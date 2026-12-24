//! The window: draws what the radio displays, and turns gestures into inputs.
mod chrome;
mod dial;
mod lcd;
mod mount;
mod oel;
mod press;
mod segments;
mod silver;
mod silver_shapes;
mod window;

pub use chrome::{Chrome, DOTS};
pub use dial::Dial;
pub use lcd::{Meter, meter_commands, text_commands, wide_text_commands};
pub use mount::{Pose, Step, steps};
pub use press::{
    Press, blue_button, chrome_button, key_button, name_button, philips_button, silver_button, sony_button,
};
pub use silver::{Picture, Silver};
pub use window::{fit, run};
