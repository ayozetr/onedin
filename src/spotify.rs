//! Drives the Spotify desktop app over MPRIS. The sound is Spotify's own.
use crate::core::{Command, MAX_VOLUME, PlayerEvent, Repeat, Track};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, Proxy, fdo::DBusProxy};
use zbus::zvariant::{OwnedValue, Value};

pub const BUS_NAME: &str = "org.mpris.MediaPlayer2.spotify";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const POLL: Duration = Duration::from_millis(400);
/// Spotify reports a change late; until then its old value would undo ours on screen.
const SETTLE: Duration = Duration::from_millis(1500);
/// A freshly started Spotify ignores "play" until it has loaded.
const PLAY_RETRY: Duration = Duration::from_secs(2);
const PLAY_ATTEMPTS: u8 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Activate,
    Deactivate,
    Command(Command),
    /// A `spotify:` address.
    Open(String),
}

pub struct Config {
    pub bus_name: String,
    /// Starts the app when it is not running.
    pub launch: Box<dyn Fn() -> std::io::Result<()> + Send>,
    pub launch_timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bus_name: BUS_NAME.into(),
            launch: Box::new(|| {
                let mut child = std::process::Command::new("spotify")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()?;
                // Collects the process when it exits; Spotify outlives us otherwise.
                std::thread::spawn(move || child.wait());
                Ok(())
            }),
            launch_timeout: Duration::from_secs(20),
        }
    }
}

/// Turns a shared link or address into a `spotify:` address.
pub fn parse_link(text: &str) -> Option<String> {
    let text = text.trim();
    let mut parts: Vec<&str> = if let Some(rest) = text.strip_prefix("spotify:") {
        rest.split(':').collect()
    } else {
        let rest = text.strip_prefix("https://open.spotify.com/")?;
        rest.split(['?', '#']).next()?.trim_end_matches('/').split('/').collect()
    };
    if parts.first().is_some_and(|p| p.starts_with("intl-")) {
        parts.remove(0);
    }
    let [kind, id] = parts[..] else { return None };
    let known = matches!(kind, "playlist" | "album" | "artist" | "track");
    (known && !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| format!("spotify:{kind}:{id}"))
}

/// Starts the control thread. It stops when the returned sender is dropped.
pub fn start(
    connection: Connection,
    config: Config,
    on_event: impl FnMut(PlayerEvent) + Send + 'static,
) -> Sender<Order> {
    let (tx, rx) = channel();
    let mut worker = Worker {
        connection,
        config,
        on_event: Box::new(on_event),
        active: false,
        starting: None,
        play: None,
        wanted: None,
        quiet_volume: None,
        quiet_modes: None,
        last: Seen::default(),
        missing: false,
    };
    std::thread::Builder::new()
        .name("spotify".into())
        .spawn(move || worker.run(&rx))
        .expect("the system can start a thread");
    tx
}

/// What was last reported, so that only changes are sent on.
#[derive(Default)]
struct Seen {
    track: Option<Track>,
    playing: Option<bool>,
    modes: Option<(bool, Repeat)>,
    volume: Option<u8>,
}

struct Worker {
    connection: Connection,
    config: Config,
    on_event: Box<dyn FnMut(PlayerEvent) + Send>,
    active: bool,
    /// Launched, and when to give up on it.
    starting: Option<Instant>,
    /// Attempts left to get it playing, and when to try next.
    play: Option<(u8, Instant)>,
    /// What to open instead of playing on, and whether it was asked to.
    wanted: Option<(String, bool)>,
    quiet_volume: Option<Instant>,
    quiet_modes: Option<Instant>,
    last: Seen,
    /// Its absence has been reported.
    missing: bool,
}

