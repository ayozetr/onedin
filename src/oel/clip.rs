//! Pioneer's `.lkd` clips: a 20-byte header, then gzip, tar and one tall BMP with the frames stacked.
use super::Rgb;
use std::fmt;
use std::io::Read;

const HEADER: usize = 20;
/// What the header calls a clip that follows the sound level.
const METER: u32 = 8;
/// Where each shade begins, in cyan clips and in white ones.
const SHADES: [[u8; 3]; 2] = [[70, 172, 225], [50, 135, 205]];
/// What clips made for one-colour displays look like on this one, from off to brightest.
const BLUES: [Rgb; 4] = [[0, 0, 0], [16, 92, 190], [38, 160, 232], [190, 240, 255]];

static FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/clips.rs"));

#[derive(Debug, PartialEq, Eq)]
pub struct ClipError(&'static str);

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "not a display clip: {}", self.0)
    }
}

impl std::error::Error for ClipError {}

#[derive(Debug)]
pub struct Clip {
    pub width: usize,
    pub height: usize,
    /// Its frames are levels, first the left channel's and then the right one's.
    pub meter: bool,
    pub frames: Vec<Vec<Rgb>>,
}

/// Every built-in clip and its name: films first, then what goes behind text, levels and stills.
pub fn clips() -> Vec<(&'static str, &'static [u8])> {
    let mut list = FILES.to_vec();
    list.sort_by_key(|(name, _)| {
        let number: u32 = name.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        let group = match name {
            n if n.starts_with("movie") => 0,
            n if n.contains("still") => 5,
            n if n.contains("meter") => 4,
            n if n.starts_with("color_bgv") => 2,
            n if n.starts_with("color") => 1,
            _ => 3,
        };
        (group, number, *name)
    });
    list
}

impl Clip {
    pub fn decode(file: &[u8]) -> Result<Self, ClipError> {
        let word = |bytes: &[u8], at: usize| {
            bytes.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")))
        };
        if !file.starts_with(b"zLKD") {
            return Err(ClipError("wrong start"));
        }
        let (Some(kind), Some(content), Some(packed)) = (word(file, 4), word(file, 12), file.get(HEADER..)) else {
            return Err(ClipError("too short"));
        };
        let mut tar = vec![];
        flate2::read::GzDecoder::new(packed).read_to_end(&mut tar).map_err(|_| ClipError("damaged"))?;
        let bmp = tar.get(512..).ok_or(ClipError("empty"))?;
        let (Some(start), Some(width), Some(rows)) = (word(bmp, 10), word(bmp, 18), word(bmp, 22)) else {
            return Err(ClipError("no picture"));
        };
        let (start, width, rows) = (start as usize, width as usize, rows as usize);
        if !bmp.starts_with(b"BM") || bmp.get(28..30) != Some(&[24, 0]) {
            return Err(ClipError("unknown picture"));
        }
        // The frame size follows from the display the clip was made for.
        let height = match (width, rows) {
            (256, 48) => 48,
            (256, _) => 64,
            (192 | 96, _) => 48,
            (128 | 64, _) => 33,
            _ => return Err(ClipError("unknown size")),
        };
        let stride = (width * 3).next_multiple_of(4);
        if rows == 0 || rows % height != 0 || bmp.len() < start + stride * rows {
            return Err(ClipError("incomplete picture"));
        }
        let shades = SHADES[usize::from(kind == 4)];
        let dot = |x: usize, y: usize| {
            // Rows are stored from the bottom up, and colours as blue, green, red.
            let at = start + (rows - 1 - y) * stride + x * 3;
            let [b, g, r] = [bmp[at], bmp[at + 1], bmp[at + 2]];
            // Versions 3 and 4 are for one-colour displays, 5 for colour.
            if kind >= 5 { [r, g, b] } else { BLUES[shades.iter().filter(|s| g >= **s).count()] }
        };
        let frame = |n: usize| (0..height * width).map(|i| dot(i % width, n * height + i / width)).collect();
        let meter = content == METER && rows / height >= 4;
        Ok(Self { width, height, meter, frames: (0..rows / height).map(frame).collect() })
    }

    /// The frame for a level between 0 and 1 on one channel.
    pub fn at_level(&self, channel: usize, level: f32) -> &[Rgb] {
        let half = self.frames.len() / 2;
        let step = (level.clamp(0.0, 1.0) * (half - 1) as f32).round() as usize;
        &self.frames[channel.min(1) * half + step]
    }
}
