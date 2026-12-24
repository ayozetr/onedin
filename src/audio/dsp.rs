use super::{BANDS, CHANNELS};
use crate::core::{Eq3, Graphic, MAX_VOLUME};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

const RAMP_SECS: f32 = 0.010;
/// The middle of each band of the spectrum, in Hz.
const CENTRES: [f64; BANDS] = [60.0, 150.0, 400.0, 1000.0, 2400.0, 5000.0, 9000.0, 14_000.0];

/// The middle of what each slider of the graphic equaliser moves, in Hz.
const SLIDERS: [f64; 5] = [60.0, 250.0, 1000.0, 3500.0, 10_000.0];

/// Everything that colours the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tone {
    pub eq: Eq3,
    pub graphic: Graphic,
}

impl From<Eq3> for Tone {
    fn from(eq: Eq3) -> Self {
        Self { eq, ..Self::default() }
    }
}

/// One dB per step, and silence at zero.
pub fn volume_gain(volume: u8) -> f32 {
    match volume {
        0 => 0.0,
        MAX_VOLUME.. => 1.0,
        v => 10f32.powf((f32::from(v) - f32::from(MAX_VOLUME)) / 20.0),
    }
}

/// Tone control and volume. Bit-transparent with a flat EQ at full volume.
pub struct Dsp {
    rate: f32,
    chain: Chain,
    /// The chain being faded out after an EQ change, and how much of it is left.
    old: Option<(Chain, f32)>,
    gain: f32,
}

impl Dsp {
    pub fn new(rate: u32, tone: impl Into<Tone>, gain: f32) -> Self {
        Self { rate: rate as f32, chain: Chain::new(rate as f32, tone.into()), old: None, gain }
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Forgets the sound so far; the next frames fade in.
    pub fn reset(&mut self) {
        self.gain = 0.0;
        self.old = None;
        self.chain = Chain::new(self.rate, self.chain.tone);
    }

    /// Never allocates, so it is safe in the audio callback.
    pub fn process(&mut self, frames: &mut [f32], tone: impl Into<Tone>, target: f32) {
        let tone = tone.into();
        if tone != self.chain.tone && self.old.is_none() {
            let new = Chain::new(self.rate, tone);
            self.old = Some((std::mem::replace(&mut self.chain, new), 1.0));
        }
        let step = 1.0 / (RAMP_SECS * self.rate);
        for frame in frames.as_chunks_mut::<CHANNELS>().0 {
            let input = [frame[0], frame[1]];
            let mut wet = self.chain.run(input);
            if let Some((old, left)) = &mut self.old {
                let was = old.run(input);
                wet = [0, 1].map(|c| wet[c] + (was[c] - wet[c]) * *left);
                *left -= step;
                if *left <= 0.0 {
                    self.old = None;
                }
            }
            self.gain += (target - self.gain).clamp(-step, step);
            frame[0] = wet[0] * self.gain;
            frame[1] = wet[1] * self.gain;
        }
    }
}

struct Chain {
    tone: Tone,
    /// Lowers everything by the biggest boost, so boosting does not clip.
    headroom: f64,
    bands: [Option<Biquad>; 8],
}

impl Chain {
    fn new(rate: f32, tone: Tone) -> Self {
        let Tone { eq, graphic: [a, b, c, d, e] } = tone;
        let rate = f64::from(rate);
        let band = |db: i8, make: fn(f64, f64) -> [f64; 5], freq: f64| {
            (db != 0).then(|| Biquad { c: make(10f64.powf(f64::from(db) / 40.0), TAU * freq / rate), z: [[0.0; 2]; 2] })
        };
        let bands = [
            band(eq.bass, low_shelf, 100.0),
            band(eq.mid, peak, 1000.0),
            band(eq.treble, high_shelf, 10_000.0),
            band(a, peak, SLIDERS[0]),
            band(b, peak, SLIDERS[1]),
            band(c, peak, SLIDERS[2]),
            band(d, peak, SLIDERS[3]),
            band(e, peak, SLIDERS[4]),
        ];
        let loudest = (0..96)
            .map(|i| 20.0 * 1000f64.powf(f64::from(i) / 95.0))
            .map(|f| bands.iter().flatten().map(|b| b.magnitude(TAU * f / rate)).product::<f64>())
            .fold(1.0, f64::max);
        Self { tone, headroom: 1.0 / loudest, bands }
    }

