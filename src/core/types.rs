use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// Characters on the LCD's main line.
pub const LCD_WIDTH: usize = 12;
pub const MAX_VOLUME: u8 = 62;
/// What the sliders of the graphic equaliser reach, in dB.
pub const GRAPHIC_LIMIT: i8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Source {
    #[default]
    Usb,
    Cd,
    Spotify,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Self::Usb => "USB",
            Self::Cd => "CD",
            Self::Spotify => "SPOTIFY",
        }
    }
}

/// The disc drive, as far as the radio cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    Missing,
    Open,
    Empty,
    /// A disc is being looked at.
    Loading,
    Disc {
        /// There is music on it.
        playable: bool,
        /// Music straight on the disc, so there are no folders.
        audio: bool,
        /// Put in while the program runs.
        inserted: bool,
    },
    /// The disc would not come out.
    Stuck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Src,
    Dial,
    Search,
    Band,
    Disp,
    Back,
    Eject,
    /// Choose the music folder; only on the keyboard.
    Folder,
    Phone,
    Prev,
    Next,
    Num(u8),
    // Keys that only the blue faceplate has.
    Pause,
    Up,
    Down,
    Left,
    Right,
    /// Browse and confirm; held, the menu.
    Enter,
    Audio,
    /// The next equaliser curve.
    Eq,
    SuperBass,
    /// Shuffle; held, repeat.
    Func,
    Clock,
    /// Keys 1-6 where they always open playlists on Spotify.
    Key(u8),
    // And those of the chrome one.
    /// Menu and confirm; held, browse.
    Menu,
    Mute,
    Brighter,
    Dimmer,
    // And those of the cassette one.
    /// Straight to a source.
    Go(Source),
    Repeat,
    /// Pushes the tape out, or back in.
    Tape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Repeat {
    Off,
    #[default]
    All,
    One,
}

/// The sliders at 60, 250, 1000, 3500 and 10 000 Hz, in dB.
pub type Graphic = [i8; 5];

/// Band gains in dB, each within -6..=6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Eq3 {
    pub bass: i8,
    pub mid: i8,
    pub treble: i8,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Track {
    pub path: Option<PathBuf>,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Whose album it is, if the file says so.
    pub album_artist: String,
    pub number: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    pub genre: String,
    pub length: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryId {
    Folders,
    Artists,
    Albums,
    Songs,
    Folder(PathBuf),
    Artist(String),
    /// Its name, and what tells it from others of that name.
    Album(String, String),
    Track(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub label: String,
    pub id: EntryId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerEvent {
    Track(Track),
    Position(Duration),
    Playing(bool),
    Loading,
    Modes { shuffle: bool, repeat: Repeat },
    Volume(u8),
    Skipped,
    NoFiles,
    NoSpotify,
    NoLink,
    Stored(u8),
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Press(Button),
    Hold(Button),
    HoldEnd(Button),
    Turn(i32),
    /// Straight to this volume.
    Volume(u8),
    /// A volume knob that switches the radio off below its minimum.
    Knob(i32),
    /// The tuning knob, which moves through the song.
    Tune(i32),
    /// A slider of the graphic equaliser, and its new gain.
    Slider(usize, i8),
    Tick(Duration),
    Clock {
        hour: u8,
        minute: u8,
    },
    Player(Source, PlayerEvent),
    Drive(Drive),
    Entries(Vec<Entry>),
    /// On or off, from the keyboard.
    Power,
    /// A faceplate of this make was put on, or it was taken off.
    Face(Option<&'static str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Activate(Source),
    Deactivate(Source),
    PlayPause,
    Next,
    Prev,
    Restart,
    /// Seconds, relative to the current position.
    Seek(i32),
    FolderStep(i32),
    SetShuffle(bool),
    SetRepeat(Repeat),
    SetVolume(u8),
    SetEq(Eq3),
    SetGraphic(Graphic),
    Browse(Option<EntryId>),
    Open(EntryId),
    PlayPreset(u8),
    StorePreset(u8),
    PickFolder,
    /// Give the disc back, or take the tray in.
    Eject,
    Quit,
}

/// What plays, as the cassette radio shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tape {
    /// There is no disc in the drive.
    Missing,
    /// Pushed out, it waits in the opening.
    Out,
    In,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub on: bool,
    /// At most `LCD_WIDTH` characters.
    pub text: String,
    /// The whole line that `text` is a part of.
    pub line: String,
    /// The same line as it is written, not as segments show it.
    pub written: String,
    /// The line answers a key: a message, a menu or a list.
    pub busy: bool,
    pub title: String,
    pub artist: String,
    pub number: Option<u32>,
    /// Whole seconds.
    pub elapsed: Duration,
    pub length: Duration,
    pub source: Source,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Keys 1-6 open stored playlists.
    pub presets: bool,
    /// 3 is brightest, 1 dimmest.
    pub brightness: u8,
    /// Up to `MAX_VOLUME`.
    pub volume: u8,
    /// The super bass curve is on.
    pub loud: bool,
    /// Any curve is on.
    pub eq: bool,
    /// Hour and minute.
    pub clock: (u8, u8),
    pub graphic: Graphic,
    pub tape: Tape,
    /// A disc is in the drive; `true` if it went in while the program ran.
    pub disc: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub power: bool,
    pub source: Source,
    pub volume: u8,
    pub eq: Eq3,
    pub graphic: Graphic,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub brightness: u8,
    pub track: Option<PathBuf>,
    pub position_secs: u64,
    pub folder: Option<PathBuf>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            power: true,
            source: Source::Usb,
            volume: 40,
            eq: Eq3::default(),
            graphic: Graphic::default(),
            shuffle: false,
            repeat: Repeat::All,
            brightness: 3,
            track: None,
            position_secs: 0,
            folder: None,
        }
    }
}
