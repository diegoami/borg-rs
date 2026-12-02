//! Policy for repositioning to line up a ranged attack.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ready {
        monsters: bool,
        bounce: i32,
        hungry: bool,
        weak: bool,
        food: i32,
    },
    Position {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Clear {
        adjacent_monster: bool,
    },
    Worthwhile {
        score: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Ready {
                monsters,
                bounce,
                hungry,
                weak,
                food,
            } => monsters && bounce <= 500 && !hungry && !weak && food != 0,
            Self::Position {
                x,
                y,
                width,
                height,
            } => (2..=width - 2).contains(&x) && (2..=height - 2).contains(&y),
            Self::Clear { adjacent_monster } => !adjacent_monster,
            Self::Worthwhile { score } => score > 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    MagicMissile,
    NetherBolt,
    Launcher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub [Source; 3]);

impl fmt::Display for Sources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn sources() -> Sources {
    Sources([Source::MagicMissile, Source::NetherBolt, Source::Launcher])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Offsets(pub [(i32, i32); 24]);

impl fmt::Display for Offsets {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn offsets() -> Offsets {
    Offsets([
        (-2, -2),
        (-2, -1),
        (-2, 0),
        (-2, 1),
        (-2, 2),
        (-1, -2),
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (-1, 2),
        (0, -2),
        (0, -1),
        (0, 1),
        (0, 2),
        (1, -2),
        (1, -1),
        (1, 0),
        (1, 1),
        (1, 2),
        (2, -2),
        (2, -1),
        (2, 0),
        (2, 1),
        (2, 2),
    ])
}
