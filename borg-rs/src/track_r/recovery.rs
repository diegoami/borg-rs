//! Pure recovery decisions and ordered rest effects.

use std::fmt;

pub(crate) mod cures;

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
    RechargeRod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestEffect {
    NoteHealing,
    NoteMana,
    NoteRodRecharge,
    RestUntil(u8),
    Rest100Turns,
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
            Self::RechargeRod => RestPlan(&[NoteRodRecharge, ResetBounceTimer, Rest100Turns, LeaveShop]),
        }
    }
}

impl fmt::Display for RestPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RestResource {
    HitPoints,
    HealingMana { depth: i32 },
    RefillMana,
}

#[derive(Clone, Copy)]
pub(crate) struct RestNeed {
    pub(crate) resource: RestResource,
    pub(crate) current: i32,
    pub(crate) maximum: i32,
}

impl RestNeed {
    pub(crate) fn needs_rest(self) -> bool {
        let target = match self.resource {
            RestResource::HitPoints => self.maximum,
            RestResource::HealingMana { depth: 86.. } => self.maximum * 7 / 10,
            RestResource::HealingMana { .. } => self.maximum * 6 / 10,
            RestResource::RefillMana => self.maximum * 8 / 10,
        };
        self.current < target
    }
}
