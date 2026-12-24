//! The chrome faceplate's display: 240x64 blue dots, with a picture or the spectrum behind the text.
use super::Meter;
use super::silver::TILT;
use crate::audio::BANDS;
use crate::core::{Display, Repeat, Source};
use crate::oel::{GAP, GLYPH, Rgb, glyph, travelled};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::time::Duration;

pub const DOTS: (usize, usize) = (240, 64);
const PICTURES: [&[u8]; 3] = [
    include_bytes!("../../assets/scenes/city.gray"),
    include_bytes!("../../assets/scenes/sea.gray"),
    include_bytes!("../../assets/scenes/hills.gray"),
];
const LETTERS: u8 = 235;
const DARK: u8 = 12;
/// A dot's colour at some brightnesses; the rest lie in between.
const RAMP: [(u8, Rgb); 5] =
    [(0, [3, 6, 24]), (80, [2, 44, 146]), (150, [0, 104, 206]), (215, [10, 172, 232]), (255, [120, 234, 255])];

/// Brightness of the dots, one row after another.
pub type Dots = Vec<u8>;

pub struct Chrome {
    scene: u8,
    meters: [Meter; BANDS],
    levels: [f32; BANDS],
    line: String,
    line_age: Duration,
    /// How long the disc has been turning.
    spin: Duration,
    drawn: Option<(Dots, usize)>,
}

impl Chrome {
    /// A city, the sea, mountains, the spectrum, and only text.
    pub const SCENES: u8 = 5;

    pub fn new(scene: u8) -> Self {
        Self {
            scene: scene % Self::SCENES,
            meters: Default::default(),
            levels: [0.0; BANDS],
            line: String::new(),
            line_age: Duration::ZERO,
            spin: Duration::ZERO,
            drawn: None,
        }
    }

    pub fn scene(&self) -> u8 {
        self.scene
    }

    pub fn step(&mut self, by: i8) {
        self.scene = (self.scene as i8 + by).rem_euclid(Self::SCENES as i8) as u8;
    }

    /// Takes in the peaks of every band; more often than the display is drawn, so that none is missed.
    pub fn hear(&mut self, bands: [f32; BANDS], passed: Duration) {
        self.levels = std::array::from_fn(|i| {
            let level = self.meters[i].update((bands[i] * TILT[i]).min(1.0), passed.as_secs_f32());
            ((level - 0.25) / 0.7).clamp(0.0, 1.0)
        });
    }

    /// The picture to show, if it is not the one already there. `size` is a dot's width in pixels.
    pub fn picture(&mut self, display: &Display, passed: Duration, size: usize) -> Option<Image> {
        let dots = self.dots(display, passed);
        if self.drawn.as_ref().is_some_and(|(old, at)| *at == size && *old == dots) {
            return None;
        }
        let (w, h) = DOTS;
        let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new((w * size) as u32, (h * size) as u32);
        let out = pixels.make_mut_slice();
        for (i, tone) in dots.iter().enumerate() {
            let lit = colour(*tone);
            for (dy, dx) in (0..size).flat_map(|dy| (0..size).map(move |dx| (dy, dx))) {
                // The mesh between the dots, once there is room for it.
                let mesh = size >= 3 && (dx == size - 1 || dy == size - 1);
                let [r, g, b] = if mesh { lit.map(|v| (u16::from(v) * 3 / 4) as u8) } else { lit };
                out[(i / w * size + dy) * w * size + i % w * size + dx] = Rgb8Pixel { r, g, b };
            }
        }
        self.drawn = Some((dots, size));
        Some(Image::from_rgb8(pixels))
    }

    pub fn dots(&mut self, display: &Display, passed: Duration) -> Dots {
        if display.line != self.line {
            self.line.clone_from(&display.line);
            self.line_age = Duration::ZERO;
        } else {
            self.line_age += passed;
        }
        if display.playing {
            self.spin += passed;
        }
        let mut page = Page(vec![0; DOTS.0 * DOTS.1]);
        if display.on {
            match self.scene {
                3 => self.spectrum(&mut page, display),
                4 => self.words(&mut page, display),
                n => {
                    page.0.copy_from_slice(PICTURES[usize::from(n)]);
                    self.front(&mut page, display);
                }
            }
        }
        page.0
    }

