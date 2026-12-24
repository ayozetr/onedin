//! The music folder: what is in it, and in which order it plays.
mod queue;
mod scan;
mod tags;
mod watch;

pub use queue::Queue;
pub use scan::Library;
pub use tags::{cover, read_track};
pub use watch::{Watch, watch, watch_every};
