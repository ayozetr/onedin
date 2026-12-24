//! Keeps the blue faceplate's display up to date.
use crate::core::{Display, Source};
use crate::oel::{Canvas, Clip, HEIGHT, Scene, WIDTH, clips, draw, enlarge};
use crate::state::Layout;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::time::Duration;

/// Dolphins, as in Pioneer's own photograph.
const FIRST: &str = "movie2";

pub struct Panel {
    list: Vec<(&'static str, &'static [u8])>,
    chosen: usize,
    clip: Option<Clip>,
    pub layout: Layout,
    clip_age: Duration,
    line: String,
    line_age: Duration,
    drawn: Option<(Canvas, usize)>,
}

impl Panel {
    pub fn new(layout: Layout, clip: Option<&str>) -> Self {
        let list = clips();
        let at = |wanted: &str| list.iter().position(|(name, _)| *name == wanted);
        let chosen = clip.and_then(at).or_else(|| at(FIRST)).unwrap_or(0);
        let mut panel = Self {
            list,
            chosen,
            clip: None,
            layout,
            clip_age: Duration::ZERO,
            line: String::new(),
            line_age: Duration::ZERO,
            drawn: None,
        };
        panel.step(0);
        panel
    }

    /// Moves along the list of clips.
    pub fn step(&mut self, by: isize) {
        self.chosen = (self.chosen as isize + by).rem_euclid(self.list.len() as isize) as usize;
        self.clip_age = Duration::ZERO;
        let (name, file) = self.list[self.chosen];
        self.clip = Clip::decode(file).inspect_err(|e| eprintln!("{name}: {e}")).ok();
    }

    pub fn clip_name(&self) -> &'static str {
        self.list[self.chosen].0
    }

    /// The picture to show, if it is not the one already there. `size` is a dot's width in pixels.
    pub fn picture(&mut self, display: &Display, levels: [f32; 2], passed: Duration, size: usize) -> Option<Image> {
        if display.line != self.line {
            self.line.clone_from(&display.line);
            self.line_age = Duration::ZERO;
        } else {
            self.line_age += passed;
        }
        // Without music the picture rests, and so does the processor.
        if display.playing {
            self.clip_age += passed;
        }
        let canvas = if display.on {
            draw(&Scene {
                clip: self.clip.as_ref(),
                clip_age: self.clip_age,
                layout: self.layout,
                line: &self.line,
                line_age: self.line_age,
                busy: display.busy,
                source: if display.source == Source::Usb { "USB" } else { "SPOTIFY" },
                title: &display.title,
                artist: &display.artist,
                number: display.number,
                elapsed: display.elapsed,
                length: display.length,
                levels,
            })
        } else {
            vec![[0; 3]; WIDTH * HEIGHT]
        };
        if self.drawn.as_ref().is_some_and(|(old, at)| *at == size && *old == canvas) {
            return None;
        }
        let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new((WIDTH * size) as u32, (HEIGHT * size) as u32);
        let out = pixels.make_mut_slice();
        enlarge(&canvas, size, |at, [r, g, b]| out[at] = Rgb8Pixel { r, g, b });
        self.drawn = Some((canvas, size));
        Some(Image::from_rgb8(pixels))
    }
}
