//! Reads audio tracks ahead of time, so a scratch has seconds to be read again before it is heard.
use super::device::Device;
use super::toc::{Extent, extents, locate, parse_path};
use crate::audio::{AudioError, CHANNELS};
use std::io;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

pub const RATE: u32 = 44_100;
/// One frame is 1/75 s of 16-bit stereo.
pub const FRAME_BYTES: usize = 2352;
/// Frames asked for at once.
pub const BLOCK: usize = 25;
/// Blocks kept ready: about eight seconds.
const AHEAD: usize = 24;
const TRIES: usize = 4;
/// How long the caller waits before it gets a chance to do something else.
const PATIENCE: Duration = Duration::from_millis(20);

/// Something that hands out whole frames.
pub trait Frames: Send + 'static {
    /// Fills the buffer, which holds whole frames, from this one on.
    fn read(&mut self, lba: i32, buffer: &mut [u8]) -> io::Result<()>;
}

/// One track of an audio disc as interleaved stereo.
pub struct DiscReader {
    blocks: Receiver<Vec<f32>>,
    fetching: JoinHandle<()>,
    /// Opens the disc again to start elsewhere.
    reopen: Box<dyn Fn() -> io::Result<Box<dyn Frames>> + Send>,
    extent: Extent,
    skip: usize,
}

impl Frames for Box<dyn Frames> {
    fn read(&mut self, lba: i32, buffer: &mut [u8]) -> io::Result<()> {
        (**self).read(lba, buffer)
    }
}

impl DiscReader {
    /// `None` if the path does not name a disc's track.
    pub fn open(path: &Path) -> Option<Result<Self, AudioError>> {
        let (device, number) = parse_path(path)?;
        let fail = |e| AudioError::Open(path.to_owned(), e);
        let extent = Device::open(&device).and_then(|d| d.toc()).and_then(|toc| {
            extents(&toc).into_iter().find(|e| e.number == number).ok_or_else(|| io::ErrorKind::NotFound.into())
        });
        let start = move |extent| {
            Self::new(extent, move || {
                Device::open(&device).map(|d| {
                    d.quieten();
                    Box::new(d) as Box<dyn Frames>
                })
            })
        };
        Some(extent.and_then(start).map_err(fail))
    }

    pub fn new(extent: Extent, reopen: impl Fn() -> io::Result<Box<dyn Frames>> + Send + 'static) -> io::Result<Self> {
        let (blocks, fetching) = ahead(reopen()?, extent.start, extent.end)?;
        Ok(Self { blocks, fetching, reopen: Box::new(reopen), extent, skip: 0 })
    }

    /// Appends the next piece, or nothing if the drive is still at it. False at the end.
    pub fn read(&mut self, out: &mut Vec<f32>) -> bool {
        match self.blocks.recv_timeout(PATIENCE) {
            Ok(block) => {
                let skipped = self.skip.min(block.len());
                self.skip -= skipped;
                out.extend_from_slice(&block[skipped..]);
                true
            }
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => false,
        }
    }

    /// The drive has nothing left to do for this track.
    pub fn is_fetched(&self) -> bool {
        self.fetching.is_finished()
    }

    pub fn seek(&mut self, to: Duration) -> bool {
        let (frame, samples) = locate(to);
        let from = self.extent.start.saturating_add(frame);
        if from >= self.extent.end {
            return false;
        }
        let Ok((blocks, fetching)) = (self.reopen)().and_then(|disc| ahead(disc, from, self.extent.end)) else {
            return false;
        };
        // Dropping the old receiver ends the old thread.
        (self.blocks, self.fetching, self.skip) = (blocks, fetching, samples * CHANNELS);
        true
    }
}

type Ahead = (Receiver<Vec<f32>>, JoinHandle<()>);

fn ahead(disc: Box<dyn Frames>, from: i32, to: i32) -> io::Result<Ahead> {
    let (blocks, ready) = sync_channel(AHEAD);
    let thread = std::thread::Builder::new().name("disc".into()).spawn(move || fetch(disc, from, to, &blocks))?;
    Ok((ready, thread))
}

fn fetch(mut disc: impl Frames, from: i32, to: i32, blocks: &SyncSender<Vec<f32>>) {
    let mut buffer = vec![0; BLOCK * FRAME_BYTES];
    let mut at = from;
    while at < to {
        let count = BLOCK.min((to - at) as usize);
        let bytes = &mut buffer[..count * FRAME_BYTES];
        if disc.read(at, bytes).is_err() && !frame_by_frame(&mut disc, at, bytes) {
            return;
        }
        let sample = |b: &[u8; 2]| f32::from(i16::from_le_bytes(*b)) / 32768.0;
        if blocks.send(bytes.as_chunks().0.iter().map(sample).collect()).is_err() {
            return;
        }
        at += count as i32;
    }
}

/// Saves what can be read around a scratch; the rest becomes silence. False if the disc is gone.
fn frame_by_frame(disc: &mut impl Frames, at: i32, bytes: &mut [u8]) -> bool {
    for (n, frame) in bytes.as_chunks_mut::<FRAME_BYTES>().0.iter_mut().enumerate() {
        let mut result = disc.read(at + n as i32, frame);
        for _ in 1..TRIES {
            if result.is_ok() {
                break;
            }
            result = disc.read(at + n as i32, frame);
        }
        let Err(e) = result else { continue };
        if matches!(e.raw_os_error(), Some(libc::ENOMEDIUM | libc::ENODEV | libc::ENXIO)) {
            return false;
        }
        frame.fill(0);
    }
    true
}
