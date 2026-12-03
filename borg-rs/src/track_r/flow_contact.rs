//! Direct contact policy for monsters, objects and traps on a flow step.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Climb {
        up: bool,
        forced_descent: bool,
    },
    Monster {
        race: i32,
        max_race: i32,
    },
    Attack {
        afraid: bool,
        protected_town_unique: bool,
    },
    OrbType {
        orbed: bool,
        tval: i32,
        first: i32,
        end: i32,
    },
    ChestDisarm {
        power: i32,
        known: bool,
        skill: i32,
        failure: i32,
    },
    ChestOpen {
        power: i32,
        unknown: bool,
    },
    Trap {
        light: bool,
        blind: bool,
        confused: bool,
        frightening: bool,
        trap: bool,
    },
    TrapSpell {
        mana: i32,
        max_mana: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Climb { up, forced_descent } => up && !forced_descent,
            Self::Monster { race, max_race } => (1..max_race - 1).contains(&race),
            Self::Attack {
                afraid,
                protected_town_unique,
            } => !afraid && !protected_town_unique,
            Self::OrbType {
                orbed,
                tval,
                first,
                end,
            } => !orbed && (first..end).contains(&tval),
            Self::ChestDisarm {
                power,
                known,
                skill,
                failure,
            } => power > 1 && known && skill - power >= failure,
            Self::ChestOpen { power, unknown } => power < 0 || unknown,
            Self::Trap {
                light,
                blind,
                confused,
                frightening,
                trap,
            } => trap && light && !blind && !confused && !frightening,
            Self::TrapSpell { mana, max_mana } => mana > max_mana * 4 / 5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Contact {
    Climb,
    Attack,
    ChestDisarm,
    ChestOpen,
    Orb,
    Pickup,
    DisableTrapActivation,
    DisableTrapSpell,
    DisarmTrap,
}
