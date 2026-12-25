//! The sound path without a sound card: a feeder and a mixer driven by hand.
use onedin::audio::{
    AudioEvent, CHANNELS, Dsp, ExtraReader, Feeder, FileReader, Mixer, Resample, Shared, Tone, volume_gain,
};
use onedin::core::Eq3;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

const FLAT: Eq3 = Eq3 { bass: 0, mid: 0, treble: 0 };

fn sine(freq: f64, rate: u32, secs: f64, amp: f64) -> Vec<f32> {
    let n = (f64::from(rate) * secs) as usize;
    (0..n).flat_map(|i| [(amp * (TAU * freq * i as f64 / f64::from(rate)).sin()) as f32; 2]).collect()
}

/// A 16-bit WAV file.
fn wav(path: &Path, rate: u32, channels: u16, samples: &[i16]) {
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut f = b"RIFF".to_vec();
    f.extend((36 + data.len() as u32).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(channels.to_le_bytes());
    f.extend(rate.to_le_bytes());
    f.extend((rate * u32::from(channels) * 2).to_le_bytes());
    f.extend((channels * 2).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend((data.len() as u32).to_le_bytes());
    f.extend(data);
    std::fs::write(path, f).unwrap();
}

fn to_i16(s: &[f32]) -> Vec<i16> {
    s.iter().map(|v| (v * 32767.0).round() as i16).collect()
}

struct Rig {
    shared: Arc<Shared>,
    feeder: Feeder,
    mixer: Mixer,
    events: Vec<AudioEvent>,
}

impl Rig {
    fn new() -> Self {
        let shared = Arc::new(Shared::default());
        let (tx, rx) = rtrb::RingBuffer::new(9600 * CHANNELS);
        let mixer = Mixer::new(shared.clone(), rx, 48_000);
        shared.set_playing(true);
        Self { feeder: Feeder::new(shared.clone(), tx, 48_000), shared, mixer, events: vec![] }
    }
    /// Renders until the feeder says it has ended, or for `limit` frames.
    fn render(&mut self, limit: usize) -> Vec<f32> {
        let mut out = vec![];
        let mut block = [0f32; 512 * CHANNELS];
        while out.len() < limit * CHANNELS && !self.events.contains(&AudioEvent::Ended) {
            for _ in 0..50 {
                if !self.feeder.step(&mut self.events) {
                    break;
                }
            }
            self.mixer.render(&mut block);
            out.extend(block);
        }
        out
    }
    fn started(&self) -> Vec<PathBuf> {
        self.events.iter().filter_map(|e| if let AudioEvent::Started(p) = e { Some(p.clone()) } else { None }).collect()
    }
}

fn play_all(path: &Path) -> Vec<f32> {
    let mut rig = Rig::new();
    rig.feeder.play(path, Duration::ZERO).unwrap();
    rig.render(48_000 * 20)
}

/// Fits a sine at `freq` to the middle of the signal and returns (amplitude, residual/signal in dB).
fn purity(samples: &[f32], freq: f64, rate: f64) -> (f64, f64) {
    let left: Vec<f64> = samples.iter().step_by(CHANNELS).map(|&s| f64::from(s)).collect();
    let mid = &left[left.len() / 4..left.len() * 3 / 4];
    let (mut ss, mut cc, mut sc, mut xs, mut xc) = (0., 0., 0., 0., 0.);
    for (i, x) in mid.iter().enumerate() {
        let (s, c) = (TAU * freq * i as f64 / rate).sin_cos();
        (ss, cc, sc, xs, xc) = (ss + s * s, cc + c * c, sc + s * c, xs + x * s, xc + x * c);
    }
    let det = ss * cc - sc * sc;
    let (a, b) = ((xs * cc - xc * sc) / det, (xc * ss - xs * sc) / det);
    let (mut res, mut sig) = (0., 0.);
    for (i, x) in mid.iter().enumerate() {
        let (s, c) = (TAU * freq * i as f64 / rate).sin_cos();
        let fit = a * s + b * c;
        res += (x - fit).powi(2);
        sig += fit * fit;
    }
    (a.hypot(b), 10.0 * (res / sig).log10())
}

fn ffmpeg(input: &Path, output: &Path, args: &[&str]) {
    let ok = Command::new("ffmpeg").args(["-v", "error", "-y", "-i"]).arg(input).args(args).arg(output).status();
    assert!(ok.expect("ffmpeg is installed").success());
}

#[test]
fn passthrough_48k() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    // Every value matters, so use noise that covers the full range.
    let mut x = 1u32;
    let samples: Vec<i16> = (0..96_000)
        .map(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 16) as i16
        })
        .collect();
    wav(&path, 48_000, 2, &samples);
    let out = play_all(&path);
    let want: Vec<f32> = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
    // The first 10 ms fade in after the flush; everything later is untouched.
    let fade = 480 * CHANNELS + 512 * CHANNELS;
    let start = out.iter().position(|&s| s != 0.0).unwrap() / CHANNELS * CHANNELS;
    assert!(out[start + fade..][..80_000] == want[fade..][..80_000], "samples were altered");
}

