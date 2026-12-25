use super::decode::Reader;
use super::{AudioError, CHANNELS, Resample, Shared};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::time::Duration;

const POSITION_EVERY: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    /// This file is now what you hear.
    Started(PathBuf),
    Position(Duration),
    /// Nothing is left to play.
    Ended,
    Unreadable(PathBuf),
}

/// Where in the output a file begins, and where in that file.
struct Mark {
    at: u64,
    path: PathBuf,
    offset: Duration,
    announced: bool,
}

#[derive(PartialEq)]
enum State {
    Idle,
    Decoding,
    /// The queued file was unreadable; the owner must queue another, or nothing.
    WaitingForNext,
    /// Everything is decoded, the buffer is playing out.
    Draining,
}

/// The decoding half: keeps the ring buffer full and reports what is audible.
pub struct Feeder {
    shared: Arc<Shared>,
    ring: rtrb::Producer<f32>,
    rate: u32,
    state: State,
    reader: Option<Reader>,
    resample: Option<Resample>,
    next: Option<PathBuf>,
    /// The next track, opened early.
    opened: Option<(PathBuf, Reader)>,
    decoded: Vec<f32>,
    ready: Vec<f32>,
    sent: usize,
    /// Output frames produced since the last flush.
    produced: u64,
    marks: VecDeque<Mark>,
    reported: Option<Duration>,
}

impl Feeder {
    pub fn new(shared: Arc<Shared>, ring: rtrb::Producer<f32>, rate: u32) -> Self {
        Self {
            shared,
            ring,
            rate,
            state: State::Idle,
            reader: None,
            resample: None,
            next: None,
            opened: None,
            decoded: vec![],
            ready: vec![],
            sent: 0,
            produced: 0,
            marks: VecDeque::new(),
            reported: None,
        }
    }

    /// Replaces whatever is playing.
    pub fn play(&mut self, path: &Path, from: Duration) -> Result<(), AudioError> {
        // Moving about in the file that is open already: it need not be opened again.
        let same = !from.is_zero() && self.marks.back().is_some_and(|m| m.path == path);
        let open = self.reader.take().filter(|_| same);
        self.clear();
        let mut reader = open.map_or_else(|| Reader::open(path), Ok)?;
        let offset = if !from.is_zero() && reader.seek(from) {
            from
        } else {
            if !from.is_zero() {
                reader = Reader::open(path)?;
            }
            Duration::ZERO
        };
        self.resample = Some(Resample::new(reader.rate(), self.rate));
        self.reader = Some(reader);
        self.marks.push_back(Mark { at: 0, path: path.to_owned(), offset, announced: false });
        self.state = State::Decoding;
        Ok(())
    }

    /// Stops and forgets everything, including the queued file.
    pub fn clear(&mut self) {
        self.next = None;
        self.opened = None;
        self.reader = None;
        self.resample = None;
        self.state = State::Idle;
        self.ready.clear();
        self.sent = 0;
        self.produced = 0;
        self.marks.clear();
        self.reported = None;
        self.shared.flush.fetch_add(1, Release);
    }

    pub fn queue_next(&mut self, path: Option<PathBuf>) {
        self.next = path;
        if self.opened.as_ref().is_some_and(|(p, _)| self.next.as_ref() != Some(p)) {
            self.opened = None;
        }
        if self.state == State::WaitingForNext {
            self.state = State::Decoding;
        }
    }

    /// The file being heard and the position in it.
    pub fn current(&self) -> Option<(PathBuf, Duration)> {
        let played = if self.flushing() { 0 } else { self.shared.played.load(Relaxed) };
        let mark = self.marks.iter().rev().find(|m| m.at <= played)?;
        let secs = (played - mark.at) as f64 / f64::from(self.rate);
        Some((mark.path.clone(), mark.offset + Duration::from_secs_f64(secs)))
    }

    /// Does a slice of work. Returns true if there is more to do right away.
    pub fn step(&mut self, events: &mut Vec<AudioEvent>) -> bool {
        self.report(events);
        if self.flushing() || self.state == State::Idle {
            return false;
        }
        if self.sent == self.ready.len() {
            self.ready.clear();
            self.sent = 0;
            if self.state == State::Decoding {
                self.decode(events);
                self.produced += (self.ready.len() / CHANNELS) as u64;
            }
        }
        let count = self.ring.slots().min(self.ready.len() - self.sent) / CHANNELS * CHANNELS;
        if count > 0
            && let Ok(chunk) = self.ring.write_chunk_uninit(count)
        {
            chunk.fill_from_iter(self.ready[self.sent..self.sent + count].iter().copied());
            self.sent += count;
        }
        if self.state == State::Draining
            && self.sent == self.ready.len()
            && self.shared.played.load(Relaxed) >= self.produced
        {
            self.state = State::Idle;
            events.push(AudioEvent::Ended);
        }
        self.sent == self.ready.len() && self.state == State::Decoding
    }

    fn flushing(&self) -> bool {
        self.shared.flush.load(Relaxed) != self.shared.flushed.load(Acquire)
    }

    fn decode(&mut self, events: &mut Vec<AudioEvent>) {
        let resample = self.resample.as_mut().expect("set with the reader");
        if let Some(reader) = &mut self.reader {
            self.decoded.clear();
            if reader.read(&mut self.decoded) {
                if !self.decoded.is_empty() {
                    resample.push(&self.decoded, &mut self.ready);
                }
                if self.opened.is_none()
                    && reader.wants_next()
                    && let Some(path) = &self.next
                    && let Ok(next) = Reader::open(path)
                {
                    self.opened = Some((path.clone(), next));
                }
                return;
            }
            self.reader = None;
        }
        let Some(path) = self.next.take() else {
            resample.finish(&mut self.ready);
            self.state = State::Draining;
            return;
        };
        let opened = self.opened.take().filter(|(p, _)| *p == path);
        match opened.map_or_else(|| Reader::open(&path), |(_, reader)| Ok(reader)) {
            Ok(reader) => {
                // Same rate: the resampler runs on, so there is no seam between songs.
                if reader.rate() != resample.from() {
                    resample.finish(&mut self.ready);
                    *resample = Resample::new(reader.rate(), self.rate);
                }
                let at = self.produced + (self.ready.len() / CHANNELS) as u64 + resample.held();
                self.marks.push_back(Mark { at, path, offset: Duration::ZERO, announced: false });
                self.reader = Some(reader);
            }
            Err(_) => {
                self.state = State::WaitingForNext;
                events.push(AudioEvent::Unreadable(path));
            }
        }
    }

    fn report(&mut self, events: &mut Vec<AudioEvent>) {
        if self.flushing() {
            return;
        }
        let played = self.shared.played.load(Relaxed);
        while self.marks.len() > 1 && self.marks[1].at <= played {
            self.marks.pop_front();
            self.reported = None;
        }
        if let Some(mark) = self.marks.front_mut().filter(|m| !m.announced) {
            mark.announced = true;
            events.push(AudioEvent::Started(mark.path.clone()));
        }
        if let Some((_, position)) = self.current()
            && self.reported.is_none_or(|last| position.abs_diff(last) >= POSITION_EVERY)
        {
            self.reported = Some(position);
            events.push(AudioEvent::Position(position));
        }
    }
}
