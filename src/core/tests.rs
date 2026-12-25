use super::Button::*;
use super::Input::{Clock, Entries, Hold, HoldEnd, Press, Tick, Turn};
use super::Repeat;
use super::*;
use std::path::PathBuf;
use std::time::Duration;

const S: Source = Source::Spotify;
const U: Source = Source::Usb;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
fn track() -> Track {
    Track { title: "Rakata".into(), artist: "Wisin".into(), album: "Pa'l Mundo".into(), ..Track::default() }
}
fn radio(source: Source) -> Radio {
    let mut r = Radio::new(Saved { source, ..Saved::default() });
    r.start();
    r.handle(Input::Player(source, PlayerEvent::Track(track())));
    r.handle(Press(Disp)); // the title alone, which fits
    r.handle(Tick(ms(2100)));
    r
}
fn event(r: &mut Radio, s: Source, e: PlayerEvent) {
    assert_eq!(r.handle(Input::Player(s, e)), vec![], "player events never cause commands");
}
fn text(r: &Radio) -> String {
    r.display().text
}

#[test]
fn src_cycles() {
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Src)), vec![Command::Deactivate(U), Command::Activate(S)]);
    assert_eq!(text(&r), "SPOTIFY");
    assert_eq!(r.handle(Press(Src))[..2], [Command::Deactivate(S), Command::Activate(U)]);
    assert_eq!(text(&r), "USB");
}

#[test]
fn starting_on_usb_restores_sound_settings() {
    let eq = Eq3 { bass: 2, mid: 0, treble: -1 };
    let mut r = Radio::new(Saved { volume: 11, eq, shuffle: true, repeat: Repeat::One, ..Saved::default() });
    let c = r.start();
    assert_eq!(c[0], Command::Activate(U));
    for want in [Command::SetVolume(11), Command::SetEq(eq), Command::SetShuffle(true), Command::SetRepeat(Repeat::One)]
    {
        assert!(c.contains(&want), "{want:?}");
    }
    let mut r = Radio::new(Saved { source: S, ..Saved::default() });
    assert_eq!(r.start(), vec![Command::Activate(S)], "Spotify keeps its own settings");
    let mut r = Radio::new(Saved { power: false, ..Saved::default() });
    assert_eq!(r.start(), vec![]);
}

#[test]
fn src_hold_powers_off() {
    for s in [U, S] {
        let mut r = radio(s);
        assert_eq!(r.handle(Hold(Src)), vec![Command::Deactivate(s)]);
        assert!(!r.display().on);
        assert_eq!(text(&r), "");
        for i in [Press(Dial), Press(Num(4)), Press(Next), Hold(Next), Turn(3), Press(Eject), Tick(ms(500))] {
            assert_eq!(r.handle(i), vec![]);
        }
        assert!(!r.saved().power);
        assert_eq!(r.handle(Press(Src))[0], Command::Activate(s), "same source as before");
        assert!(r.display().on);
    }
}

#[test]
fn power_key() {
    let mut r = radio(U);
    assert_eq!(r.handle(Input::Power), vec![Command::Deactivate(U)]);
    assert!(!r.display().on);
    assert_eq!(r.handle(Input::Power)[0], Command::Activate(U));
}

#[test]
fn band_hold_quits() {
    let mut r = radio(U);
    assert_eq!(r.handle(Hold(Band)), vec![Command::Quit]);
    r.handle(Hold(Src));
    assert_eq!(r.handle(Hold(Band)), vec![Command::Quit]);
    assert!(!r.saved().power);
}

#[test]
fn dial_volume() {
    let mut r = radio(U);
    assert_eq!(r.handle(Turn(-9)), vec![Command::SetVolume(31)]);
    assert_eq!(text(&r), "VOL 31");
    r.handle(Tick(ms(1900)));
    assert_eq!(text(&r), "VOL 31");
    r.handle(Tick(ms(200)));
    assert_eq!(text(&r), "RAKATA");
    assert_eq!(r.handle(Turn(500)), vec![Command::SetVolume(62)]);
    assert_eq!(r.handle(Turn(1)), vec![], "already at the top");
    assert_eq!(r.handle(Turn(-500)), vec![Command::SetVolume(0)]);
    assert_eq!(r.saved().volume, 0);
}