    fn run(&mut self, input: [f32; CHANNELS]) -> [f32; CHANNELS] {
        if self.bands.iter().all(Option::is_none) {
            return input;
        }
        let mut frame = input.map(|s| f64::from(s) * self.headroom);
        for band in self.bands.iter_mut().flatten() {
            for (c, s) in frame.iter_mut().enumerate() {
                *s = band.run(c, *s);
            }
        }
        // Phase shift can still push a rare peak over full scale.
        frame.map(|s| s.clamp(-1.0, 1.0) as f32)
    }
}

/// Splits the sound into the bands of a spectrum display. It only listens.
pub struct Spectrum([Biquad; BANDS]);

impl Spectrum {
    pub fn new(rate: u32) -> Self {
        let rate = f64::from(rate);
        // Slow outputs have no treble to show.
        Self(CENTRES.map(|f| Biquad { c: band_pass(TAU * f.min(rate * 0.45) / rate), z: [[0.0; 2]; 2] }))
    }

    /// The peak of each band over these frames.
    pub fn peaks(&mut self, frames: &[f32]) -> [f32; BANDS] {
        let mut peaks = [0f64; BANDS];
        for frame in frames.as_chunks::<CHANNELS>().0 {
            let middle = f64::from(frame[0] + frame[1]) / 2.0;
            for (band, peak) in self.0.iter_mut().zip(&mut peaks) {
                *peak = peak.max(band.run(0, middle).abs());
            }
        }
        peaks.map(|p| p as f32)
    }
}

/// Transposed direct form II: b0 b1 b2 a1 a2, with a0 divided out.
struct Biquad {
    c: [f64; 5],
    z: [[f64; 2]; CHANNELS],
}

impl Biquad {
    fn run(&mut self, channel: usize, x: f64) -> f64 {
        let ([b0, b1, b2, a1, a2], z) = (self.c, &mut self.z[channel]);
        let y = b0 * x + z[0];
        z[0] = b1 * x - a1 * y + z[1];
        z[1] = b2 * x - a2 * y;
        y
    }

    fn magnitude(&self, w: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.c;
        let at = |c0: f64, c1: f64, c2: f64| {
            let re = c0 + c1 * w.cos() + c2 * (2.0 * w).cos();
            let im = c1 * w.sin() + c2 * (2.0 * w).sin();
            re.hypot(im)
        };
        at(b0, b1, b2) / at(1.0, a1, a2)
    }
}

// Coefficients from Robert Bristow-Johnson's Audio EQ Cookbook; `a` is the square root of the gain.

fn low_shelf(a: f64, w: f64) -> [f64; 5] {
    shelf(a, w, 1.0)
}

fn high_shelf(a: f64, w: f64) -> [f64; 5] {
    shelf(a, w, -1.0)
}

/// The two shelves differ only in the sign of the cosine terms.
fn shelf(a: f64, w: f64, side: f64) -> [f64; 5] {
    let cos = w.cos() * side;
    let slope = 2.0 * a.sqrt() * w.sin() * FRAC_1_SQRT_2;
    let (p, m) = (a + 1.0, a - 1.0);
    let a0 = p + m * cos + slope;
    [
        a * (p - m * cos + slope) / a0,
        side * 2.0 * a * (m - p * cos) / a0,
        a * (p - m * cos - slope) / a0,
        side * -2.0 * (m + p * cos) / a0,
        (p + m * cos - slope) / a0,
    ]
}

fn peak(a: f64, w: f64) -> [f64; 5] {
    const Q: f64 = 0.7;
    let alpha = w.sin() / (2.0 * Q);
    let a0 = 1.0 + alpha / a;
    let b1 = -2.0 * w.cos() / a0;
    [(1.0 + alpha * a) / a0, b1, (1.0 - alpha * a) / a0, b1, (1.0 - alpha / a) / a0]
}

fn band_pass(w: f64) -> [f64; 5] {
    const Q: f64 = 1.1;
    let alpha = w.sin() / (2.0 * Q);
    let a0 = 1.0 + alpha;
    [alpha / a0, 0.0, -alpha / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0]
}
