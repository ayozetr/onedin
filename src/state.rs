//! What survives a restart.
use crate::core::Saved;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// What the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// The radio alone.
    #[default]
    Radio,
    Dashboard,
}

/// The faceplate in the slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    #[default]
    #[serde(rename = "DEH-09BT")]
    Deh09bt,
    #[serde(rename = "DEH-P7600MP")]
    DehP7600mp,
    #[serde(rename = "DFX888")]
    Dfx888,
    #[serde(rename = "CQ-DF801U")]
    CqDf801u,
    #[serde(rename = "DC480")]
    Dc480,
    #[serde(rename = "CDX-G1200U")]
    CdxG1200u,
    #[serde(rename = "none")]
    None,
}

impl Model {
    /// The name it greets with.
    pub fn make(self) -> Option<&'static str> {
        match self {
            Self::Deh09bt | Self::DehP7600mp => Some("PIONEER"),
            Self::Dfx888 | Self::CqDf801u => Some("PANASONIC"),
            Self::Dc480 => Some("PHILIPS"),
            Self::CdxG1200u => Some("SONY"),
            Self::None => None,
        }
    }
}

/// How the blue faceplate's display is divided.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// As it left the factory: clip, small text and level bars.
    #[default]
    Original,
    /// A clip above one large line.
    Wide,
    /// Only the clip.
    Full,
    /// Only text.
    Text,
}

impl Layout {
    pub fn next(self) -> Self {
        match self {
            Self::Original => Self::Wide,
            Self::Wide => Self::Full,
            Self::Full => Self::Text,
            Self::Text => Self::Original,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub view: View,
    pub model: Model,
    /// It is night in the dashboard.
    pub night: bool,
    pub layout: Layout,
    /// Name of the clip on the display.
    pub clip: Option<String>,
    /// How the silver faceplate shows the spectrum.
    pub pattern: u8,
    /// What the chrome faceplate shows behind the text.
    pub scene: u8,
    /// Window width in logical pixels.
    pub width: Option<f32>,
    /// The same, for the dashboard.
    pub dashboard_width: Option<f32>,
    pub radio: Saved,
    /// Spotify links stored on keys 1-6.
    pub presets: BTreeMap<String, String>,
}

pub fn default_path() -> PathBuf {
    base("XDG_STATE_HOME", ".local/state").join("onedin/state.toml")
}

/// The XDG music folder, as set in the desktop's settings.
pub fn default_music() -> PathBuf {
    let home = home();
    let config = std::fs::read_to_string(base("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs"));
    let line = config.ok().and_then(|c| c.lines().find_map(|l| l.strip_prefix("XDG_MUSIC_DIR=").map(str::to_owned)));
    match line.as_deref().map(|l| l.trim_matches('"')) {
        Some(value) => value.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(value), |rest| home.join(rest)),
        None => home.join("Music"),
    }
}

/// Missing file: defaults. Damaged file: defaults too, but the file is kept aside.
pub fn load(path: &Path) -> State {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return State::default(),
        Err(e) => {
            eprintln!("cannot read {}: {e}", path.display());
            return State::default();
        }
    };
    toml::from_str(&text).unwrap_or_else(|e| {
        let aside = path.with_extension("toml.bad");
        eprintln!("{} is damaged ({e}); kept as {}", path.display(), aside.display());
        if let Err(e) = std::fs::rename(path, &aside) {
            eprintln!("cannot keep it: {e}");
        }
        State::default()
    })
}

pub fn save(path: &Path, state: &State) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut state = state.clone();
    // TOML holds text only; one odd file name must not cost all the settings.
    state.radio.track = state.radio.track.filter(|p| p.to_str().is_some());
    state.radio.folder = state.radio.folder.filter(|p| p.to_str().is_some());
    let text = toml::to_string_pretty(&state).map_err(io::Error::other)?;
    // Written aside and renamed, so a crash never leaves half a file.
    let temporary = path.with_extension("toml.new");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

pub fn base(variable: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(variable).map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        _ => home().join(fallback),
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
