use super::blinker::HALF;
use super::{AudioError, AudioEvent, BANDS, CHANNELS, Feeder, Listener, Mixer, Shared};
use crate::core::{Eq3, Graphic};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, SampleFormat, StreamConfig};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How much decoded audio waits in the buffer.
const BUFFER_MS: usize = 200;
const POLL: Duration = Duration::from_millis(15);
const RETRY: Duration = Duration::from_secs(1);
/// Silence before the sound card may rest.
const REST: Duration = Duration::from_secs(10);

enum Order {
    Play(u64, PathBuf, Duration),
    Next(Option<PathBuf>),
    Stop(u64),
}

/// Plays files on the default output device.
pub struct Engine {
    shared: Arc<Shared>,
    orders: Option<Sender<Order>>,
    thread: Option<JoinHandle<()>>,
    /// Numbers every start and stop, so late events can be told apart.
    session: AtomicU64,
    listener: Mutex<Option<Listener>>,
}

impl Engine {
    /// `on_event` runs on the decoding thread. It gets the number of the `play` the event belongs to.
    pub fn new(on_event: impl FnMut(u64, AudioEvent) + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let (orders, inbox) = channel();
        let worker_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name("audio-feeder".into())
            .spawn(move || run(&worker_shared, &inbox, on_event))
            .expect("the system can start a thread");
        Self {
            shared,
            orders: Some(orders),
            thread: Some(thread),
            session: AtomicU64::new(0),
            listener: Mutex::default(),
        }
    }

    /// Returns the number its events will carry.
    pub fn play(&self, path: &Path, from: Duration) -> u64 {
        let session = self.session.fetch_add(1, Relaxed) + 1;
        self.order(Order::Play(session, path.to_owned(), from));
        session
    }

    /// The file to continue with, without a gap, when the current one ends.
    pub fn queue_next(&self, path: Option<PathBuf>) {
        self.order(Order::Next(path));
    }

    pub fn stop(&self) {
        self.order(Order::Stop(self.session.fetch_add(1, Relaxed) + 1));
    }

    pub fn set_playing(&self, on: bool) {
        self.shared.set_playing(on);
    }

    pub fn set_volume(&self, volume: u8) {
        self.shared.set_volume(volume);
    }

    pub fn set_graphic(&self, graphic: Graphic) {
        self.shared.set_graphic(graphic);
    }

    pub fn set_eq(&self, eq: Eq3) {
        self.shared.set_eq(eq);
    }

    /// The sound of a faceplate snapping in.
    pub fn click(&self) {
        self.shared.click();
    }

    pub fn set_hazard(&self, on: bool) {
        self.shared.set_hazard(on);
    }

    /// Has the sound card ready for a click that comes soon.
    pub fn wake(&self) {
        self.shared.wake();
    }

    pub fn hazard_lit(&self) -> bool {
        self.shared.hazard_lit()
    }

    /// Whether the levels and the spectrum also follow what the Spotify app plays.
    pub fn listen_to_spotify(&self, on: bool) {
        let mut listener = self.listener.lock().expect("no panics while holding it");
        if on != listener.is_some() {
            *listener = on.then(|| Listener::new("spotify", self.shared.clone()));
        }
    }

    /// Reads and resets the peak levels.
    pub fn take_levels(&self) -> [f32; CHANNELS] {
        self.shared.take_levels()
    }

