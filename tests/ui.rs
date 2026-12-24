use onedin::core::{Button, Display, Input, Radio, Saved, Source};
use onedin::state::Model;
use onedin::ui::{
    Chrome, DOTS, Dial, Meter, Picture, Pose, Press, Silver, Step, blue_button, chrome_button, fit, key_button,
    meter_commands, name_button, philips_button, silver_button, sony_button, steps, text_commands, wide_text_commands,
};
use std::time::Duration;

#[test]
fn presses_and_holds() {
    let mut p = Press::default();
    p.down(Button::Next);
    assert_eq!(p.up(), Some(Input::Press(Button::Next)));
    p.down(Button::Next);
    assert_eq!(p.held(false, false), Some(Input::Hold(Button::Next)));
    assert_eq!(p.up(), Some(Input::HoldEnd(Button::Next)));
    p.down(Button::Num(4));
    assert_eq!(p.held(false, false), None);
    assert_eq!(p.up(), Some(Input::Press(Button::Num(4))), "a slow press still counts");
    p.down(Button::Num(4));
    assert_eq!(p.held(true, false), Some(Input::Hold(Button::Num(4))));
    assert_eq!((p.up(), p.up()), (Some(Input::HoldEnd(Button::Num(4))), None));
}

#[test]
fn dial_turns_and_clicks() {
    let at = |deg: f32| (60.0 * deg.to_radians().cos(), 60.0 * deg.to_radians().sin());
    let mut d = Dial::default();
    d.down(60.0, 0.0);
    assert_eq!(d.moved(60.5, 1.0), 0);
    assert!(d.up(), "hardly moved: a click");
    d.down(60.0, 0.0);
    let steps: i32 = (1..=181).map(|a| at(a as f32)).map(|(x, y)| d.moved(x, y)).sum();
    assert_eq!(steps, 36, "clockwise, across the seam");
    let back: i32 = (0..=90).map(|a| at(181.0 - a as f32)).map(|(x, y)| d.moved(x, y)).sum();
    assert!((-18..=-17).contains(&back), "{back}");
    assert!(!d.up());
    assert_eq!(d.angle(), (steps + back) as f32 * 5.0);
}

#[test]
fn lcd_shapes() {
    let count = |s: &str| s.matches('Z').count();
    let (blank, all) = text_commands("");
    assert_eq!(count(&blank), 0);
    let (lit, unlit) = text_commands("8A-");
    assert_eq!(count(&lit) + count(&unlit), count(&all));
    assert!(count(&lit) > 20);
    // Everything the display can say has a shape.
    for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+-:'/&()!?,.".chars() {
        assert!(count(&text_commands(&c.to_string()).0) > 0, "{c}");
    }
    assert_eq!(
        (count(&meter_commands(0.0).0), count(&meter_commands(1.0).0), count(&meter_commands(9.0).0)),
        (0, 84, 84)
    );
}

#[test]
fn meter_jumps_up_and_falls_slowly() {
    let mut m = Meter::default();
    assert_eq!(m.update(1.0, 0.03), 1.0);
    let later = m.update(0.0, 0.1);
    assert!((0.7..0.95).contains(&later), "{later}");
    assert_eq!(m.update(0.0, 5.0), 0.0);
    assert!((m.update(0.1, 0.03) - 0.5).abs() < 0.01);
}

#[test]
fn every_key_has_a_button() {
    for n in ["src", "phone", "band", "eject", "search", "disp", "back", "prev", "next", "n1", "n6"] {
        assert!(name_button(n).is_some(), "{n}");
    }
    assert_eq!(
        (key_button("4"), key_button("S"), key_button("7"), key_button("")),
        (Some(Button::Num(4)), Some(Button::Src), None, None)
    );
}

#[test]
fn losing_the_keyboard_ends_a_hold_but_presses_nothing() {
    let mut p = Press::default();
    p.down(Button::Next);
    assert_eq!(p.cancel(), None);
    p.down(Button::Next);
    p.held(false, false);
    assert_eq!((p.cancel(), p.up()), (Some(Input::HoldEnd(Button::Next)), None));
}

#[test]
fn any_edge_can_resize() {
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1.0, "{a} {b}");
    near(fit((1000.0, 308.0), (1200.0, 308.0), 1400.0 / 431.0), 1200.0);
    near(fit((1000.0, 308.0), (1000.0, 400.0), 1400.0 / 431.0), 1299.0);
    near(fit((1000.0, 308.0), (800.0, 308.0), 1400.0 / 431.0), 800.0);
    near(fit((1000.0, 308.0), (1000.0, 308.0), 1400.0 / 431.0), 1000.0);
}

