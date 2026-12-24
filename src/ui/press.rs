use crate::core::{Button, Input, Source};
use std::time::Duration;

pub const HOLD: Duration = Duration::from_millis(600);

/// Tells short presses from holds. A key without a hold function acts as a short press however long it takes.
#[derive(Default)]
pub struct Press {
    down: Option<(Button, bool)>,
}

impl Press {
    pub fn down(&mut self, button: Button) {
        self.down = Some((button, false));
    }

    /// Called once the key has been down for `HOLD`. Only the red radio's BAND closes the app: it has the way out printed on it.
    pub fn held(&mut self, presets: bool, panasonic: bool) -> Option<Input> {
        let (button, held) = self.down.as_mut()?;
        *held = match button {
            Button::Band => !panasonic,
            Button::Src | Button::Back | Button::Prev | Button::Next => true,
            Button::Left | Button::Right | Button::Enter | Button::Func | Button::Menu | Button::Key(_) => true,
            Button::Num(_) => presets,
            _ => false,
        };
        held.then_some(Input::Hold(*button))
    }

    pub fn up(&mut self) -> Option<Input> {
        let (button, held) = self.down.take()?;
        Some(if held { Input::HoldEnd(button) } else { Input::Press(button) })
    }

    /// The release will never come. A hold ends; a short press does not happen.
    pub fn cancel(&mut self) -> Option<Input> {
        self.down.take().and_then(|(button, held)| held.then_some(Input::HoldEnd(button)))
    }
}

const NAMES: [(&str, Button); 42] = [
    ("src", Button::Src),
    ("phone", Button::Phone),
    ("band", Button::Band),
    ("eject", Button::Eject),
    ("search", Button::Search),
    ("disp", Button::Disp),
    ("back", Button::Back),
    ("prev", Button::Prev),
    ("next", Button::Next),
    ("n1", Button::Num(1)),
    ("n2", Button::Num(2)),
    ("n3", Button::Num(3)),
    ("n4", Button::Num(4)),
    ("n5", Button::Num(5)),
    ("n6", Button::Num(6)),
    ("dial", Button::Dial),
    // The blue faceplate's own.
    ("pause", Button::Pause),
    ("up", Button::Up),
    ("down", Button::Down),
    ("left", Button::Left),
    ("right", Button::Right),
    ("enter", Button::Enter),
    ("audio", Button::Audio),
    ("eq", Button::Eq),
    ("eqex", Button::SuperBass),
    ("func", Button::Func),
    ("clock", Button::Clock),
    ("k1", Button::Key(1)),
    ("k2", Button::Key(2)),
    ("k3", Button::Key(3)),
    ("k4", Button::Key(4)),
    ("k5", Button::Key(5)),
    ("k6", Button::Key(6)),
    // The chrome one's.
    ("menu", Button::Menu),
    ("mute", Button::Mute),
    ("brighter", Button::Brighter),
    ("dimmer", Button::Dimmer),
    // The cassette one's.
    ("tape", Button::Tape),
    ("usb", Button::Go(Source::Usb)),
    ("spotify", Button::Go(Source::Spotify)),
    ("cd", Button::Go(Source::Cd)),
    ("repeat", Button::Repeat),
];

/// The button a faceplate key stands for.
pub fn name_button(name: &str) -> Option<Button> {
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

pub fn button_name(button: Button) -> &'static str {
    NAMES.iter().find(|(_, b)| *b == button).map_or("", |(n, _)| n)
}

/// The blue faceplate's key for a button of the red one; `None` if it has none.
pub fn blue_button(button: Button) -> Option<Button> {
    Some(match button {
        Button::Num(n) => Button::Key(n),
        Button::Dial | Button::Search => Button::Enter,
        Button::Prev => Button::Left,
        Button::Next => Button::Right,
        Button::Phone => Button::Clock,
        Button::Band => return None,
        other => other,
    })
}

/// What the silver faceplate's keys do; `presets` when 1-6 open playlists.
pub fn silver_button(button: Button, presets: bool) -> Button {
    match button {
        Button::Num(3) if !presets => Button::Pause,
        // Its 4 is for shuffling, and its 6 for repeating.
        Button::Num(4) if !presets => Button::Num(5),
        Button::Num(5) if !presets => Button::Num(3),
        other => other,
    }
}

/// What the Sony's keys do; `presets` when 1-6 open playlists.
pub fn sony_button(button: Button, presets: bool) -> Button {
    match button {
        // Its 1 goes back an album and its 2 forward, 3 repeats, 4 shuffles and 6 pauses.
        Button::Num(3) if !presets => Button::Num(6),
        Button::Num(4) if !presets => Button::Num(5),
        Button::Num(5) if !presets => Button::Num(3),
        Button::Num(6) if !presets => Button::Pause,
        other => other,
    }
}

/// The chrome faceplate's key for a button of the red one.
pub fn chrome_button(button: Button) -> Button {
    match button {
        Button::Dial => Button::Menu,
        Button::Prev => Button::Left,
        Button::Next => Button::Right,
        other => other,
    }
}

/// The cassette faceplate's key for a button of the red one.
pub fn philips_button(button: Button) -> Button {
    match button {
        Button::Dial | Button::Search => Button::Enter,
        Button::Prev => Button::Left,
        Button::Next => Button::Right,
        Button::Eject => Button::Tape,
        other => other,
    }
}

/// The button a typed character stands for.
pub fn key_button(text: &str) -> Option<Button> {
    let key = |k: slint::platform::Key| char::from(k);
    let c = text.chars().next()?;
    Some(match c.to_ascii_lowercase() {
        's' => Button::Src,
        'b' => Button::Band,
        't' => Button::Phone,
        'e' => Button::Folder,
        'm' => Button::Mute,
        'j' => Button::Eject,
        'd' => Button::Disp,
        '/' | 'f' => Button::Search,
        ' ' => Button::Num(4),
        n @ '1'..='6' => Button::Num(n as u8 - b'0'),
        c if c == key(slint::platform::Key::Return) => Button::Dial,
        c if c == key(slint::platform::Key::Backspace) => Button::Back,
        c if c == key(slint::platform::Key::Escape) => Button::Back,
        c if c == key(slint::platform::Key::LeftArrow) => Button::Prev,
        c if c == key(slint::platform::Key::RightArrow) => Button::Next,
        _ => return None,
    })
}