    /// The text as on the original: source, track, time and clock over a picture.
    fn front(&self, page: &mut Page, display: &Display) {
        let name = display.source.name();
        let size = if name.len() > 3 { (1, 3) } else { (3, 3) };
        let wide = name.len() * (GLYPH + 1) * size.0 - size.0;
        page.text(name, 35 - wide as i32 / 2, 3, size, (2, 68));
        if display.source == Source::Cd {
            page.disc(self.spin);
        } else {
            for (i, level) in self.levels.into_iter().enumerate() {
                page.bar(8 + i * 7, 6, (30, 55), level, false);
            }
        }
        if let Some(n) = display.number {
            page.text("TRC", 91, 2, (1, 1), (70, 140));
            page.text(&format!("{n:02}"), 89, 11, (2, 2), (70, 140));
        }
        page.text("TIME", 150, 2, (1, 1), (140, 200));
        page.text(&time(display.elapsed), 144, 11, (2, 2), (130, 204));
        page.text(&clock(display), 207, 2, (1, 1), (204, 240));
        page.line(&self.line, 38, (2, 2), (70, 237), self.line_age);
        marks(page, display, 55, 72);
    }

    fn spectrum(&self, page: &mut Page, display: &Display) {
        page.line(&self.line, 1, (2, 2), (3, 198), self.line_age);
        page.text(&time(display.elapsed), 206, 1, (1, 1), (204, 240));
        page.text(&clock(display), 206, 9, (1, 1), (204, 240));
        for (i, level) in self.levels.into_iter().enumerate() {
            page.bar(5 + i * 29, 27, (18, 63), level, true);
        }
    }

    fn words(&self, page: &mut Page, display: &Display) {
        page.text(display.source.name(), 3, 1, (1, 1), (0, 50));
        if let Some(n) = display.number {
            page.text(&format!("TRC {n:02}"), 52, 1, (1, 1), (50, 95));
        }
        page.text(&time(display.elapsed), 98, 1, (1, 1), (96, 136));
        page.text(&clock(display), 207, 1, (1, 1), (204, 240));
        if display.busy || display.title.is_empty() {
            page.line(&self.line, 19, (3, 3), (3, 237), self.line_age);
        } else {
            page.line(&display.title, 12, (3, 3), (3, 237), self.line_age);
            page.line(&display.artist, 37, (2, 2), (3, 237), self.line_age);
        }
        marks(page, display, 54, 3);
        if !display.length.is_zero() {
            let part = (display.elapsed.as_secs_f32() / display.length.as_secs_f32()).min(1.0);
            page.fill((0, DOTS.0), (62, 64), 60);
            page.fill((0, (part * DOTS.0 as f32) as usize), (62, 64), LETTERS);
        }
    }
}

/// What is switched on, in small letters.
fn marks(page: &mut Page, display: &Display, y: i32, x: i32) {
    let repeat = match display.repeat {
        Repeat::Off => "",
        Repeat::All => "REP",
        Repeat::One => "REP 1",
    };
    let marks = [
        (display.volume == 0, "MUTE"),
        (display.loud, "HDB"),
        (display.shuffle, "RAND"),
        (display.repeat != Repeat::Off, repeat),
    ];
    for (n, (_, mark)) in marks.into_iter().enumerate().filter(|(_, (on, _))| *on) {
        page.text(mark, x + n as i32 * 32, y, (1, 1), (0, DOTS.0));
    }
}

fn time(t: Duration) -> String {
    format!("{}:{:02}", t.as_secs() / 60, t.as_secs() % 60)
}

fn clock(display: &Display) -> String {
    format!("{:02}:{:02}", display.clock.0, display.clock.1)
}