#[test]
fn spotify_volume_is_followed() {
    let mut r = radio(S);
    event(&mut r, S, PlayerEvent::Volume(20));
    assert_eq!(r.handle(Turn(1)), vec![Command::SetVolume(21)]);
    assert_eq!(r.saved().volume, 40, "USB volume is separate");
}

#[test]
fn num_functions() {
    for s in [U, S] {
        let mut r = radio(s);
        assert_eq!(r.handle(Press(Num(3))), vec![Command::Restart]);
        assert_eq!(r.handle(Press(Num(4))), vec![Command::PlayPause]);
        event(&mut r, s, PlayerEvent::Modes { shuffle: false, repeat: Repeat::Off });
        assert_eq!(r.handle(Press(Num(5))), vec![Command::SetShuffle(true)]);
        assert_eq!(r.handle(Press(Num(5))), vec![Command::SetShuffle(false)]);
        for want in [Repeat::All, Repeat::One, Repeat::Off] {
            assert_eq!(r.handle(Press(Num(6))), vec![Command::SetRepeat(want)]);
            assert_eq!(r.display().repeat, want);
        }
        assert_eq!(r.handle(Press(Next)), vec![Command::Next]);
        assert_eq!(r.handle(Press(Prev)), vec![Command::Prev]);
    }
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Num(1))), vec![Command::FolderStep(-1)]);
    assert_eq!(r.handle(Press(Num(2))), vec![Command::FolderStep(1)]);
}

#[test]
fn folder_step_and_search_need_usb() {
    for b in [Num(1), Num(2), Search] {
        let mut r = radio(S);
        assert_eq!(r.handle(Press(b)), vec![]);
        assert_eq!(text(&r), "NOT AVAIL");
    }
}

#[test]
fn band_switches_spotify_presets() {
    let mut r = radio(S);
    assert_eq!(r.handle(Hold(Num(2))), vec![], "holds do nothing in function mode");
    assert_eq!(r.handle(Press(Band)), vec![]);
    assert_eq!(text(&r), "PRESETS");
    assert_eq!(r.handle(Press(Num(2))), vec![Command::PlayPreset(2)]);
    assert_eq!(r.handle(Hold(Num(2))), vec![Command::StorePreset(2)]);
    event(&mut r, S, PlayerEvent::Stored(2));
    assert_eq!(text(&r), "STORED 2");
    r.handle(Press(Band));
    assert_eq!(r.handle(Press(Num(4))), vec![Command::PlayPause]);
}

#[test]
fn hold_seeks() {
    let mut r = radio(U);
    assert_eq!(r.handle(Hold(Next)), vec![]);
    assert_eq!(r.handle(Tick(ms(100))), vec![]);
    assert_eq!(r.handle(Tick(ms(150))), vec![Command::Seek(5)]);
    assert_eq!(r.handle(Tick(ms(500))), vec![Command::Seek(5), Command::Seek(5)]);
    assert_eq!(r.handle(HoldEnd(Next)), vec![]);
    assert_eq!(r.handle(Tick(ms(500))), vec![]);
    r.handle(Hold(Prev));
    assert_eq!(r.handle(Tick(ms(250))), vec![Command::Seek(-5)]);
}

#[test]
fn disp_cycles() {
    let mut r = radio(U);
    event(&mut r, U, PlayerEvent::Position(Duration::from_secs(187)));
    r.handle(Clock { hour: 9, minute: 5 });
    let mut seen = vec![text(&r)];
    for _ in 0..6 {
        r.handle(Press(Disp));
        seen.push(text(&r));
    }
    assert_eq!(seen, ["RAKATA", "WISIN", "PA'L MUNDO", "03:07", "09:05", "WISIN - RAKA", "RAKATA"]);
    event(&mut r, U, PlayerEvent::Track(Track { artist: " ".into(), album: String::new(), ..track() }));
    r.handle(Press(Disp));
    assert_eq!(text(&r), "00:00", "empty fields are skipped and position restarts");
}

