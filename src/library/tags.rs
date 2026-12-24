use crate::core::Track;
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, Tag};
use std::path::Path;

/// Never fails: a file whose tags cannot be read is still listed by its name.
pub fn read_track(path: &Path) -> Track {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut track = Track { path: Some(path.to_owned()), title: name, ..Track::default() };
    let file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("tags of {}: {e}", path.display());
            return track;
        }
    };
    track.length = file.properties().duration();
    let Some(tag) = tag(&file) else { return track };
    let clean = |s: Option<std::borrow::Cow<'_, str>>| s.map(|s| s.trim().to_owned()).unwrap_or_default();
    let title = clean(tag.title());
    if !title.is_empty() {
        track.title = title;
    }
    track.artist = clean(tag.artist());
    track.album = clean(tag.album());
    track.genre = clean(tag.genre());
    track.number = tag.track();
    track.disc = tag.disk();
    track.year = tag.date().map(|d| u32::from(d.year));
    track
}

/// The front cover, or else the first picture, as stored in the file.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    let file = lofty::read_from_path(path).ok()?;
    let pictures = tag(&file)?.pictures();
    let front = pictures.iter().find(|p| p.pic_type() == PictureType::CoverFront);
    front.or(pictures.first()).map(|p| p.data().to_vec())
}

fn tag(file: &TaggedFile) -> Option<&Tag> {
    file.primary_tag().or_else(|| file.first_tag())
}