#[test]
fn swapping_faces_ends_with_the_wanted_one() {
    let kinds = |a, b| steps(a, b).into_iter().map(|(_, s)| s).collect::<Vec<_>>();
    assert!(steps(Model::Deh09bt, Model::Deh09bt).is_empty());
    let on = kinds(Model::None, Model::Deh09bt);
    assert_eq!(on[0], Step::Take(Model::Deh09bt, Pose::Away));
    assert_eq!(on[on.len() - 2..], [Step::Click(Model::Deh09bt), Step::Clear]);
    assert!(!on.contains(&Step::Release));
    let off = kinds(Model::Deh09bt, Model::None);
    assert_eq!((off[0], off[1]), (Step::Release, Step::Take(Model::Deh09bt, Pose::Seated)));
    assert_eq!(off.last(), Some(&Step::Clear));
    let total: Duration = steps(Model::None, Model::Deh09bt).iter().map(|(d, _)| *d).sum();
    assert!((1.0..2.5).contains(&total.as_secs_f32()), "{total:?}");
}

#[test]
fn no_step_starts_before_the_last_movement_ends() {
    for (a, b) in [(Model::None, Model::Deh09bt), (Model::Deh09bt, Model::None)] {
        let list = steps(a, b);
        for pair in list.windows(2) {
            if let Step::Move(_, time) = pair[0].1 {
                assert!(pair[1].0 >= time, "{pair:?}");
            }
        }
    }
}

#[test]
fn blue_keys() {
    for n in ["pause", "up", "down", "left", "right", "enter", "audio", "eq", "eqex", "func", "clock", "k1", "k6"] {
        assert!(name_button(n).is_some(), "{n}");
    }
    let blue = |text| key_button(text).and_then(blue_button);
    assert_eq!((blue("3"), blue("f"), blue("b")), (Some(Button::Key(3)), Some(Button::Enter), None));
    let mut p = Press::default();
    p.down(Button::Right);
    assert_eq!(p.held(false, false), Some(Input::Hold(Button::Right)));
}

#[test]
fn one_faceplate_leaves_before_the_other_comes() {
    let list: Vec<_> = steps(Model::Deh09bt, Model::DehP7600mp).into_iter().map(|(_, s)| s).collect();
    let at = |step| list.iter().position(|s| *s == step).unwrap();
    assert!(at(Step::Clear) < at(Step::Take(Model::DehP7600mp, Pose::Away)));
    assert_eq!(list[list.len() - 2..], [Step::Click(Model::DehP7600mp), Step::Clear]);
}

#[test]
fn only_the_red_band_key_closes_the_app() {
    let mut p = Press::default();
    p.down(Button::Band);
    assert_eq!(p.held(false, true), None);
    assert_eq!(p.up(), Some(Input::Press(Button::Band)), "a slow press still counts");
    p.down(Button::Band);
    assert_eq!(p.held(false, false), Some(Input::Hold(Button::Band)));
}

#[test]
fn silver_keys_do_what_is_printed_on_them() {
    let keys = |presets| [1, 2, 3, 4, 5, 6].map(|n| silver_button(Button::Num(n), presets));
    let n = Button::Num;
    assert_eq!(keys(false), [n(1), n(2), Button::Pause, n(5), n(3), n(6)], "4 shuffles");
    assert_eq!(keys(true), [1, 2, 3, 4, 5, 6].map(n), "playlists");
    assert_eq!(silver_button(Button::Src, false), Button::Src);
}

fn shown(line: &str) -> Display {
    Display { line: line.into(), volume: 31, ..Radio::new(Saved::default()).display() }
}

fn draw(silver: &mut Silver, display: &Display, level: f32) -> Option<Picture> {
    silver.picture(display, [level; 2], [level; 8], Duration::from_millis(33))
}