#[test]
fn starts_with_artist_and_title_scrolling() {
    let mut r = Radio::new(Saved::default());
    r.start();
    event(&mut r, U, PlayerEvent::Track(track()));
    r.handle(Tick(ms(2100)));
    assert_eq!(text(&r), "WISIN - RAKA");
    r.handle(Tick(ms(1500 + 2 * 300)));
    assert_ne!(text(&r), "WISIN - RAKA", "it moves on");
    event(&mut r, U, PlayerEvent::Track(Track { title: "Advert".into(), ..Track::default() }));
    assert_eq!(text(&r), "ADVERT", "no dash without an artist");
}

#[test]
fn missing_field_falls_back_to_title() {
    let mut r = radio(S);
    r.handle(Press(Disp));
    assert_eq!(text(&r), "WISIN");
    event(&mut r, S, PlayerEvent::Track(Track { title: "Advert".into(), ..Track::default() }));
    assert_eq!(text(&r), "ADVERT", "never the previous artist");
    event(&mut r, S, PlayerEvent::Track(Track::default()));
    assert_eq!(text(&r), "SPOTIFY");
}

#[test]
fn menu_eq() {
    let mut r = radio(U);
    r.handle(Press(Dial));
    assert_eq!(text(&r), "EQ");
    r.handle(Turn(1));
    assert_eq!(text(&r), "BASS");
    assert_eq!(r.handle(Press(Dial)), vec![]);
    assert_eq!(text(&r), "BASS 0");
    let want = Eq3 { bass: 3, mid: 0, treble: 0 };
    assert_eq!(r.handle(Turn(3)), vec![Command::SetEq(want)]);
    assert_eq!(text(&r), "BASS +3");
    r.handle(Turn(50));
    assert_eq!(text(&r), "BASS +6");
    r.handle(Turn(-3));
    r.handle(Press(Dial));
    assert_eq!(text(&r), "BASS");
    r.handle(Press(Back));
    assert_eq!(text(&r), "RAKATA");
    assert_eq!(r.saved().eq, want);
}

#[test]
fn menu_presets_folder_and_timeout() {
    let mut r = radio(U);
    r.handle(Press(Dial));
    r.handle(Press(Dial));
    assert_eq!(text(&r), "FLAT");
    assert!(matches!(r.handle(Turn(1))[..], [Command::SetEq(e)] if e != Eq3::default()));
    r.handle(Press(Back));
    r.handle(Turn(4));
    assert_eq!(text(&r), "FOLDER");
    assert_eq!(r.handle(Press(Dial)), vec![Command::PickFolder]);
    assert_eq!(text(&r), "RAKATA", "the menu closes");
    r.handle(Press(Dial));
    r.handle(Tick(Duration::from_secs(16)));
    assert_eq!(text(&r), "RAKATA", "the menu times out");
}

#[test]
fn eq_is_not_available_in_spotify() {
    let mut r = radio(S);
    r.handle(Press(Dial));
    r.handle(Turn(1));
    assert_eq!(r.handle(Press(Dial)), vec![]);
    assert_eq!(text(&r), "NOT AVAIL");
}

#[test]
fn browse_song() {
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Search)), vec![Command::Browse(None)]);
    let e = |l: &str, id| Entry { label: l.into(), id };
    r.handle(Entries(vec![e("Folders", EntryId::Folders), e("Songs", EntryId::Songs)]));
    assert_eq!(text(&r), "FOLDERS");
    assert_eq!(r.handle(Turn(1)), vec![], "turning moves, it does not change volume");
    assert_eq!(text(&r), "SONGS");
    assert_eq!(r.handle(Press(Dial)), vec![Command::Browse(Some(EntryId::Songs))]);
    let p = PathBuf::from("/m/a.mp3");
    r.handle(Entries(vec![e("Niño", EntryId::Track(p.clone()))]));
    assert_eq!(text(&r), "NINO");
    assert_eq!(r.handle(Press(Back)), vec![Command::Browse(None)]);
    r.handle(Entries(vec![e("Songs", EntryId::Songs)]));
    r.handle(Press(Dial));
    r.handle(Entries(vec![e("Niño", EntryId::Track(p.clone()))]));
    assert_eq!(r.handle(Press(Dial)), vec![Command::Open(EntryId::Track(p))]);
    assert_eq!(text(&r), "RAKATA");
}

