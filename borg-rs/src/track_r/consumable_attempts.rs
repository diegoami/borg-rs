//! Use gates shared by normal and emergency consumable attempts.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    UnknownMatch {
        quantity: u8,
        type_matches: bool,
        aware: bool,
    },
    CriticalRation {
        vanilla: bool,
        last: i32,
        elapsed: i32,
    },
    CriticalRoll(i32),
    CriticalStock(i32),
    Read {
        dark: bool,
        blind: bool,
        confused: bool,
        forgetful: bool,
        unknown: bool,
    },
    Food {
        quantity: u8,
        aware: bool,
        edible: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::UnknownMatch {
                quantity,
                type_matches,
                aware,
            } => quantity != 0 && type_matches && !aware,
            Self::CriticalRation {
                vanilla,
                last,
                elapsed,
            } => {
                if vanilla {
                    elapsed > 4
                } else {
                    last != 0 && (1..=4).contains(&elapsed)
                }
            }
            Self::CriticalRoll(draw) => draw < 74,
            Self::CriticalStock(quantity) => quantity >= 2,
            Self::Read {
                dark,
                blind,
                confused,
                forgetful,
                unknown,
            } => !dark && !blind && !confused && (unknown || !forgetful),
            Self::Food {
                quantity,
                aware,
                edible,
            } => quantity != 0 && aware && edible,
        }
    }
}
