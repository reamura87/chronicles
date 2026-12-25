//! What the person in the studio does while they are looked at.
//!
//! The first row of the Body page. It belongs to the studio and not to the
//! resident: nothing of it is saved. Left alone they stand as people do, with
//! breath and weight, and now and then do something of their own.
use super::*;
use chronicles_motion::act::Act;
use chronicles_motion::math::unit;

pub(super) const FIELD: usize = COUNT + life::ROWS;
pub(super) const NAME: &str = "Movement";

/// What somebody in the studio does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Stands, breathes, and has little habits.
    Own,
    /// Holds quite still, to be measured.
    Still,
    Walk,
    Run,
    /// The same gesture, over and over.
    Do(Act),
}

const ALL: [(Move, &str); 25] = [
    (Move::Own, "Own ways"),
    (Move::Still, "Still"),
    (Move::Walk, "Walk"),
    (Move::Run, "Run"),
    (Move::Do(Act::Stretch), "Stretch"),
    (Move::Do(Act::HandsOnHips), "Hands on hips"),
    (Move::Do(Act::FoldArms), "Fold the arms"),
    (Move::Do(Act::Bow), "Bow"),
    (Move::Do(Act::FistUp), "Fist up"),
    (Move::Do(Act::Shrug), "Shrug"),
    (Move::Do(Act::ChinUp), "Chin up"),
    (Move::Do(Act::HandToChin), "Hand to chin"),
    (Move::Do(Act::ScratchHead), "Scratch head"),
    (Move::Do(Act::RubNeck), "Rub the neck"),
    (Move::Do(Act::TuckHair), "Tuck hair"),
    (Move::Do(Act::ClaspHands), "Clasp hands"),
    (Move::Do(Act::HandOnHeart), "Hand on heart"),
    (Move::Do(Act::Point), "Point"),
    (Move::Do(Act::TapFoot), "Tap the foot"),
    (Move::Do(Act::Chuckle), "Chuckle"),
    (Move::Do(Act::HoldBelly), "Laugh"),
    (Move::Do(Act::HugSelf), "Hug oneself"),
    (Move::Do(Act::HideFace), "Hide the face"),
    (Move::Do(Act::CrouchShy), "Squat down"),
    (Move::Do(Act::Start), "Start"),
];
pub(super) const CHOICES: usize = ALL.len();

/// What people do who only stand there, and what goes with the next one.
const HABITS: [Act; 9] = [
    Act::Stretch,
    Act::HandsOnHips,
    Act::RubNeck,
    Act::TuckHair,
    Act::FoldArms,
    Act::ClaspHands,
    Act::ScratchHead,
    Act::ChinUp,
    Act::HandToChin,
];

impl Move {
    pub fn nth(i: usize) -> Self {
        ALL[i.min(CHOICES - 1)].0
    }

    /// Metres a second on the spot, if they go.
    pub fn pace(self) -> Option<f32> {
        match self {
            Self::Walk => Some(1.25),
            Self::Run => Some(3.1),
            _ => None,
        }
    }

    /// The gesture whose turn it is: the `turn`th since this began.
    pub fn act(self, seed: u64, turn: u32) -> Option<Act> {
        match self {
            Self::Do(act) => Some(act),
            Self::Own => {
                // Everybody goes through them in an order of their own, and
                // through all of them before one comes again.
                let from = (unit(seed, 1201) * HABITS.len() as f32) as usize;
                let by = [1, 2, 4, 5, 7][(unit(seed, 1202) * 4.99) as usize];
                Some(HABITS[(from + by * turn as usize) % HABITS.len()])
            }
            _ => None,
        }
    }

    /// Seconds before the `turn`th gesture begins.
    pub fn rest(self, seed: u64, turn: u32) -> f32 {
        match self {
            Self::Do(_) if turn == 0 => 0.15,
            Self::Do(_) => 0.9,
            _ if turn == 0 => 1.2,
            _ => 2.2 + 3. * unit(seed, 1203 + u64::from(turn)),
        }
    }
}

pub(super) fn label(value: u8) -> &'static str {
    ALL[profile::choice(value, CHOICES)].1
}

#[test]
fn everybody_has_all_habits_and_every_movement_a_name_that_fits() {
    use std::collections::BTreeSet;
    for seed in 0..60 {
        let done: BTreeSet<_> = (0..HABITS.len() as u32)
            .map(|t| Move::Own.act(seed, t).unwrap() as usize)
            .collect();
        assert_eq!(done.len(), HABITS.len());
    }
    let names: BTreeSet<_> = ALL.iter().map(|m| m.1).collect();
    assert_eq!(names.len(), CHOICES);
    assert!(names.iter().all(|n| n.len() <= 14));
    for (i, (_, name)) in ALL.iter().enumerate() {
        let slot = profile::slot(i, CHOICES);
        assert_eq!((profile::choice(slot, CHOICES), label(slot)), (i, *name));
    }
    assert_eq!(Move::nth(0), Move::Own);
}
