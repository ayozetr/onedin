//! Plays files through the real engine: `play VOLUME SECONDS FILE...`
use onedin::audio::Engine;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
fn main() {
    let mut args = std::env::args().skip(1);
    let volume = args.next().and_then(|v| v.parse().ok()).expect("volume 0-62");
    let secs = args.next().and_then(|v| v.parse().ok()).expect("seconds");
    let files: Vec<PathBuf> = args.map(Into::into).collect();
    let engine = Engine::new(|_, e| println!("{e:?}"));
    engine.set_volume(volume);
    engine.set_playing(true);
    engine.play(&files[0], Duration::ZERO);
    engine.queue_next(files.get(1).cloned());
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        std::thread::sleep(Duration::from_millis(500));
        println!("level {:?}", engine.take_levels());
    }
}
