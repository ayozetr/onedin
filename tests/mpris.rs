//! Spotify control and publishing, on a private session bus with a stand-in player.
use onedin::core::{Button, Command as Cmd, Input, PlayerEvent, Repeat, Track};
use onedin::publish::{Publisher, Request, is_first};
use onedin::spotify::{Config, Order, parse_link, start};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, Proxy, connection::Builder};
use zbus::zvariant::{OwnedValue, Value};

const NAME: &str = "org.mpris.MediaPlayer2.fake";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

struct Bus(Child, String);
impl Bus {
    fn new() -> Self {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        Self(child, line.trim().to_owned())
    }
    fn connect(&self) -> Connection {
        Builder::address(self.1.as_str()).unwrap().build().unwrap()
    }
}
impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Fake {
    title: String,
    artist: Vec<String>,
    status: String,
    volume: f64,
    shuffle: bool,
    can_seek: bool,
    log: Vec<String>,
}
struct Player(Arc<Mutex<Fake>>);
impl Player {
    fn log(&self, s: impl Into<String>) {
        self.0.lock().unwrap().log.push(s.into());
    }
}
#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn play(&self) {
        self.log("Play");
        self.0.lock().unwrap().status = "Playing".into();
    }
    fn pause(&self) {
        self.log("Pause");
    }
    fn play_pause(&self) {
        self.log("PlayPause");
    }
    fn next(&self) {
        self.log("Next");
    }
    fn previous(&self) {
        self.log("Previous");
    }
    fn seek(&self, by: i64) {
        self.log(format!("Seek {by}"));
    }
    fn open_uri(&self, uri: String) {
        self.log(format!("Open {uri}"));
    }
    #[zbus(property)]
    fn playback_status(&self) -> String {
        self.0.lock().unwrap().status.clone()
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let f = self.0.lock().unwrap();
        let mut m: HashMap<String, Value<'_>> = HashMap::new();
        m.insert("xesam:title".into(), f.title.clone().into());
        m.insert("xesam:artist".into(), f.artist.clone().into());
        m.insert("mpris:length".into(), 100_000_000u64.into());
        m.into_iter().map(|(k, v)| (k, v.try_into_owned().unwrap())).collect()
    }
    #[zbus(property)]
    fn position(&self) -> i64 {
        97_000_000
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.0.lock().unwrap().can_seek
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.0.lock().unwrap().volume
    }
    #[zbus(property)]
    fn set_volume(&self, v: f64) {
        self.log(format!("Volume {v:.3}"));
        self.0.lock().unwrap().volume = v;
    }
    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.0.lock().unwrap().shuffle
    }
    #[zbus(property)]
    fn set_shuffle(&self, v: bool) {
        self.log(format!("Shuffle {v}"));
    }
    #[zbus(property)]
    fn loop_status(&self) -> String {
        "Playlist".into()
    }
    #[zbus(property)]
    fn set_loop_status(&self, v: String) {
        self.log(format!("Loop {v}"));
    }
}

fn fake() -> Arc<Mutex<Fake>> {
    Arc::new(Mutex::new(Fake {
        title: "One".into(),
        artist: vec!["A".into(), "B".into()],
        status: "Paused".into(),
        volume: 0.5,
        shuffle: true,
        can_seek: true,
        log: vec![],
    }))
}
fn serve(bus: &Bus, fake: &Arc<Mutex<Fake>>) -> Connection {
    let c = bus.connect();
    c.object_server().at(PATH, Player(fake.clone())).unwrap();
    c.request_name(NAME).unwrap();
    c
}
fn control(bus: &Bus, timeout: Duration) -> (Sender<Order>, Receiver<PlayerEvent>, Arc<Mutex<u32>>) {
    let (tx, rx) = channel();
    let launched = Arc::new(Mutex::new(0));
    let count = launched.clone();
    let launch = Box::new(move || {
        *count.lock().unwrap() += 1;
        Ok(())
    });
    let config = Config { bus_name: NAME.into(), launch, launch_timeout: timeout };
    let orders = start(bus.connect(), config, move |e| drop(tx.send(e)));
    (orders, rx, launched)
}
#[track_caller]
fn wait(rx: &Receiver<PlayerEvent>, want: impl Fn(&PlayerEvent) -> bool) -> PlayerEvent {
    let end = Instant::now() + Duration::from_secs(5);
    let mut seen = vec![];
    while let Ok(e) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if want(&e) {
            return e;
        }
        seen.push(e);
    }
    panic!("not seen; got {seen:?}");
}
#[track_caller]
fn wait_log(f: &Arc<Mutex<Fake>>, want: &str) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f.lock().unwrap().log.iter().any(|l| l == want) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{want} not called: {:?}", f.lock().unwrap().log);
}

