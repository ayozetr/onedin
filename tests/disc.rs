//! Audio discs without a drive: the table of contents, and reading around damage.
use onedin::audio::CHANNELS;
use onedin::disc::{BLOCK, DiscReader, Entry, Extent, FRAME_BYTES, Frames, extents, parse_path, track_path, tracks};
use onedin::library::Library;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

const FRAME_SAMPLES: usize = FRAME_BYTES / 2;
const SILENT: f32 = 0.0;

fn entry(number: u8, start: i32, data: bool) -> Entry {
    Entry { number, start, data }
}

/// Every sample holds its frame's number. Frames in `bad` fail, the first `heals` times or always.
#[derive(Clone)]
struct Fake {
    bad: std::ops::Range<i32>,
    heals: usize,
    failed: Arc<AtomicUsize>,
    error: i32,
}

impl Fake {
    fn new(bad: std::ops::Range<i32>, heals: usize, error: i32) -> Self {
        Self { bad, heals, failed: Arc::default(), error }
    }
    fn reader(&self, start: i32, end: i32) -> DiscReader {
        let fake = self.clone();
        DiscReader::new(Extent { number: 1, start, end }, move || Ok(Box::new(fake.clone()) as Box<dyn Frames>))
            .unwrap()
    }
}

impl Frames for Fake {
    fn read(&mut self, lba: i32, buffer: &mut [u8]) -> io::Result<()> {
        for (n, frame) in buffer.as_chunks_mut::<FRAME_BYTES>().0.iter_mut().enumerate() {
            let at = lba + n as i32;
            if self.bad.contains(&at) && self.failed.load(Relaxed) < self.heals {
                self.failed.fetch_add(1, Relaxed);
                return Err(io::Error::from_raw_os_error(self.error));
            }
            for sample in frame.as_chunks_mut::<2>().0 {
                sample.copy_from_slice(&(at as i16).to_le_bytes());
            }
        }
        Ok(())
    }
}

fn all(reader: &mut DiscReader) -> Vec<f32> {
    let mut out = vec![];
    while reader.read(&mut out) {}
    out
}

/// The frame number each frame's first sample holds.
fn numbers(samples: &[f32]) -> Vec<i32> {
    samples.chunks(FRAME_SAMPLES).map(|f| (f[0] * 32768.0) as i32).collect()
}

#[test]
fn table_of_contents() {
    // A game or an "enhanced" disc: data first, or in a second session.
    let toc = [
        entry(1, 0, true),
        entry(2, 1000, false),
        entry(3, 5000, false),
        entry(4, 40_000, true),
        entry(0xaa, 60_000, false),
    ];
    let e = extents(&toc);
    assert_eq!(e, [Extent { number: 2, start: 1000, end: 5000 }, Extent { number: 3, start: 5000, end: 28_600 }]);
    let t = tracks(Path::new("/dev/sr0"), &toc);
    assert_eq!((t[0].title.as_str(), t[0].number), ("Track 2", Some(2)));
    assert_eq!(t[1].length, Duration::from_secs_f64(23_600.0 / 75.0));
    assert!(extents(&[]).is_empty() && extents(&[entry(1, 0, true), entry(0xaa, 9, false)]).is_empty());
}

#[test]
fn track_names_go_both_ways() {
    let path = track_path(Path::new("/dev/sr1"), 12);
    assert_eq!(parse_path(&path), Some(("/dev/sr1".into(), 12)));
    assert_eq!(parse_path(Path::new("/music/cdda:/12")), None);
    assert_eq!(parse_path(Path::new("/music/a.mp3")), None);
}

#[test]
fn an_audio_disc_is_browsed_in_its_own_order() {
    let toc: Vec<_> = (1..=12).map(|n| entry(n, i32::from(n) * 1000, false)).collect();
    let library = Library::from_tracks(tracks(Path::new("/dev/sr0"), &toc));
    let labels: Vec<_> = library.browse(None).into_iter().map(|e| e.label).collect();
    assert_eq!((labels.len(), labels[1].as_str(), labels[10].as_str()), (11, "Track 2", "Track 11"));
}

#[test]
fn reads_every_sample_once() {
    let mut reader = Fake::new(0..0, 0, 0).reader(100, 163);
    let out = all(&mut reader);
    assert_eq!(out.len(), 63 * FRAME_SAMPLES);
    assert_eq!(numbers(&out), (100..163).collect::<Vec<_>>());
    // The thread may need a moment more to end than its last block to arrive.
    let start = Instant::now();
    while !reader.is_fetched() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
}

#[test]
fn seeks_to_the_sample() {
    let mut reader = Fake::new(0..0, 0, 0).reader(100, 400);
    // 2 s and 10 samples: 150 frames in, and a little.
    assert!(reader.seek(Duration::from_secs_f64(2.0 + 10.0 / 44_100.0)));
    let out = all(&mut reader);
    assert_eq!(out.len(), 150 * FRAME_SAMPLES - 10 * CHANNELS);
    assert_eq!((out[0] * 32768.0) as i32, 250);
    assert!(!reader.seek(Duration::from_secs(9)), "past the end");
}

#[test]
fn a_scratch_that_reads_on_a_second_try_is_not_heard() {
    let out = all(&mut Fake::new(110..111, 3, libc::EIO).reader(100, 150));
    assert_eq!(numbers(&out), (100..150).collect::<Vec<_>>());
}

#[test]
fn a_deep_scratch_costs_only_its_own_frames() {
    let out = all(&mut Fake::new(110..112, usize::MAX, libc::EIO).reader(100, 100 + 2 * BLOCK as i32));
    let want: Vec<_> = (100..100 + 2 * BLOCK as i32).map(|n| if (110..112).contains(&n) { 0 } else { n }).collect();
    assert_eq!(numbers(&out), want);
    assert!(out[10 * FRAME_SAMPLES..12 * FRAME_SAMPLES].iter().all(|s| *s == SILENT));
}

#[test]
fn a_disc_that_is_taken_out_ends_the_track() {
    let out = all(&mut Fake::new(150..9999, usize::MAX, libc::ENOMEDIUM).reader(100, 9999));
    assert_eq!(numbers(&out), (100..150).collect::<Vec<_>>());
}