#[test]
fn browse_empty_and_leave() {
    let mut r = radio(U);
    r.handle(Press(Search));
    r.handle(Entries(vec![]));
    assert_eq!(text(&r), "EMPTY");
    assert_eq!(r.handle(Press(Dial)), vec![]);
    assert_eq!(r.handle(Turn(1)), vec![]);
    assert_eq!(r.handle(Press(Back)), vec![]);
    assert_eq!(text(&r), "RAKATA");
    r.handle(Entries(vec![]));
    assert_eq!(text(&r), "RAKATA", "a late answer does not reopen browsing");
}

#[test]
fn phone_eject_dimmer() {
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Eject)), vec![Command::PickFolder]);
    assert_eq!(r.handle(Press(Phone)), vec![]);
    assert_eq!(text(&r), "NOT AVAIL");
    let seen: Vec<u8> = (0..3)
        .map(|_| {
            r.handle(Hold(Back));
            r.display().brightness
        })
        .collect();
    assert_eq!(seen, [2, 1, 3]);
}

#[test]
fn messages() {
    let mut r = radio(U);
    event(&mut r, U, PlayerEvent::Skipped);
    assert_eq!(text(&r), "SKIPPED");
    r.handle(Tick(ms(2100)));
    assert_eq!(text(&r), "RAKATA");
    event(&mut r, U, PlayerEvent::NoFiles);
    r.handle(Tick(Duration::from_secs(60)));
    assert_eq!(text(&r), "NO FILES", "stays");
    event(&mut r, U, PlayerEvent::Track(track()));
    assert_eq!(text(&r), "RAKATA");
}

#[test]
fn inactive_source_does_not_touch_the_display() {
    let mut r = radio(U);
    event(&mut r, S, PlayerEvent::Track(Track { title: "Other".into(), ..Track::default() }));
    event(&mut r, S, PlayerEvent::Playing(true));
    event(&mut r, S, PlayerEvent::NoSpotify);
    assert_eq!(text(&r), "RAKATA");
    assert!(!r.display().playing);
}

#[test]
fn saved_out_of_range_is_clamped() {
    let r =
        Radio::new(Saved { volume: 200, brightness: 0, eq: Eq3 { bass: 90, mid: -90, treble: 0 }, ..Saved::default() });
    let s = r.saved();
    assert_eq!((s.volume, s.brightness, s.eq), (62, 1, Eq3 { bass: 6, mid: -6, treble: 0 }));
}

#[test]
fn lcd_text_transliterates() {
    assert_eq!(lcd_text("Héctor el Father"), "HECTOR EL FATHER");
    assert_eq!(lcd_text("Niño"), "NINO");
    assert_eq!(lcd_text("Привет"), "PRIVET");
    assert_eq!(lcd_text(" a\n\tb  c "), "A B C");
}

#[test]
fn scroll_wraps() {
    assert_eq!(scroll("TWELVE CHARS", 12, Duration::from_secs(99)), "TWELVE CHARS");
    let s = "HECTOR EL FATHER";
    assert_eq!(scroll(s, 12, ms(1700)), "HECTOR EL FA");
    assert_eq!(scroll(s, 12, ms(1800)), "ECTOR EL FAT");
    assert_eq!(scroll(s, 12, ms(1500 + 300 * 16)), "   HECTOR EL");
    assert_eq!(scroll(s, 12, ms(1500 + 300 * 19)), "HECTOR EL FA");
}