#[test]
fn silver_display() {
    let count = |s: &str| s.matches('Z').count();
    let mut s = Silver::new(0);
    let full = draw(&mut s, &shown("CD 01"), 1.0).unwrap();
    assert_eq!(count(&full.bars), 8 * 10 * 3, "every bar is full");
    assert!(count(&full.text) > 10);
    assert_eq!(draw(&mut s, &shown("CD 01"), 1.0), None, "nothing changed");
    let later = s.picture(&shown("CD 01"), [0.0; 2], [0.0; 8], Duration::from_secs(5)).unwrap();
    assert_eq!((count(&later.bars), later.text), (0, full.text));
    assert!(!later.white.is_empty(), "the gauge shows the volume");
    let off = draw(&mut s, &Display { on: false, ..shown("CD 01") }, 1.0).unwrap();
    assert_eq!(off, Picture::default());
}

#[test]
fn silver_patterns() {
    let bars = |pattern| {
        let mut s = Silver::new(pattern);
        draw(&mut s, &shown("X"), 1.0).unwrap().bars.matches('Z').count() / 24
    };
    assert_eq!([0, 1, 2, 3, 4, 5].map(bars), [10, 10, 1, 10, 10, 0]);
    let mut s = Silver::new(0);
    s.step(-1);
    assert_eq!(s.pattern(), Silver::PATTERNS - 1);
    s.step(1);
    assert_eq!(s.pattern(), 0);
    assert_eq!(Silver::new(200).pattern(), 200 % Silver::PATTERNS, "a damaged setting still works");
}

#[test]
fn chrome_keys_and_pictures() {
    for n in ["menu", "mute", "brighter", "dimmer", "up", "down", "left", "right", "pause", "eqex", "src", "eject"] {
        assert!(name_button(n).is_some(), "{n}");
    }
    let key = |text| key_button(text).map(chrome_button);
    assert_eq!((key("m"), key("2"), key("s")), (Some(Button::Mute), Some(Button::Num(2)), Some(Button::Src)));
    assert_eq!(chrome_button(Button::Dial), Button::Menu);

    let mut radio = Radio::new(Saved::default());
    radio.start();
    let (mut chrome, ms) = (Chrome::new(0), Duration::from_millis);
    let mut seen = vec![];
    for scene in 0..Chrome::SCENES {
        assert_eq!(chrome.scene(), scene);
        let dots = chrome.dots(&radio.display(), ms(50));
        assert_eq!(dots.len(), DOTS.0 * DOTS.1);
        assert!(!seen.contains(&dots), "scene {scene} is like another");
        seen.push(dots);
        chrome.step(1);
    }
    assert_eq!(chrome.scene(), 0);
    chrome.step(-2);
    let still = chrome.dots(&radio.display(), ms(50));
    chrome.hear([1.0; 8], ms(33));
    assert_ne!(chrome.dots(&radio.display(), ms(0)), still, "the spectrum moves");
    radio.handle(Input::Power);
    assert!(chrome.dots(&radio.display(), ms(50)).iter().all(|d| *d == 0), "dark when off");
}

#[test]
fn cassette_keys() {
    assert_eq!(philips_button(Button::Eject), Button::Tape);
    assert_eq!(philips_button(Button::Prev), Button::Left);
    assert_eq!(philips_button(Button::Dial), Button::Enter);
    let bands = ["usb", "spotify", "cd"].map(name_button);
    assert_eq!(bands, [Source::Usb, Source::Spotify, Source::Cd].map(|s| Some(Button::Go(s))));
}

#[test]
fn sony_keys_do_what_is_printed_on_them() {
    let keys = |presets| [1, 2, 3, 4, 5, 6].map(|n| sony_button(Button::Num(n), presets));
    assert_eq!(keys(false)[2..], [Button::Num(6), Button::Num(5), Button::Num(3), Button::Pause]);
    assert_eq!(keys(true), [1, 2, 3, 4, 5, 6].map(Button::Num));
}

#[test]
fn the_sony_has_the_same_segments_further_apart() {
    let ((lit, unlit), (wide_lit, wide_unlit)) = (text_commands("8A-"), wide_text_commands("8A-"));
    let count = |s: &str| s.matches('M').count();
    assert_eq!((count(&lit), count(&unlit)), (count(&wide_lit), count(&wide_unlit)));
    let right = |s: &str| {
        let numbers = s.split(|c: char| c.is_ascii_uppercase()).filter_map(|p| p.split_once(' '));
        numbers.map(|(x, _)| x.parse::<f32>().unwrap()).fold(0.0, f32::max)
    };
    // The last character ends inside the window.
    assert!((1240.0..1330.0).contains(&right(&wide_unlit)), "{}", right(&wide_unlit));
}
