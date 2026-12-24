use super::scan::folder;
use crate::core::{Repeat, Track};
use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};

/// Play order over the whole library.
#[derive(Default)]
pub struct Queue {
    tracks: Vec<Track>,
    /// Indices into `tracks`, in playing order.
    order: Vec<usize>,
    /// Position in `order`.
    at: usize,
    shuffle: bool,
    repeat: Repeat,
    unreadable: HashSet<PathBuf>,
}

impl Queue {
    pub fn new(tracks: Vec<Track>, shuffle: bool, repeat: Repeat) -> Self {
        let mut queue = Self { tracks, shuffle, repeat, ..Self::default() };
        queue.arrange(None);
        queue
    }

    pub fn current(&self) -> Option<&Track> {
        self.track(self.at)
    }

    /// What follows when the current track ends by itself.
    pub fn peek_next(&self) -> Option<&Track> {
        if self.repeat == Repeat::One && self.current().is_some_and(|t| self.readable(t)) {
            return self.current();
        }
        self.find(1, self.repeat != Repeat::Off).and_then(|at| self.track(at))
    }

    /// The track keys: they ignore "repeat one" and wrap around.
    pub fn step(&mut self, direction: i32) -> Option<&Track> {
        self.at = self.find(direction, true)?;
        self.current()
    }

    /// First track of the next or previous folder.
    pub fn folder_step(&mut self, direction: i32) -> Option<&Track> {
        let mut folders: Vec<&Path> = self.tracks.iter().filter(|t| self.readable(t)).filter_map(folder).collect();
        folders.dedup();
        let now = self.current().and_then(folder);
        let i = folders.iter().position(|f| Some(*f) == now).unwrap_or(0) as i64;
        let target = *folders.get((i + i64::from(direction)).rem_euclid(folders.len().max(1) as i64) as usize)?;
        let first = self.tracks.iter().find(|t| folder(t) == Some(target) && self.readable(t))?;
        let path = first.path.clone()?;
        self.select(&path)
    }

    /// Back to the first playable track.
    pub fn rewind(&mut self) {
        self.at = (0..self.order.len()).find(|&at| self.track(at).is_some_and(|t| self.readable(t))).unwrap_or(0);
    }

    /// Jumps to a chosen track. In shuffle, all the others come after it.
    pub fn select(&mut self, path: &Path) -> Option<&Track> {
        self.follow(path)?;
        if self.shuffle {
            self.arrange(self.order.get(self.at).copied());
        }
        self.current()
    }

    /// Moves along to a track that playback reached by itself, keeping the order.
    pub fn follow(&mut self, path: &Path) -> Option<&Track> {
        self.at = self.order.iter().position(|&i| self.tracks[i].path.as_deref() == Some(path))?;
        self.current()
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if self.shuffle != on {
            self.shuffle = on;
            self.arrange(self.order.get(self.at).copied());
        }
    }

    pub fn set_repeat(&mut self, repeat: Repeat) {
        self.repeat = repeat;
    }

    /// Skips this file from now on.
    pub fn mark_unreadable(&mut self, path: &Path) {
        self.unreadable.insert(path.to_owned());
    }

    /// Files may have been repaired or come back.
    pub fn forgive(&mut self) {
        self.unreadable.clear();
    }

    pub fn is_playable(&self) -> bool {
        self.tracks.iter().any(|t| self.readable(t))
    }

    fn track(&self, at: usize) -> Option<&Track> {
        self.order.get(at).map(|&i| &self.tracks[i])
    }

    fn readable(&self, track: &Track) -> bool {
        track.path.as_ref().is_some_and(|p| !self.unreadable.contains(p))
    }

    fn find(&self, direction: i32, wrap: bool) -> Option<usize> {
        let len = self.order.len() as i64;
        (1..=len)
            .map(|n| self.at as i64 + n * i64::from(direction))
            .take_while(|at| wrap || (0..len).contains(at))
            .map(|at| at.rem_euclid(len) as usize)
            .find(|&at| self.track(at).is_some_and(|t| self.readable(t)))
    }

    /// Rebuilds the order around the track being played, which keeps playing.
    fn arrange(&mut self, current: Option<usize>) {
        self.order = (0..self.tracks.len()).collect();
        self.at = current.unwrap_or(0);
        if self.shuffle && !self.order.is_empty() {
            let mut random = RandomState::new().hash_one(self.tracks.len()) | 1;
            for i in (1..self.order.len()).rev() {
                // xorshift64
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                self.order.swap(i, (random % (i as u64 + 1)) as usize);
            }
            if let Some(current) = current {
                let at = self.order.iter().position(|&i| i == current).expect("order holds every index");
                self.order.swap(0, at);
            }
            self.at = 0;
        }
    }
}
