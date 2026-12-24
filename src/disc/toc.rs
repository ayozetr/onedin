//! A disc's table of contents, and the names its tracks go by inside the player.
use super::reader::RATE;
use crate::core::Track;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Frames per second of sound.
pub const FRAMES_PER_SECOND: i32 = 75;
/// What lies between the music and the data of a disc that has both.
const SESSION_GAP: i32 = 11_400;
const PREFIX: &str = "cdda:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub number: u8,
    /// First frame.
    pub start: i32,
    pub data: bool,
}

/// Where an audio track lies: its first frame, and the one after its last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub number: u8,
    pub start: i32,
    pub end: i32,
}

/// The audio tracks of a table that closes with the end of the disc.
pub fn extents(toc: &[Entry]) -> Vec<Extent> {
    toc.windows(2)
        .filter(|pair| !pair[0].data)
        .map(|pair| {
            let gap = if pair[1].data { SESSION_GAP } else { 0 };
            Extent { number: pair[0].number, start: pair[0].start, end: pair[1].start - gap }
        })
        .filter(|e| e.end > e.start)
        .collect()
}

/// Audio discs carry no names, so the tracks go by their numbers.
pub fn tracks(device: &Path, toc: &[Entry]) -> Vec<Track> {
    let track = |e: Extent| Track {
        path: Some(track_path(device, e.number)),
        title: format!("Track {}", e.number),
        number: Some(e.number.into()),
        length: Duration::from_secs_f64(f64::from(e.end - e.start) / f64::from(FRAMES_PER_SECOND)),
        ..Track::default()
    };
    extents(toc).into_iter().map(track).collect()
}

/// Stands for an audio track wherever a file's path would.
pub fn track_path(device: &Path, number: u8) -> PathBuf {
    Path::new(PREFIX).join(device.strip_prefix("/").unwrap_or(device)).join(number.to_string())
}

pub fn parse_path(path: &Path) -> Option<(PathBuf, u8)> {
    let device = path.parent()?.strip_prefix(PREFIX).ok()?;
    Some((Path::new("/").join(device), path.file_name()?.to_str()?.parse().ok()?))
}

/// The frame that holds this moment, and the samples to skip in it.
pub fn locate(at: Duration) -> (i32, usize) {
    let samples = (at.as_secs_f64() * f64::from(RATE)).round() as u64;
    let per_frame = u64::from(RATE) / FRAMES_PER_SECOND as u64;
    (i32::try_from(samples / per_frame).unwrap_or(i32::MAX), (samples % per_frame) as usize)
}
