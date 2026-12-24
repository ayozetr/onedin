//! Follows the drive on its own thread: discs come and go, and so does the drive.
use super::device::{Device, Status};
use super::{mount, tracks};
use crate::library::Library;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How long the player may take to let go of the disc.
const RELEASE: Duration = Duration::from_secs(4);
/// The disk service learns about a new disc a little later than we do.
const MOUNT_WITHIN: Duration = Duration::from_secs(6);

#[derive(Debug)]
pub enum Drive {
    Missing,
    Open,
    Empty,
    /// A disc is being looked at.
    Loading,
    Disc {
        library: Library,
        /// Music straight on the disc, not files.
        audio: bool,
        /// Put in while the program runs.
        inserted: bool,
    },
    /// The disc would not come out.
    Stuck,
}

/// Asks the drive to give the disc back, or to take the tray in if it is out.
pub struct Ejector(Sender<()>);

impl Ejector {
    pub fn eject(&self) {
        // Fails only if the thread panicked, which it has already reported.
        let _ = self.0.send(());
    }
}

/// `report` runs on the watching thread, first of all with what is there now.
pub fn watch(report: impl FnMut(Drive) + Send + 'static) -> Ejector {
    let (orders, inbox) = channel();
    let started = std::thread::Builder::new().name("drive".into()).spawn(move || run(&inbox, report));
    if let Err(e) = started {
        eprintln!("cannot watch the disc drive: {e}");
    }
    Ejector(orders)
}

fn run(inbox: &Receiver<()>, mut report: impl FnMut(Drive)) {
    let mut last = None;
    let mut first = true;
    loop {
        let now = look();
        if last.as_ref() != Some(&now) {
            let ready = now.as_ref().filter(|(_, status)| *status == Status::Ready);
            if let Some((device, _)) = ready {
                report(Drive::Loading);
                report(open(device, !first));
            } else {
                report(match &now {
                    None => Drive::Missing,
                    Some((_, Status::Open)) => Drive::Open,
                    Some((_, Status::Busy)) => Drive::Loading,
                    Some(_) => Drive::Empty,
                });
            }
            // A disc that was in from the start is still spinning up then.
            first &= matches!(now, Some((_, Status::Busy)));
            last = Some(now);
        }
        match inbox.recv_timeout(LOOK_EVERY) {
            Ok(()) => {
                if let Some((device, status)) = last.as_ref().and_then(Option::as_ref)
                    && let Err(e) = move_tray(device, *status)
                {
                    eprintln!("{}: {e}", device.display());
                    report(Drive::Stuck);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// The drive to use: one with a disc, or else the first.
fn look() -> Option<(PathBuf, Status)> {
    let mut names: Vec<_> = std::fs::read_dir("/sys/block")
        .ok()?
        .filter_map(|e| Some(e.ok()?.file_name()))
        .filter(|n| n.to_string_lossy().starts_with("sr"))
        .collect();
    names.sort();
    let mut drives: Vec<_> = names
        .iter()
        .map(|n| Path::new("/dev").join(n))
        .filter_map(|path| Some((Device::open(&path).and_then(|d| d.status()).ok()?, path)))
        .map(|(status, path)| (path, status))
        .collect();
    let with_disc = drives.iter().position(|(_, s)| *s == Status::Ready).unwrap_or(0);
    (!drives.is_empty()).then(|| drives.swap_remove(with_disc))
}

fn open(device: &Path, inserted: bool) -> Drive {
    let toc = Device::open(device).and_then(|d| d.toc()).unwrap_or_else(|e| {
        eprintln!("{}: no table of contents: {e}", device.display());
        vec![]
    });
    let music = tracks(device, &toc);
    if !music.is_empty() {
        return Drive::Disc { library: Library::from_tracks(music), audio: true, inserted };
    }
    let library = if toc.is_empty() { Library::default() } else { files(device) };
    Drive::Disc { library, audio: false, inserted }
}

fn files(device: &Path) -> Library {
    let start = Instant::now();
    loop {
        match mount::mount(device) {
            Ok(folder) => return Library::scan(&folder),
            Err(_) if start.elapsed() < MOUNT_WITHIN => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => {
                eprintln!("{}: cannot open its files: {e}", device.display());
                return Library::default();
            }
        }
    }
}

fn move_tray(device: &Path, status: Status) -> Result<(), Box<dyn std::error::Error>> {
    if status == Status::Open {
        return Ok(Device::open(device)?.close_tray()?);
    }
    let start = Instant::now();
    loop {
        let done = mount::unmount(device).map_err(Into::into).and_then(|()| Ok(Device::open(device)?.eject()?));
        match done {
            // Whatever was playing from it may need a moment to stop.
            Err(_) if start.elapsed() < RELEASE => std::thread::sleep(Duration::from_millis(200)),
            other => return other,
        }
    }
}