fn colour(tone: u8) -> Rgb {
    let above = RAMP.iter().position(|(at, _)| *at >= tone).unwrap_or(RAMP.len() - 1).max(1);
    let ((from, dark), (to, light)) = (RAMP[above - 1], RAMP[above]);
    let part = f32::from(tone - from) / f32::from(to - from);
    std::array::from_fn(|i| (f32::from(dark[i]) + (f32::from(light[i]) - f32::from(dark[i])) * part) as u8)
}

struct Page(Dots);

impl Page {
    fn put(&mut self, x: i32, y: i32, (from, to): (usize, usize), tone: u8) {
        if (from as i32..to.min(DOTS.0) as i32).contains(&x) && (0..DOTS.1 as i32).contains(&y) {
            self.0[y as usize * DOTS.0 + x as usize] = tone;
        }
    }

    fn fill(&mut self, across: (usize, usize), rows: (usize, usize), tone: u8) {
        for y in rows.0..rows.1 {
            self.0[y * DOTS.0..][across.0..across.1.min(DOTS.0)].fill(tone);
        }
    }

    /// Letters with a dark edge, so that they stand out from the picture. Nothing shows outside `area`.
    fn text(&mut self, s: &str, x: i32, y: i32, (wide, tall): (usize, usize), area: (usize, usize)) {
        for (spread, tone) in [(1, DARK), (0, LETTERS)] {
            for (n, c) in s.chars().enumerate() {
                let left = x + (n * (GLYPH + 1) * wide) as i32;
                if left + (GLYPH * wide) as i32 + 1 < area.0 as i32 || left > area.1 as i32 {
                    continue;
                }
                let shape = glyph(c);
                for (dx, dy) in (0..GLYPH).flat_map(|dx| (0..7).map(move |dy| (dx, dy))) {
                    if shape[dx] >> dy & 1 == 0 {
                        continue;
                    }
                    for py in -spread..tall as i32 + spread {
                        for px in -spread..wide as i32 + spread {
                            self.put(left + (dx * wide) as i32 + px, y + (dy * tall) as i32 + py, area, tone);
                        }
                    }
                }
            }
        }
    }

    /// Text that moves if it does not fit.
    fn line(&mut self, s: &str, y: i32, size: (usize, usize), area: (usize, usize), age: Duration) {
        let long = s.chars().count() * (GLYPH + 1) * size.0;
        let x = area.0 as i32 + 1;
        if long <= area.1 - area.0 + size.0 {
            return self.text(s, x, y, size, area);
        }
        let x = x - travelled(long, age);
        self.text(s, x, y, size, area);
        self.text(s, x + (long + GAP) as i32, y, size, area);
    }

    /// A band of the spectrum, in steps, brighter towards the top; `whole` shows the unlit steps, too.
    fn bar(&mut self, x: usize, w: usize, (top, bottom): (usize, usize), level: f32, whole: bool) {
        let steps = (bottom - top) / 3;
        // The lowest step stays, so that a silent spectrum is still one.
        let lit = ((level * steps as f32).round() as usize).max(1);
        for n in 0..if whole { steps } else { lit } {
            self.fill((x - 1, x + w + 1), (bottom - 3 * n - 3, bottom - 3 * n + 1), DARK);
            let tone = if n < lit { 120 + (115 * n / steps) as u8 } else { 34 };
            self.fill((x, x + w), (bottom - 3 * n - 2, bottom - 3 * n), tone);
        }
    }

    /// The disc, lying flat; two gleams go round while it plays.
    fn disc(&mut self, spin: Duration) {
        let turn = spin.as_secs_f32() * 1.6;
        for (y, x) in (24..54).flat_map(|y| (5..66).map(move |x| (y, x))) {
            let (dx, dy) = ((x as f32 - 35.0) / 28.0, (y as f32 - 39.0) / 13.0);
            let r = dx.hypot(dy);
            let gleam = (2.0 * (dy.atan2(dx) - turn)).cos().max(0.0).powi(6);
            let tone = match r {
                _ if r > 1.08 => continue,
                _ if r > 0.98 || r < 0.13 => DARK,
                _ if r < 0.3 => 120,
                _ => 178 + (62.0 * gleam) as u8,
            };
            self.put(x, y, (0, DOTS.0), tone);
        }
    }
}
