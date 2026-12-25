//! Carries out what the radio decides, and tells it what happened.
use crate::audio::{AudioEvent, Engine};
use crate::core::{self, Command, Display, Eq3, Graphic, Input, PlayerEvent, Radio, Source, Track};
use crate::disc::Drive;
use crate::library::{Library, Queue};
use crate::publish::{Publisher, Request};
use crate::spotify::{self, Order, parse_link};
use crate::state::{self, Layout, Model, State, View};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

/// The previous-track key goes back to the start once a song has played this long.
const RESTART_AFTER: Duration = Duration::from_secs(3);
const SAVE_EVERY: Duration = Duration::from_secs(10);

/// What the runtime needs from the sound engine.
pub trait Output {
    /// Returns the number that this playback's events carry.
    fn play(&self, path: &Path, from: Duration) -> u64;
    fn queue_next(&self, path: Option<PathBuf>);
    fn stop(&self);
    fn set_playing(&self, on: bool);
    fn set_volume(&self, volume: u8);
    fn set_eq(&self, eq: Eq3);
    fn set_graphic(&self, graphic: Graphic);
}

impl Output for std::sync::Arc<Engine> {
    fn play(&self, path: &Path, from: Duration) -> u64 {
        Engine::play(self, path, from)
    }
    fn queue_next(&self, path: Option<PathBuf>) {
        Engine::queue_next(self, path);
    }
    fn stop(&self) {
        Engine::stop(self);
    }
    fn set_playing(&self, on: bool) {
        Engine::set_playing(self, on);
    }
    fn set_volume(&self, volume: u8) {
        Engine::set_volume(self, volume);
    }
    fn set_eq(&self, eq: Eq3) {
        Engine::set_eq(self, eq);
    }
    fn set_graphic(&self, graphic: Graphic) {
        Engine::set_graphic(self, graphic);
    }
}

pub enum Message {
    Input(Input),
    Audio(u64, AudioEvent),
    Spotify(PlayerEvent),
    Desktop(Request),
    Drive(Drive),
    FolderPicked(PathBuf),
    Scanned(PathBuf, Library),
    Width(View, f32),
    View(View),
    /// What the blue faceplate's display shows from now on.
    Screen(Layout, String),
    /// The way the silver faceplate shows the spectrum.
    Pattern(u8),
    /// What the chrome faceplate shows behind the text.
    Scene(u8),
    Night(bool),
    /// The faceplate that is now in the slot.
    Fitted(Model),
}

/// Things only the window or the system can do.
pub enum Effect {
    PickFolder,
    /// Bring the window to the front.
    Raise,
    /// Open the disc drive, or close it if it is open.
    Eject,
    Quit,
    /// Read this folder and answer with `Message::Scanned`; watch it from now on.
    Scan(PathBuf),
}

/// The sliders work only on the radio that has them.
fn sliders(model: Model, graphic: Graphic) -> Graphic {
    if model == Model::Dc480 { graphic } else { Graphic::default() }
}

/// One place that music comes from.
#[derive(Default)]
struct Deck {
    library: Library,
    queue: Queue,
    scanned: bool,
    /// The engine holds the current track, so "play" just resumes it.
    loaded: bool,
    /// What is heard is no longer in the folder, so it is not the queue's current track.
    stray: bool,
    position: Duration,
    /// Where to start when it is not loaded.
    resume: Option<(PathBuf, Duration)>,
}

pub struct Runtime<O: Output> {
    radio: Radio,
    output: O,
    spotify: Sender<Order>,
    publisher: Option<Publisher>,
    clipboard: Box<dyn Fn() -> Option<String> + Send>,
    effect: Box<dyn Fn(Effect) + Send>,
    state_path: PathBuf,
    state: State,
    /// What the file holds.
    stored: Option<State>,
    folder: PathBuf,
    usb: Deck,
    cd: Deck,
    /// Which of the two the engine works for.
    front: Source,
    /// `front` is the chosen source, and the radio is on.
    active: bool,
    playing: bool,
    session: u64,
    unsaved: Duration,
}

impl<O: Output> Runtime<O> {
    pub fn new(
        output: O,
        spotify: Sender<Order>,
        publisher: Option<Publisher>,
        clipboard: impl Fn() -> Option<String> + Send + 'static,
        effect: impl Fn(Effect) + Send + 'static,
        state_path: PathBuf,
    ) -> Self {
        let state = state::load(&state_path);
        let saved = state.radio.clone();
        // Before anything can play, or it would start at full volume.
        output.set_volume(saved.volume);
        output.set_eq(saved.eq);
        output.set_graphic(sliders(state.model, saved.graphic));
        let folder = saved.folder.clone().unwrap_or_else(state::default_music);
        let resume = saved.track.clone().map(|t| (t, Duration::from_secs(saved.position_secs)));
        let mut radio = Radio::new(saved.clone());
        if state.model == Model::None {
            // Nothing is active yet, so there is nothing to stop.
            radio.handle(Input::Face(None));
        }
        Self {
            usb: Deck { queue: Queue::new(vec![], saved.shuffle, saved.repeat), resume, ..Deck::default() },
            cd: Deck::default(),
            front: Source::Usb,
            radio,
            output,
            spotify,
            publisher,
            clipboard: Box::new(clipboard),
            effect: Box::new(effect),
            stored: state_path.exists().then(|| state.clone()),
            state_path,
            state,
            folder,
            active: false,
            playing: false,
            session: 0,
            unsaved: Duration::ZERO,
        }
    }

