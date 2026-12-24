//! Shows OneDIN to the desktop as a media player while it plays local files,
//! so media keys and the system's media controls work.
use crate::core::{Button, Command, Input, Track};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::blocking::Connection;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

pub const BUS_NAME: &str = "org.mpris.MediaPlayer2.onedin";
const PATH: &str = "/org/mpris/MediaPlayer2";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Input(Input),
    Command(Command),
}

type Send = Arc<dyn Fn(Request) + std::marker::Send + Sync>;

#[derive(Default)]
struct Now {
    track: Track,
    cover: Option<PathBuf>,
    playing: bool,
    position: Duration,
}

struct Root(Send);

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {}
    fn quit(&self) {
        self.0(Request::Command(Command::Quit));
    }
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "OneDIN"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "onedin"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![]
    }
}

struct Player {
    now: Arc<Mutex<Now>>,
    send: Send,
}

impl Player {
    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().expect("no panics while holding it")
    }
    fn press(&self, button: Button) {
        (self.send)(Request::Input(Input::Press(button)));
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.press(Button::Next);
    }
    fn previous(&self) {
        self.press(Button::Prev);
    }
    fn play_pause(&self) {
        self.press(Button::Num(4));
    }
    fn play(&self) {
        if !self.now().playing {
            self.press(Button::Num(4));
        }
    }
    fn pause(&self) {
        if self.now().playing {
            self.press(Button::Num(4));
        }
    }
    fn stop(&self) {
        self.pause();
    }
    fn seek(&self, offset: i64) {
        (self.send)(Request::Command(Command::Seek((offset / 1_000_000) as i32)));
    }
    fn set_position(&self, _track: ObjectPath<'_>, position: i64) {
        let delta = position / 1_000_000 - self.now().position.as_secs() as i64;
        (self.send)(Request::Command(Command::Seek(delta as i32)));
    }
    fn open_uri(&self, _uri: &str) {}

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        if self.now().playing { "Playing" } else { "Paused" }
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let now = self.now();
        let mut map: HashMap<String, Value<'_>> = HashMap::new();
        let id = ObjectPath::from_static_str_unchecked("/org/onedin/track");
        map.insert("mpris:trackid".into(), id.into());
        map.insert("mpris:length".into(), (now.track.length.as_micros() as i64).into());
        map.insert("xesam:title".into(), now.track.title.clone().into());
        map.insert("xesam:artist".into(), vec![now.track.artist.clone()].into());
        map.insert("xesam:album".into(), now.track.album.clone().into());
        if let Some(cover) = &now.cover {
            map.insert("mpris:artUrl".into(), format!("file://{}", cover.display()).into());
        }
        map.into_iter().filter_map(|(k, v)| Some((k, v.try_into_owned().ok()?))).collect()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.now().position.as_micros() as i64
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

pub struct Publisher {
    connection: Connection,
    now: Arc<Mutex<Now>>,
    cover_dir: PathBuf,
    visible: bool,
}

impl Publisher {
    pub fn new(
        connection: Connection,
        cover_dir: PathBuf,
        send: impl Fn(Request) + std::marker::Send + Sync + 'static,
    ) -> zbus::Result<Self> {
        let (now, send): (Arc<Mutex<Now>>, Send) = (Arc::default(), Arc::new(send));
        connection.object_server().at(PATH, Root(send.clone()))?;
        connection.object_server().at(PATH, Player { now: now.clone(), send })?;
        Ok(Self { connection, now, cover_dir, visible: false })
    }

    pub fn set_visible(&mut self, visible: bool) {
        if self.visible == visible {
            return;
        }
        let done = if visible {
            self.connection.request_name(BUS_NAME)
        } else {
            self.connection.release_name(BUS_NAME).map(drop)
        };
        match done {
            Ok(()) => self.visible = visible,
            Err(e) => eprintln!("media controls: {e}"),
        }
    }

    pub fn set_track(&self, track: &Track) {
        let cover = track.path.as_deref().and_then(crate::library::cover).and_then(|data| self.store(&data));
        {
            let mut now = self.now();
            (now.track, now.cover, now.position) = (track.clone(), cover, Duration::ZERO);
        }
        self.changed(async |p, e| p.metadata_changed(e).await);
    }

    pub fn set_playing(&self, playing: bool) {
        self.now().playing = playing;
        self.changed(async |p, e| p.playback_status_changed(e).await);
    }

    pub fn set_position(&self, position: Duration) {
        self.now().position = position;
    }

    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().expect("no panics while holding it")
    }

    /// The desktop caches pictures by name, so two files take turns.
    fn store(&self, data: &[u8]) -> Option<PathBuf> {
        let last = self.now().cover.take();
        let mut path = self.cover_dir.join("cover-a");
        if last.as_ref() == Some(&path) {
            path = self.cover_dir.join("cover-b");
        }
        std::fs::create_dir_all(&self.cover_dir)
            .and_then(|()| std::fs::write(&path, data))
            .inspect_err(|e| eprintln!("cannot store the cover: {e}"))
            .ok()?;
        Some(path)
    }

    fn changed(&self, emit: impl AsyncFnOnce(&Player, &zbus::object_server::SignalEmitter<'_>) -> zbus::Result<()>) {
        let result = self.connection.object_server().interface::<_, Player>(PATH).and_then(|player| {
            let emitter = player.signal_emitter().to_owned();
            zbus::block_on(emit(&player.get(), &emitter))
        });
        if let Err(e) = result {
            eprintln!("media controls: {e}");
        }
    }
}
