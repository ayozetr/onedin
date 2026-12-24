//! The disc drive: what is in it, reading audio discs, and the tray.
mod device;
mod mount;
mod reader;
mod toc;
mod watch;

pub use reader::{BLOCK, DiscReader, FRAME_BYTES, Frames, RATE};
pub use toc::{Entry, Extent, extents, parse_path, track_path, tracks};
pub use watch::{Drive, Ejector, watch};
