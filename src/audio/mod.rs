//! Local playback. Two halves meet at a lock-free ring buffer: the [`Feeder`]
//! decodes on a normal thread, the [`Mixer`] runs inside the audio callback.
mod blinker;
mod decode;
mod dsp;
mod engine;
mod extra;
mod feeder;
mod listener;
mod mixer;
mod resample;

pub use blinker::Blinker;
pub use decode::{AudioError, FileReader};
pub use dsp::{Dsp, Spectrum, Tone, volume_gain};
pub use engine::Engine;
pub use extra::ExtraReader;
pub use feeder::{AudioEvent, Feeder};
pub use listener::Listener;
pub use mixer::Mixer;
pub use resample::Resample;

use crate::core::{Eq3, Graphic, MAX_VOLUME};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

/// Everything is interleaved stereo from the decoder onwards.
pub const CHANNELS: usize = 2;
/// How many parts a spectrum has.
pub const BANDS: usize = 8;
/// The car's own sounds are always this loud, whatever the radio does.
const CAR_GAIN: f32 = 0.08;

/// Values both halves can read without waiting for each other.
pub struct Shared {
    playing: AtomicBool,
    volume: AtomicU32,
    eq: AtomicU32,
    graphic: AtomicU64,
    /// Bumped to ask the mixer to discard what is buffered; it answers in `flushed`.
    flush: AtomicU32,
    flushed: AtomicU32,
    /// Frames played since the last flush.
    played: AtomicU64,
    levels: [AtomicU32; CHANNELS],
    bands: [AtomicU32; BANDS],
    /// Counts the clicks asked for.
    clicks: AtomicU32,
    /// Counts the calls to `wake`.
    wakes: AtomicU32,
    hazard: AtomicBool,
    /// The hazard lamp is lit at this moment.
    lit: AtomicBool,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            playing: AtomicBool::new(false),
            volume: AtomicU32::new(MAX_VOLUME.into()),
            eq: AtomicU32::new(0),
            graphic: AtomicU64::new(0),
            flush: AtomicU32::new(0),
            flushed: AtomicU32::new(0),
            played: AtomicU64::new(0),
            levels: Default::default(),
            bands: Default::default(),
            clicks: AtomicU32::new(0),
            wakes: AtomicU32::new(0),
            hazard: AtomicBool::new(false),
            lit: AtomicBool::new(false),
        }
    }
}

impl Shared {
    pub fn set_playing(&self, on: bool) {
        self.playing.store(on, Relaxed);
    }

    pub fn set_volume(&self, volume: u8) {
        self.volume.store(volume.into(), Relaxed);
    }

    pub fn set_eq(&self, eq: Eq3) {
        let [a, b, c] = [eq.bass, eq.mid, eq.treble].map(|v| v as u8);
        self.eq.store(u32::from_le_bytes([a, b, c, 0]), Relaxed);
    }

    pub fn set_graphic(&self, graphic: Graphic) {
        let [a, b, c, d, e] = graphic.map(|v| v as u8);
        self.graphic.store(u64::from_le_bytes([a, b, c, d, e, 0, 0, 0]), Relaxed);
    }

    /// Plays the sound of a faceplate snapping in, over whatever plays.
    pub fn click(&self) {
        self.clicks.fetch_add(1, Relaxed);
    }

    /// The hazard lights, heard over whatever plays.
    pub fn set_hazard(&self, on: bool) {
        self.hazard.store(on, Relaxed);
    }

    fn calls(&self) -> u32 {
        self.clicks.load(Relaxed).wrapping_add(self.wakes.load(Relaxed))
    }

    /// Has the sound card ready for a sound that comes soon.
    pub fn wake(&self) {
        self.wakes.fetch_add(1, Relaxed);
    }

    pub fn hazard_lit(&self) -> bool {
        self.lit.load(Relaxed)
    }

    fn tone(&self) -> Tone {
        let [bass, mid, treble, _] = self.eq.load(Relaxed).to_le_bytes().map(|v| v as i8);
        let [a, b, c, d, e, ..] = self.graphic.load(Relaxed).to_le_bytes().map(|v| v as i8);
        Tone { eq: Eq3 { bass, mid, treble }, graphic: [a, b, c, d, e] }
    }

    /// Adds these frames to the levels and the bands.
    pub fn measure(&self, spectrum: &mut Spectrum, frames: &[f32]) {
        for (c, level) in self.levels.iter().enumerate() {
            let peak = frames.iter().skip(c).step_by(CHANNELS).fold(0f32, |m, s| m.max(s.abs()));
            level.fetch_max(peak.to_bits(), Relaxed);
        }
        for (peak, band) in spectrum.peaks(frames).into_iter().zip(&self.bands) {
            band.fetch_max(peak.to_bits(), Relaxed);
        }
    }

    /// Peak level per channel since the last call, before volume.
    pub fn take_levels(&self) -> [f32; CHANNELS] {
        self.levels.each_ref().map(|l| f32::from_bits(l.swap(0, Relaxed)))
    }

    /// The same for each band of the spectrum, from bass to treble.
    pub fn take_bands(&self) -> [f32; BANDS] {
        self.bands.each_ref().map(|l| f32::from_bits(l.swap(0, Relaxed)))
    }
}
