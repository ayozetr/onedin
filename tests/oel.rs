use onedin::oel::{Clip, HEIGHT, Scene, WIDTH, clips, draw, enlarge, marquee_time};
use onedin::state::Layout;
use std::collections::HashSet;
use std::time::Duration;

fn scene(clip: Option<&Clip>, layout: Layout) -> Scene<'_> {
    Scene {
        clip,
        clip_age: Duration::ZERO,
        layout,
        line: "ZION Y LENNOX - YO VOY",
        line_age: Duration::from_secs(60),
        busy: false,
        source: "USB",
        title: "YO VOY",
        artist: "ZION Y LENNOX",
        number: Some(12),
        elapsed: Duration::from_secs(80),
        length: Duration::from_secs(200),
        levels: [0.0; 2],
    }
}

#[test]
fn every_clip_opens_and_fits_every_layout() {
    let list = clips();
    assert_eq!((list.len(), list[0].0, list[9].0), (83, "movie1", "movie10_f"));
    let names: HashSet<_> = list.iter().map(|(n, _)| n).collect();
    assert_eq!(names.len(), 83);
    for (name, file) in list {
        let clip = Clip::decode(file).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(clip.frames.iter().all(|f| f.len() == clip.width * clip.height), "{name}");
        assert_eq!(clip.meter, name.contains("meter"), "{name}");
        let count = match name {
            n if n.contains("still") => 1..=1,
            _ => 20..=200,
        };
        assert!(count.contains(&clip.frames.len()), "{name}: {}", clip.frames.len());
        for layout in [Layout::Original, Layout::Wide, Layout::Full] {
            let canvas =
                draw(&Scene { clip_age: Duration::from_millis(600), levels: [0.9; 2], ..scene(Some(&clip), layout) });
            assert_eq!(canvas.len(), WIDTH * HEIGHT);
            let clip_side = canvas.chunks(WIDTH).take(46).flat_map(|r| &r[..180]);
            assert!(clip_side.filter(|c| **c != [0; 3]).count() > 100, "{name} shows");
        }
    }
}

#[test]
fn damaged_clips_are_refused() {
    let file = clips()[0].1;
    for bad in [&b""[..], b"zLKD", &file[..19], &file[..file.len() / 2], &file[1..]] {
        assert!(Clip::decode(bad).is_err());
    }
}

#[test]
fn films_run_and_meters_follow_the_music() {
    let of = |name: &str| Clip::decode(clips().iter().find(|(n, _)| *n == name).unwrap().1).unwrap();
    let film = of("movie1");
    let at = |ms| draw(&Scene { clip_age: Duration::from_millis(ms), ..scene(Some(&film), Layout::Full) });
    assert_ne!(at(0), at(600));
    assert_eq!(at(0), at(3600), "60 frames of 60 ms");
    let meter = of("alt_meter_li04");
    let lit = |levels| {
        let canvas = draw(&Scene { levels, ..scene(Some(&meter), Layout::Full) });
        let side = |from: usize| {
            canvas.chunks(WIDTH).flat_map(|r| &r[from..from + WIDTH / 2]).filter(|c| **c != [0; 3]).count()
        };
        (side(0), side(WIDTH / 2))
    };
    let (quiet, left, both) = (lit([0.0; 2]), lit([1.0, 0.0]), lit([1.0; 2]));
    assert!(left.0 > quiet.0 + 500 && left.1 == quiet.1 && both.1 > quiet.1 + 500, "{quiet:?} {left:?} {both:?}");
}

#[test]
fn the_line_is_seen_whole() {
    let s = scene(None, Layout::Wide);
    let views: HashSet<_> = (0..100).map(|i| draw(&Scene { line_age: Duration::from_millis(i * 100), ..s })).collect();
    assert!(views.len() > 50, "it moves");
    let short = Scene { line: "USB", ..s };
    assert_eq!(draw(&Scene { line_age: Duration::ZERO, ..short }), draw(&short), "a short one rests");
    assert!(marquee_time(s.line, WIDTH, 2) > marquee_time("USB", WIDTH, 2));
    // Over a clip, only an answer to a key covers the picture.
    let film = Clip::decode(clips()[0].1).unwrap();
    let s = scene(Some(&film), Layout::Full);
    assert_ne!(draw(&Scene { busy: true, ..s }), draw(&s));
}

#[test]
fn text_layout_shows_progress() {
    let bar = |secs| {
        let s = Scene { elapsed: Duration::from_secs(secs), ..scene(None, Layout::Text) };
        let canvas = draw(&s);
        let row = canvas[61 * WIDTH..62 * WIDTH].to_vec();
        row.iter().filter(|c| **c == row[0]).count()
    };
    assert_eq!((bar(100), bar(500)), (128, 256), "past the end it stays full");
}

#[test]
fn dots_grow_with_a_mesh() {
    let canvas = vec![[90, 90, 90]; WIDTH * HEIGHT];
    for (size, dark) in [(1, 0), (2, 0), (3, 5)] {
        let mut out = vec![[0; 3]; WIDTH * HEIGHT * size * size];
        enlarge(&canvas, size, |at, c| out[at] = c);
        assert_eq!(out.iter().filter(|c| c[0] == 30).count(), dark * WIDTH * HEIGHT, "{size}");
        assert!(out.iter().all(|c| c[0] > 0));
    }
}