#[test]
fn resample_quality() {
    for freq in [1000.0, 15_000.0, 19_500.0] {
        let mut r = Resample::new(44_100, 48_000);
        let mut out = vec![];
        for chunk in sine(freq, 44_100, 2.0, 0.5).chunks(2304) {
            r.push(chunk, &mut out);
        }
        r.finish(&mut out);
        let (amp, residual) = purity(&out, freq, 48_000.0);
        assert!(residual < -100.0, "{freq} Hz: residual {residual:.1} dB");
        assert!((amp / 0.5).log10().abs() * 20.0 < 0.1, "{freq} Hz: level off, {amp}");
    }
}

#[test]
fn resample_length() {
    for frames in [1usize, 100, 4704, 44_100, 100_001] {
        let mut r = Resample::new(44_100, 48_000);
        let mut out = vec![];
        r.push(&vec![0.25; frames * CHANNELS], &mut out);
        r.finish(&mut out);
        let want = (frames as f64 * 48_000.0 / 44_100.0).round() as usize;
        assert_eq!(out.len() / CHANNELS, want, "{frames} frames");
        if frames > 10_000 {
            assert!(out[..200].iter().any(|s| *s > 0.2), "starts late");
        }
    }
}

#[test]
fn formats() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a.wav");
    wav(&src, 44_100, 2, &to_i16(&sine(1000.0, 44_100, 2.0, 0.5)));
    let cases: [(&str, &[&str], f64); 4] = [
        ("b.flac", &[], -80.0),
        ("c.mp3", &["-b:a", "320k"], -50.0),
        ("d.m4a", &["-c:a", "aac", "-b:a", "256k"], -40.0),
        ("e.ogg", &["-c:a", "libvorbis", "-q:a", "8"], -40.0),
    ];
    for (name, args, limit) in cases {
        let path = dir.path().join(name);
        ffmpeg(&src, &path, args);
        let mut reader = FileReader::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut out = vec![];
        while reader.read(&mut out) {}
        assert_eq!(reader.rate(), 44_100, "{name}");
        let secs = out.len() as f64 / 2.0 / 44_100.0;
        assert!((secs - 2.0).abs() < 0.1, "{name}: {secs} s");
        let (amp, residual) = purity(&out, 1000.0, 44_100.0);
        assert!((amp - 0.5).abs() < 0.02 && residual < limit, "{name}: {amp} {residual:.1} dB");
    }
}

