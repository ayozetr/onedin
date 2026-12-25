use crate::core::Track;
use karbon_audio::tags::{TagKey, load_picture};
use lofty::file::{AudioFile, TaggedFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, ItemKey, Tag};
use std::path::Path;

/// Never fails: a file whose tags cannot be read is still listed by its name.
pub fn read_track(path: &Path) -> Track {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut track = Track { path: Some(path.to_owned()), title: name, ..Track::default() };
    if is_wma(path) {
        if let Err(e) = read_wma(path, &mut track) {
            eprintln!("tags of {}: {e}", path.display());
        }
        return track;
    }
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
    track.album_artist = clean(tag.get_string(ItemKey::AlbumArtist).map(Into::into));
    track.genre = clean(tag.genre());
    track.number = tag.track();
    track.disc = tag.disk();
    track.year = tag.date().map(|d| u32::from(d.year));
    track
}

/// The front cover, or else the first picture, as stored in the file.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    if is_wma(path) {
        let tags = karbon_audio::metadata::read_metadata(path).ok()?.tags;
        return load_picture(&mut std::fs::File::open(path).ok()?, tags.front_cover()?).ok();
    }
    let file = lofty::read_from_path(path).ok()?;
    let pictures = tag(&file)?.pictures();
    let front = pictures.iter().find(|p| p.pic_type() == PictureType::CoverFront);
    front.or(pictures.first()).map(|p| p.data().to_vec())
}

fn is_wma(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wma"))
}

/// Lofty does not know these files.
fn read_wma(path: &Path, track: &mut Track) -> std::io::Result<()> {
    let file = karbon_audio::metadata::read_metadata(path)?;
    let clean = |key| file.tags.get(&key).unwrap_or_default().trim().to_owned();
    let title = clean(TagKey::Title);
    if !title.is_empty() {
        track.title = title;
    }
    track.artist = clean(TagKey::Artist);
    track.album = clean(TagKey::Album);
    track.album_artist = clean(TagKey::AlbumArtist);
    track.genre = clean(TagKey::Genre);
    track.number = file.tags.track_number();
    track.disc = file.tags.disc_number();
    track.year = file.tags.year().and_then(|y| y.try_into().ok());
    track.length = file.properties.duration().unwrap_or_default();
    Ok(())
}

fn tag(file: &TaggedFile) -> Option<&Tag> {
    file.primary_tag().or_else(|| file.first_tag())
}