    /// Reads and resets the peaks of the spectrum's bands.
    pub fn take_bands(&self) -> [f32; BANDS] {
        self.shared.take_bands()
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            // Fails only if the thread panicked, which it has already reported.
            let _ = orders.send(order);
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Output {
    feeder: Feeder,
    broken: Arc<AtomicBool>,
    stream: cpal::Stream,
    resting: bool,
    /// When there last was something to hear.
    heard: Instant,
    /// Clicks and wakes so far.
    calls: u32,
}

impl Output {
    /// Lets the sound card rest while there is nothing to hear, and wakes it.
    fn rest(&mut self, shared: &Shared) {
        let calls = shared.calls();
        if shared.playing.load(Relaxed) || shared.hazard.load(Relaxed) || calls != self.calls {
            (self.calls, self.heard) = (calls, Instant::now());
            if self.resting {
                match self.stream.play() {
                    Ok(()) => self.resting = false,
                    Err(_) => self.broken.store(true, Relaxed),
                }
            }
        } else if !self.resting && self.heard.elapsed() >= REST {
            self.heard = Instant::now();
            // An output that cannot pause just runs on.
            self.resting = self.stream.pause().is_ok();
        }
    }
}

fn open_output(shared: &Arc<Shared>) -> Result<Output, AudioError> {
    let fail = |e: cpal::Error| AudioError::Output(e.to_string());
    let device =
        cpal::default_host().default_output_device().ok_or_else(|| AudioError::Output("no output device".into()))?;
    let default = device.default_output_config().map_err(fail)?;
    if default.sample_format() != SampleFormat::F32 {
        eprintln!("audio: the device prefers {}, asking for f32", default.sample_format());
    }
    let mut config: StreamConfig = default.into();
    config.channels = CHANNELS as u16;
    let rate = config.sample_rate;
    let (tx, rx) = rtrb::RingBuffer::new(rate as usize * BUFFER_MS / 1000 * CHANNELS);
    // A new ring starts empty, so there is nothing for the mixer to flush.
    shared.flushed.store(shared.flush.load(Relaxed), Relaxed);
    shared.played.store(0, Relaxed);
    let calls = shared.calls();
    let mut mixer = Mixer::new(shared.clone(), rx, rate);
    let broken = Arc::new(AtomicBool::new(false));
    let flag = broken.clone();
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| mixer.render(out),
            move |e: cpal::Error| match e.kind() {
                // Rerouted by the system, or a passing hiccup: the stream lives on.
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
                _ => {
                    eprintln!("audio: {e}");
                    flag.store(true, Relaxed);
                }
            },
            None,
        )
        .map_err(fail)?;
    stream.play().map_err(fail)?;
    Ok(Output {
        feeder: Feeder::new(shared.clone(), tx, rate),
        broken,
        stream,
        resting: false,
        heard: Instant::now(),
        calls,
    })
}

fn run(shared: &Arc<Shared>, inbox: &Receiver<Order>, mut on_event: impl FnMut(u64, AudioEvent)) {
    let mut session = 0;
    let begun = Instant::now();
    let mut output: Option<Output> = None;
    let mut retry_at = Instant::now();
    // Survives losing the device: what to resume, and what follows it.
    let mut current: Option<(PathBuf, Duration)> = None;
    let mut next: Option<PathBuf> = None;
    let mut events = vec![];
    let mut busy = false;
    loop {
        let order = if busy {
            inbox.try_recv().ok()
        } else {
            match inbox.recv_timeout(POLL) {
                Ok(order) => Some(order),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        };
        if output.as_ref().is_some_and(|o| o.broken.load(Relaxed)) {
            output = None;
        }
        let mut restart = false;
        if output.is_none() && Instant::now() >= retry_at {
            match open_output(shared) {
                Ok(new) => (output, restart) = (Some(new), current.is_some()),
                Err(e) => {
                    eprintln!("{e}");
                    retry_at = Instant::now() + RETRY;
                }
            }
        }
        match order {
            Some(Order::Play(number, path, from)) => {
                (session, current, next, restart) = (number, Some((path, from)), None, true);
            }
            Some(Order::Next(path)) => {
                next.clone_from(&path);
                if let Some(o) = &mut output {
                    o.feeder.queue_next(path);
                }
            }
            Some(Order::Stop(number)) => {
                session = number;
                (current, next) = (None, None);
                if let Some(o) = &mut output {
                    o.feeder.clear();
                }
            }
            None => {}
        }
        let Some(o) = &mut output else {
            // Nobody hears the hazard lights, but they blink.
            shared.lit.store(begun.elapsed().as_millis() / HALF.as_millis() % 2 == 0, Relaxed);
            busy = false;
            continue;
        };
        o.rest(shared);
        if let Some((path, from)) = current.as_ref().filter(|_| restart) {
            if let Err(e) = o.feeder.play(path, *from) {
                eprintln!("{e}");
                events.push(AudioEvent::Unreadable(path.clone()));
                current = None;
            } else {
                o.feeder.queue_next(next.clone());
            }
        }
        busy = o.feeder.step(&mut events);
        for event in events.drain(..) {
            match &event {
                AudioEvent::Started(path) => {
                    if next.as_ref() == Some(path) {
                        next = None;
                    }
                    current = o.feeder.current();
                }
                AudioEvent::Position(_) => current = o.feeder.current(),
                AudioEvent::Ended => current = None,
                AudioEvent::Unreadable(_) => {}
            }
            on_event(session, event);
        }
    }
}