#[test]
fn follows_metadata_and_adverts() {
    let (bus, f) = (Bus::new(), fake());
    let _c = serve(&bus, &f);
    let (orders, rx, launched) = control(&bus, Duration::from_secs(1));
    orders.send(Order::Activate).unwrap();
    let PlayerEvent::Track(t) = wait(&rx, |e| matches!(e, PlayerEvent::Track(_))) else { unreachable!() };
    assert_eq!((t.title.as_str(), t.artist.as_str(), t.length.as_secs()), ("One", "A, B", 100));
    wait(&rx, |e| *e == PlayerEvent::Position(Duration::from_secs(97)));
    wait(&rx, |e| *e == PlayerEvent::Volume(31));
    wait(&rx, |e| *e == PlayerEvent::Modes { shuffle: true, repeat: Repeat::All });
    wait(&rx, |e| *e == PlayerEvent::Playing(true));
    wait_log(&f, "Play");
    (f.lock().unwrap().title, f.lock().unwrap().artist) = ("Advert".into(), vec![]);
    let PlayerEvent::Track(t) = wait(&rx, |e| matches!(e, PlayerEvent::Track(_))) else { unreachable!() };
    assert_eq!((t.title.as_str(), t.artist.as_str()), ("Advert", ""));
    assert_eq!(*launched.lock().unwrap(), 0);
}

#[test]
fn commands_reach_the_player() {
    let (bus, f) = (Bus::new(), fake());
    let _c = serve(&bus, &f);
    let (orders, rx, _) = control(&bus, Duration::from_secs(1));
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| matches!(e, PlayerEvent::Track(_)));
    for (command, want) in [
        (Cmd::PlayPause, "PlayPause"),
        (Cmd::Next, "Next"),
        (Cmd::Prev, "Previous"),
        (Cmd::Restart, "Seek -97000000"),
        (Cmd::Seek(-5), "Seek -5000000"),
        (Cmd::Seek(5), "Seek 2000000"),
        (Cmd::SetVolume(62), "Volume 1.000"),
        (Cmd::SetShuffle(false), "Shuffle false"),
        (Cmd::SetRepeat(Repeat::One), "Loop Track"),
    ] {
        orders.send(Order::Command(command)).unwrap();
        wait_log(&f, want);
    }
    orders.send(Order::Open("spotify:playlist:x".into())).unwrap();
    wait_log(&f, "Open spotify:playlist:x");
    f.lock().unwrap().can_seek = false;
    orders.send(Order::Command(Cmd::Restart)).unwrap();
    wait(&rx, |e| *e == PlayerEvent::Unsupported);
    orders.send(Order::Deactivate).unwrap();
    wait_log(&f, "Pause");
}

#[test]
fn starts_a_closed_player_and_gives_up() {
    let bus = Bus::new();
    let (orders, rx, launched) = control(&bus, Duration::from_millis(900));
    let begun = Instant::now();
    orders.send(Order::Activate).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), PlayerEvent::Loading);
    assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), PlayerEvent::NoSpotify);
    assert!(begun.elapsed() >= Duration::from_millis(900));
    assert_eq!(*launched.lock().unwrap(), 1);
    // Trying again works once it is there, and so does noticing that it quit.
    let f = fake();
    let c = serve(&bus, &f);
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| matches!(e, PlayerEvent::Track(_)));
    drop(c);
    wait(&rx, |e| *e == PlayerEvent::NoSpotify);
}