    pub fn start(&mut self) {
        (self.effect)(Effect::Scan(self.folder.clone()));
        let commands = self.radio.start();
        self.run(commands);
    }

    pub fn display(&self) -> Display {
        self.radio.display()
    }

    pub fn handle(&mut self, message: Message) {
        self.take(message);
        if let Some(p) = &self.publisher {
            let (shuffle, repeat) = self.radio.modes(self.front);
            p.set_controls(self.radio.volume(), shuffle, repeat);
        }
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Input(input) => self.input(input),
            Message::Audio(session, event) if session == self.session && self.deck().loaded => self.audio(event),
            Message::Audio(..) => {}
            Message::Spotify(event) => {
                self.radio.handle(Input::Player(Source::Spotify, event));
            }
            Message::Drive(drive) => self.drive(drive),
            Message::Desktop(Request::Input(input)) => self.input(input),
            Message::Desktop(Request::Command(command)) => self.run(vec![command]),
            Message::Desktop(Request::Raise) => (self.effect)(Effect::Raise),
            Message::FolderPicked(folder) => {
                self.folder = folder;
                if self.front == Source::Usb {
                    self.stop();
                }
                self.usb = Deck { queue: self.queue_of(Source::Usb, vec![]), ..Deck::default() };
                self.tell_from(Source::Usb, PlayerEvent::Loading);
                (self.effect)(Effect::Scan(self.folder.clone()));
                self.save();
            }
            Message::Scanned(folder, library) if folder == self.folder => self.scanned(library),
            Message::Scanned(..) => {}
            Message::Width(View::Radio, width) => self.state.width = Some(width),
            Message::Width(View::Dashboard, width) => self.state.dashboard_width = Some(width),
            Message::View(view) => {
                self.state.view = view;
                self.save();
            }
            Message::Screen(layout, clip) => (self.state.layout, self.state.clip) = (layout, Some(clip)),
            Message::Pattern(pattern) => self.state.pattern = pattern,
            Message::Scene(scene) => self.state.scene = scene,
            Message::Night(night) => {
                self.state.night = night;
                self.save();
            }
            Message::Fitted(model) => {
                let graphic = self.radio.saved().graphic;
                let (old, new) = (sliders(self.state.model, graphic), sliders(model, graphic));
                if old != new {
                    self.output.set_graphic(new);
                }
                self.state.model = model;
                self.input(Input::Face(model.make()));
                self.save();
            }
        }
    }

    /// Writes the settings if they changed.
    pub fn save(&mut self) {
        self.unsaved = Duration::ZERO;
        self.state.radio = self.radio.saved();
        self.state.radio.folder = Some(self.folder.clone());
        if self.stored.as_ref() == Some(&self.state) {
            return;
        }
        match state::save(&self.state_path, &self.state) {
            Ok(()) => self.stored = Some(self.state.clone()),
            Err(e) => eprintln!("cannot save {}: {e}", self.state_path.display()),
        }
    }

    fn input(&mut self, input: Input) {
        if let Input::Tick(dt) = input {
            self.unsaved += dt;
            if self.unsaved >= SAVE_EVERY {
                self.save();
            }
        }
        let commands = self.radio.handle(input);
        self.run(commands);
    }

    fn run(&mut self, commands: Vec<Command>) {
        for command in commands {
            match command {
                Command::Activate(Source::Spotify) => self.spotify(Order::Activate),
                Command::Activate(source) => self.activate(source),
                Command::Deactivate(Source::Usb | Source::Cd) => {
                    self.active = false;
                    self.set_playing(false);
                    if let Some(p) = &mut self.publisher {
                        p.set_visible(false);
                    }
                    self.save();
                }
                Command::Deactivate(Source::Spotify) => {
                    self.spotify(Order::Deactivate);
                    self.save();
                }
                Command::Browse(id) => {
                    let entries = self.deck().library.browse(id.as_ref());
                    self.radio.handle(Input::Entries(entries));
                }
                Command::PickFolder => (self.effect)(Effect::PickFolder),
                Command::Eject => {
                    // The drive keeps a disc that is in use.
                    if self.front == Source::Cd {
                        self.set_aside();
                    }
                    (self.effect)(Effect::Eject);
                }
                Command::SetGraphic(graphic) => self.output.set_graphic(sliders(self.state.model, graphic)),
                Command::Quit => {
                    self.save();
                    self.output.stop();
                    (self.effect)(Effect::Quit);
                }
                Command::PlayPreset(n) => match self.state.presets.get(&n.to_string()) {
                    Some(uri) => self.spotify(Order::Open(uri.clone())),
                    None => self.tell_spotify(PlayerEvent::NoLink),
                },
                Command::StorePreset(n) => match (self.clipboard)().as_deref().and_then(parse_link) {
                    Some(uri) => {
                        self.state.presets.insert(n.to_string(), uri);
                        self.save();
                        self.tell_spotify(PlayerEvent::Stored(n));
                    }
                    None => self.tell_spotify(PlayerEvent::NoLink),
                },
                command if self.active => self.local(command),
                command => self.spotify(Order::Command(command)),
            }
        }
    }

    /// Commands for local playback.
    fn local(&mut self, command: Command) {
        match command {
            Command::PlayPause if self.playing => self.set_playing(false),
            Command::PlayPause => self.resume(),
            Command::Next => self.step(1),
            Command::Prev if self.deck().position >= RESTART_AFTER => self.play_from(Duration::ZERO),
            Command::Prev => self.step(-1),
            Command::Restart => self.play_from(Duration::ZERO),
            Command::Seek(secs) => {
                let by = Duration::from_secs(secs.unsigned_abs().into());
                let to = if secs < 0 { self.deck().position.saturating_sub(by) } else { self.deck().position + by };
                let length = self.deck().queue.current().map(|t| t.length).filter(|l| !l.is_zero());
                let end = length.map_or(Duration::MAX, |l| l.saturating_sub(Duration::from_secs(1)));
                self.seek(to.min(end));
            }
            Command::FolderStep(direction) => {
                if self.deck_mut().queue.folder_step(direction).is_some() {
                    self.play_from(Duration::ZERO);
                }
            }
            Command::SetShuffle(on) => {
                self.deck_mut().queue.set_shuffle(on);
                self.queue_next();
            }
            Command::SetRepeat(repeat) => {
                self.deck_mut().queue.set_repeat(repeat);
                self.queue_next();
            }
            Command::SetVolume(volume) => self.output.set_volume(volume),
            Command::SetEq(eq) => self.output.set_eq(eq),
            Command::Open(crate::core::EntryId::Track(path)) => {
                if self.deck_mut().queue.select(&path).is_some() {
                    self.play_from(Duration::ZERO);
                }
            }
            other => eprintln!("local playback cannot do {other:?}"),
        }
    }

    fn deck(&self) -> &Deck {
        if self.front == Source::Cd { &self.cd } else { &self.usb }
    }

    fn deck_mut(&mut self) -> &mut Deck {
        if self.front == Source::Cd { &mut self.cd } else { &mut self.usb }
    }

    /// Lets go of the current track, remembering where it was.
    fn set_aside(&mut self) {
        if self.deck().loaded {
            self.stop();
            let deck = self.deck_mut();
            deck.resume = deck.queue.current().and_then(|t| t.path.clone()).map(|path| (path, deck.position));
        }
    }

    fn drive(&mut self, drive: Drive) {
        let drive = match drive {
            Drive::Missing => core::Drive::Missing,
            Drive::Open => core::Drive::Open,
            Drive::Empty => core::Drive::Empty,
            Drive::Loading => core::Drive::Loading,
            Drive::Stuck => core::Drive::Stuck,
            Drive::Disc { library, audio, inserted } => {
                self.change_disc(library, true);
                core::Drive::Disc { playable: self.cd.queue.is_playable(), audio, inserted }
            }
        };
        if !matches!(drive, core::Drive::Disc { .. } | core::Drive::Stuck) {
            self.change_disc(Library::default(), false);
        }
        self.input(Input::Drive(drive));
    }

    fn change_disc(&mut self, library: Library, scanned: bool) {
        if self.front == Source::Cd && self.cd.loaded {
            self.stop();
        }
        let queue = self.queue_of(Source::Cd, library.tracks().to_vec());
        self.cd = Deck { library, queue, scanned, ..Deck::default() };
    }

    fn activate(&mut self, source: Source) {
        if self.front != source {
            self.set_aside();
            self.front = source;
        }
        self.active = true;
        if let Some(p) = &mut self.publisher {
            p.set_visible(true);
        }
        match source {
            _ if self.deck().scanned => self.resume(),
            // The radio itself knows what the drive is doing.
            Source::Cd => {}
            _ => self.tell(PlayerEvent::Loading),
        }
    }

    fn resume(&mut self) {
        if !self.deck().queue.is_playable() {
            self.no_files();
        } else if self.deck().loaded {
            self.set_playing(true);
        } else {
            let deck = self.deck_mut();
            let wanted = deck.resume.take().filter(|(path, _)| deck.queue.select(path).is_some());
            self.play_from(wanted.map_or(Duration::ZERO, |(_, at)| at));
        }
    }

    /// Plays the queue's current track.
    fn play_from(&mut self, from: Duration) {
        if self.load(from) {
            self.set_playing(true);
        }
    }

    /// Gets the current track ready; it is heard if the player is not paused.
    fn load(&mut self, from: Duration) -> bool {
        let Some(track) = self.cue(from) else { return false };
        self.announce(&track);
        self.moved(from);
        true
    }

    /// Goes elsewhere in the current track.
    fn seek(&mut self, to: Duration) {
        if !self.deck().loaded || self.deck().stray {
            self.load(to);
        } else if self.cue(to).is_some() {
            self.moved(to);
        }
    }

    /// Gives the queue's current track to the engine.
    fn cue(&mut self, from: Duration) -> Option<Track> {
        let queue = &self.deck().queue;
        let Some(track) = queue.current().filter(|_| queue.is_playable()).cloned() else {
            self.no_files();
            return None;
        };
        self.session = self.output.play(track.path.as_ref()?, from);
        let deck = self.deck_mut();
        (deck.loaded, deck.stray) = (true, false);
        self.queue_next();
        Some(track)
    }

    fn moved(&mut self, to: Duration) {
        self.deck_mut().position = to;
        self.tell(PlayerEvent::Position(to));
        if let Some(p) = &self.publisher {
            p.set_position(to);
        }
    }

    fn step(&mut self, direction: i32) {
        self.deck_mut().queue.step(direction);
        self.play_from(Duration::ZERO);
    }

    fn queue_next(&self) {
        if self.deck().loaded {
            self.output.queue_next(self.deck().queue.peek_next().and_then(|t| t.path.clone()));
        }
    }

    fn audio(&mut self, event: AudioEvent) {
        let now = self.deck().queue.current().and_then(|t| t.path.clone());
        match event {
            AudioEvent::Started(path) if now.as_ref() == Some(&path) => {
                // The same track again: "repeat one", or our own order confirmed.
                self.queue_next();
            }
            AudioEvent::Started(path) => {
                if let Some(track) = self.deck_mut().queue.follow(&path).cloned() {
                    let deck = self.deck_mut();
                    (deck.position, deck.stray) = (Duration::ZERO, false);
                    self.announce(&track);
                    self.queue_next();
                }
            }
            AudioEvent::Position(position) => self.moved(position),
            AudioEvent::Ended => {
                // Only without repeat: wait at the beginning.
                let deck = self.deck_mut();
                deck.queue.rewind();
                (deck.loaded, deck.position) = (false, Duration::ZERO);
                self.set_playing(false);
                if let Some(track) = self.deck().queue.current().cloned() {
                    self.announce(&track);
                }
            }
            AudioEvent::Unreadable(path) => {
                self.deck_mut().queue.mark_unreadable(&path);
                if !self.deck().queue.is_playable() {
                    self.stop();
                    self.no_files();
                } else if now.as_ref() == Some(&path) {
                    self.step(1);
                } else {
                    self.queue_next();
                }
                self.tell(PlayerEvent::Skipped);
            }
        }
    }

    fn scanned(&mut self, library: Library) {
        if library.skipped() > 0 {
            eprintln!("{}: {} files in formats OneDIN does not play", self.folder.display(), library.skipped());
        }
        let first = !std::mem::replace(&mut self.usb.scanned, true);
        let here = self.front == Source::Usb;
        let active = self.active && here;
        if !first && library.tracks() == self.usb.library.tracks() {
            let playable = self.usb.queue.is_playable();
            self.usb.queue.forgive();
            if active && !playable && self.usb.queue.is_playable() {
                self.resume();
            }
            return;
        }
        let now = self.usb.queue.current().and_then(|t| t.path.clone());
        self.usb.queue = self.queue_of(Source::Usb, library.tracks().to_vec());
        self.usb.library = library;
        // A song that was removed from the folder still plays to its end.
        let kept = now.is_some_and(|path| self.usb.queue.select(&path).is_some());
        if !self.usb.queue.is_playable() {
            if here {
                self.stop();
            }
            self.tell_from(Source::Usb, PlayerEvent::NoFiles);
        } else if self.usb.loaded {
            self.usb.stray = !kept;
            self.queue_next();
        } else if active && (first || !kept) {
            self.resume();
        }
    }

    fn queue_of(&self, source: Source, tracks: Vec<Track>) -> Queue {
        let (shuffle, repeat) = self.radio.modes(source);
        Queue::new(tracks, shuffle, repeat)
    }

    fn stop(&mut self) {
        self.output.stop();
        self.deck_mut().loaded = false;
        self.set_playing(false);
    }

    fn set_playing(&mut self, on: bool) {
        self.playing = on;
        self.output.set_playing(on);
        self.tell(PlayerEvent::Playing(on));
        if let Some(p) = &self.publisher {
            p.set_playing(on);
        }
    }

    fn announce(&mut self, track: &Track) {
        self.tell(PlayerEvent::Track(track.clone()));
        if let Some(p) = &self.publisher {
            p.set_track(track);
        }
    }

    fn no_files(&mut self) {
        // An empty drive is not an empty disc.
        if self.front == Source::Usb || self.cd.scanned {
            self.tell(PlayerEvent::NoFiles);
        }
    }

    fn tell(&mut self, event: PlayerEvent) {
        self.tell_from(self.front, event);
    }

    fn tell_from(&mut self, source: Source, event: PlayerEvent) {
        self.radio.handle(Input::Player(source, event));
    }

    fn tell_spotify(&mut self, event: PlayerEvent) {
        self.radio.handle(Input::Player(Source::Spotify, event));
    }

    fn spotify(&self, order: spotify::Order) {
        // Fails only if its thread panicked, which it has already reported.
        let _ = self.spotify.send(order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Button, Repeat, Saved};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Vec<String>>>, Rc<std::cell::Cell<u64>>);
    impl Fake {
        fn add(&self, s: String) {
            self.0.borrow_mut().push(s);
        }
        fn take(&self) -> Vec<String> {
            self.0.take()
        }
    }
    impl Output for Fake {
        fn play(&self, path: &Path, from: Duration) -> u64 {
            self.add(format!("play {} {}", path.display(), from.as_secs()));
            self.1.set(self.1.get() + 1);
            self.1.get()
        }
        fn queue_next(&self, path: Option<PathBuf>) {
            self.add(format!("next {}", path.map_or("-".into(), |p| p.display().to_string())));
        }
        fn stop(&self) {
            self.add("stop".into());
        }
        fn set_playing(&self, on: bool) {
            self.add(format!("playing {on}"));
        }
        fn set_volume(&self, v: u8) {
            self.add(format!("volume {v}"));
        }
        fn set_eq(&self, _: Eq3) {}
        fn set_graphic(&self, g: Graphic) {
            self.add(format!("graphic {g:?}"));
        }
    }

    struct Rig {
        run: Runtime<Fake>,
        out: Fake,
        spotify: Receiver<Order>,
        effects: Arc<Mutex<Vec<String>>>,
        dir: tempfile::TempDir,
    }

    /// Files that exist only by name; the fake output does not mind.
    fn files(dir: &Path, names: &[&str]) -> Library {
        for n in names {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        Library::scan(dir)
    }

    fn rig(names: &[&str], saved: Saved, clipboard: &'static str) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("m");
        std::fs::create_dir(&music).unwrap();
        let track = saved.track.map(|t| music.join(t));
        let radio = Saved { folder: Some(music.clone()), track, ..saved };
        let path = dir.path().join("state.toml");
        state::save(&path, &State { radio, ..State::default() }).unwrap();
        let (tx, spotify) = channel();
        let (out, effects) = (Fake::default(), Arc::new(Mutex::new(vec![])));
        let log = effects.clone();
        let effect = move |e| {
            log.lock().unwrap().push(match e {
                Effect::PickFolder => "pick".to_owned(),
                Effect::Raise => "raise".to_owned(),
                Effect::Eject => "eject".to_owned(),
                Effect::Quit => "quit".to_owned(),
                Effect::Scan(p) => format!("scan {}", p.file_name().unwrap().display()),
            });
        };
        let mut run = Runtime::new(out.clone(), tx, None, move || Some(clipboard.into()), effect, path);
        run.start();
        run.handle(Message::Scanned(music.clone(), files(&music, names)));
        Rig { run, out, spotify, effects, dir }
    }

    impl Rig {
        fn at(&self, n: &str) -> PathBuf {
            self.dir.path().join("m").join(n)
        }
        fn press(&mut self, b: Button) -> Vec<String> {
            self.out.take();
            self.run.handle(Message::Input(Input::Press(b)));
            self.log()
        }
        fn audio(&mut self, e: AudioEvent) -> Vec<String> {
            self.out.take();
            self.run.handle(Message::Audio(self.out.1.get(), e));
            self.log()
        }
        fn log(&self) -> Vec<String> {
            let root = format!("{}/", self.dir.path().join("m").display());
            self.out.take().iter().map(|l| l.replace(&root, "")).collect()
        }
        fn text(&mut self) -> String {
            self.run.handle(Message::Input(Input::Tick(Duration::from_millis(2100))));
            self.run.display().text
        }
    }

    const ABC: [&str; 3] = ["a.mp3", "b.mp3", "c.mp3"];

    #[test]
    fn plays_on_start_and_resumes_where_it_was() {
        let saved = Saved { track: Some("b.mp3".into()), position_secs: 42, volume: 9, ..Saved::default() };
        let mut r = rig(&ABC, saved, "");
        let log = r.log();
        assert!(log.contains(&"volume 9".into()));
        assert!(log.ends_with(&["play b.mp3 42".into(), "next c.mp3".into(), "playing true".into()]), "{log:?}");
        assert_eq!(r.text(), "B");
        assert!(r.run.display().playing);
    }

    #[test]
    fn missing_saved_track_starts_first() {
        let saved = Saved { track: Some("gone.mp3".into()), position_secs: 42, ..Saved::default() };
        assert!(rig(&ABC, saved, "").log().contains(&"play a.mp3 0".into()));
    }

    #[test]
    fn missing_or_empty_folder_is_no_files() {
        let mut r = rig(&[], Saved::default(), "");
        assert_eq!(r.text(), "NO FILES");
        for b in [Button::Next, Button::Prev, Button::Num(1), Button::Num(4), Button::Num(3)] {
            assert!(!r.press(b).iter().any(|l| l.starts_with("play ")));
        }
        assert_eq!(r.text(), "NO FILES");
        // Copying music in makes it play.
        let folder = r.at("");
        let folder = folder.components().as_path().to_owned();
        let library = files(&folder, &ABC);
        r.run.handle(Message::Scanned(folder, library));
        assert!(r.log().contains(&"play a.mp3 0".into()));
    }

    #[test]
    fn music_waits_for_the_faceplate() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.audio(AudioEvent::Position(Duration::from_secs(5)));
        r.run.handle(Message::Fitted(Model::None));
        assert_eq!(r.log(), ["playing false"]);
        assert_eq!(r.press(Button::Next), Vec::<String>::new());
        let stored = state::load(&r.dir.path().join("state.toml"));
        assert_eq!((stored.model, stored.radio.power), (Model::None, false));
        r.run.handle(Message::Fitted(Model::Deh09bt));
        let log = r.log();
        assert!(log.contains(&"playing true".into()) && !log.iter().any(|l| l.starts_with("play ")), "{log:?}");
        assert_eq!(state::load(&r.dir.path().join("state.toml")).model, Model::Deh09bt);
    }

    #[test]
    fn only_the_cassette_radio_has_sliders() {
        let mut r = rig(&ABC, Saved { graphic: [3, 0, 0, 0, -2], ..Saved::default() }, "");
        assert!(r.log().contains(&"graphic [0, 0, 0, 0, 0]".into()));
        r.run.handle(Message::Fitted(Model::Dc480));
        assert_eq!(r.log(), ["graphic [3, 0, 0, 0, -2]"]);
        r.run.handle(Message::Input(Input::Slider(0, 5)));
        assert_eq!(r.log(), ["graphic [5, 0, 0, 0, -2]"]);
        r.run.handle(Message::Fitted(Model::DehP7600mp));
        assert_eq!(r.log(), ["graphic [0, 0, 0, 0, 0]"]);
        assert_eq!(state::load(&r.dir.path().join("state.toml")).radio.graphic, [5, 0, 0, 0, -2]);
    }

    #[test]
    fn remembers_the_blue_faceplate_and_its_display() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.run.handle(Message::Screen(Layout::Wide, "movie4".into()));
        r.run.handle(Message::Fitted(Model::DehP7600mp));
        let stored = state::load(&r.dir.path().join("state.toml"));
        assert_eq!((stored.model, stored.layout), (Model::DehP7600mp, Layout::Wide));
        assert_eq!(stored.clip.as_deref(), Some("movie4"));
    }

    #[test]
    fn starts_silent_without_a_faceplate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.toml");
        // Damaged by hand: on, yet nothing in the slot.
        state::save(&path, &State { model: Model::None, ..State::default() }).unwrap();
        let (out, (tx, orders)) = (Fake::default(), channel());
        let mut run = Runtime::new(out.clone(), tx, None, || None, |_| {}, path);
        run.start();
        assert!(!run.display().on && orders.try_recv().is_err());
        run.handle(Message::Input(Input::Power));
        assert!(!run.display().on);
    }

    #[test]
    fn remembers_the_night() {
        let mut r = rig(&ABC, Saved::default(), "");
        let kept = |r: &Rig| state::load(&r.dir.path().join("state.toml")).night;
        r.run.handle(Message::Night(true));
        assert!(kept(&r));
        r.run.handle(Message::Night(false));
        assert!(!kept(&r));
    }

    #[test]
    fn each_view_remembers_its_width() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.run.handle(Message::Width(View::Radio, 900.0));
        r.run.handle(Message::Width(View::Dashboard, 700.0));
        r.run.handle(Message::View(View::Dashboard));
        let s = state::load(&r.dir.path().join("state.toml"));
        assert_eq!((s.view, s.width, s.dashboard_width), (View::Dashboard, Some(900.0), Some(700.0)));
    }

    #[test]
    fn keys() {
        let mut r = rig(&ABC, Saved::default(), "");
        assert_eq!(r.press(Button::Next), ["play b.mp3 0", "next c.mp3", "playing true"]);
        assert_eq!(r.press(Button::Num(4)), ["playing false"]);
        assert_eq!(r.press(Button::Num(4)), ["playing true"]);
        r.audio(AudioEvent::Position(Duration::from_secs(5)));
        assert_eq!(r.press(Button::Prev)[0], "play b.mp3 0", "restarts first");
        assert_eq!(r.press(Button::Prev)[0], "play a.mp3 0");
        assert_eq!(r.press(Button::Num(6)), ["next a.mp3"], "repeat one");
        assert_eq!(r.press(Button::Num(6)), ["next b.mp3"], "repeat off");
    }

    #[test]
    fn follows_the_engine_to_the_next_song() {
        let mut r = rig(&ABC, Saved::default(), "");
        assert_eq!(r.audio(AudioEvent::Started(r.at("a.mp3"))), ["next b.mp3"]);
        assert_eq!(r.audio(AudioEvent::Started(r.at("b.mp3"))), ["next c.mp3"]);
        assert_eq!(r.text(), "B");
    }

    #[test]
    fn repeat_one_only_applies_when_the_song_ends() {
        let mut r = rig(&ABC, Saved { repeat: Repeat::One, ..Saved::default() }, "");
        assert_eq!(r.audio(AudioEvent::Started(r.at("a.mp3"))), ["next a.mp3"]);
        assert_eq!(r.press(Button::Next)[..2], ["play b.mp3 0", "next b.mp3"]);
    }

    #[test]
    fn repeat_off_stops_at_the_end_and_starts_over() {
        let mut r = rig(&ABC, Saved { repeat: Repeat::Off, track: Some("c.mp3".into()), ..Saved::default() }, "");
        assert_eq!(r.audio(AudioEvent::Started(r.at("c.mp3"))), ["next -"]);
        assert_eq!(r.audio(AudioEvent::Ended), ["playing false"]);
        assert_eq!(r.text(), "A");
        assert_eq!(r.press(Button::Num(4))[0], "play a.mp3 0");
    }

    #[test]
    fn unreadable_files() {
        let mut r = rig(&ABC, Saved::default(), "");
        assert_eq!(r.audio(AudioEvent::Unreadable(r.at("b.mp3"))), ["next c.mp3"], "queued one");
        assert_eq!(r.run.display().text, "SKIPPED");
        assert_eq!(r.audio(AudioEvent::Unreadable(r.at("a.mp3")))[0], "play c.mp3 0", "current one");
        let log = r.audio(AudioEvent::Unreadable(r.at("c.mp3")));
        assert_eq!(log, ["stop", "playing false"], "never loops");
        assert_eq!(r.text(), "NO FILES");
    }

    #[test]
    fn sources_never_play_together() {
        let mut r = rig(&ABC, Saved::default(), "");
        assert_eq!(r.press(Button::Src), ["playing false"]);
        assert_eq!(r.spotify.try_iter().collect::<Vec<_>>(), [Order::Activate]);
        assert_eq!(r.press(Button::Next), [""; 0]);
        assert_eq!(r.spotify.try_iter().collect::<Vec<_>>(), [Order::Command(Command::Next)]);
        let log = r.press(Button::Src);
        assert_eq!(r.spotify.try_iter().collect::<Vec<_>>(), [Order::Deactivate]);
        assert_eq!(log[0], "playing true", "resumes without reloading");
    }

    #[test]
    fn spotify_presets() {
        let link = "https://open.spotify.com/playlist/1yS9?si=x";
        let mut r = rig(&ABC, Saved { source: Source::Spotify, ..Saved::default() }, link);
        r.spotify.try_iter().count();
        r.press(Button::Band);
        r.press(Button::Num(3));
        assert_eq!(r.run.display().text, "NO LINK");
        r.run.handle(Message::Input(Input::Hold(Button::Num(3))));
        assert_eq!(r.run.display().text, "STORED 3");
        r.press(Button::Num(3));
        assert_eq!(r.spotify.try_iter().collect::<Vec<_>>(), [Order::Open("spotify:playlist:1yS9".into())]);
        let mut r = rig(&ABC, Saved { source: Source::Spotify, ..Saved::default() }, "not a link");
        r.press(Button::Band);
        r.run.handle(Message::Input(Input::Hold(Button::Num(3))));
        assert_eq!(r.run.display().text, "NO LINK");
    }

    #[test]
    fn folder_changes() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Eject);
        let other = r.dir.path().join("other");
        std::fs::create_dir(&other).unwrap();
        r.run.handle(Message::FolderPicked(other.clone()));
        assert_eq!(r.text(), "LOADING");
        assert_eq!(*r.effects.lock().unwrap(), ["scan m", "pick", "scan other"]);
        let stale = Library::scan(&r.at(""));
        r.run.handle(Message::Scanned(r.dir.path().join("m"), stale));
        assert_eq!(r.text(), "LOADING", "an answer about the old folder is ignored");
        r.out.take();
        r.run.handle(Message::Scanned(other.clone(), files(&other, &["z.mp3"])));
        assert!(r.out.take()[0].ends_with("other/z.mp3 0"));
    }

    #[test]
    fn rescan_does_not_interrupt() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Next);
        r.out.take();
        let m = r.dir.path().join("m");
        let same = Library::scan(&m);
        r.run.handle(Message::Scanned(m.clone(), same));
        assert_eq!(r.log(), [""; 0]);
        r.run.handle(Message::Scanned(m.clone(), files(&m, &["bb.mp3"])));
        assert_eq!(r.log(), ["next bb.mp3"]);
    }

    #[test]
    fn quitting_saves() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Next);
        r.audio(AudioEvent::Position(Duration::from_secs(77)));
        r.run.handle(Message::Width(View::Radio, 800.0));
        r.run.handle(Message::Input(Input::Hold(Button::Band)));
        assert_eq!(r.effects.lock().unwrap().last().unwrap(), "quit");
        let s = state::load(&r.dir.path().join("state.toml"));
        assert_eq!((s.radio.track, s.radio.position_secs, s.width), (Some(r.at("b.mp3")), 77, Some(800.0)));
    }

    #[test]
    fn volume_is_set_before_anything_plays() {
        let r = rig(&ABC, Saved { volume: 9, source: Source::Spotify, ..Saved::default() }, "");
        assert_eq!(r.log()[0], "volume 9");
    }

    #[test]
    fn seeking_keeps_the_pause() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Num(4));
        r.out.take();
        r.run.handle(Message::Desktop(Request::Command(Command::Seek(5))));
        assert!(!r.log().contains(&"playing true".into()));
        assert!(!r.run.display().playing);
    }

    #[test]
    fn seeking_after_the_song_was_removed_starts_a_listed_one() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Next);
        r.audio(AudioEvent::Position(Duration::from_secs(20)));
        std::fs::remove_file(r.at("b.mp3")).unwrap();
        let m = r.dir.path().join("m");
        r.run.handle(Message::Scanned(m.clone(), Library::scan(&m)));
        assert_eq!(r.text(), "B");
        r.run.handle(Message::Desktop(Request::Command(Command::Seek(5))));
        assert_eq!(r.text(), "A");
    }

    #[test]
    fn the_desktop_brings_the_window_to_the_front() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.run.handle(Message::Desktop(Request::Raise));
        assert_eq!(r.effects.lock().unwrap().last().unwrap(), "raise");
    }

    #[test]
    fn seeking_works_without_a_known_length() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.audio(AudioEvent::Position(Duration::from_secs(20)));
        r.out.take();
        r.run.handle(Message::Desktop(Request::Command(Command::Seek(5))));
        assert_eq!(r.log()[0], "play a.mp3 25");
    }

    #[test]
    fn a_rescan_gives_unreadable_files_another_chance() {
        let mut r = rig(&["a.mp3"], Saved::default(), "");
        r.audio(AudioEvent::Unreadable(r.at("a.mp3")));
        r.out.take();
        let m = r.dir.path().join("m");
        r.run.handle(Message::Scanned(m.clone(), Library::scan(&m)));
        assert_eq!(r.log()[0], "play a.mp3 0");
    }

    #[test]
    fn saves_changes_whatever_the_source() {
        let mut r = rig(&ABC, Saved { source: Source::Spotify, ..Saved::default() }, "");
        r.run.handle(Message::Width(View::Radio, 640.0));
        r.run.handle(Message::Input(Input::Tick(SAVE_EVERY)));
        assert_eq!(state::load(&r.dir.path().join("state.toml")).width, Some(640.0));
    }

    #[test]
    fn late_events_of_the_previous_song_are_ignored() {
        let mut r = rig(&ABC, Saved { repeat: Repeat::Off, track: Some("c.mp3".into()), ..Saved::default() }, "");
        let old = r.out.1.get();
        r.press(Button::Prev);
        r.run.handle(Message::Audio(old, AudioEvent::Ended));
        r.run.handle(Message::Audio(old, AudioEvent::Position(Duration::from_secs(200))));
        assert_eq!(r.log(), [""; 0]);
        assert!(r.run.display().playing);
        assert_eq!(r.press(Button::Prev)[0], "play a.mp3 0", "still at the start of b");
    }

    fn disc(n: u8, inserted: bool) -> Message {
        let toc: Vec<_> =
            (1..=n + 1).map(|i| crate::disc::Entry { number: i, start: i32::from(i) * 9000, data: false }).collect();
        let tracks = crate::disc::tracks(Path::new("/dev/sr0"), &toc);
        Message::Drive(Drive::Disc { library: Library::from_tracks(tracks), audio: true, inserted })
    }

    #[test]
    fn a_disc_plays_when_it_goes_in_and_usb_goes_on_when_it_comes_out() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.press(Button::Next);
        r.audio(AudioEvent::Position(Duration::from_secs(33)));
        r.out.take();
        r.run.handle(disc(3, true));
        let log = r.log();
        let at = log.iter().position(|l| l == "stop").expect("the USB song is put aside");
        assert!(log[at..].contains(&"play cdda:/dev/sr0/1 0".into()), "{log:?}");
        assert_eq!((r.text().as_str(), r.run.display().source), ("TRACK 1", Source::Cd));
        assert!(r.run.display().playing);
        assert_eq!(r.press(Button::Next)[0], "play cdda:/dev/sr0/2 0");
        assert_eq!(r.text(), "TRACK 2");
        // The keys act on the disc, and scans of the music folder change nothing.
        let m = r.dir.path().join("m");
        r.out.take();
        r.run.handle(Message::Scanned(m.clone(), files(&m, &["d.mp3"])));
        assert_eq!(r.log(), [""; 0]);
        assert_eq!(r.press(Button::Eject), ["stop", "playing false"]);
        assert_eq!(r.effects.lock().unwrap().last().unwrap(), "eject");
        r.run.handle(Message::Drive(Drive::Open));
        assert!(r.log().contains(&"play b.mp3 33".into()));
        assert_eq!(r.text(), "B");
    }

    #[test]
    fn the_disc_source_without_a_disc() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.run.handle(Message::Drive(Drive::Empty));
        r.press(Button::Src);
        assert_eq!(r.text(), "NO DISC");
        for b in [Button::Num(4), Button::Next, Button::Num(3), Button::Num(1)] {
            assert!(!r.press(b).iter().any(|l| l.starts_with("play ")));
            assert_eq!(r.text(), "NO DISC");
        }
        // Then one goes in.
        r.run.handle(Message::Drive(Drive::Loading));
        assert_eq!(r.text(), "LOADING");
        r.out.take();
        r.run.handle(disc(2, true));
        assert!(r.log().contains(&"play cdda:/dev/sr0/1 0".into()));
    }

    #[test]
    fn a_disc_that_would_not_come_out_plays_on() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.run.handle(disc(2, true));
        r.audio(AudioEvent::Position(Duration::from_secs(9)));
        r.press(Button::Eject);
        r.run.handle(Message::Drive(Drive::Stuck));
        assert_eq!(r.run.display().text, "EJECT ERROR");
        assert_eq!(r.press(Button::Num(4))[0], "play cdda:/dev/sr0/1 9");
    }

    #[test]
    fn a_disc_that_was_already_in_starts_only_if_it_was_playing() {
        let mut r = rig(&ABC, Saved::default(), "");
        r.out.take();
        r.run.handle(disc(2, false));
        assert_eq!(r.log(), [""; 0]);
        let mut r = rig(&ABC, Saved { source: Source::Cd, ..Saved::default() }, "");
        assert!(!r.log().iter().any(|l| l.starts_with("play ")));
        r.run.handle(disc(2, false));
        assert!(r.log().contains(&"play cdda:/dev/sr0/1 0".into()));
    }

    #[test]
    fn without_a_drive_a_stored_disc_source_falls_back() {
        let mut r = rig(&ABC, Saved { source: Source::Cd, ..Saved::default() }, "");
        r.run.handle(Message::Drive(Drive::Missing));
        assert!(r.log().contains(&"play a.mp3 0".into()));
    }
}
