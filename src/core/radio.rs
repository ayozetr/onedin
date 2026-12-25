use super::text::{lcd_text, scroll};
use super::types::*;
use std::time::Duration;

const OVERLAY: Duration = Duration::from_secs(2);
const EJECTING: &str = "EJECT";
const SEEK_EVERY: Duration = Duration::from_millis(250);
const SEEK_SECS: i32 = 5;
const MENU_TIMEOUT: Duration = Duration::from_secs(15);
const EQ_LIMIT: i8 = 6;

const MENU: [MenuItem; 6] =
    [MenuItem::Preset, MenuItem::Bass, MenuItem::Mid, MenuItem::Treble, MenuItem::Folder, MenuItem::Dimmer];

const PRESETS: [(&str, Eq3); 5] = [
    ("FLAT", Eq3 { bass: 0, mid: 0, treble: 0 }),
    ("POWERFUL", Eq3 { bass: 4, mid: 0, treble: 3 }),
    ("NATURAL", Eq3 { bass: 2, mid: 0, treble: 1 }),
    ("VOCAL", Eq3 { bass: -2, mid: 3, treble: 1 }),
    ("SUPER BASS", Eq3 { bass: 6, mid: 0, treble: 0 }),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuItem {
    Preset,
    Bass,
    Mid,
    Treble,
    Folder,
    Dimmer,
}

impl MenuItem {
    fn label(self) -> &'static str {
        match self {
            Self::Preset => "EQ",
            Self::Bass => "BASS",
            Self::Mid => "MID",
            Self::Treble => "TREBLE",
            Self::Folder => "FOLDER",
            Self::Dimmer => "DIMMER",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    /// Artist and title in one line.
    Song,
    Title,
    Artist,
    Album,
    Elapsed,
    Clock,
}

impl Field {
    fn next(self) -> Self {
        match self {
            Self::Song => Self::Title,
            Self::Title => Self::Artist,
            Self::Artist => Self::Album,
            Self::Album => Self::Elapsed,
            Self::Elapsed => Self::Clock,
            Self::Clock => Self::Song,
        }
    }
}

enum Mode {
    Normal,
    Menu {
        selected: usize,
        editing: bool,
    },
    /// `path` holds the lists opened so far; `entries` is `None` while loading.
    Browse {
        path: Vec<EntryId>,
        entries: Option<Vec<Entry>>,
        selected: usize,
    },
}

const SLIDERS: [&str; 5] = ["60 HZ", "250 HZ", "1 KHZ", "3.5 KHZ", "10 KHZ"];

/// What a source last told us about itself.
#[derive(Default)]
struct SourceState {
    track: Track,
    position: Duration,
    playing: bool,
    shuffle: bool,
    repeat: Repeat,
    volume: u8,
    /// The volume from before it was muted.
    muted: Option<u8>,
    /// A condition that stays on screen until the source has a track again.
    status: Option<&'static str>,
}

pub struct Radio {
    /// The faceplate is in the slot; without it nothing responds.
    fitted: bool,
    on: bool,
    source: Source,
    usb: SourceState,
    cd: SourceState,
    spotify: SourceState,
    drive: Drive,
    /// A disc is in, or was until a moment ago.
    disc_in: bool,
    /// Where to go when the disc comes out.
    before: Source,
    eq: Eq3,
    graphic: Graphic,
    /// The tape was pushed out, and waits in the opening.
    tape_out: bool,
    /// What there is to see of a disc: `true` if it went in while the program ran.
    disc_seen: Option<bool>,
    brightness: u8,
    saved: Saved,
    field: Field,
    clock: (u8, u8),
    mode: Mode,
    idle: Duration,
    overlay: Option<(String, Duration)>,
    line_age: Duration,
    /// Direction and time since the last seek, while a track key is held.
    seeking: Option<(i32, Duration)>,
    presets: bool,
}

impl Radio {
    pub fn new(saved: Saved) -> Self {
        let limit = |v: i8| v.clamp(-EQ_LIMIT, EQ_LIMIT);
        Self {
            fitted: true,
            on: saved.power,
            source: saved.source,
            usb: SourceState {
                volume: saved.volume.min(MAX_VOLUME),
                shuffle: saved.shuffle,
                repeat: saved.repeat,
                ..SourceState::default()
            },
            // Its volume is the USB's.
            cd: SourceState { status: Some("LOADING"), ..SourceState::default() },
            spotify: SourceState { volume: MAX_VOLUME, ..SourceState::default() },
            drive: Drive::Missing,
            disc_in: false,
            before: if saved.source == Source::Cd { Source::Usb } else { saved.source },
            eq: Eq3 { bass: limit(saved.eq.bass), mid: limit(saved.eq.mid), treble: limit(saved.eq.treble) },
            graphic: saved.graphic.map(|v| v.clamp(-GRAPHIC_LIMIT, GRAPHIC_LIMIT)),
            tape_out: false,
            disc_seen: None,
            brightness: saved.brightness.clamp(1, 3),
            saved,
            field: Field::Song,
            clock: (0, 0),
            mode: Mode::Normal,
            idle: Duration::ZERO,
            overlay: None,
            line_age: Duration::ZERO,
            seeking: None,
            presets: false,
        }
    }

    /// Commands that bring the outside world in line with the restored state.
    pub fn start(&mut self) -> Vec<Command> {
        if self.on { self.activate(self.source) } else { vec![] }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Command> {
        match input {
            Input::Player(source, event) => {
                self.player(source, event);
                return vec![];
            }
            Input::Clock { hour, minute } => {
                self.clock = (hour, minute);
                return vec![];
            }
            Input::Face(make) => return self.face(make),
            Input::Drive(drive) => return self.drive(drive),
            _ if !self.fitted => return vec![],
            Input::Power if self.on => return self.hold(Button::Src),
            Input::Power => return self.handle(Input::Press(Button::Src)),
            Input::Slider(n, gain) => return self.slide(n, gain),
            Input::Knob(steps) if self.on => {
                let down = steps < 0 && matches!(self.mode, Mode::Normal) && self.speaker().volume == 0;
                return if down { self.hold(Button::Src) } else { self.handle(Input::Turn(steps)) };
            }
            Input::Knob(steps) if steps > 0 => {
                let mut commands = self.handle(Input::Press(Button::Src));
                commands.extend(self.handle(Input::Turn(steps)));
                return commands;
            }
            Input::Tune(steps) if self.on && matches!(self.mode, Mode::Normal) => {
                return vec![Command::Seek(steps * SEEK_SECS)];
            }
            Input::Tune(steps) => return self.handle(Input::Turn(steps)),
            Input::Press(Button::Go(source)) if !self.on && self.has(source) => {
                self.on = true;
                return self.activate(source);
            }
            Input::Hold(Button::Band) => return vec![Command::Quit],
            Input::Press(Button::Src) if !self.on => {
                self.on = true;
                return self.activate(self.source);
            }
            // A disc comes out of a radio that is off, too.
            Input::Press(Button::Eject) if self.has_disc() => {}
            Input::Press(Button::Tape) if self.has_disc() && self.source == Source::Cd => {}
            _ if !self.on => return vec![],
            _ => {}
        }
        if matches!(input, Input::Press(_) | Input::Hold(_) | Input::Turn(_)) {
            self.idle = Duration::ZERO;
        }
        match input {
            Input::Press(button) => self.press(button),
            Input::Hold(button) => self.hold(button),
            Input::HoldEnd(_) => {
                self.seeking = None;
                vec![]
            }
            Input::Turn(steps) => self.turn(steps),
            Input::Volume(volume) => self.set_volume(volume.min(MAX_VOLUME)),
            Input::Tick(dt) => self.tick(dt),
            Input::Entries(list) => {
                if let Mode::Browse { entries, selected, .. } = &mut self.mode {
                    (*entries, *selected) = (Some(list), 0);
                    self.line_age = Duration::ZERO;
                }
                vec![]
            }
            Input::Player(..) | Input::Clock { .. } | Input::Face(_) | Input::Drive(_) | Input::Power => {
                unreachable!("handled above")
            }
            Input::Knob(_) | Input::Tune(_) | Input::Slider(..) => unreachable!("handled above"),
        }
    }

    pub fn display(&self) -> Display {
        let state = self.state(self.source);
        let line = if self.on { self.line(lcd_text) } else { String::new() };
        Display {
            on: self.on,
            text: scroll(&line, LCD_WIDTH, self.line_age),
            line,
            written: match &self.overlay {
                _ if !self.on => String::new(),
                // Nobody writes that on a tape.
                Some((message, _)) if message == EJECTING => self.beneath(|s| s.trim().to_owned()),
                _ => self.line(|s| s.trim().to_owned()),
            },
            busy: self.on && (self.overlay.is_some() || !matches!(self.mode, Mode::Normal)),
            title: lcd_text(&state.track.title),
            artist: lcd_text(&state.track.artist),
            number: state.track.number,
            elapsed: Duration::from_secs(state.position.as_secs()),
            length: state.track.length,
            source: self.source,
            playing: self.on && state.playing,
            shuffle: state.shuffle,
            repeat: state.repeat,
            presets: self.presets && self.source == Source::Spotify,
            brightness: self.brightness,
            volume: if self.source == Source::Spotify { self.spotify.volume } else { self.usb.volume },
            loud: self.source != Source::Spotify && self.eq == PRESETS[PRESETS.len() - 1].1,
            eq: self.source != Source::Spotify && self.eq != Eq3::default(),
            clock: self.clock,
            graphic: self.graphic,
            tape: match self.source {
                Source::Cd if self.disc_seen.is_none() => Tape::Missing,
                _ if self.tape_out => Tape::Out,
                _ => Tape::In,
            },
            disc: self.disc_seen,
        }
    }

    pub fn saved(&self) -> Saved {
        Saved {
            power: self.on,
            source: self.source,
            // Nobody wants to start in silence without knowing why.
            volume: self.usb.muted.filter(|_| self.usb.volume == 0).unwrap_or(self.usb.volume),
            eq: self.eq,
            graphic: self.graphic,
            shuffle: self.usb.shuffle,
            repeat: self.usb.repeat,
            brightness: self.brightness,
            track: self.usb.track.path.clone().or_else(|| self.saved.track.clone()),
            position_secs: if self.usb.track.path.is_some() {
                self.usb.position.as_secs()
            } else {
                self.saved.position_secs
            },
            folder: self.saved.folder.clone(),
        }
    }

    /// The volume of the radio's own sound.
    pub fn volume(&self) -> u8 {
        self.usb.volume
    }

    /// Shuffle and repeat.
    pub fn modes(&self, source: Source) -> (bool, Repeat) {
        let state = self.state(source);
        (state.shuffle, state.repeat)
    }

    fn state(&self, source: Source) -> &SourceState {
        match source {
            Source::Usb => &self.usb,
            Source::Cd => &self.cd,
            Source::Spotify => &self.spotify,
        }
    }

    fn state_mut(&mut self, source: Source) -> &mut SourceState {
        match source {
            Source::Usb => &mut self.usb,
            Source::Cd => &mut self.cd,
            Source::Spotify => &mut self.spotify,
        }
    }

    fn activate(&mut self, source: Source) -> Vec<Command> {
        self.source = source;
        self.tape_out = false;
        self.show(source.name());
        let mut commands = vec![Command::Activate(source)];
        if source != Source::Spotify {
            let (shuffle, repeat) = self.modes(source);
            commands.extend([
                Command::SetVolume(self.usb.volume),
                Command::SetEq(self.eq),
                Command::SetShuffle(shuffle),
                Command::SetRepeat(repeat),
            ]);
        }
        commands
    }

    fn switch(&mut self, to: Source) -> Vec<Command> {
        let old = self.source;
        self.leave_mode();
        self.seeking = None;
        if to == Source::Cd {
            self.before = old;
        }
        let mut commands = vec![Command::Deactivate(old)];
        commands.extend(self.activate(to));
        commands
    }

    fn has_disc(&self) -> bool {
        matches!(self.drive, Drive::Disc { .. })
    }

    /// A disc that goes in plays; when it comes out, the radio goes back to what it did before.
    fn drive(&mut self, drive: Drive) -> Vec<Command> {
        if drive == Drive::Stuck {
            if self.on {
                self.show("EJECT ERROR");
            }
            return vec![];
        }
        let had_disc = self.disc_in;
        // A tray that closes over a disc: it shows at once, not when it has been read.
        let closing = matches!(self.drive, Drive::Open | Drive::Empty) && drive == Drive::Loading;
        self.drive = drive;
        // On its way out, a disc may look busy for a moment.
        self.disc_in = self.has_disc() || (had_disc && drive == Drive::Loading);
        let new = closing || matches!(drive, Drive::Disc { inserted: true, .. });
        self.disc_seen = (self.disc_in || closing).then(|| self.disc_seen.unwrap_or(new));
        self.cd = SourceState { shuffle: self.cd.shuffle, repeat: self.cd.repeat, ..SourceState::default() };
        self.cd.status = match drive {
            Drive::Disc { playable: true, .. } => None,
            Drive::Disc { .. } => Some("NO AUDIO"),
            Drive::Loading => Some("LOADING"),
            _ => Some("NO DISC"),
        };
        let here = self.source == Source::Cd;
        match drive {
            Drive::Disc { playable: true, inserted: true, .. } if !here => {
                if self.on {
                    return self.switch(Source::Cd);
                }
                (self.before, self.source) = (self.source, Source::Cd);
            }
            Drive::Disc { playable: true, inserted, .. } if here && (self.on || inserted) => {}
            Drive::Disc { playable: false, inserted: true, .. } if self.on => {
                self.show("NO AUDIO");
                return vec![];
            }
            Drive::Missing | Drive::Open | Drive::Empty if here && (had_disc || drive == Drive::Missing) => {
                if self.on {
                    return self.switch(self.before);
                }
                self.source = self.before;
                return vec![];
            }
            _ => return vec![],
        }
        // Without a faceplate the disc waits; putting one on starts it.
        if !self.fitted {
            return vec![];
        }
        self.on = true;
        self.leave_mode();
        self.activate(Source::Cd)
    }

    fn press(&mut self, button: Button) -> Vec<Command> {
        match button {
            Button::Src => self.switch(match self.source {
                Source::Usb if self.drive != Drive::Missing => Source::Cd,
                Source::Usb | Source::Cd => Source::Spotify,
                Source::Spotify => Source::Usb,
            }),
            Button::Dial => self.confirm(),
            Button::Back => self.back(),
            Button::Search if self.source != Source::Spotify => {
                self.mode = Mode::Browse { path: vec![], entries: None, selected: 0 };
                self.clear_overlay();
                vec![Command::Browse(None)]
            }
            Button::Band if self.source == Source::Spotify => {
                self.presets = !self.presets;
                self.show(if self.presets { "PRESETS" } else { "FUNCTIONS" });
                vec![]
            }
            Button::Band => self.unavailable(),
            Button::Disp => {
                self.field = self.field.next();
                while self.field_text(self.field).is_none() {
                    self.field = self.field.next();
                }
                self.clear_overlay();
                vec![]
            }
            Button::Eject => match self.drive {
                Drive::Disc { .. } | Drive::Open => {
                    self.show(EJECTING);
                    vec![Command::Eject]
                }
                Drive::Empty if self.source == Source::Cd => vec![Command::Eject],
                Drive::Loading => vec![],
                _ => vec![Command::PickFolder],
            },
            Button::Folder => vec![Command::PickFolder],
            Button::Search | Button::Phone => self.unavailable(),
            Button::Prev => vec![Command::Prev],
            Button::Next => vec![Command::Next],
            Button::Num(n) if self.presets && self.source == Source::Spotify => vec![Command::PlayPreset(n)],
            Button::Num(n) => self.function(n),
            Button::Key(n) if self.source == Source::Spotify => vec![Command::PlayPreset(n)],
            Button::Key(n) => self.function(n),
            Button::Pause => vec![Command::PlayPause],
            Button::Func => self.function(5),
            Button::Repeat => self.function(6),
            Button::Go(source) if !self.has(source) => self.unavailable(),
            Button::Go(source) if source == self.source => {
                self.show(source.name());
                vec![]
            }
            Button::Go(source) => self.switch(source),
            Button::Tape if self.source == Source::Cd => self.press(Button::Eject),
            Button::Tape => {
                self.tape_out = !self.tape_out;
                // Out, it stops; back in, it plays.
                let playing = self.state(self.source).playing;
                if self.tape_out != playing {
                    return vec![];
                }
                if self.source == Source::Spotify {
                    // It answers late, and the next press may come before that.
                    self.spotify.playing = !playing;
                }
                vec![Command::PlayPause]
            }
            Button::Menu => self.confirm(),
            Button::Mute => self.mute(),
            Button::Brighter | Button::Dimmer => {
                let up = button == Button::Brighter;
                self.brightness = if up { (self.brightness + 1).min(3) } else { (self.brightness - 1).max(1) };
                self.show(&format!("DIMMER {}", self.brightness));
                vec![]
            }
            Button::Clock => {
                self.show(&format!("{:02}:{:02}", self.clock.0, self.clock.1));
                vec![]
            }
            Button::Left | Button::Right | Button::Up | Button::Down => self.steer(button),
            Button::Enter if matches!(self.mode, Mode::Normal) => self.press(Button::Search),
            Button::Enter => self.confirm(),
            Button::Audio | Button::Eq | Button::SuperBass if self.source == Source::Spotify => self.unavailable(),
            Button::Audio => {
                let after = |item| match item {
                    MenuItem::Bass => MenuItem::Mid,
                    MenuItem::Mid => MenuItem::Treble,
                    _ => MenuItem::Bass,
                };
                let item = match self.mode {
                    Mode::Menu { selected, editing: true } => after(MENU[selected]),
                    _ => MenuItem::Bass,
                };
                let selected = MENU.iter().position(|i| *i == item).expect("it is in the menu");
                self.mode = Mode::Menu { selected, editing: true };
                self.clear_overlay();
                vec![]
            }
            Button::Eq => {
                let next = PRESETS.iter().position(|(_, eq)| *eq == self.eq).map_or(0, |now| (now + 1) % PRESETS.len());
                self.curve(next)
            }
            Button::SuperBass => {
                let bass = PRESETS.len() - 1;
                self.curve(if self.eq == PRESETS[bass].1 { 0 } else { bass })
            }
        }
    }

    /// The four-way knob: songs and folders, or the way through a menu.
    fn steer(&mut self, button: Button) -> Vec<Command> {
        match (&self.mode, button) {
            (Mode::Normal, Button::Left) => vec![Command::Prev],
            (Mode::Normal, Button::Right) => vec![Command::Next],
            (Mode::Normal, _) if !self.has_folders() => self.unavailable(),
            (Mode::Normal, Button::Up) => vec![Command::FolderStep(1)],
            (Mode::Normal, _) => vec![Command::FolderStep(-1)],
            (_, Button::Left) => self.back(),
            (_, Button::Right) => self.confirm(),
            // Up raises a value, but goes back in a list.
            (Mode::Menu { editing: true, .. }, _) => self.turn(if button == Button::Up { 1 } else { -1 }),
            _ => self.turn(if button == Button::Up { -1 } else { 1 }),
        }
    }

    fn has(&self, source: Source) -> bool {
        source != Source::Cd || self.drive != Drive::Missing
    }

    fn slide(&mut self, n: usize, gain: i8) -> Vec<Command> {
        let gain = gain.clamp(-GRAPHIC_LIMIT, GRAPHIC_LIMIT);
        let Some(slider) = self.graphic.get_mut(n).filter(|now| **now != gain) else { return vec![] };
        *slider = gain;
        if self.on && self.source == Source::Spotify {
            self.show("NOT AVAIL");
        } else if self.on {
            self.show(&if gain == 0 { format!("{} 0", SLIDERS[n]) } else { format!("{} {gain:+}", SLIDERS[n]) });
        }
        vec![Command::SetGraphic(self.graphic)]
    }

    fn has_folders(&self) -> bool {
        match self.source {
            Source::Usb => true,
            Source::Cd => matches!(self.drive, Drive::Disc { audio: false, .. }),
            Source::Spotify => false,
        }
    }

    fn curve(&mut self, n: usize) -> Vec<Command> {
        let (name, eq) = PRESETS[n];
        self.leave_mode();
        self.eq = eq;
        self.show(name);
        vec![Command::SetEq(eq)]
    }

    fn function(&mut self, n: u8) -> Vec<Command> {
        let source = self.source;
        match n {
            1 | 2 if self.has_folders() => vec![Command::FolderStep(if n == 1 { -1 } else { 1 })],
            3 => vec![Command::Restart],
            4 => vec![Command::PlayPause],
            5 => {
                let state = self.state_mut(source);
                state.shuffle = !state.shuffle;
                let on = state.shuffle;
                self.show(if on { "SHUFFLE ON" } else { "SHUFFLE OFF" });
                vec![Command::SetShuffle(on)]
            }
            6 => {
                let state = self.state_mut(source);
                let (next, label) = match state.repeat {
                    Repeat::Off => (Repeat::All, "REPEAT ALL"),
                    Repeat::All => (Repeat::One, "REPEAT ONE"),
                    Repeat::One => (Repeat::Off, "REPEAT OFF"),
                };
                state.repeat = next;
                self.show(label);
                vec![Command::SetRepeat(next)]
            }
            _ => self.unavailable(),
        }
    }

    /// Taking the face off turns the radio off; putting it on always turns it on.
    fn face(&mut self, make: Option<&str>) -> Vec<Command> {
        let on = make.is_some();
        if std::mem::replace(&mut self.fitted, on) == on {
            return vec![];
        }
        let Some(make) = make else {
            return if self.on { self.hold(Button::Src) } else { vec![] };
        };
        self.on = true;
        let commands = self.activate(self.source);
        self.show(make);
        commands
    }

    fn hold(&mut self, button: Button) -> Vec<Command> {
        match button {
            Button::Src => {
                self.on = false;
                self.leave_mode();
                self.overlay = None;
                self.seeking = None;
                vec![Command::Deactivate(self.source)]
            }
            Button::Left | Button::Right if !matches!(self.mode, Mode::Normal) => self.steer(button),
            Button::Next | Button::Right => {
                self.seeking = Some((1, Duration::ZERO));
                vec![]
            }
            Button::Prev | Button::Left => {
                self.seeking = Some((-1, Duration::ZERO));
                vec![]
            }
            Button::Back => {
                self.dim();
                vec![]
            }
            Button::Num(n) if self.presets && self.source == Source::Spotify => vec![Command::StorePreset(n)],
            Button::Key(n) if self.source == Source::Spotify => vec![Command::StorePreset(n)],
            Button::Key(n) => self.function(n),
            Button::Func => self.function(6),
            Button::Enter if matches!(self.mode, Mode::Normal) => self.confirm(),
            Button::Menu if matches!(self.mode, Mode::Normal) => self.press(Button::Search),
            _ => vec![],
        }
    }

    fn turn(&mut self, steps: i32) -> Vec<Command> {
        match &mut self.mode {
            Mode::Normal => {
                let state = self.speaker();
                // Turning it brings a muted radio back.
                let now = state.muted.take().filter(|_| state.volume == 0).unwrap_or(state.volume);
                let volume = (i32::from(now) + steps).clamp(0, i32::from(MAX_VOLUME)) as u8;
                self.set_volume(volume)
            }
            Mode::Menu { selected, editing: false } => {
                *selected = wrap(*selected, steps, MENU.len());
                self.clear_overlay();
                vec![]
            }
            Mode::Menu { selected, editing: true } => {
                let item = MENU[*selected];
                self.clear_overlay();
                let nudge = |v: i8| (i32::from(v) + steps).clamp(-i32::from(EQ_LIMIT), i32::from(EQ_LIMIT)) as i8;
                let before = self.eq;
                match item {
                    MenuItem::Preset => {
                        let now = PRESETS.iter().position(|(_, eq)| *eq == self.eq).unwrap_or(0);
                        self.eq = PRESETS[wrap(now, steps, PRESETS.len())].1;
                    }
                    MenuItem::Bass => self.eq.bass = nudge(self.eq.bass),
                    MenuItem::Mid => self.eq.mid = nudge(self.eq.mid),
                    MenuItem::Treble => self.eq.treble = nudge(self.eq.treble),
                    MenuItem::Folder | MenuItem::Dimmer => {}
                }
                if self.eq == before { vec![] } else { vec![Command::SetEq(self.eq)] }
            }
            Mode::Browse { entries, selected, .. } => {
                if let Some(list) = entries.as_ref().filter(|l| !l.is_empty()) {
                    *selected = wrap(*selected, steps, list.len());
                }
                self.clear_overlay();
                vec![]
            }
        }
    }

    /// Whose volume it is: the disc shares the USB's.
    fn speaker(&mut self) -> &mut SourceState {
        self.state_mut(if self.source == Source::Spotify { Source::Spotify } else { Source::Usb })
    }

    fn set_volume(&mut self, volume: u8) -> Vec<Command> {
        let state = self.speaker();
        state.muted = None;
        let changed = std::mem::replace(&mut state.volume, volume) != volume;
        self.show(&format!("VOL {volume}"));
        if changed { vec![Command::SetVolume(volume)] } else { vec![] }
    }

    fn mute(&mut self) -> Vec<Command> {
        let state = self.speaker();
        let volume = match state.muted.take() {
            Some(before) if state.volume == 0 => before,
            _ if state.volume == 0 => return self.turn(0),
            _ => {
                state.muted = Some(state.volume);
                0
            }
        };
        state.volume = volume;
        self.show(if volume == 0 { "MUTE ON" } else { "MUTE OFF" });
        vec![Command::SetVolume(volume)]
    }

    /// The dial was pressed.
    fn confirm(&mut self) -> Vec<Command> {
        match &mut self.mode {
            Mode::Normal => {
                self.mode = Mode::Menu { selected: 0, editing: false };
                self.clear_overlay();
                vec![]
            }
            Mode::Menu { editing: editing @ true, .. } => {
                *editing = false;
                self.clear_overlay();
                vec![]
            }
            Mode::Menu { selected, editing } => match MENU[*selected] {
                MenuItem::Folder => {
                    self.leave_mode();
                    vec![Command::PickFolder]
                }
                MenuItem::Dimmer => {
                    self.dim();
                    vec![]
                }
                _ if self.source == Source::Spotify => self.unavailable(),
                _ => {
                    *editing = true;
                    self.clear_overlay();
                    vec![]
                }
            },
            Mode::Browse { path, entries, selected } => {
                let Some(id) = entries.as_ref().and_then(|l| l.get(*selected)).map(|e| e.id.clone()) else {
                    return vec![];
                };
                if matches!(id, EntryId::Track(_)) {
                    self.leave_mode();
                    return vec![Command::Open(id)];
                }
                path.push(id.clone());
                *entries = None;
                self.clear_overlay();
                vec![Command::Browse(Some(id))]
            }
        }
    }

    fn back(&mut self) -> Vec<Command> {
        match &mut self.mode {
            Mode::Menu { editing: editing @ true, .. } => *editing = false,
            Mode::Browse { path, entries, .. } if !path.is_empty() => {
                path.pop();
                *entries = None;
                let parent = path.last().cloned();
                self.clear_overlay();
                return vec![Command::Browse(parent)];
            }
            _ => self.leave_mode(),
        }
        self.clear_overlay();
        vec![]
    }

    fn tick(&mut self, dt: Duration) -> Vec<Command> {
        self.line_age += dt;
        self.idle += dt;
        if let Some((_, left)) = &mut self.overlay {
            *left = left.saturating_sub(dt);
            if left.is_zero() {
                self.clear_overlay();
            }
        }
        if self.idle >= MENU_TIMEOUT && !matches!(self.mode, Mode::Normal) {
            self.leave_mode();
        }
        let mut commands = vec![];
        if let Some((direction, waited)) = &mut self.seeking {
            *waited += dt;
            while *waited >= SEEK_EVERY {
                *waited -= SEEK_EVERY;
                commands.push(Command::Seek(*direction * SEEK_SECS));
            }
        }
        commands
    }

    fn player(&mut self, source: Source, event: PlayerEvent) {
        let state = self.state_mut(source);
        let mut message = None;
        match event {
            PlayerEvent::Track(track) => {
                let changed = state.track != track || state.status.is_some();
                state.status = None;
                if changed {
                    state.track = track;
                    state.position = Duration::ZERO;
                    if source == self.source {
                        self.line_age = Duration::ZERO;
                    }
                }
            }
            PlayerEvent::Position(position) => state.position = position,
            PlayerEvent::Playing(playing) => {
                let was = std::mem::replace(&mut state.playing, playing);
                // Something else set it going: the tape is in again.
                if playing && !was && source == self.source {
                    self.tape_out = false;
                }
            }
            PlayerEvent::Modes { shuffle, repeat } => (state.shuffle, state.repeat) = (shuffle, repeat),
            PlayerEvent::Volume(volume) => state.volume = volume.min(MAX_VOLUME),
            PlayerEvent::Loading => state.status = Some("LOADING"),
            PlayerEvent::NoFiles => {
                let status = if source == Source::Cd { "NO AUDIO" } else { "NO FILES" };
                (state.status, state.playing) = (Some(status), false);
            }
            PlayerEvent::NoSpotify => (state.status, state.playing) = (Some("NO SPOTIFY"), false),
            PlayerEvent::Skipped => message = Some("SKIPPED".to_owned()),
            PlayerEvent::NoLink => message = Some("NO LINK".to_owned()),
            PlayerEvent::Stored(n) => message = Some(format!("STORED {n}")),
            PlayerEvent::Unsupported => message = Some("NOT AVAIL".to_owned()),
        }
        if let Some(message) = message.filter(|_| source == self.source && self.on) {
            self.show(&message);
        }
    }

    /// The full, unscrolled line; `spell` turns names into what can be shown.
    fn line(&self, spell: fn(&str) -> String) -> String {
        if let Some((message, _)) = &self.overlay {
            return message.clone();
        }
        self.beneath(spell)
    }

    /// What it shows when no message covers it.
    fn beneath(&self, spell: fn(&str) -> String) -> String {
        match &self.mode {
            Mode::Normal => {
                let state = self.state(self.source);
                state.status.map(str::to_owned).unwrap_or_else(|| {
                    self.spelt(self.field, spell)
                        .or_else(|| self.spelt(Field::Title, spell))
                        .unwrap_or_else(|| self.source.name().to_owned())
                })
            }
            Mode::Menu { selected, editing } => {
                let item = MENU[*selected];
                let value = match item {
                    MenuItem::Bass => self.eq.bass,
                    MenuItem::Mid => self.eq.mid,
                    MenuItem::Treble => self.eq.treble,
                    MenuItem::Preset if *editing => {
                        let name = PRESETS.iter().find(|(_, eq)| *eq == self.eq).map_or("CUSTOM", |(n, _)| n);
                        return name.to_owned();
                    }
                    _ => return item.label().to_owned(),
                };
                match (*editing, value) {
                    (false, _) => item.label().to_owned(),
                    (true, 0) => format!("{} 0", item.label()),
                    (true, v) => format!("{} {v:+}", item.label()),
                }
            }
            Mode::Browse { entries: None, .. } => "LOADING".to_owned(),
            Mode::Browse { entries: Some(list), selected, .. } => {
                list.get(*selected).map_or_else(|| "EMPTY".to_owned(), |e| spell(&e.label))
            }
        }
    }

    fn field_text(&self, field: Field) -> Option<String> {
        self.spelt(field, lcd_text)
    }

    fn spelt(&self, field: Field, spell: fn(&str) -> String) -> Option<String> {
        let state = self.state(self.source);
        let text = match field {
            Field::Song => {
                let (artist, title) = (spell(&state.track.artist), spell(&state.track.title));
                if artist.is_empty() || title.is_empty() { String::new() } else { format!("{artist} - {title}") }
            }
            Field::Title => spell(&state.track.title),
            Field::Artist => spell(&state.track.artist),
            Field::Album => spell(&state.track.album),
            Field::Elapsed => {
                let s = state.position.as_secs();
                format!("{:02}:{:02}", s / 60, s % 60)
            }
            Field::Clock => format!("{:02}:{:02}", self.clock.0, self.clock.1),
        };
        (!text.is_empty()).then_some(text)
    }

    fn unavailable(&mut self) -> Vec<Command> {
        self.show("NOT AVAIL");
        vec![]
    }

    fn dim(&mut self) {
        self.brightness = if self.brightness == 1 { 3 } else { self.brightness - 1 };
        self.show(&format!("DIMMER {}", self.brightness));
    }

    fn show(&mut self, message: &str) {
        self.overlay = Some((message.to_owned(), OVERLAY));
        self.line_age = Duration::ZERO;
    }

    fn clear_overlay(&mut self) {
        self.overlay = None;
        self.line_age = Duration::ZERO;
    }

    fn leave_mode(&mut self) {
        self.mode = Mode::Normal;
        self.line_age = Duration::ZERO;
    }
}

fn wrap(now: usize, steps: i32, len: usize) -> usize {
    (now as i64 + i64::from(steps)).rem_euclid(len as i64) as usize
}
