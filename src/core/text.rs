use std::time::Duration;

const PAUSE: Duration = Duration::from_millis(1500);
const STEP_MS: u128 = 300;
const GAP: usize = 3;

/// What the segments can show: upper-case ASCII with single spaces.
pub fn lcd_text(s: &str) -> String {
    let ascii = deunicode::deunicode(s).to_uppercase();
    ascii.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The visible window of a line that has been on screen for `elapsed`.
pub fn scroll(s: &str, width: usize, elapsed: Duration) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= width {
        return s.to_owned();
    }
    let steps = (elapsed.saturating_sub(PAUSE).as_millis() / STEP_MS) as usize;
    let looped = chars.iter().copied().chain(std::iter::repeat_n(' ', GAP));
    looped.cycle().skip(steps % (chars.len() + GAP)).take(width).collect()
}
