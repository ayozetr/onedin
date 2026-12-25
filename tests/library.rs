use onedin::core::{EntryId, Repeat, Saved, Track, lcd_text};
use onedin::library::{Library, Queue, cover, read_track, watch_every};
use onedin::state::{self, State};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn song(path: &Path, tags: &[(&str, &str)]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=d=0.3"]);
    for (k, v) in tags {
        c.args(["-metadata", &format!("{k}={v}")]);
    }
    assert!(c.arg(path).status().unwrap().success());
}
fn labels(l: &Library, id: Option<EntryId>) -> Vec<String> {
    l.browse(id.as_ref()).into_iter().map(|e| e.label).collect()
}
fn list(names: &[&str]) -> Vec<Track> {
    names.iter().map(|n| Track { path: Some(PathBuf::from(n)), title: (*n).into(), ..Track::default() }).collect()
}
/// Leaks, so results of several `&mut` calls can be compared at once.
fn title(t: Option<&Track>) -> &'static str {
    t.map_or("-", |t| Box::leak(t.title.clone().into_boxed_str()))
}

#[test]
fn reads_all_fields() {
    let dir = tempfile::tempdir().unwrap();
    let tags = [
        ("title", "Niño"),
        ("artist", "Héctor"),
        ("album", "Uno"),
        ("track", "3/9"),
        ("disc", "2"),
        ("date", "2005"),
        ("genre", "Reggaeton"),
    ];
    for ext in ["mp3", "flac", "m4a", "ogg", "opus", "wma"] {
        let path = dir.path().join(format!("a.{ext}"));
        song(&path, &tags);
        let t = read_track(&path);
        assert_eq!(
            (t.title.as_str(), t.artist.as_str(), t.album.as_str(), t.genre.as_str()),
            ("Niño", "Héctor", "Uno", "Reggaeton"),
            "{ext}"
        );
        assert_eq!((t.number, t.disc, t.year), (Some(3), Some(2), Some(2005)), "{ext}");
        assert!(t.length > Duration::from_millis(200), "{ext}");
        assert_eq!(cover(&path), None);
    }
}

#[test]
fn untagged_blank_foreign_and_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    song(&at("plain.wav"), &[]);
    song(&at("blank.mp3"), &[("title", "   "), ("artist", " ")]);
    song(&at("ru.mp3"), &[("title", "Привет")]);
    std::fs::write(at("broken.mp3"), b"nothing useful").unwrap();
    assert_eq!(read_track(&at("plain.wav")).title, "plain");
    assert_eq!(
        (read_track(&at("blank.mp3")).title, read_track(&at("blank.mp3")).artist),
        ("blank".into(), String::new())
    );
    assert_eq!(lcd_text(&read_track(&at("ru.mp3")).title), "PRIVET");
    assert_eq!(Library::scan(dir.path()).tracks().len(), 4, "corrupt files are still listed");
    assert_eq!(read_track(&at("broken.mp3")).title, "broken");
}

#[test]
fn scan_order_skips_and_links() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for n in ["B/10 x.wav", "B/2 x.wav", "a/z.WAV", ".hidden/no.wav"] {
        song(&r.join(n), &[]);
    }
    std::fs::write(r.join("a/old.ape"), b"x").unwrap();
    std::fs::write(r.join("a/cover.jpg"), b"x").unwrap();
    std::os::unix::fs::symlink(r, r.join("a/loop")).unwrap();
    let l = Library::scan(r);
    let names: Vec<_> = l.tracks().iter().map(|t| t.title.as_str()).collect();
    assert_eq!(names, ["z", "2 x", "10 x"]);
    assert_eq!(l.skipped(), 1);
    assert!(Library::scan(&r.join("missing")).tracks().is_empty());
}

