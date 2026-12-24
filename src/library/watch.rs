use super::Library;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// How often to look whether the folder itself appeared, vanished or was mounted.
const LOOK_EVERY: Duration = Duration::from_secs(5);
/// A copy in progress must have been quiet this long.
const QUIET: Duration = Duration::from_secs(2);
/// Without change notices, read everything again now and then.
const BLIND_RESCAN: Duration = Duration::from_secs(120);

/// Reads the folder now and after every change, until dropped.
pub struct Watch(Arc<AtomicBool>);

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

/// `on_library` runs on the watching thread.
pub fn watch(folder: PathBuf, on_library: impl FnMut(Library) + Send + 'static) -> Watch {
    watch_every(folder, LOOK_EVERY, QUIET, on_library)
}

pub fn watch_every(
    folder: PathBuf,
    look: Duration,
    quiet: Duration,
    mut on_library: impl FnMut(Library) + Send + 'static,
) -> Watch {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    std::thread::spawn(move || {
        // Kept here too, so the channel outlives a lost watcher.
        let (changed, changes) = channel::<()>();
        while !stopped.load(Relaxed) {
            let seen = identity(&folder);
            // Registered before reading, so nothing falls in between.
            let watcher = seen.and_then(|_| notices(&folder, changed.clone()));
            let mut read = Instant::now();
            on_library(Library::scan(&folder));
            // Until the folder is a different one, for example because a drive was mounted.
            while !stopped.load(Relaxed) && identity(&folder) == seen {
                let blind = seen.is_some() && watcher.is_none() && read.elapsed() >= BLIND_RESCAN;
                if changes.recv_timeout(look).is_err() && !blind {
                    continue;
                }
                while changes.recv_timeout(quiet).is_ok() {}
                if stopped.load(Relaxed) {
                    return;
                }
                read = Instant::now();
                on_library(Library::scan(&folder));
            }
        }
    });
    Watch(stop)
}

fn notices(folder: &Path, changed: Sender<()>) -> Option<RecommendedWatcher> {
    let handler = move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|e| !e.kind.is_access()) {
            let _ = changed.send(());
        }
    };
    notify::recommended_watcher(handler)
        .and_then(|mut w| w.watch(folder, RecursiveMode::Recursive).map(|()| w))
        .inspect_err(|e| eprintln!("changes in the music folder will be noticed late: {e}"))
        .ok()
}

fn identity(folder: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    folder.metadata().ok().map(|m| (m.dev(), m.ino()))
}
