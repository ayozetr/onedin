//! The kernel's CD-ROM interface (`linux/cdrom.h`).
use super::reader::{FRAME_BYTES, Frames};
use super::toc::Entry;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const READ_TOC_HEADER: libc::c_ulong = 0x5305;
const READ_TOC_ENTRY: libc::c_ulong = 0x5306;
const EJECT: libc::c_ulong = 0x5309;
const READ_AUDIO: libc::c_ulong = 0x530e;
const CLOSE_TRAY: libc::c_ulong = 0x5319;
const SELECT_SPEED: libc::c_ulong = 0x5322;
const DRIVE_STATUS: libc::c_ulong = 0x5326;
const LOCK_DOOR: libc::c_ulong = 0x5329;
const LBA: u8 = 1;
/// Stands for the end of the disc in its table of contents.
const LEAD_OUT: u8 = 0xaa;
const DATA: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Empty,
    Open,
    /// The disc is spinning up.
    Busy,
    Ready,
}

#[repr(C)]
#[derive(Default)]
struct TocHeader {
    first: u8,
    last: u8,
}

#[repr(C)]
#[derive(Default)]
struct TocEntry {
    track: u8,
    /// Four bits each: address type below, control above.
    kind: u8,
    format: u8,
    lba: i32,
    mode: u8,
}

#[repr(C)]
struct ReadAudio {
    lba: i32,
    format: u8,
    frames: i32,
    buffer: *mut u8,
}

pub struct Device(File);

impl Device {
    /// Without waiting for a disc, and without locking the tray.
    pub fn open(path: &Path) -> io::Result<Self> {
        OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path).map(Self)
    }

    pub fn status(&self) -> io::Result<Status> {
        // The highest slot number means "the current one".
        Ok(match self.number(DRIVE_STATUS, libc::c_int::MAX as libc::c_ulong)? {
            2 => Status::Open,
            3 => Status::Busy,
            4 => Status::Ready,
            _ => Status::Empty,
        })
    }

    /// Every track, and then the end of the disc.
    pub fn toc(&self) -> io::Result<Vec<Entry>> {
        let mut header = TocHeader::default();
        self.pointer(READ_TOC_HEADER, &mut header)?;
        (header.first..=header.last)
            .chain([LEAD_OUT])
            .map(|track| {
                let mut entry = TocEntry { track, format: LBA, ..TocEntry::default() };
                self.pointer(READ_TOC_ENTRY, &mut entry)?;
                Ok(Entry { number: track, start: entry.lba, data: entry.kind >> 4 & DATA != 0 })
            })
            .collect()
    }

    /// Full speed is loud, and music needs little. Drives that cannot do it stay as they are.
    pub fn quieten(&self) {
        let _ = self.number(SELECT_SPEED, 8);
    }

    pub fn eject(&self) -> io::Result<()> {
        // Refused if nothing had locked it, which is fine.
        let _ = self.number(LOCK_DOOR, 0);
        self.number(EJECT, 0).map(drop)
    }

    pub fn close_tray(&self) -> io::Result<()> {
        self.number(CLOSE_TRAY, 0).map(drop)
    }

    fn number(&self, request: libc::c_ulong, value: libc::c_ulong) -> io::Result<i32> {
        // SAFETY: the descriptor is open, and these requests take a plain number.
        check(unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, value) })
    }

    fn pointer<T>(&self, request: libc::c_ulong, value: &mut T) -> io::Result<i32> {
        // SAFETY: the descriptor is open, and `T` is the C layout this request reads and writes.
        check(unsafe { libc::ioctl(self.0.as_raw_fd(), request as _, std::ptr::from_mut(value)) })
    }
}

impl Frames for Device {
    fn read(&mut self, lba: i32, buffer: &mut [u8]) -> io::Result<()> {
        let frames = (buffer.len() / FRAME_BYTES) as i32;
        let mut order = ReadAudio { lba, format: LBA, frames, buffer: buffer.as_mut_ptr() };
        // `frames` whole frames fit in the buffer, which outlives the call.
        self.pointer(READ_AUDIO, &mut order).map(drop)
    }
}

fn check(result: i32) -> io::Result<i32> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn layouts_match_the_kernel() {
        assert_eq!((size_of::<TocHeader>(), size_of::<TocEntry>()), (2, 12));
        assert_eq!((offset_of!(TocEntry, lba), offset_of!(TocEntry, mode)), (4, 8));
        assert_eq!((offset_of!(ReadAudio, frames), offset_of!(ReadAudio, buffer)), (8, 16));
    }

    #[test]
    fn a_plain_file_is_no_drive() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let device = Device::open(file.path()).unwrap();
        assert!(device.status().is_err() && device.toc().is_err() && device.eject().is_err());
    }
}