/// What ffmpeg makes of the file, at the file's own rate.
fn reference(path: &Path, rate: u32) -> Vec<f32> {
    let raw = path.with_extension("raw");
    ffmpeg(path, &raw, &["-f", "f32le", "-ac", "2", "-ar", &rate.to_string()]);
    std::fs::read(&raw).unwrap().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

#[test]
fn wma_and_opus_sound_as_ffmpeg_plays_them() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a.wav");
    let mixed: Vec<f32> =
        sine(300.0, 44_100, 6.0, 0.3).iter().zip(sine(5000.0, 44_100, 6.0, 0.2)).map(|(a, b)| a + b).collect();
    wav(&src, 44_100, 2, &to_i16(&mixed));
    // Opus decoders may differ in the last bits; WMA has one behaviour to match.
    for (name, args, rate, limit) in [
        ("two.wma", ["-c:a", "wmav2", "-b:a", "192k"], 44_100, 1e-5),
        ("one.WMA", ["-c:a", "wmav1", "-b:a", "128k"], 44_100, 1e-5),
        ("c.opus", ["-c:a", "libopus", "-b:a", "160k"], 48_000, 2e-3),
    ] {
        let path = dir.path().join(name);
        ffmpeg(&src, &path, &args);
        assert!(ExtraReader::knows(&path));
        let mut reader = ExtraReader::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(reader.rate(), rate, "{name}");
        let mut ours = vec![];
        while reader.read(&mut ours) {}
        let theirs = reference(&path, rate);
        assert!(ours.len().abs_diff(theirs.len()) <= 2 * 4096, "{name}: {} and {}", ours.len(), theirs.len());
        let worst = ours.iter().zip(&theirs).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(worst < limit, "{name}: off by {worst}");
        // Forwards, backwards, and past the end.
        for at in [4.0, 1.5] {
            assert!(reader.seek(Duration::from_secs_f64(at)), "{name}");
            let mut after = vec![];
            while after.len() < 20_000 && reader.read(&mut after) {}
            let from = (at * f64::from(rate)) as usize * CHANNELS;
            let worst = after.iter().zip(&ours[from..]).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
            assert!(worst < 0.01, "{name}: off by {worst} after going to {at}");
        }
        assert!(!reader.seek(Duration::from_secs(60)), "{name}");
        // And through the whole path, like any other file.
        assert!(play_all(&path).iter().any(|s| *s > 0.3), "{name}");
    }
    let bad = dir.path().join("bad.wma");
    std::fs::write(&bad, b"not music").unwrap();
    assert!(ExtraReader::open(&bad).is_err());
    assert!(!ExtraReader::knows(&src));
}

#[test]
fn moving_about_in_the_open_file() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("ramp.wav");
    let samples: Vec<i16> = (0..48_000 * 8).flat_map(|i| [(i / 48_000 * 3000 + 1000) as i16; 2]).collect();
    wav(&src, 48_000, 2, &samples);
    for name in ["ramp.wav", "ramp.flac", "ramp.mp3", "ramp.m4a", "ramp.ogg", "ramp.wma"] {
        let path = dir.path().join(name);
        if path != src {
            ffmpeg(&src, &path, &[]);
        }
        let mut rig = Rig::new();
        rig.feeder.play(&path, Duration::ZERO).unwrap();
        rig.render(4800);
        for secs in [5, 2, 6, 1] {
            rig.feeder.play(&path, Duration::from_millis(secs * 1000 + 300)).unwrap();
            let out = rig.render(9600);
            let (_, at) = rig.feeder.current().unwrap();
            assert!((at.as_secs_f64() - secs as f64 - 0.5).abs() < 0.06, "{name}: {at:?}");
            let level = out[out.len() - 2] * 32768.0;
            assert!((level - (secs * 3000 + 1000) as f32).abs() < 1300.0, "{name}: {level} at {secs}");
        }
    }
}

#[test]
fn mono_and_surround() {
    let dir = tempfile::tempdir().unwrap();
    let mono = dir.path().join("m.wav");
    wav(&mono, 48_000, 1, &(0..4800).map(|i| i as i16).collect::<Vec<_>>());
    let mut out = vec![];
    let mut r = FileReader::open(&mono).unwrap();
    while r.read(&mut out) {}
    assert_eq!(out.len(), 9600);
    assert!(out.chunks(2).all(|f| f[0] == f[1]));
    let six = dir.path().join("s.wav");
    ffmpeg(&mono, &six, &["-ac", "6"]);
    let mut out = vec![];
    let mut r = FileReader::open(&six).unwrap();
    while r.read(&mut out) {}
    assert_eq!(out.len(), 9600);
}