#[test]
fn a_playlist_starts_a_closed_player() {
    let bus = Bus::new();
    let (orders, rx, launched) = control(&bus, Duration::from_secs(10));
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| *e == PlayerEvent::Loading);
    orders.send(Order::Open("spotify:playlist:x".into())).unwrap();
    let f = fake();
    let _c = serve(&bus, &f);
    wait_log(&f, "Open spotify:playlist:x");
    assert!(!f.lock().unwrap().log.contains(&"Play".to_owned()));
    assert_eq!(*launched.lock().unwrap(), 1);
}

#[test]
fn a_playlist_after_it_quit_starts_it_again() {
    let bus = Bus::new();
    let (orders, rx, launched) = control(&bus, Duration::from_millis(1500));
    let f = fake();
    let c = serve(&bus, &f);
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| matches!(e, PlayerEvent::Track(_)));
    drop(c);
    wait(&rx, |e| *e == PlayerEvent::NoSpotify);
    orders.send(Order::Open("spotify:album:y".into())).unwrap();
    wait(&rx, |e| *e == PlayerEvent::Loading);
    f.lock().unwrap().log.clear();
    let _c = serve(&bus, &f);
    wait_log(&f, "Open spotify:album:y");
    assert_eq!(*launched.lock().unwrap(), 1);
}

#[test]
fn only_one_at_a_time() {
    let bus = Bus::new();
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let first = bus.connect();
    assert!(is_first(&first));
    let _p = Publisher::new(first, dir.path().into(), move |r| tx.lock().unwrap().send(r).unwrap()).unwrap();
    assert!(!is_first(&bus.connect()));
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(Request::Raise));
}

#[test]
fn the_desktop_sees_jumps_and_has_the_controls() {
    let bus = Bus::new();
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let mut p = Publisher::new(bus.connect(), dir.path().into(), move |r| tx.lock().unwrap().send(r).unwrap()).unwrap();
    p.set_visible(true);
    p.set_controls(31, false, Repeat::One);
    let client = bus.connect();
    let proxy = Proxy::new(&client, onedin::publish::BUS_NAME, PATH, PLAYER).unwrap();
    let mut seeked = proxy.receive_signal("Seeked").unwrap();
    for ms in [250, 500, 750, 20_000, 20_250] {
        p.set_position(Duration::from_millis(ms));
    }
    assert_eq!(seeked.next().unwrap().body().deserialize::<i64>().unwrap(), 20_000_000);
    assert_eq!(proxy.get_property::<f64>("Volume").unwrap(), 0.5);
    assert_eq!(proxy.get_property::<String>("LoopStatus").unwrap(), "Track");
    proxy.set_property("Volume", 1.0f64).unwrap();
    proxy.set_property("Shuffle", false).unwrap();
    proxy.set_property("Shuffle", true).unwrap();
    proxy.set_property("LoopStatus", "Playlist").unwrap();
    let got: Vec<Request> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let press = |b| Request::Input(Input::Press(b));
    let repeat = press(Button::Repeat);
    assert_eq!(got, [Request::Input(Input::Volume(62)), press(Button::Func), repeat.clone(), repeat]);
}

#[test]
fn slow_start() {
    let bus = Bus::new();
    let (orders, rx, _) = control(&bus, Duration::from_secs(10));
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| *e == PlayerEvent::Loading);
    std::thread::sleep(Duration::from_millis(700));
    let f = fake();
    let _c = serve(&bus, &f);
    wait(&rx, |e| matches!(e, PlayerEvent::Track(_)));
    wait_log(&f, "Play");
}

