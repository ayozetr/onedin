//! Composes what the display shows.
use super::font::{GLYPH, glyph};
use super::{Clip, Rgb};
use crate::state::Layout;
use std::time::Duration;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 64;
/// One row after another.
pub type Canvas = Vec<Rgb>;

const FRAME: Duration = Duration::from_millis(60);
const PAUSE: Duration = Duration::from_millis(1500);
/// Dots a long line moves per second.
const SPEED: f32 = 48.0;
/// Space between the end of a moving line and its return.
pub const GAP: usize = 36;

const CYAN: Rgb = [70, 205, 245];
const WHITE: Rgb = [205, 243, 255];
const DEEP: Rgb = [14, 60, 128];
/// Width of the clip beside the level bars.
const BESIDE: usize = 215;
/// Top and height of each piece of a level bar.
const PIECES: [(usize, usize); 9] = [(16, 2), (20, 4), (26, 3), (31, 4), (37, 6), (45, 4), (51, 3), (56, 4), (62, 2)];
const BARS: [(usize, usize); 2] = [(217, 0), (237, 4)];
/// The colours of the pieces from the middle outwards, and when unlit.
const BAR_LIT: [Rgb; 5] = [[255, 255, 255], [240, 230, 226], [214, 202, 197], [160, 140, 124], [132, 112, 94]];
const BAR_UNLIT: Rgb = [58, 48, 40];

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub clip: Option<&'a Clip>,
    /// How long the clip has been running.
    pub clip_age: Duration,
    pub layout: Layout,
    pub line: &'a str,
    pub line_age: Duration,
    /// The line answers a key, so it must be seen.
    pub busy: bool,
    pub source: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    pub number: Option<u32>,
    pub elapsed: Duration,
    pub length: Duration,
    /// Left and right, between 0 and 1.
    pub levels: [f32; 2],
}

struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

pub fn draw(scene: &Scene) -> Canvas {
    let mut canvas = vec![[0; 3]; WIDTH * HEIGHT];
    let c = &mut canvas;
    let time = format!("{}:{:02}", scene.elapsed.as_secs() / 60, scene.elapsed.as_secs() % 60);
    // A new song introduces itself once, in large letters.
    let band = scene.busy || scene.line_age < marquee_time(scene.line, BESIDE, 2);
    match scene.layout {
        Layout::Original => {
            film(c, scene, Area { x: 0, y: 0, w: BESIDE, h: HEIGHT });
            fill(c, Area { x: 186, y: 0, w: 70, h: 11 }, [0; 3]);
            fill(c, Area { x: 186, y: 11, w: 30, h: 11 }, [0; 3]);
            marquee(c, scene.line, Area { x: 189, y: 1, w: 67, h: 7 }, scene.line_age, CYAN, 1);
            text(c, &time, 189, 11, CYAN, 1, BESIDE);
            bars(c, scene.levels);
            if band {
                fill(c, Area { x: 0, y: 46, w: BESIDE, h: 18 }, [0; 3]);
                caption(c, scene, BESIDE);
            }
        }
        Layout::Wide => {
            film(c, scene, Area { x: 0, y: 0, w: WIDTH, h: 47 });
            caption(c, scene, WIDTH);
        }
        Layout::Full => {
            film(c, scene, Area { x: 0, y: 0, w: WIDTH, h: HEIGHT });
            if band {
                fill(c, Area { x: 0, y: 46, w: WIDTH, h: 18 }, [0; 3]);
                caption(c, scene, WIDTH);
            }
        }
        Layout::Text => {
            text(c, scene.source, 0, 1, CYAN, 1, 60);
            if let Some(n) = scene.number {
                text(c, &format!("TRACK {n}"), 66, 1, CYAN, 1, 200);
            }
            text(c, &time, WIDTH - (time.len() * 6 - 1).min(WIDTH), 1, CYAN, 1, WIDTH);
            if scene.busy || scene.title.is_empty() {
                marquee(c, scene.line, Area { x: 0, y: 20, w: WIDTH, h: 21 }, scene.line_age, WHITE, 3);
            } else {
                marquee(c, scene.title, Area { x: 0, y: 15, w: WIDTH, h: 21 }, scene.line_age, WHITE, 3);
                marquee(c, scene.artist, Area { x: 0, y: 42, w: WIDTH, h: 14 }, scene.line_age, CYAN, 2);
            }
            if !scene.length.is_zero() {
                let part = (scene.elapsed.as_secs_f32() / scene.length.as_secs_f32()).min(1.0);
                fill(c, Area { x: 0, y: 61, w: WIDTH, h: 2 }, DEEP);
                fill(c, Area { x: 0, y: 61, w: (part * WIDTH as f32) as usize, h: 2 }, CYAN);
            }
        }
    }
    canvas
}

/// The line in large letters along the bottom.
fn caption(c: &mut Canvas, scene: &Scene, w: usize) {
    marquee(c, scene.line, Area { x: 0, y: 49, w, h: 14 }, scene.line_age, WHITE, 2);
}

/// How long a line needs to be read once.
pub fn marquee_time(line: &str, w: usize, size: usize) -> Duration {
    let long = line.chars().count() * (GLYPH + 1) * size;
    if long <= w + size { PAUSE * 2 } else { PAUSE * 2 + Duration::from_secs_f32((long + GAP) as f32 / SPEED) }
}

