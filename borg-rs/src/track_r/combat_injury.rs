//! Combat poison and bleeding gates and treatment order.

use super::recovery::cures::{Activation, Potion, Treatment};
use crate::borg_headers::borg_magic_h::{
    CURE_POISON, HEALING, HERBAL_CURING, HOLY_WORD, MINOR_HEALING,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    LeaveToEscape {
        danger: i32,
        avoidance: i32,
    },
    PoisonConcerning {
        poisoned: bool,
        hp: i32,
        max_hp: i32,
    },
    Critical {
        afflicted: bool,
        hp: i32,
        max_hp: i32,
    },
    Reserve {
        hp: i32,
        max_hp: i32,
    },
    BleedingLowHp {
        hp: i32,
        max_hp: i32,
    },
    BleedingRoll(i32),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::LeaveToEscape { danger, avoidance } => danger > avoidance * 2 / 10,
            Self::PoisonConcerning {
                poisoned,
                hp,
                max_hp,
            } => poisoned && hp < max_hp / 2,
            Self::Critical {
                afflicted,
                hp,
                max_hp,
            } => afflicted && (hp < 2 || hp < max_hp / 20),
            Self::Reserve { hp, max_hp } => hp < max_hp / 20,
            Self::BleedingLowHp { hp, max_hp } => hp < max_hp / 3,
            Self::BleedingRoll(draw) => draw < 20,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Poison,
    RestoreMana,
    EmergencyPoison,
    BuyTime,
    PoisonReserve,
    UnknownItems,
    Bleeding,
    BleedingReserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Recipe(pub &'static [Treatment]);

impl std::fmt::Display for Recipe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn recipe(stage: Stage) -> Recipe {
    use Treatment::*;

    Recipe(match stage {
        Stage::Poison => &[
            CastWithFailure(CURE_POISON, 60),
            CastWithFailure(HERBAL_CURING, 60),
            Quaff(Potion::CurePoison),
            Activate(Activation::CureBody),
            Activate(Activation::CureCritical),
            Activate(Activation::CureTemp),
            Activate(Activation::RemFearPois),
            Activate(Activation::CureFull),
            Activate(Activation::CureFull2),
            Activate(Activation::CureLarge),
            StaffCuringUnchecked,
            FastRecoveryMushroom,
            PurgingMushroom,
            Activate(Activation::PurgingMushroom),
            CureCritical { force: true },
            CastWithFailure(HEALING, 60),
            CastWithFailure(HOLY_WORD, 60),
            StaffHealing,
        ],
        Stage::RestoreMana => &[
            Quaff(Potion::RestoreMana),
            Activate(Activation::RestoreMana),
        ],
        Stage::EmergencyPoison => &[
            Cast(CURE_POISON),
            Cast(HERBAL_CURING),
            Cast(HOLY_WORD),
            Cast(HEALING),
        ],
        Stage::BuyTime => &[Quaff(Potion::CureLight), Quaff(Potion::CureSerious)],
        Stage::PoisonReserve => &[
            Quaff(Potion::StarHealing),
            Quaff(Potion::Life),
            Quaff(Potion::Healing),
        ],
        Stage::UnknownItems => &[QuaffUnknown, EatUnknown, UseUnknown],
        Stage::Bleeding => &[
            Quaff(Potion::CureSerious),
            Quaff(Potion::CureLight),
            CureCriticalBelow(10),
            Cast(MINOR_HEALING),
            Quaff(Potion::CureCritical),
        ],
        Stage::BleedingReserve => &[
            Quaff(Potion::Healing),
            Quaff(Potion::StarHealing),
            Quaff(Potion::Life),
        ],
    })
}
