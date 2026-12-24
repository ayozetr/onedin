//! Taking a faceplate off and putting another on, as a list of timed steps.
use crate::state::Model;
use std::time::Duration;

/// Where the loose faceplate is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Out of sight, towards the viewer.
    Away,
    /// Held in front of the slot.
    Front,
    /// In the slot.
    Seated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The radio loses its face: lights and music go.
    Release,
    /// A loose, unlit face shows at this pose, at once.
    Take(Model, Pose),
    /// The loose face travels to this pose in this time.
    Move(Pose, Duration),
    /// It clicks into place and the radio wakes up.
    Click(Model),
    /// Nothing loose is left.
    Clear,
}

/// Every step with the wait before it.
pub fn steps(now: Model, wanted: Model) -> Vec<(Duration, Step)> {
    let ms = Duration::from_millis;
    let mut list = vec![];
    if now == wanted {
        return list;
    }
    if now != Model::None {
        list.extend([
            (ms(0), Step::Release),
            // The lights fade first.
            (ms(380), Step::Take(now, Pose::Seated)),
            (ms(40), Step::Move(Pose::Front, ms(420))),
            (ms(560), Step::Move(Pose::Away, ms(300))),
            (ms(320), Step::Clear),
        ]);
    }
    if wanted != Model::None {
        list.extend([
            (ms(120), Step::Take(wanted, Pose::Away)),
            (ms(40), Step::Move(Pose::Front, ms(380))),
            (ms(680), Step::Move(Pose::Seated, ms(460))),
            (ms(460), Step::Click(wanted)),
            (ms(60), Step::Clear),
        ]);
    }
    list
}
