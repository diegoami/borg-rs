//! Reactive terrain destruction and immediate level-escape valuation.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    QuakeDanger {
        danger: i32,
        avoidance: i32,
        summoner: bool,
    },
    DestructionDanger {
        danger: i32,
        avoidance: i32,
        deep_and_wounded: bool,
    },
    DestructionStaff {
        danger: i32,
        avoidance: i32,
        low_hp: bool,
    },
    LevelDanger {
        danger: i32,
        avoidance: i32,
    },
    LevelUnique {
        morgoth: bool,
        unique: i32,
        anti_summon: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::QuakeDanger {
                danger,
                avoidance,
                summoner,
            } => summoner || danger >= avoidance * 6 / 10,
            Self::DestructionDanger {
                danger,
                avoidance,
                deep_and_wounded,
            } => danger > avoidance || (deep_and_wounded && danger > avoidance * 8 / 10),
            Self::DestructionStaff {
                danger,
                avoidance,
                low_hp,
            } => danger > avoidance * 4 || (low_hp && danger > avoidance),
            Self::LevelDanger { danger, avoidance } => danger >= avoidance * 2,
            Self::LevelUnique {
                morgoth,
                unique,
                anti_summon,
            } => !(morgoth || (unique >= 1 && anti_summon)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Projection {
    Quake {
        danger: i32,
        avoidance: i32,
        threats: i32,
    },
    Destruction {
        danger: i32,
        avoidance: i32,
        unique: i32,
    },
}

impl Projection {
    pub(crate) fn adjusted(self) -> i32 {
        match self {
            Self::Quake {
                danger,
                avoidance,
                threats,
            } if danger > avoidance * 7 / 10 => match threats {
                n if n >= 4 => danger / 3,
                3 => danger * 6 / 10,
                _ => 9999,
            },
            Self::Quake { .. } => 9999,
            Self::Destruction {
                danger,
                avoidance,
                unique,
            } => {
                if unique >= 10 || (unique <= 2 && danger < avoidance * 2) {
                    0
                } else {
                    danger
                }
            }
        }
    }
}