impl Worker {
    fn run(&mut self, orders: &Receiver<Order>) {
        loop {
            // Nothing to watch while another source is on.
            let order = if self.active {
                orders.recv_timeout(POLL)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match order {
                Ok(order) => self.order(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.active {
                self.poll();
            }
        }
    }

    fn order(&mut self, order: Order) {
        match order {
            Order::Activate => {
                self.active = true;
                self.last = Seen::default();
                self.play = Some((PLAY_ATTEMPTS, Instant::now()));
                self.missing = false;
                if !self.running() {
                    self.launch();
                }
            }
            Order::Deactivate => {
                (self.active, self.starting, self.play, self.wanted) = (false, None, None, None);
                if self.running()
                    && let Err(e) = self.call("Pause", &())
                {
                    eprintln!("spotify: {e}");
                }
            }
            Order::Open(uri) if self.starting.is_some() => self.wanted = Some((uri, false)),
            Order::Open(uri) if !self.running() => {
                self.wanted = Some((uri, false));
                self.launch();
            }
            Order::Open(uri) => {
                (self.play, self.wanted) = (None, None);
                self.report(|w| w.call("OpenUri", &(uri.as_str(),)));
            }
            Order::Command(Command::PlayPause) if self.missing && !self.running() => self.launch(),
            Order::Command(command) => {
                // While it starts, nothing can be done with it, so what was wanted still is.
                if self.starting.is_none() {
                    (self.play, self.wanted) = (None, None);
                }
                self.report(|w| w.command(command));
            }
        }
    }

    /// Runs an action; a refusal is shown on the display.
    fn report(&mut self, action: impl FnOnce(&mut Self) -> zbus::Result<()>) {
        if self.starting.is_some() || !self.running() {
            return;
        }
        if let Err(e) = action(self) {
            eprintln!("spotify: {e}");
            (self.on_event)(PlayerEvent::Unsupported);
        }
    }

    fn command(&mut self, command: Command) -> zbus::Result<()> {
        match command {
            Command::PlayPause => self.call("PlayPause", &()),
            Command::Next => self.call("Next", &()),
            Command::Prev => self.call("Previous", &()),
            Command::Restart => self.seek_to(|_, _| Duration::ZERO),
            Command::Seek(secs) => self.seek_to(|now, length| {
                let step = Duration::from_secs(secs.unsigned_abs().into());
                let to = if secs < 0 { now.saturating_sub(step) } else { now + step };
                to.min(length.saturating_sub(Duration::from_secs(1)))
            }),
            Command::SetVolume(v) => {
                self.quiet_volume = Some(Instant::now() + SETTLE);
                self.last.volume = Some(v);
                self.set("Volume", f64::from(v) / f64::from(MAX_VOLUME))
            }
            Command::SetShuffle(on) => {
                self.expect_modes();
                self.set("Shuffle", on)
            }
            Command::SetRepeat(repeat) => {
                self.expect_modes();
                let name = match repeat {
                    Repeat::Off => "None",
                    Repeat::All => "Playlist",
                    Repeat::One => "Track",
                };
                self.set("LoopStatus", name)
            }
            other => {
                eprintln!("spotify cannot do {other:?}");
                Ok(())
            }
        }
    }

    fn seek_to(&mut self, target: impl FnOnce(Duration, Duration) -> Duration) -> zbus::Result<()> {
        let player = self.player()?;
        if !player.get_property::<bool>("CanSeek")? {
            return Err(zbus::Error::Failure("this track cannot seek".into()));
        }
        let now = Duration::from_micros(player.get_property::<i64>("Position")?.max(0) as u64);
        let length = self.last.track.as_ref().map(|t| t.length).filter(|l| !l.is_zero()).unwrap_or(Duration::MAX);
        let delta = target(now, length).as_micros() as i64 - now.as_micros() as i64;
        self.call("Seek", &(delta,))
    }

    fn poll(&mut self) {
        if !self.running() {
            match self.starting {
                Some(deadline) if Instant::now() < deadline => {}
                _ if self.missing => {}
                _ => self.gone(),
            }
            return;
        }
        self.missing = false;
        if self.starting.take().is_some() {
            self.play = Some((PLAY_ATTEMPTS, Instant::now()));
        }
        let properties = self.player().and_then(|p| {
            let all =
                Proxy::new(&self.connection, p.destination().to_owned(), PATH, "org.freedesktop.DBus.Properties")?;
            all.call::<_, _, HashMap<String, OwnedValue>>("GetAll", &(PLAYER,))
        });
        match properties {
            Ok(properties) => self.follow(&properties),
            Err(e) => eprintln!("spotify: {e}"),
        }
    }

    fn follow(&mut self, p: &HashMap<String, OwnedValue>) {
        let playing = p.get("PlaybackStatus").and_then(text) == Some("Playing");
        // A freshly started Spotify may play on by itself before it is asked for the right thing.
        if playing && self.wanted.as_ref().is_none_or(|(_, asked)| *asked) {
            (self.play, self.wanted) = (None, None);
        } else if let Some((left, at)) = self.play
            && Instant::now() >= at
        {
            self.play = (left > 1).then(|| (left - 1, Instant::now() + PLAY_RETRY));
            let result = match &mut self.wanted {
                Some((uri, asked)) => {
                    *asked = true;
                    let uri = uri.clone();
                    self.call("OpenUri", &(uri.as_str(),))
                }
                None => self.call("Play", &()),
            };
            if let Err(e) = result {
                eprintln!("spotify: {e}");
            }
        }
        let track = p.get("Metadata").and_then(|m| HashMap::try_from(m.try_clone().ok()?).ok()).map(|m| track(&m));
        // An empty track means "still loading", unless there was one before.
        if let Some(track) = track
            && self.last.track.as_ref() != Some(&track)
        {
            self.last.track = Some(track.clone());
            (self.on_event)(PlayerEvent::Track(track));
        }
        if self.last.playing != Some(playing) {
            self.last.playing = Some(playing);
            (self.on_event)(PlayerEvent::Playing(playing));
        }
        if let Some(position) = p.get("Position").and_then(|v| i64::try_from(v).ok()) {
            (self.on_event)(PlayerEvent::Position(Duration::from_micros(position.max(0) as u64)));
        }
        let settled = |quiet: &mut Option<Instant>| {
            if quiet.is_some_and(|until| Instant::now() < until) {
                return false;
            }
            *quiet = None;
            true
        };
        if settled(&mut self.quiet_volume)
            && let Some(volume) = p.get("Volume").and_then(|v| f64::try_from(v).ok())
        {
            let volume = (volume.clamp(0.0, 1.0) * f64::from(MAX_VOLUME)).round() as u8;
            if self.last.volume != Some(volume) {
                self.last.volume = Some(volume);
                (self.on_event)(PlayerEvent::Volume(volume));
            }
        }
        if settled(&mut self.quiet_modes) {
            let shuffle = p.get("Shuffle").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
            let repeat = match p.get("LoopStatus").and_then(text) {
                Some("Track") => Repeat::One,
                Some("Playlist") => Repeat::All,
                _ => Repeat::Off,
            };
            if self.last.modes != Some((shuffle, repeat)) {
                self.last.modes = Some((shuffle, repeat));
                (self.on_event)(PlayerEvent::Modes { shuffle, repeat });
            }
        }
    }

    fn gone(&mut self) {
        // Stays active: it is picked up again as soon as it appears.
        (self.missing, self.starting, self.play, self.last) = (true, None, None, Seen::default());
        self.wanted = None;
        (self.on_event)(PlayerEvent::NoSpotify);
    }

    fn launch(&mut self) {
        (self.on_event)(PlayerEvent::Loading);
        match (self.config.launch)() {
            Ok(()) => self.starting = Some(Instant::now() + self.config.launch_timeout),
            Err(e) => {
                eprintln!("cannot start Spotify: {e}");
                self.gone();
            }
        }
    }

    /// Reports the modes again once settled, in case Spotify ignored the change.
    fn expect_modes(&mut self) {
        self.quiet_modes = Some(Instant::now() + SETTLE);
        self.last.modes = None;
    }

    fn running(&self) -> bool {
        let name = self.config.bus_name.as_str().try_into();
        DBusProxy::new(&self.connection).and_then(|bus| Ok(bus.name_has_owner(name?)?)).unwrap_or_else(|e| {
            eprintln!("session bus: {e}");
            false
        })
    }

    fn player(&self) -> zbus::Result<Proxy<'static>> {
        // Properties are always read fresh, so nothing needs to be cached.
        zbus::blocking::proxy::Builder::new(&self.connection)
            .destination(self.config.bus_name.clone())?
            .path(PATH)?
            .interface(PLAYER)?
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
    }

    fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(&self, method: &str, body: &B) -> zbus::Result<()> {
        self.player()?.call_method(method, body).map(drop)
    }

    fn set<'a>(&self, property: &str, value: impl Into<Value<'a>>) -> zbus::Result<()> {
        Ok(self.player()?.set_property(property, value.into())?)
    }
}

fn text(value: &OwnedValue) -> Option<&str> {
    value.downcast_ref::<&str>().ok()
}

fn track(meta: &HashMap<String, OwnedValue>) -> Track {
    let string = |key: &str| meta.get(key).and_then(text).unwrap_or_default().trim().to_owned();
    let number = |key: &str| meta.get(key).and_then(|v| i32::try_from(v).ok()).and_then(|n| u32::try_from(n).ok());
    let artists = meta.get("xesam:artist").and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok());
    // The specification says i64; Spotify sends u64.
    let length = meta
        .get("mpris:length")
        .map_or(0, |v| u64::try_from(v).unwrap_or_else(|_| i64::try_from(v).map_or(0, |n| n.max(0) as u64)));
    Track {
        title: string("xesam:title"),
        artist: artists.unwrap_or_default().join(", ").trim_matches([',', ' ']).to_owned(),
        album: string("xesam:album"),
        number: number("xesam:trackNumber"),
        disc: number("xesam:discNumber"),
        length: Duration::from_micros(length),
        ..Track::default()
    }
}