#[test]
fn browse_groups_and_album_order() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    song(&r.join("d/a.mp3"), &[("title", "Last"), ("artist", "Zed"), ("album", "Al"), ("disc", "2"), ("track", "1")]);
    song(&r.join("d/b.mp3"), &[("title", "Second"), ("artist", "Ágata"), ("album", "Al"), ("track", "2")]);
    song(&r.join("d/c.mp3"), &[("title", "First"), ("artist", "Zed"), ("album", "Al"), ("track", "1")]);
    song(&r.join("e/x.mp3"), &[]);
    let l = Library::scan(r);
    assert_eq!(labels(&l, None), ["FOLDERS", "ARTISTS", "ALBUMS", "SONGS"]);
    assert_eq!(labels(&l, Some(EntryId::Folders)), ["d", "e"]);
    assert_eq!(labels(&l, Some(EntryId::Folder(r.join("d")))), ["Last", "Second", "First"]);
    assert_eq!(labels(&l, Some(EntryId::Artists)), ["Ágata", "Zed"]);
    assert_eq!(labels(&l, Some(EntryId::Artist("Zed".into()))), ["First", "Last"]);
    assert_eq!(labels(&l, Some(EntryId::Albums)), ["Al"]);
    let al = l.browse(Some(&EntryId::Albums)).remove(0).id;
    assert_eq!(labels(&l, Some(al)), ["First", "Second", "Last"]);
    assert_eq!(labels(&l, Some(EntryId::Songs)), ["First", "Last", "Second", "x"]);
    assert!(labels(&Library::default(), None).is_empty());
}

#[test]
fn albums_of_the_same_name_stay_apart() {
    let dir = tempfile::tempdir().unwrap();
    let track = |file: &str, title: &str, artist: &str, owner: &str| {
        let tags = [("title", title), ("artist", artist), ("album", "Hits"), ("album_artist", owner)];
        song(&dir.path().join(file), &tags[..if owner.is_empty() { 3 } else { 4 }]);
    };
    // One album on two discs, another whose guests differ, and one of many artists.
    track("a/1/1.mp3", "A1", "Ana", "");
    track("a/2/1.mp3", "A2", "Ana", "");
    track("b/1.mp3", "B1", "Beto", "Beto");
    track("b/2.mp3", "B2", "Beto y Carla", "Beto");
    track("many/1.mp3", "M1", "Dora", "");
    track("many/2.mp3", "M2", "Eva", "");
    let l = Library::scan(dir.path());
    let albums = l.browse(Some(&EntryId::Albums));
    let mut found: Vec<_> = albums.into_iter().map(|e| (e.label, labels(&l, Some(e.id)))).collect();
    found.sort();
    let want = |label: &str, songs: [&str; 2]| (label.to_owned(), songs.map(str::to_owned).to_vec());
    assert_eq!(
        found,
        [want("Hits - Ana", ["A1", "A2"]), want("Hits - Beto", ["B1", "B2"]), want("Hits - many", ["M1", "M2"])]
    );
}

#[test]
fn queue_moves_and_repeats() {
    let mut q = Queue::new(list(&["a", "b", "c"]), false, Repeat::All);
    assert_eq!((title(q.current()), title(q.peek_next())), ("a", "b"));
    assert_eq!(title(q.step(-1)), "c");
    assert_eq!(title(q.peek_next()), "a", "repeat all wraps");
    q.set_repeat(Repeat::Off);
    assert_eq!(title(q.peek_next()), "-", "repeat off stops at the end");
    assert_eq!(title(q.step(1)), "a", "but the key still wraps");
    q.set_repeat(Repeat::One);
    assert_eq!(title(q.peek_next()), "a");
    assert_eq!(title(q.step(1)), "b", "the key leaves the repeated track");
    assert_eq!(title(q.select(Path::new("c"))), "c");
    assert_eq!(title(q.select(Path::new("zz"))), "-");
    assert_eq!(title(q.current()), "c");
}

#[test]
fn queue_with_one_or_no_tracks() {
    let mut q = Queue::new(list(&["a"]), true, Repeat::All);
    assert_eq!(
        (title(q.step(1)), title(q.step(-1)), title(q.peek_next()), title(q.folder_step(1))),
        ("a", "a", "a", "a")
    );
    let mut q = Queue::default();
    assert_eq!((title(q.step(1)), title(q.peek_next()), title(q.folder_step(1))), ("-", "-", "-"));
    q.set_shuffle(true);
    assert!(!q.is_playable());
}