#[test]
fn eq_shapes_and_never_clips() {
    let run = |eq, freq, amp| {
        let mut s = sine(freq, 48_000, 1.0, amp);
        Dsp::new(48_000, eq, 1.0).process(&mut s, eq, 1.0);
        s
    };
    let input = sine(440.0, 48_000, 1.0, 1.0);
    assert!(run(FLAT, 440.0, 1.0) == input, "flat is exact");
    let bass = Eq3 { bass: 6, mid: 0, treble: 0 };
    let db = |eq, f| 20.0 * (purity(&run(eq, f, 0.1), f, 48_000.0).0 / 0.1).log10();
    let boost = db(bass, 30.0) - db(bass, 5000.0);
    assert!((boost - 6.0).abs() < 0.6, "bass +6 gives {boost:.2} dB");
    let treble = Eq3 { bass: 0, mid: 0, treble: -6 };
    let cut = db(treble, 18_000.0) - db(treble, 300.0);
    assert!((cut + 6.0).abs() < 0.8, "treble -6 gives {cut:.2} dB");
    let all = Eq3 { bass: 6, mid: 6, treble: 6 };
    for f in [30.0, 100.0, 440.0, 1000.0, 3000.0, 10_000.0, 18_000.0] {
        assert!(run(all, f, 1.0).iter().all(|s| s.abs() <= 1.0), "{f} Hz clips");
        let (_, residual) = purity(&run(all, f, 1.0), f, 48_000.0);
        assert!(residual < -80.0, "{f} Hz distorts: {residual:.1} dB");
    }
}

#[test]
fn every_slider_moves_its_own_band() {
    let flat = Tone::default();
    let db = |tone: Tone, freq: f64| {
        let mut s = sine(freq, 48_000, 1.0, 0.1);
        Dsp::new(48_000, tone, 1.0).process(&mut s, tone, 1.0);
        20.0 * (purity(&s, freq, 48_000.0).0 / 0.1).log10()
    };
    for (n, freq) in [60.0, 250.0, 1000.0, 3500.0, 10_000.0].into_iter().enumerate() {
        let mut tone = flat;
        tone.graphic[n] = -12;
        assert!((db(tone, freq) + 12.0).abs() < 0.5, "{freq} Hz: {:.2} dB", db(tone, freq));
        let far = if n < 3 { 18_000.0 } else { 40.0 };
        assert!(db(tone, far).abs() < 0.5, "{freq} Hz moves {far} Hz by {:.2} dB", db(tone, far));
    }
    let all = Tone { graphic: [12; 5], ..flat };
    let mut loud = sine(1000.0, 48_000, 0.5, 1.0);
    Dsp::new(48_000, all, 1.0).process(&mut loud, all, 1.0);
    assert!(loud.iter().all(|s| s.abs() <= 1.0));
}

#[test]
fn changes_do_not_click() {
    // Largest step between neighbouring samples of a quiet low tone.
    let jump = |s: &[f32]| {
        s.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f32::max)
    };
    let tone = sine(100.0, 48_000, 0.2, 0.5);
    let natural = jump(&tone);
    let mut dsp = Dsp::new(48_000, FLAT, 1.0);
    let (mut a, mut b, mut c) = (tone.clone(), tone.clone(), tone.clone());
    dsp.process(&mut a, FLAT, 0.0);
    assert!(jump(&a) < natural + 0.5 / 480.0 + 1e-4, "volume");
    assert_eq!(*a.last().unwrap(), 0.0);
    dsp.process(&mut b, FLAT, 1.0);
    dsp.process(&mut c, Eq3 { bass: 6, mid: -6, treble: 6 }, 1.0);
    b.extend(c);
    assert!(jump(&b) < natural * 2.5, "eq: {} vs {natural}", jump(&b));
}

#[test]
fn volume_curve() {
    assert_eq!((volume_gain(0), volume_gain(62)), (0.0, 1.0));
    assert!((volume_gain(42) - 0.1).abs() < 1e-6);
    assert!((1..=62).all(|v| volume_gain(v) > volume_gain(v - 1)));
}

#[test]
fn gapless() {
    for rate in [48_000, 44_100] {
        let dir = tempfile::tempdir().unwrap();
        let whole = to_i16(&sine(200.0, rate, 2.0, 0.5));
        let cut = whole.len() / 2 + 246;
        let (a, b) = (dir.path().join("a.flac"), dir.path().join("b.flac"));
        for (path, part) in [(&a, &whole[..cut]), (&b, &whole[cut..])] {
            let tmp = dir.path().join("t.wav");
            wav(&tmp, rate, 2, part);
            ffmpeg(&tmp, path, &[]);
        }
        let mut rig = Rig::new();
        rig.feeder.play(&a, Duration::ZERO).unwrap();
        rig.feeder.queue_next(Some(b.clone()));
        let out = rig.render(48_000 * 5);
        let (_, residual) = purity(&out, 200.0, 48_000.0);
        assert!(residual < -75.0, "{rate}: seam of {residual:.1} dB");
        assert_eq!(rig.started(), [a, b]);
        assert_eq!(rig.events.last(), Some(&AudioEvent::Ended));
    }
}

