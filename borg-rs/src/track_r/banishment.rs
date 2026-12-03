//! Mass Banishment and periodic removal of overpopulated monster groups.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    MassDanger {
        danger: i32,
        avoidance: i32,
        simulation: bool,
    },
    MassStrain {
        strain: i32,
        hp: i32,
    },
    Improvement {
        before: i32,
        after: i32,
        limit: i32,
    },
    NastyHealth {
        hp: i32,
        max_hp: i32,
    },
    NastyDepth(i32),
    NastyDanger {
        danger: i32,
        avoidance: i32,
    },
    NastyCount {
        population: i32,
        limit: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::MassDanger {
                danger,
                avoidance,
                simulation,
            } => !simulation || danger >= avoidance * 12 / 10,
            Self::MassStrain { strain, hp } => strain * 12 / 10 < hp,
            Self::Improvement {
                before,
                after,
                limit,
            } => before > after && after <= limit,
            Self::NastyHealth { hp, max_hp } => hp >= 250 && hp >= max_hp * 7 / 10,
            Self::NastyDepth(depth) => depth >= 25,
            Self::NastyDanger { danger, avoidance } => danger <= avoidance / 4,
            Self::NastyCount { population, limit } => population >= limit,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MassProjection {
    pub danger: i32,
    pub removed: i32,
    pub strain: i32,
    pub unique: i32,
}

impl MassProjection {
    pub(crate) fn adjusted(self) -> i32 {
        let projected = (self.danger - self.removed).max(0) + self.strain;
        if self.unique >= 10 && self.strain / 3 > 8 {
            projected * 6 / 10
        } else {
            projected
        }
    }
}
