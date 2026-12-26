//! Retreat eligibility and safe-grid preference for recovery flows.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Recovery {
        bounce: i32,
        level: i32,
    },
    Need {
        hp: i32,
        max_hp: i32,
        mana: Option<(i32, i32)>,
        ailments: bool,
    },
    Ready {
        fleeing: bool,
        hungry: bool,
    },
    Bounds {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Anchor {
        stairs: bool,
        glyph: bool,
    },
    Mood {
        lava: bool,
        immune: bool,
        weak: bool,
        lit: bool,
        elapsed: i32,
    },
    RecentStep {
        index: i32,
    },
    RecoveryDistance {
        distance: i32,
    },
    Comfortable {
        danger: i32,
        fear: i32,
        avoidance: i32,
        mana: Option<(i32, i32)>,
        charging_rod: bool,
    },
    RestSurface {
        wall: bool,
        passable_rubble: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Recovery { bounce, level } => bounce <= 500 && level > 5,
            Self::Need {
                hp,
                max_hp,
                mana,
                ailments,
            } => {
                hp <= max_hp / 3
                    || mana.is_some_and(|(current, maximum)| maximum != 0 && current <= maximum / 4)
                    || ailments
            }
            Self::Ready { fleeing, hungry } => !fleeing && !hungry,
            Self::Bounds {
                x,
                y,
                width,
                height,
            } => (3..width - 2).contains(&x) && (3..height - 2).contains(&y),
            Self::Anchor { stairs, glyph } => stairs || glyph,
            Self::Mood {
                lava,
                immune,
                weak,
                lit,
                elapsed,
            } => (!lava || immune) && !weak && lit && elapsed < 2_000,
            Self::RecentStep { index } => index < 25,
            Self::RecoveryDistance { distance } => distance >= 7,
            Self::Comfortable { danger, fear, avoidance, mana, charging_rod } => {
                danger <= avoidance / 4 && (charging_rod || danger <= fear
                    || (danger < avoidance / 10 && mana.is_some_and(|(current, max)| current < max * 8 / 10)))
            }
            Self::RestSurface {
                wall,
                passable_rubble,
            } => !wall || passable_rubble,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cell {
    Floor(i32, i32),
    Wall(i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shapes(pub &'static [&'static [Cell]]);

impl fmt::Display for Shapes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn shapes() -> Shapes {
    use Cell::{Floor as F, Wall as W};
    Shapes(&[
        &[
            F(-1, 0),
            F(1, 0),
            W(0, -1),
            W(0, 1),
            W(1, -1),
            W(1, 1),
            W(-1, -1),
            W(-1, 1),
        ],
        &[
            F(0, -1),
            F(0, 1),
            W(-1, 0),
            W(1, 0),
            W(1, -1),
            W(1, 1),
            W(-1, -1),
            W(-1, 1),
        ],
        &[F(-1, 0), F(1, 0), W(0, -1), W(0, 1)],
        &[F(0, -1), F(0, 1), W(-1, 0), W(1, 0)],
        &[W(-1, 0), F(-1, -1), F(-1, 1), F(-2, 0)],
        &[W(1, 0), F(1, -1), F(1, 1), F(2, 0)],
        &[W(0, 1), F(-1, 1), F(1, 1), F(0, 2)],
        &[W(0, -1), F(-1, -1), F(1, -1), F(0, -2)],
    ])
}

pub(crate) const SCAN_RADIUS: i32 = 25;
