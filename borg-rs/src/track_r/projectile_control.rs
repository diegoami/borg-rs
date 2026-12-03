//! Eligibility and danger reduction for projectile status effects.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Level {
        player: i32,
        monster: i32,
    },
    Ready {
        blocked: bool,
        slowed: bool,
        confused: bool,
        awake: bool,
        high_level: bool,
    },
    Polymorph {
        danger: i32,
        avoidance: i32,
        afraid: bool,
    },
    TurnUndead {
        confused: bool,
        slowed: bool,
        awake: bool,
        monster: i32,
        player: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Level { player, monster } => {
                monster
                    > 10 + if player < 13 {
                        0
                    } else {
                        (player - 10) / 4 * 3
                    }
            }
            Self::Ready {
                blocked,
                slowed,
                confused,
                awake,
                high_level,
            } => !(blocked || slowed || confused || !awake || high_level),
            Self::Polymorph {
                danger,
                avoidance,
                afraid,
            } => afraid || danger >= avoidance * 2,
            Self::TurnUndead {
                confused,
                slowed,
                awake,
                monster,
                player,
            } => !confused && !slowed && awake && monster <= player - 5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reduction {
    pub before: i32,
    pub after: i32,
    pub afraid_at_low_level: bool,
}

impl Reduction {
    pub(crate) fn score(self) -> i32 {
        self.before + if self.afraid_at_low_level { 20 } else { 0 } - self.after
    }
}
