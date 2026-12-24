//! The blue faceplate's display: 256x64 dots that show clips, text and levels.
mod clip;
mod font;
mod screen;

pub use clip::{Clip, ClipError, clips};
pub use font::{GLYPH, glyph};
pub use screen::{Canvas, GAP, HEIGHT, Scene, WIDTH, draw, enlarge, marquee_time, travelled};

pub type Rgb = [u8; 3];