#[test]
fn without_its_face_the_radio_is_dead() {
    let mut r = radio(U);
    assert_eq!(r.handle(Input::Face(None)), vec![Command::Deactivate(U)]);
    assert!(!r.display().on);
    assert_eq!(r.handle(Input::Face(None)), vec![]);
    for input in [Press(Src), Press(Next), Hold(Band), Hold(Src), Turn(3), Input::Power, Tick(ms(500))] {
        assert_eq!(r.handle(input.clone()), vec![], "{input:?}");
    }
    assert!(!r.display().on);
    assert_eq!(r.handle(Input::Face(Some("PIONEER")))[0], Command::Activate(U));
    assert_eq!((r.display().on, text(&r).as_str()), (true, "PIONEER"));
    r.handle(Tick(ms(2100)));
    assert_eq!(text(&r), "RAKATA");
    assert_eq!(r.handle(Input::Face(Some("PIONEER"))), vec![], "already there");
}

#[test]
fn a_face_put_back_turns_on_even_if_it_was_off() {
    let mut r = radio(S);
    r.handle(Hold(Src));
    assert_eq!(r.handle(Input::Face(None)), vec![]);
    assert_eq!(r.handle(Input::Face(Some("PIONEER"))), vec![Command::Activate(S)]);
}

#[test]
fn blue_four_way_knob_and_menu() {
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Right)), vec![Command::Next]);
    assert_eq!(r.handle(Press(Left)), vec![Command::Prev]);
    assert_eq!(r.handle(Press(Up)), vec![Command::FolderStep(1)]);
    assert_eq!(r.handle(Press(Pause)), vec![Command::PlayPause]);
    r.handle(Hold(Right));
    assert_eq!(r.handle(Tick(ms(250))), vec![Command::Seek(5)]);
    r.handle(HoldEnd(Right));
    assert_eq!(r.handle(Press(Enter)), vec![Command::Browse(None)]);
    let entry = |n: &str| Entry { label: n.into(), id: EntryId::Album(n.into(), String::new()) };
    r.handle(Entries(vec![entry("a"), entry("b")]));
    r.handle(Press(Down));
    assert_eq!((r.display().line.as_str(), r.display().busy), ("B", true));
    assert_eq!(r.handle(Press(Right)), vec![Command::Browse(Some(EntryId::Album("b".into(), String::new())))]);
    assert_eq!(r.handle(Press(Left)), vec![Command::Browse(None)]);
    assert_eq!(r.handle(Press(Back)), vec![]);
    assert!(!r.display().busy);
    r.handle(Hold(Enter));
    assert_eq!(text(&r), "EQ");
}

#[test]
fn blue_sound_keys() {
    let mut r = radio(U);
    r.handle(Press(Audio));
    assert_eq!(text(&r), "BASS 0");
    assert_eq!(r.handle(Press(Up)), vec![Command::SetEq(Eq3 { bass: 1, mid: 0, treble: 0 })]);
    r.handle(Press(Audio));
    assert_eq!(text(&r), "MID 0");
    assert_eq!(r.handle(Press(SuperBass)), vec![Command::SetEq(Eq3 { bass: 6, mid: 0, treble: 0 })]);
    assert_eq!(r.handle(Press(SuperBass)), vec![Command::SetEq(Eq3::default())]);
    r.handle(Press(Eq));
    assert_eq!(text(&r), "POWERFUL");
    assert_eq!(r.handle(Press(Func)), vec![Command::SetShuffle(true)]);
    assert_eq!(r.handle(Hold(Func)), vec![Command::SetRepeat(Repeat::One)]);
    r.handle(Clock { hour: 9, minute: 5 });
    r.handle(Press(Button::Clock));
    assert_eq!(text(&r), "09:05");
    let mut r = radio(S);
    for b in [Audio, Eq, SuperBass, Up] {
        assert_eq!(r.handle(Press(b)), vec![]);
        assert_eq!(text(&r), "NOT AVAIL");
    }
}

#[test]
fn blue_number_keys_are_playlists_on_spotify() {
    let mut r = radio(S);
    assert_eq!(r.handle(Press(Key(2))), vec![Command::PlayPreset(2)]);
    assert_eq!(r.handle(Hold(Key(2))), vec![Command::StorePreset(2)]);
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Key(2))), vec![Command::FolderStep(1)]);
    assert_eq!(r.handle(Hold(Key(4))), vec![Command::PlayPause], "a slow press still counts");
}

