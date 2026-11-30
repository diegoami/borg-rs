//! Pure recovery decisions and ordered rest effects.

use std::fmt;

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRisk {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
}

impl RecoveryRisk {
    pub(crate) fn allows_recovery(self) -> bool {
        self.danger <= self.avoidance / 4
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRoll {
    pub(crate) roll: i32,
    pub(crate) below_half_hp: bool,
    pub(crate) below_quarter_hp: bool,
}

impl RecoveryRoll {
    pub(crate) fn adjusted(self) -> i32 {
        let penalties = i32::from(self.below_half_hp) + i32::from(self.below_quarter_hp);
        self.roll - 10 * penalties
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RestKind {
    Healing,
    Mana,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestEffect {
    NoteHealing,
    NoteMana,
    RestUntil(u8),
    ResetBounceTimer,
    ResetInvisibilityTimer,
    LeaveShop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RestPlan(pub(crate) &'static [RestEffect]);

impl RestKind {
    pub(crate) fn plan(self) -> RestPlan {
        use RestEffect::*;

        match self {
            Self::Healing => RestPlan(&[
                NoteHealing,
                RestUntil(b'&'),
                ResetBounceTimer,
                ResetInvisibilityTimer,
            ]),
            Self::Mana => RestPlan(&[NoteMana, RestUntil(b'*'), LeaveShop]),
        }
    }
}

impl fmt::Display for RestPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}
