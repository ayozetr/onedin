//! The sound of a car's indicators.
use super::{CHANNELS, MAX_VOLUME, Resample, volume_gain};
use std::time::Duration;

/// Two clicks of the same length, one after the other: the lamp goes on, the lamp goes off.
const SOUND: &[u8] = include_bytes!("../../assets/sounds/blinker.wav");
const HEADER: usize = 44;
const SOUND_RATE: u32 = 44_100;
/// From one click to the other.
pub const HALF: Duration = Duration::from_millis(400);
/// It is heard at least as loud as the music at this volume.
const QUIETEST: u8 = 30;

/// Repeats the two clicks for as long as the hazard lights are on.
pub struct Blinker {
    clicks: [Vec<f32>; 2],
    /// Frames from one click to the other.
    half: usize,
    /// Where it is in the round; nowhere when off.
    at: Option<usize>,
}

impl Blinker {
    pub fn new(rate: u32) -> Self {
        let samples: Vec<f32> =
            SOUND[HEADER..].as_chunks().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect();
        let click = |samples: &[f32]| {
            let stereo: Vec<f32> = samples.iter().flat_map(|s| [*s; CHANNELS]).collect();
            let (mut resample, mut out) = (Resample::new(SOUND_RATE, rate), vec![]);
            resample.push(&stereo, &mut out);
            resample.finish(&mut out);
            out.into_iter().step_by(CHANNELS).collect()
        };
        let (on, off) = samples.split_at(samples.len() / 2);
        Self { clicks: [click(on), click(off)], half: (HALF.as_secs_f64() * f64::from(rate)) as usize, at: None }
    }

    /// Adds it to `out`. Returns whether the lamp is lit.
    pub fn render(&mut self, on: bool, volume: u8, out: &mut [f32]) -> bool {
        let gain = volume_gain(volume.clamp(QUIETEST, MAX_VOLUME));
        for frame in out.as_chunks_mut::<CHANNELS>().0 {
            let at = match self.at {
                // Switched off, a click that has begun is still heard whole.
                Some(at) if on || at % self.half != 0 => at,
                _ if on => 0,
                _ => {
                    self.at = None;
                    return false;
                }
            };
            if let Some(sample) = self.clicks[at / self.half].get(at % self.half) {
                frame.iter_mut().for_each(|s| *s = (*s + sample * gain).clamp(-1.0, 1.0));
            }
            self.at = Some((at + 1) % (2 * self.half));
        }
        on && self.at.is_some_and(|at| at < self.half)
    }
}