/// How far a line `long` dots wide has moved. It rests at the start of every round.
pub fn travelled(long: usize, age: Duration) -> i32 {
    let round = (long + GAP) as f32 / SPEED;
    let at = age.as_secs_f32() % (round + PAUSE.as_secs_f32());
    ((at - PAUSE.as_secs_f32()).max(0.0) * SPEED) as i32
}

/// Text that moves if it does not fit.
fn marquee(c: &mut Canvas, s: &str, area: Area, age: Duration, colour: Rgb, size: usize) {
    let long = s.chars().count() * (GLYPH + 1) * size;
    if long <= area.w + size {
        letters(c, s, area.x as i32, &area, colour, size);
        return;
    }
    let shift = travelled(long, age);
    letters(c, s, area.x as i32 - shift, &area, colour, size);
    letters(c, s, area.x as i32 - shift + (long + GAP) as i32, &area, colour, size);
}

fn text(c: &mut Canvas, s: &str, x: usize, y: usize, colour: Rgb, size: usize, end: usize) {
    letters(c, s, x as i32, &Area { x, y, w: end.saturating_sub(x), h: 7 * size }, colour, size);
}

/// Letters from `x` on, cut to the area.
fn letters(c: &mut Canvas, s: &str, x: i32, area: &Area, colour: Rgb, size: usize) {
    for (n, ch) in s.chars().enumerate() {
        let left = x + (n * (GLYPH + 1) * size) as i32;
        if left + (GLYPH * size) as i32 <= area.x as i32 || left >= (area.x + area.w) as i32 {
            continue;
        }
        let shape = glyph(ch);
        for dy in 0..7 * size {
            for dx in 0..GLYPH * size {
                let at = left + dx as i32;
                let inside = at >= area.x as i32 && at < (area.x + area.w).min(WIDTH) as i32;
                if inside && shape[dx / size] >> (dy / size) & 1 == 1 {
                    c[(area.y + dy) * WIDTH + at as usize] = colour;
                }
            }
        }
    }
}

fn fill(c: &mut Canvas, area: Area, colour: Rgb) {
    for row in c.chunks_mut(WIDTH).skip(area.y).take(area.h) {
        row[area.x..(area.x + area.w).min(WIDTH)].fill(colour);
    }
}

fn film(c: &mut Canvas, scene: &Scene, area: Area) {
    let Some(clip) = scene.clip else { return };
    if !clip.meter {
        let n = (scene.clip_age.as_millis() / FRAME.as_millis()) as usize % clip.frames.len();
        return blit(c, clip, &clip.frames[n], &area);
    }
    let w = area.w / 2;
    for (channel, level) in scene.levels.into_iter().enumerate() {
        blit(c, clip, clip.at_level(channel, level), &Area { x: area.x + channel * w, w, ..area });
    }
}

/// Puts a frame in the middle of the area, doubled if it is small, and cuts what does not fit.
fn blit(c: &mut Canvas, clip: &Clip, frame: &[Rgb], area: &Area) {
    let size = if clip.height < 40 && clip.width * 2 <= area.w + 48 { 2 } else { 1 };
    let (w, h) = (clip.width * size, clip.height * size);
    let start = |outer: usize, inner: usize| (outer as i32 - inner as i32) / 2;
    let (left, top) = (start(area.w, w), start(area.h, h));
    for y in 0..area.h {
        for x in 0..area.w {
            let (fx, fy) = (x as i32 - left, y as i32 - top);
            if (0..w as i32).contains(&fx) && (0..h as i32).contains(&fy) {
                c[(area.y + y) * WIDTH + area.x + x] = frame[fy as usize / size * clip.width + fx as usize / size];
            }
        }
    }
}

fn bars(c: &mut Canvas, levels: [f32; 2]) {
    fill(c, Area { x: BESIDE, y: 11, w: WIDTH - BESIDE, h: HEIGHT - 11 }, [0; 3]);
    for ((x, up), level) in BARS.into_iter().zip(levels) {
        for (n, (y, h)) in PIECES.into_iter().enumerate() {
            let away = n.abs_diff(PIECES.len() / 2);
            let lit = (level * PIECES.len() as f32 * 0.6 - away as f32).clamp(0.0, 1.0);
            let mix = |i: usize| {
                (f32::from(BAR_UNLIT[i]) + (f32::from(BAR_LIT[away][i]) - f32::from(BAR_UNLIT[i])) * lit) as u8
            };
            fill(c, Area { x, y: y - up, w: 18, h }, [mix(0), mix(1), mix(2)]);
        }
    }
}

/// The dots `size` pixels wide, with the dark mesh between them once there is room for it.
pub fn enlarge(canvas: &Canvas, size: usize, mut put: impl FnMut(usize, Rgb)) {
    let across = WIDTH * size;
    for (i, colour) in canvas.iter().enumerate() {
        let (x, y) = (i % WIDTH * size, i / WIDTH * size);
        for dy in 0..size {
            for dx in 0..size {
                let mesh = size >= 3 && (dx == size - 1 || dy == size - 1);
                put((y + dy) * across + x + dx, if mesh { colour.map(|v| v / 3) } else { *colour });
            }
        }
    }
}