#[test]
fn seek_lands_on_the_right_sample() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("ramp.wav");
    // Each second has its own level, 3000 apart; lossy files wobble around it.
    let samples: Vec<i16> = (0..44_100 * 8).flat_map(|i| [(i / 44_100 * 3000 + 1000) as i16; 2]).collect();
    wav(&src, 44_100, 2, &samples);
    for name in ["ramp.wav", "ramp.flac", "ramp.mp3"] {
        let path = dir.path().join(name);
        if path != src {
            ffmpeg(&src, &path, &[]);
        }
        let mut r = FileReader::open(&path).unwrap();
        assert!(r.seek(Duration::from_millis(4950)), "{name}");
        let mut out = vec![];
        while out.len() < 44_100 && r.read(&mut out) {}
        let level = |i: usize| out[i * 2] * 32768.0;
        assert!((level(500) - 13_000.0).abs() < 1200.0, "{name}: {}", level(500));
        assert!((level(6000) - 16_000.0).abs() < 1200.0, "{name}: {}", level(6000));
    }
}

#[test]
fn spectrum_tells_bass_from_treble() {
    for (freq, wanted) in [(60.0, 0), (1000.0, 3), (14_000.0, 7)] {
        let sound = sine(freq, 48_000, 0.5, 0.5);
        let peaks = onedin::audio::Spectrum::new(48_000).peaks(&sound);
        let loudest = (0..8).max_by(|a, b| peaks[*a].total_cmp(&peaks[*b])).unwrap();
        assert_eq!(loudest, wanted, "{freq} Hz: {peaks:?}");
        assert!((0.35..0.65).contains(&peaks[loudest]), "{peaks:?}");
        assert!(peaks[(wanted + 4) % 8] < 0.15, "{peaks:?}");
    }
}

#[test]
fn position_pause_and_replace() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.wav"), dir.path().join("b.wav"));
    wav(&a, 48_000, 2, &to_i16(&sine(300.0, 48_000, 6.0, 0.5)));
    wav(&b, 48_000, 2, &to_i16(&sine(300.0, 48_000, 6.0, 0.5)));
    let mut rig = Rig::new();
    rig.feeder.play(&a, Duration::from_secs(2)).unwrap();
    rig.render(48_000);
    let (path, at) = rig.feeder.current().unwrap();
    assert_eq!(path, a);
    assert!((at.as_secs_f64() - 3.0).abs() < 0.05, "{at:?}");
    assert!(rig.shared.take_levels()[0] > 0.4);

    rig.shared.set_playing(false);
    rig.render(2048);
    let (_, paused) = rig.feeder.current().unwrap();
    assert!(rig.render(48_000).iter().all(|s| *s == 0.0));
    assert_eq!(rig.feeder.current().unwrap().1, paused, "pausing keeps the position");

    rig.shared.set_playing(true);
    rig.feeder.play(&b, Duration::ZERO).unwrap();
    rig.render(24_000);
    let (path, at) = rig.feeder.current().unwrap();
    assert_eq!(path, b);
    assert!((at.as_secs_f64() - 0.5).abs() < 0.05, "{at:?}");
    assert_eq!(rig.started(), [a, b]);
}

