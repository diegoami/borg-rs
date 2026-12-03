//! Attack device eligibility, charge valuation and unknown-item selection.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    WandDepth(i32),
    Charges(i32),
    DeviceFailure(i32),
    UnknownSlot {
        present: bool,
        matching_type: bool,
        aware: bool,
        charged: bool,
    },
    UnknownName {
        rod: bool,
        tried: bool,
    },
    WonderDanger {
        danger: i32,
        avoidance: i32,
    },
    DragonArmour {
        artifact: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::WandDepth(depth) => depth != 0,
            Self::Charges(charges) => charges != 0,
            Self::DeviceFailure(failure) => failure <= 500,
            Self::UnknownSlot {
                present,
                matching_type,
                aware,
                charged,
            } => present && matching_type && !aware && charged,
            Self::UnknownName { rod, tried } => !rod || !tried,
            Self::WonderDanger { danger, avoidance } => danger >= avoidance * 7 / 10,
            Self::DragonArmour { artifact } => !artifact,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Score {
    Staff(i32),
    Wand { value: i32, level: i32 },
}

impl Score {
    pub(crate) fn adjusted(self) -> i32 {
        match self {
            Self::Staff(value) => value - 50,
            Self::Wand { value, level } if level > 5 => value - 5,
            Self::Wand { value, .. } => value,
        }
    }
}
