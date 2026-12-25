use super::read_track;
use crate::core::{Entry, EntryId, Track, lcd_text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const PLAYABLE: [&str; 9] = ["mp3", "wav", "flac", "m4a", "mp4", "aac", "ogg", "opus", "wma"];
/// Music we cannot play, counted so a half-empty list can be explained.
const OTHER_AUDIO: [&str; 7] = ["ape", "wv", "aif", "aiff", "mpc", "dsf", "ra"];

#[derive(Clone, Debug, Default)]
pub struct Library {
    tracks: Vec<Track>,
    skipped: usize,
    /// One plain list, without folders or tags to group by.
    plain: bool,
}

impl Library {
    /// Reads the folder and everything below it. A missing folder is an empty library.
    pub fn scan(root: &Path) -> Self {
        let (mut files, mut skipped, mut seen) = (vec![], 0, HashSet::new());
        collect(root, &mut files, &mut skipped, &mut seen);
        files.sort_by_cached_key(|p| (p.parent().map(sort_key), p.parent().map(Path::to_owned), sort_key(p)));
        Self { tracks: files.iter().map(|p| read_track(p)).collect(), skipped, plain: false }
    }

    /// Tracks that come from elsewhere, in playing order.
    pub fn from_tracks(tracks: Vec<Track>) -> Self {
        Self { tracks, skipped: 0, plain: true }
    }

    /// In playing order: folder by folder, by file name.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn skipped(&self) -> usize {
        self.skipped
    }

    pub fn browse(&self, id: Option<&EntryId>) -> Vec<Entry> {
        let entry = |label: &str, id| Entry { label: label.to_owned(), id };
        match id {
            None if self.tracks.is_empty() => vec![],
            None if self.plain => songs(self.tracks.iter().collect()),
            None => vec![
                entry("FOLDERS", EntryId::Folders),
                entry("ARTISTS", EntryId::Artists),
                entry("ALBUMS", EntryId::Albums),
                entry("SONGS", EntryId::Songs),
            ],
            Some(EntryId::Folders) => {
                let mut folders: Vec<&Path> = self.tracks.iter().filter_map(folder).collect();
                folders.dedup();
                let name = |f: &Path| f.file_name().unwrap_or(f.as_os_str()).to_string_lossy().into_owned();
                folders.into_iter().map(|f| Entry { label: name(f), id: EntryId::Folder(f.to_owned()) }).collect()
            }
            Some(EntryId::Artists) => self.groups(|t| &t.artist, EntryId::Artist),
            Some(EntryId::Albums) => self.albums(),
            Some(EntryId::Songs) => by_title(self.tracks.iter().collect()),
            Some(EntryId::Folder(path)) => songs(self.tracks.iter().filter(|t| folder(t) == Some(path)).collect()),
            Some(EntryId::Artist(name)) => by_title(self.tracks.iter().filter(|t| t.artist == *name).collect()),
            Some(EntryId::Album(name, owner)) => {
                let owned = self.tracks.iter().zip(self.owners());
                let mut tracks: Vec<&Track> =
                    owned.filter(|(t, o)| t.album == *name && o == owner).map(|(t, _)| t).collect();
                // Stable, so tracks without numbers stay in file name order.
                tracks.sort_by_key(|t| (t.disc.unwrap_or(1), t.number.unwrap_or(u32::MAX)));
                songs(tracks)
            }
            Some(EntryId::Track(_)) => vec![],
        }
    }

    /// Albums of the same name are told apart by whose they are.
    fn albums(&self) -> Vec<Entry> {
        let owners = self.owners();
        let albums: BTreeMap<(String, &String, &String), ()> = self
            .tracks
            .iter()
            .zip(&owners)
            .filter(|(t, _)| !t.album.is_empty())
            .map(|(t, owner)| ((lcd_text(&t.album), &t.album, owner), ()))
            .collect();
        let mut named: HashMap<&String, usize> = HashMap::new();
        for (_, name, _) in albums.keys() {
            *named.entry(name).or_default() += 1;
        }
        let label = |name: &String, owner: &String| {
            let path = Path::new(owner);
            // It is a folder where the artists differ.
            let owner = path.file_name().filter(|_| path.is_absolute()).map_or(owner.into(), |n| n.to_string_lossy());
            if named[name] > 1 { format!("{name} - {owner}") } else { name.clone() }
        };
        albums
            .keys()
            .map(|(_, name, owner)| Entry {
                label: label(name, owner),
                id: EntryId::Album((*name).clone(), (*owner).clone()),
            })
            .collect()
    }

    /// Whose album each track belongs to: the album's artist, or the one artist that it has in its folder,
    /// or else that folder.
    fn owners(&self) -> Vec<String> {
        let mut artists: HashMap<_, Option<&String>> = HashMap::new();
        for t in &self.tracks {
            let one = artists.entry((folder(t), &t.album)).or_insert(Some(&t.artist));
            *one = one.filter(|a| **a == t.artist);
        }
        let owner = |t: &Track| match artists[&(folder(t), &t.album)] {
            _ if !t.album_artist.is_empty() => t.album_artist.clone(),
            Some(artist) => artist.clone(),
            None => folder(t).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
        };
        self.tracks.iter().map(owner).collect()
    }

    /// Distinct non-empty values, sorted as they are displayed.
    fn groups(&self, value: fn(&Track) -> &String, id: fn(String) -> EntryId) -> Vec<Entry> {
        let distinct: BTreeMap<(String, &String), ()> =
            self.tracks.iter().map(value).filter(|v| !v.is_empty()).map(|v| ((lcd_text(v), v), ())).collect();
        distinct.into_keys().map(|(_, v)| Entry { label: v.clone(), id: id(v.clone()) }).collect()
    }
}

pub(super) fn folder(track: &Track) -> Option<&Path> {
    track.path.as_deref().and_then(Path::parent)
}

fn songs(tracks: Vec<&Track>) -> Vec<Entry> {
    let id = |t: &Track| t.path.clone().map(EntryId::Track);
    tracks.into_iter().filter_map(|t| Some(Entry { label: t.title.clone(), id: id(t)? })).collect()
}

fn by_title(mut tracks: Vec<&Track>) -> Vec<Entry> {
    tracks.sort_by_cached_key(|t| lcd_text(&t.title));
    songs(tracks)
}

/// Case and accents do not matter, and "2" comes before "10".
fn sort_key(path: &Path) -> Vec<(String, u64)> {
    let text = lcd_text(&path.to_string_lossy());
    let (mut key, mut word, mut digits) = (vec![], String::new(), String::new());
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            key.push((std::mem::take(&mut word), digits.parse().unwrap_or(u64::MAX)));
            digits.clear();
        }
        word.push(c);
    }
    key.push((word, digits.parse().unwrap_or(0)));
    key
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>, skipped: &mut usize, seen: &mut HashSet<PathBuf>) {
    // Resolving links first means a link back up the tree is visited only once.
    let Ok(real) = dir.canonicalize() else {
        eprintln!("cannot read folder {}", dir.display());
        return;
    };
    if !seen.insert(real) {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("cannot read folder {}: {e}", dir.display());
            return;
        }
    };
    for path in entries.filter_map(|e| Some(e.ok()?.path())) {
        if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
            continue;
        }
        if path.is_dir() {
            collect(&path, files, skipped, seen);
            continue;
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if PLAYABLE.contains(&ext.as_str()) {
            files.push(path);
        } else if OTHER_AUDIO.contains(&ext.as_str()) {
            *skipped += 1;
        }
    }
}