#[test]
fn bad_files() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("good.wav");
    wav(&good, 48_000, 2, &to_i16(&sine(300.0, 48_000, 1.0, 0.5)));
    let mp3 = dir.path().join("cut.mp3");
    ffmpeg(&good, &mp3, &[]);
    let bytes = std::fs::read(&mp3).unwrap();
    std::fs::write(&mp3, &bytes[..bytes.len() / 2]).unwrap();
    let garbage = dir.path().join("garbage.mp3");
    std::fs::write(&garbage, (0..50_000u32).map(|i| ((i * 7919) >> 3) as u8 & 0x7f).collect::<Vec<_>>()).unwrap();
    let empty = dir.path().join("empty.flac");
    std::fs::write(&empty, b"").unwrap();
    assert!(!play_all(&mp3).is_empty(), "a cut file plays what is left");
    for bad in [&garbage, &empty, &dir.path().join("missing.mp3")] {
        assert!(FileReader::open(bad).is_err(), "{bad:?}");
    }
    // An unreadable file in the queue is reported, and the owner chooses what follows.
    let mut rig = Rig::new();
    rig.feeder.play(&good, Duration::ZERO).unwrap();
    rig.feeder.queue_next(Some(garbage.clone()));
    rig.render(43_000);
    assert!(rig.events.contains(&AudioEvent::Unreadable(garbage)));
    rig.feeder.queue_next(Some(good.clone()));
    rig.render(48_000 * 5);
    assert_eq!(rig.started(), [good.clone(), good]);
    assert_eq!(rig.events.last(), Some(&AudioEvent::Ended));
}

#[test]
fn the_click_is_heard_while_paused_and_follows_the_volume() {
    let click = |volume| {
        let mut rig = Rig::new();
        rig.shared.set_playing(false);
        rig.shared.set_volume(volume);
        let mut out = vec![0f32; 9600 * CHANNELS];
        rig.mixer.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        rig.shared.click();
        rig.mixer.render(&mut out);
        let peak = out.iter().fold(0f32, |m, s| m.max(s.abs()));
        let mut after = vec![0f32; 9600 * CHANNELS];
        rig.mixer.render(&mut after);
        assert!(after.iter().all(|s| *s == 0.0), "it clicks once");
        peak
    };
    let loud = click(62);
    assert!((0.1..0.6).contains(&loud), "{loud}");
    assert!((0.01..loud / 2.0).contains(&click(40)));
    assert_eq!(click(0), 0.0);
}

#[test]
fn the_hazard_lights_tick_evenly_over_the_music() {
    let half = 19_200;
    for block in [512, 1000] {
        let mut rig = Rig::new();
        rig.shared.set_playing(false);
        rig.shared.set_hazard(true, 62);
        let (mut out, mut lit) = (vec![], vec![]);
        let mut piece = vec![0f32; block * CHANNELS];
        while out.len() < half * CHANNELS * 6 {
            rig.mixer.render(&mut piece);
            lit.extend(vec![rig.shared.hazard_lit(); block]);
            out.extend_from_slice(&piece);
        }
        let mono: Vec<f32> = out.iter().step_by(CHANNELS).copied().collect();
        assert!(mono[..half / 4].iter().any(|s| s.abs() > 0.4));
        assert!(mono[half / 2..half].iter().all(|s| *s == 0.0));
        assert!(mono[..half] != mono[half..2 * half], "on and off sound different");
        assert!(mono[..2 * half] == mono[2 * half..4 * half], "every round is the same");
        assert!(lit[half / 2] && !lit[half * 3 / 2] && lit[half * 5 / 2]);
        // Off, it ends the click that has begun and starts no other.
        rig.shared.set_hazard(false, 62);
        let mut rest = vec![0f32; half * 4 * CHANNELS];
        rig.mixer.render(&mut rest);
        assert!(rest[half * CHANNELS..].iter().all(|s| *s == 0.0));
        assert!(!rig.shared.hazard_lit());
    }
    // It adds to the music, and stays audible when the radio is turned down.
    let peak = |volume| {
        let mut rig = Rig::new();
        rig.shared.set_playing(false);
        rig.shared.set_hazard(true, volume);
        let mut out = vec![0f32; half * 2 * CHANNELS];
        rig.mixer.render(&mut out);
        out.iter().fold(0f32, |m, s| m.max(s.abs()))
    };
    assert!(peak(62) > peak(40) && peak(40) > peak(0) && peak(0) > 0.01);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.wav");
    wav(&path, 48_000, 2, &to_i16(&sine(300.0, 48_000, 2.0, 0.2)));
    let mix = |on| {
        let mut rig = Rig::new();
        rig.shared.set_hazard(on, 40);
        rig.feeder.play(&path, Duration::ZERO).unwrap();
        rig.render(48_000)
    };
    let (alone, both) = (mix(false), mix(true));
    let added = alone.iter().zip(&both).map(|(a, b)| (b - a).abs()).fold(0f32, f32::max);
    assert!((added - peak(40)).abs() < 0.001, "{added}");
}
