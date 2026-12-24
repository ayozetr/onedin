//! The stereo's behaviour, with no I/O: inputs in, commands and display out.
mod radio;
#[cfg(test)]
mod tests;
mod text;
mod types;

pub use radio::Radio;
pub use text::{lcd_text, scroll};
pub use types::*;