const DISC: Drive = Drive::Disc { playable: true, audio: true, inserted: true };

fn to_cd(c: &[Command]) -> bool {
    c.contains(&Command::Activate(Source::Cd))
}

#[test]
fn src_visits_the_disc_only_if_there_is_a_drive() {
    let mut r = radio(U);
    r.handle(Input::Drive(Drive::Empty));
    assert!(to_cd(&r.handle(Press(Src))));
    assert_eq!(text(&r), "CD");
    r.handle(Tick(ms(2100)));
    assert_eq!(text(&r), "NO DISC");
    assert_eq!(r.handle(Press(Eject)), vec![Command::Eject], "opens the tray");
    assert!(r.handle(Press(Src)).contains(&Command::Activate(S)));
    assert!(r.handle(Press(Src)).contains(&Command::Activate(U)));
    assert_eq!(r.handle(Press(Eject)), vec![Command::PickFolder]);
    assert_eq!(r.handle(Press(Folder)), vec![Command::PickFolder]);
}

#[test]
fn a_disc_takes_over_and_gives_back() {
    for s in [U, S] {
        let mut r = radio(s);
        r.handle(Input::Drive(Drive::Loading));
        let c = r.handle(Input::Drive(DISC));
        assert_eq!(c[..2], [Command::Deactivate(s), Command::Activate(Source::Cd)]);
        assert_eq!(r.handle(Press(Eject)), vec![Command::Eject]);
        assert_eq!(r.handle(Input::Drive(Drive::Loading)), vec![]);
        let c = r.handle(Input::Drive(Drive::Open));
        assert_eq!(c[..2], [Command::Deactivate(Source::Cd), Command::Activate(s)]);
    }
}

#[test]
fn taking_out_a_disc_that_does_not_play_changes_nothing() {
    let mut r = radio(U);
    r.handle(Input::Drive(Drive::Disc { playable: true, audio: true, inserted: false }));
    assert_eq!(r.display().source, U);
    assert_eq!(r.handle(Input::Drive(Drive::Open)), vec![]);
    let film = Drive::Disc { playable: false, audio: false, inserted: true };
    assert_eq!(r.handle(Input::Drive(film)), vec![], "a film does not stop the music");
    assert_eq!(text(&r), "NO AUDIO");
}

#[test]
fn a_disc_turns_the_radio_on_but_waits_for_a_faceplate() {
    let mut r = radio(U);
    r.handle(Hold(Src));
    assert!(to_cd(&r.handle(Input::Drive(DISC))) && r.display().on);
    r.handle(Hold(Src));
    assert_eq!(r.handle(Press(Eject)), vec![Command::Eject], "also when off");
    let mut r = radio(U);
    r.handle(Input::Face(None));
    assert_eq!(r.handle(Input::Drive(DISC)), vec![]);
    assert!(to_cd(&r.handle(Input::Face(Some("PIONEER")))));
}

#[test]
fn an_audio_disc_has_no_folders_and_shares_the_volume() {
    let mut r = radio(U);
    r.handle(Turn(1));
    r.handle(Input::Drive(DISC));
    assert_eq!(r.handle(Press(Num(1))), vec![]);
    assert_eq!(text(&r), "NOT AVAIL");
    assert_eq!(r.handle(Turn(1)), vec![Command::SetVolume(42)]);
    assert_eq!(r.saved().volume, 42);
    r.handle(Input::Drive(Drive::Disc { playable: true, audio: false, inserted: true }));
    assert_eq!(r.handle(Press(Num(1))), vec![Command::FolderStep(-1)]);
}

