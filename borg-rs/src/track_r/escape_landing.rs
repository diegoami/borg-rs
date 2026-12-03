//! Sampling rules for random phase and teleport landings.

pub(crate) const TRIALS: i32 = 100;
pub(crate) const ATTEMPTS: i32 = 100;
pub(crate) const PHASE_RANGE: i32 = 10;
pub(crate) const TELEPORT_RANGE: i32 = 100;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Distance {
        distance: i32,
        extent: i32,
    },
    Interior {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Blocked {
        floor: bool,
        occupied: bool,
        web: bool,
    },
    Unreliable {
        unknown: bool,
        max_hp: i32,
        attempts: i32,
    },
    Fatal {
        danger: i32,
        hp: i32,
    },
    TeleportUnknown {
        detected: bool,
        age: i32,
    },
    Supplies {
        phase_or_teleport: i32,
        escape: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Distance { distance, extent } => (extent / 2..=extent).contains(&distance),
            Self::Interior {
                x,
                y,
                width,
                height,
            } => (1..width - 1).contains(&x) && (1..height - 1).contains(&y),
            Self::Blocked {
                floor,
                occupied,
                web,
            } => !floor || occupied || web,
            Self::Unreliable {
                unknown,
                max_hp,
                attempts,
            } => (unknown && max_hp < 30) || attempts >= ATTEMPTS,
            Self::Fatal { danger, hp } => hp < danger,
            Self::TeleportUnknown { detected, age } => detected || age > 2000,
            Self::Supplies {
                phase_or_teleport,
                escape,
            } => phase_or_teleport != 0 || escape != 0,
        }
    }
}