#[test]
fn links() {
    let want = Some("spotify:playlist:1yS9".to_owned());
    for ok in [
        "https://open.spotify.com/playlist/1yS9?si=d118",
        " https://open.spotify.com/intl-es/playlist/1yS9/ \n",
        "spotify:playlist:1yS9",
    ] {
        assert_eq!(parse_link(ok), want, "{ok}");
    }
    for bad in [
        "",
        "hello",
        "https://example.com/playlist/1",
        "https://open.spotify.com/user/x",
        "spotify:playlist:",
        "spotify:playlist:a/b",
        "https://open.spotify.com/playlist/",
    ] {
        assert_eq!(parse_link(bad), None, "{bad}");
    }
}

#[test]
fn publishes_the_local_track() {
    let bus = Bus::new();
    let dir = tempfile::tempdir().unwrap();
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    let send = move |r| tx.lock().unwrap().send(r).unwrap();
    let mut p = Publisher::new(bus.connect(), dir.path().into(), send).unwrap();
    let client = bus.connect();
    let name = onedin::publish::BUS_NAME;
    let proxy = || Proxy::new(&client, name, PATH, PLAYER).unwrap();
    assert!(proxy().get_property::<String>("PlaybackStatus").is_err(), "hidden at first");
    p.set_visible(true);
    p.set_track(&Track { title: "Rakata".into(), length: Duration::from_secs(9), ..Track::default() });
    p.set_playing(true);
    p.set_position(Duration::from_secs(4));
    assert_eq!(proxy().get_property::<String>("PlaybackStatus").unwrap(), "Playing");
    assert_eq!(proxy().get_property::<i64>("Position").unwrap(), 4_000_000);
    let meta = proxy().get_property::<HashMap<String, OwnedValue>>("Metadata").unwrap();
    assert_eq!(meta["xesam:title"].downcast_ref::<&str>().unwrap(), "Rakata");
    proxy().call_method("Next", &()).unwrap();
    proxy().call_method("Pause", &()).unwrap();
    proxy().call_method("Play", &()).unwrap();
    proxy().call_method("Seek", &(-3_000_000i64,)).unwrap();
    let got: Vec<Request> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let press = |b| Request::Input(Input::Press(b));
    assert_eq!(got, [press(Button::Next), press(Button::Num(4)), Request::Command(Cmd::Seek(-3))]);
    p.set_visible(false);
    assert!(proxy().get_property::<String>("PlaybackStatus").is_err());
}

#[test]
fn notices_spotify_coming_back() {
    let bus = Bus::new();
    let (orders, rx, launched) = control(&bus, Duration::from_millis(300));
    orders.send(Order::Activate).unwrap();
    wait(&rx, |e| *e == PlayerEvent::NoSpotify);
    let f = fake();
    let c = serve(&bus, &f);
    wait(&rx, |e| matches!(e, PlayerEvent::Track(_)));
    drop(c);
    wait(&rx, |e| *e == PlayerEvent::NoSpotify);
    std::thread::sleep(Duration::from_millis(900));
    assert!(!rx.try_iter().any(|e| e == PlayerEvent::NoSpotify), "said once");
    orders.send(Order::Command(Cmd::PlayPause)).unwrap();
    wait(&rx, |e| *e == PlayerEvent::Loading);
    assert_eq!(*launched.lock().unwrap(), 2, "play starts it again");
}

#[test]
fn ignored_modes_are_corrected() {
    let (bus, f) = (Bus::new(), fake());
    let _c = serve(&bus, &f);
    let (orders, rx, _) = control(&bus, Duration::from_secs(1));
    orders.send(Order::Activate).unwrap();
    let modes = PlayerEvent::Modes { shuffle: true, repeat: Repeat::All };
    wait(&rx, |e| *e == modes);
    orders.send(Order::Command(Cmd::SetShuffle(false))).unwrap();
    wait(&rx, |e| *e == modes);
}