#[test]
fn mute_and_back() {
    for s in [U, S] {
        let mut r = radio(s);
        event(&mut r, s, PlayerEvent::Volume(30));
        assert_eq!(r.handle(Press(Mute)), vec![Command::SetVolume(0)]);
        assert_eq!((text(&r).as_str(), r.display().volume), ("MUTE ON", 0));
        assert_ne!(r.saved().volume, 0, "it does not start in silence next time");
        assert_eq!(r.handle(Press(Mute)), vec![Command::SetVolume(30)]);
        assert_eq!(text(&r), "MUTE OFF");
        r.handle(Press(Mute));
        assert_eq!(r.handle(Turn(2)), vec![Command::SetVolume(32)], "turning it brings it back");
        assert_eq!(r.handle(Press(Mute)), vec![Command::SetVolume(0)]);
    }
    let mut r = Radio::new(Saved { volume: 0, ..Saved::default() });
    r.start();
    assert_eq!(r.handle(Press(Mute)), vec![], "there is nothing to go back to");
}

#[test]
fn keys_of_the_chrome_faceplate() {
    let mut r = radio(U);
    let mut after = |b| {
        r.handle(Press(b));
        r.display().brightness
    };
    assert_eq!([Brighter, Dimmer, Dimmer, Dimmer, Brighter].map(&mut after), [3, 2, 1, 1, 2]);
    assert_eq!(r.handle(Hold(Menu)), vec![Command::Browse(None)], "held, it browses");
    r.handle(Press(Left));
    r.handle(Press(Menu));
    assert_eq!(text(&r), "EQ");
    r.handle(Press(Down));
    assert_eq!(text(&r), "BASS");
    r.handle(Press(Menu));
    assert_eq!(r.handle(Turn(1)), vec![Command::SetEq(Eq3 { bass: 1, mid: 0, treble: 0 })]);
}

#[test]
fn a_disc_is_seen_going_in_and_out() {
    let mut r = radio(U);
    r.handle(Input::Drive(Drive::Loading));
    assert_eq!(r.display().disc, None, "nothing is known yet");
    r.handle(Input::Drive(Drive::Disc { playable: true, audio: true, inserted: false }));
    assert_eq!(r.display().disc, Some(false), "it was in from the start");
    r.handle(Input::Drive(Drive::Loading));
    assert_eq!(r.display().disc, Some(false), "on its way out");
    r.handle(Input::Drive(Drive::Open));
    assert_eq!(r.display().disc, None);
    r.handle(Input::Drive(Drive::Loading));
    assert_eq!(r.display().disc, Some(true), "the tray took it in");
    r.handle(Input::Drive(DISC));
    assert_eq!(r.display().disc, Some(true));
    // A tray closed over nothing does not leave CD.
    r.handle(Input::Drive(Drive::Open));
    r.handle(Press(Go(Source::Cd)));
    r.handle(Input::Drive(Drive::Loading));
    assert_eq!(r.handle(Input::Drive(Drive::Empty)), vec![]);
    assert_eq!((r.display().source, r.display().tape), (Source::Cd, super::Tape::Missing));
}

#[test]
fn the_volume_knob_is_also_the_switch() {
    let mut r = Radio::new(Saved { volume: 1, ..Saved::default() });
    r.start();
    assert_eq!(r.handle(Input::Knob(-1)), vec![Command::SetVolume(0)]);
    assert_eq!(r.handle(Input::Knob(-1)), vec![Command::Deactivate(U)]);
    assert!(!r.display().on);
    assert_eq!(r.handle(Input::Knob(-1)), vec![]);
    let c = r.handle(Input::Knob(2));
    assert_eq!((c.first(), c.last()), (Some(&Command::Activate(U)), Some(&Command::SetVolume(2))));
    r.handle(Press(Menu));
    r.handle(Input::Knob(1));
    assert_eq!(text(&r), "BASS", "in a menu it moves");
}

#[test]
fn the_tuning_knob_moves_through_the_song_or_a_list() {
    let mut r = radio(U);
    assert_eq!(r.handle(Input::Tune(2)), vec![Command::Seek(10)]);
    r.handle(Press(Menu));
    assert_eq!(r.handle(Input::Tune(1)), vec![]);
    assert_eq!(text(&r), "BASS");
}

