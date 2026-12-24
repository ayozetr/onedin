use super::segments::{CHARACTERS, LEFT, METER_BLOCK, PITCH, SEGMENTS, TOP};
use crate::core::LCD_WIDTH;
use std::fmt::Write;

const COLUMNS: usize = 28;
const ROWS: usize = 3;
/// How far the meter falls per second, as a share of its length.
const FALL: f32 = 1.6;

/// Outlines of the lit and the unlit segments for a line of text.
pub fn text_commands(text: &str) -> (String, String) {
    let (mut lit, mut unlit) = (String::new(), String::new());
    let mut chars = text.chars();
    for cell in 0..LCD_WIDTH {
        let c = chars.next().unwrap_or(' ');
        let on = CHARACTERS.iter().find(|(known, _)| *known == c).map_or(0, |(_, bits)| *bits);
        for (i, segment) in SEGMENTS.iter().enumerate() {
            let out = if on >> i & 1 == 1 { &mut lit } else { &mut unlit };
            shift(segment, LEFT + cell as f32 * PITCH, TOP, out);
        }
    }
    (lit, unlit)
}

/// Outlines of the lit and the unlit blocks for a level between 0 and 1.
pub fn meter_commands(level: f32) -> (String, String) {
    let (mut lit, mut unlit) = (String::new(), String::new());
    let columns = (level.clamp(0.0, 1.0) * COLUMNS as f32).round() as usize;
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let out = if column < columns { &mut lit } else { &mut unlit };
            let x = 663.5 + (ROWS - 1 - row) as f32 + column as f32 * 6.62;
            shift(METER_BLOCK, x, 180.0 + row as f32 * 6.75, out);
        }
    }
    (lit, unlit)
}

/// Moves an outline made only of absolute `M`, `L` and `Z`.
pub(super) fn shift(path: &str, dx: f32, dy: f32, out: &mut String) {
    for part in path.split_inclusive(|c: char| c.is_ascii_uppercase()) {
        let (numbers, letter) = part.split_at(part.len() - 1);
        if let Some((x, y)) = numbers.split_once(' ') {
            let at = |v: &str| v.parse::<f32>().expect("generated numbers");
            write!(out, "{:.2} {:.2}", at(x) + dx, at(y) + dy).expect("writing to a string");
        }
        out.push_str(letter);
    }
}

/// Turns peaks into a needle that jumps up and falls gently.
#[derive(Default)]
pub struct Meter(f32);

impl Meter {
    pub fn update(&mut self, peak: f32, seconds: f32) -> f32 {
        // -40 dB to full scale, which is where music lives.
        let level = if peak > 0.0 { 1.0 + peak.log10() / 2.0 } else { 0.0 };
        self.0 = level.clamp(0.0, 1.0).max(self.0 - FALL * seconds).max(0.0);
        self.0
    }
}
