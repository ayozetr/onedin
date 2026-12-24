//! The silver faceplate's display: a line of characters, a spectrum and what surrounds them.
use super::Meter;
use super::lcd::shift;
use super::segments::CHARACTERS;
use super::silver_shapes::{BARS, CELLS, DIAL, GREEN, LEFT, PITCH, SEGMENTS, TOP, WEDGE, WHITE};
use crate::audio::BANDS;
use crate::core::{Display, MAX_VOLUME, scroll};
use std::time::Duration;

const STEPS: usize = BARS[0].len();
/// How long a peak stays before it drops, and how long it takes per step.
const HANG: Duration = Duration::from_millis(500);
const DROP: Duration = Duration::from_millis(70);
/// Music has less and less towards the treble; this evens the bars out.
pub(super) const TILT: [f32; BANDS] = [1.0, 1.1, 1.4, 1.8, 2.4, 3.4, 4.6, 6.0];

/// The lit outlines, by colour.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub text: String,
    pub bars: String,
    pub green: String,
    pub white: String,
}

#[derive(Default)]
pub struct Silver {
    pattern: u8,
    bands: [Meter; BANDS],
    peaks: [(usize, Duration); BANDS],
    line: String,
    line_age: Duration,
    drawn: Picture,
}

impl Silver {
    /// Ways to show the spectrum: rising bars, with peaks, peaks alone, from the middle, from the top, and none.
    pub const PATTERNS: u8 = 6;

    pub fn new(pattern: u8) -> Self {
        Self { pattern: pattern % Self::PATTERNS, ..Self::default() }
    }

    pub fn pattern(&self) -> u8 {
        self.pattern
    }

    pub fn step(&mut self, by: i8) {
        self.pattern = (self.pattern as i8 + by).rem_euclid(Self::PATTERNS as i8) as u8;
    }

    /// The picture to show, if it is not the one already there. `levels` are 0 to 1, `bands` are peaks.
    pub fn picture(
        &mut self,
        display: &Display,
        levels: [f32; 2],
        bands: [f32; BANDS],
        passed: Duration,
    ) -> Option<Picture> {
        if display.line != self.line {
            self.line.clone_from(&display.line);
            self.line_age = Duration::ZERO;
        } else {
            self.line_age += passed;
        }
        let heights: [usize; BANDS] = std::array::from_fn(|i| {
            let level = self.bands[i].update((bands[i] * TILT[i]).min(1.0), passed.as_secs_f32());
            // Quiet bands stay down, or every bar would always be half up.
            (((level - 0.25) / 0.7).clamp(0.0, 1.0) * STEPS as f32).round() as usize
        });
        for (peak, height) in self.peaks.iter_mut().zip(heights) {
            peak.1 += passed;
            if height >= peak.0 {
                *peak = (height, Duration::ZERO);
            } else if peak.1 >= HANG + DROP {
                *peak = (peak.0 - 1, HANG);
            }
        }
        let picture = if display.on { self.draw(display, levels, heights) } else { Picture::default() };
        if picture == self.drawn {
            return None;
        }
        self.drawn = picture.clone();
        Some(picture)
    }

    fn draw(&self, display: &Display, [left, right]: [f32; 2], heights: [usize; BANDS]) -> Picture {
        let mut text = String::new();
        for (cell, c) in scroll(&self.line, CELLS, self.line_age).chars().enumerate() {
            let on = CHARACTERS.iter().find(|(known, _)| *known == c).map_or(0, |(_, bits)| *bits);
            for (_, segment) in SEGMENTS.iter().enumerate().filter(|(i, _)| on >> i & 1 == 1) {
                shift(segment, LEFT + cell as f32 * PITCH, TOP, &mut text);
            }
        }
        let mut bars = String::new();
        for (bar, (height, (peak, _))) in BARS.iter().zip(heights.into_iter().zip(self.peaks)) {
            for (step, shape) in bar.iter().enumerate() {
                let at_peak = step + 1 == peak;
                let lit = match self.pattern {
                    0 => step < height,
                    1 => step < height || at_peak,
                    2 => at_peak,
                    // Twice the distance from the middle, so that a full bar is full.
                    3 => (2 * step + 1).abs_diff(STEPS) < height,
                    4 => STEPS - 1 - step < height,
                    _ => false,
                };
                if lit {
                    bars.push_str(shape);
                }
            }
        }
        let filled = |shapes: &[&'static str], level: f32| -> String {
            let count = (level.clamp(0.0, 1.0) * shapes.len() as f32).round() as usize;
            shapes[..count].concat()
        };
        let volume = f32::from(display.volume) / f32::from(MAX_VOLUME);
        Picture {
            text,
            bars,
            green: filled(&GREEN, left) + &filled(&WEDGE, left.max(right)),
            white: filled(&WHITE, right) + &filled(&DIAL, volume),
        }
    }
}