#[test]
fn sliders_move_even_when_it_is_off() {
    let mut r = radio(U);
    assert_eq!(r.handle(Input::Slider(3, 4)), vec![Command::SetGraphic([0, 0, 0, 4, 0])]);
    assert_eq!(text(&r), "3.5 KHZ +4");
    assert_eq!(r.handle(Input::Slider(3, 4)), vec![]);
    r.handle(Hold(Src));
    assert_eq!(r.handle(Input::Slider(0, -99)), vec![Command::SetGraphic([-12, 0, 0, 4, 0])]);
    assert_eq!((r.saved().graphic, r.display().on), ([-12, 0, 0, 4, 0], false));
    assert_eq!(r.handle(Input::Slider(9, 1)), vec![]);
    assert_eq!(radio(S).handle(Input::Slider(0, 1)).len(), 1);
}

#[test]
fn the_tape_stops_when_it_comes_out() {
    let mut r = radio(U);
    event(&mut r, U, PlayerEvent::Playing(true));
    assert_eq!(r.display().tape, super::Tape::In);
    assert_eq!(r.handle(Press(Tape)), vec![Command::PlayPause]);
    event(&mut r, U, PlayerEvent::Playing(true));
    assert_eq!(r.display().tape, super::Tape::Out, "late news of the old state");
    event(&mut r, U, PlayerEvent::Playing(false));
    assert_eq!(r.handle(Press(Tape)), vec![Command::PlayPause]);
    assert_eq!(r.display().tape, super::Tape::In);
    // Paused, it comes out in silence, and playing by other means takes it in.
    assert_eq!(r.handle(Press(Tape)), vec![]);
    event(&mut r, U, PlayerEvent::Playing(true));
    assert_eq!(r.display().tape, super::Tape::In);
    // On CD the tape is the disc.
    r.handle(Input::Drive(DISC));
    assert_eq!(r.handle(Press(Tape)), vec![Command::Eject]);
    assert_eq!(r.display().line, "EJECT");
    assert_ne!(r.display().written, "EJECT", "nobody writes that on a tape");
}

#[test]
fn band_keys_go_straight_to_a_source() {
    let mut r = radio(U);
    assert_eq!(r.handle(Press(Go(U))), vec![]);
    assert_eq!(r.handle(Press(Go(Source::Cd))), vec![]);
    assert_eq!(text(&r), "NOT AVAIL");
    assert_eq!(r.handle(Press(Go(S))), vec![Command::Deactivate(U), Command::Activate(S)]);
    r.handle(Hold(Src));
    assert_eq!(r.handle(Press(Go(U)))[0], Command::Activate(U));
    assert!(r.display().on);
}

#[test]
fn a_label_keeps_accents() {
    let mut r = Radio::new(Saved::default());
    r.start();
    let song = Track { title: "Año".into(), artist: "Jóse".into(), ..track() };
    event(&mut r, U, PlayerEvent::Track(song));
    assert_eq!(r.display().written, "USB");
    r.handle(Tick(ms(2100)));
    assert_eq!((r.display().line.as_str(), r.display().written.as_str()), ("JOSE - ANO", "Jóse - Año"));
}

#[test]
fn the_desktop_sets_the_volume() {
    let mut r = Radio::new(Saved { volume: 20, ..Saved::default() });
    r.start();
    assert_eq!(r.handle(Input::Volume(35)), vec![Command::SetVolume(35)]);
    assert_eq!((r.volume(), r.display().text.trim()), (35, "VOL 35"));
    assert_eq!(r.handle(Input::Volume(35)), vec![]);
    assert_eq!(r.handle(Input::Volume(200)), vec![Command::SetVolume(62)]);
}

#[test]
fn the_tape_can_go_back_in_before_spotify_answers() {
    let mut r = Radio::new(Saved { source: Source::Spotify, ..Saved::default() });
    r.start();
    r.handle(Input::Player(Source::Spotify, PlayerEvent::Playing(true)));
    for tape in [super::Tape::Out, super::Tape::In] {
        assert_eq!(r.handle(Press(Button::Tape)), vec![Command::PlayPause]);
        assert_eq!(r.display().tape, tape);
    }
}