#[test]
fn shuffle_plays_each_once_and_keeps_current() {
    let names: Vec<String> = (0..50).map(|i| format!("{i:02}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut q = Queue::new(list(&names), false, Repeat::All);
    q.select(Path::new("20"));
    q.set_shuffle(true);
    assert_eq!(title(q.current()), "20");
    let mut order = vec![title(q.current()).to_owned()];
    order.extend((0..49).map(|_| title(q.step(1)).to_owned()));
    assert_eq!(order.iter().collect::<HashSet<_>>().len(), 50);
    assert_ne!(order, names);
    let now = title(q.current()).to_owned();
    q.set_shuffle(false);
    assert_eq!(title(q.current()), now);
    let i: usize = now.parse().unwrap();
    assert_eq!(title(q.step(1)), names[(i + 1) % 50]);
}

#[test]
fn unreadable_files_are_skipped_until_none_is_left() {
    let mut q = Queue::new(list(&["a", "b", "c"]), false, Repeat::One);
    q.mark_unreadable(Path::new("b"));
    assert_eq!(title(q.step(1)), "c");
    q.mark_unreadable(Path::new("c"));
    assert_eq!(title(q.peek_next()), "a", "repeat one does not retry a broken file");
    assert!(q.is_playable());
    q.mark_unreadable(Path::new("a"));
    assert!(!q.is_playable());
    assert_eq!((title(q.step(1)), title(q.peek_next())), ("-", "-"));
}

#[test]
fn folder_steps() {
    let mut q = Queue::new(list(&["x/1", "x/2", "y/1", "z/1"]), false, Repeat::All);
    q.step(1);
    assert_eq!(title(q.folder_step(1)), "y/1");
    assert_eq!(title(q.folder_step(-1)), "x/1");
    assert_eq!(title(q.folder_step(-1)), "z/1");
}

#[test]
fn state_round_trip_and_damage() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deep/state.toml");
    assert_eq!(state::load(&path), State::default());
    let mut s = State { width: Some(900.0), ..State::default() };
    s.radio = Saved { volume: 7, track: Some("/m/ñ.mp3".into()), folder: Some("/m".into()), ..Saved::default() };
    s.presets.insert("3".into(), "spotify:playlist:x".into());
    state::save(&path, &s).unwrap();
    assert_eq!(state::load(&path), s);
    std::fs::write(&path, "radio = 3 [").unwrap();
    assert_eq!(state::load(&path), State::default());
    assert_eq!(std::fs::read_to_string(path.with_extension("toml.bad")).unwrap(), "radio = 3 [");
}

#[test]
fn choosing_a_song_in_shuffle_still_plays_all_the_others() {
    let tracks: Vec<Track> = (0..20).map(|i| Track { path: Some(format!("{i}").into()), ..Track::default() }).collect();
    for i in 0..20 {
        let mut q = Queue::new(tracks.clone(), true, Repeat::Off);
        q.select(Path::new(&i.to_string()));
        let mut left = 0;
        while let Some(next) = q.peek_next().and_then(|t| t.path.clone()) {
            q.follow(&next);
            left += 1;
        }
        assert_eq!(left, 19, "from {i}");
    }
}

#[test]
fn folders_that_differ_only_in_accents_stay_apart() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["Musica/1.mp3", "M\u{fa}sica/2.mp3", "Musica/3.mp3", "M\u{fa}sica/4.mp3"] {
        let p = dir.path().join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }
    assert_eq!(Library::scan(dir.path()).browse(Some(&EntryId::Folders)).len(), 2);
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_text_does_not_stop_saving() {
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.toml");
    let bad = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b"/m/caf\xe9.mp3"));
    let mut state = State { width: Some(700.0), ..State::default() };
    state.radio.track = Some(bad);
    state::save(&path, &state).unwrap();
    assert_eq!((state::load(&path).width, state::load(&path).radio.track), (Some(700.0), None));
}

#[test]
fn a_folder_that_appears_later_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let (music, ms) = (dir.path().join("usb"), Duration::from_millis);
    let (tx, rx) = std::sync::mpsc::channel();
    let watch = watch_every(music.clone(), ms(50), ms(50), move |l| tx.send(l.tracks().len()).unwrap());
    let next = || rx.recv_timeout(ms(3000));
    assert_eq!(next(), Ok(0));
    std::fs::create_dir(dir.path().join("new")).unwrap();
    std::fs::write(dir.path().join("new/a.mp3"), b"x").unwrap();
    std::fs::rename(dir.path().join("new"), &music).unwrap();
    assert_eq!(next(), Ok(1), "like mounting a drive");
    std::fs::write(music.join("b.mp3"), b"x").unwrap();
    assert_eq!(next(), Ok(2));
    std::fs::remove_dir_all(&music).unwrap();
    while next() != Ok(0) {}
    drop(watch);
    // Removing it may be noticed twice; what matters is that the thread ends.
    while let Ok(n) = rx.recv_timeout(ms(1000)) {
        assert_eq!(n, 0);
    }
    assert_eq!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Disconnected));
}
