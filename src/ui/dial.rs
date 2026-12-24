/// Degrees of turn per step.
const STEP: f32 = 5.0;
/// Movement below this is a click, in faceplate units.
const SLOP: f32 = 4.0;

/// Follows the pointer around the dial.
#[derive(Default)]
pub struct Dial {
    grip: Option<Grip>,
    /// Steps turned so far, so that the artwork can follow.
    turned: i32,
}

struct Grip {
    start: (f32, f32),
    angle: f32,
    rest: f32,
    moved: bool,
}

impl Dial {
    pub fn down(&mut self, x: f32, y: f32) {
        self.grip = Some(Grip { start: (x, y), angle: y.atan2(x).to_degrees(), rest: 0.0, moved: false });
    }

    /// Returns the steps to turn.
    pub fn moved(&mut self, x: f32, y: f32) -> i32 {
        let Some(grip) = &mut self.grip else { return 0 };
        if !grip.moved && (x - grip.start.0).hypot(y - grip.start.1) < SLOP {
            return 0;
        }
        grip.moved = true;
        let angle = y.atan2(x).to_degrees();
        // The short way round, also across the ±180° seam.
        grip.rest += (angle - grip.angle + 540.0).rem_euclid(360.0) - 180.0;
        grip.angle = angle;
        let steps = (grip.rest / STEP).trunc();
        grip.rest -= steps * STEP;
        self.turned += steps as i32;
        steps as i32
    }

    /// Returns true if it was a click.
    pub fn up(&mut self) -> bool {
        self.grip.take().is_some_and(|g| !g.moved)
    }

    pub fn turn(&mut self, steps: i32) {
        self.turned += steps;
    }

    pub fn angle(&self) -> f32 {
        self.turned as f32 * STEP
    }
}
