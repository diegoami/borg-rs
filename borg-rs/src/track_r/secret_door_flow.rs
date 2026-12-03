//! Policy for choosing and recording searches for secret doors.

use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_GRANITE, FEAT_OPEN, FEAT_RUBBLE, FEAT_SECRET,
};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Start {
        depth: i32,
        weak: bool,
        elapsed: i32,
        safe: bool,
    },
    Risk {
        bored: bool,
        danger: i32,
        avoidance: i32,
    },
    Surface {
        known: bool,
        trap: bool,
        floor: bool,
    },
    Target {
        cost: i32,
        level: i32,
        searches: u8,
        bored: bool,
    },
    LeashProbe {
        has_stair: bool,
        level: i32,
        safe: bool,
    },
    Leash {
        level: i32,
        player: i32,
        target: i32,
    },
    Prefer {
        best: i32,
        value: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Start {
                depth,
                weak,
                elapsed,
                safe,
            } => depth != 0 && !weak && (elapsed <= 3000 || !safe),
            Self::Risk {
                bored,
                danger,
                avoidance,
            } => bored || danger <= avoidance / 4,
            Self::Surface { known, trap, floor } => known && !trap && floor,
            Self::Target {
                cost,
                level,
                searches,
                bored,
            } => {
                cost < 50
                    && (level >= 30 || cost < 25)
                    && searches < 50
                    && i32::from(searches) < level
                    && (bored || searches <= 5)
            }
            Self::LeashProbe {
                has_stair,
                level,
                safe,
            } => has_stair && level < 15 && safe,
            Self::Leash {
                level,
                player,
                target,
            } => {
                let broad = level * 3 + 9;
                let tight = level + 9;
                (player > broad || target < broad)
                    && (level > 3 || target < level + 5)
                    && (level > 10 || target < tight)
            }
            Self::Prefer { best, value } => best < 0 || value >= best,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub feature: u32,
    pub occupied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Evidence {
    Reject,
    Support { cardinal: i32, diagonal: i32 },
}

impl fmt::Display for Evidence {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn evidence(near: [Grid; 8]) -> Evidence {
    let (sides, corners) = near.split_at(4);
    if !sides.iter().any(|grid| grid.feature >= FEAT_GRANITE)
        || near.iter().any(|grid| grid.occupied)
    {
        return Evidence::Reject;
    }
    let diagonal = corners
        .iter()
        .filter(|grid| grid.feature >= FEAT_SECRET && grid.feature != FEAT_RUBBLE)
        .count() as i32;
    if diagonal < 2 {
        return Evidence::Reject;
    }
    let cardinal = sides
        .iter()
        .filter(|grid| {
            let f = grid.feature;
            f != FEAT_RUBBLE
                && ((FEAT_SECRET..=FEAT_GRANITE).contains(&f)
                    || matches!(f, FEAT_OPEN | FEAT_BROKEN | FEAT_CLOSED))
        })
        .count() as i32;
    Evidence::Support { cardinal, diagonal }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SearchScore {
    pub cardinal: i32,
    pub diagonal: i32,
    pub searches: u8,
    pub cost: i32,
    pub elapsed: i32,
    pub level: i32,
    pub bored: bool,
}

impl SearchScore {
    pub(crate) fn value(self) -> i32 {
        let value = self.cardinal * 500 + self.diagonal * 100
            - i32::from(self.searches) * 40
            - self.cost * 2
            - self.elapsed
            - (50 - self.level) * 5;
        if value > 0 && (self.bored || value >= 1500) {
            value
        } else {
            -1
        }
    }
}

pub(crate) fn next_search_count(count: u8) -> u8 {
    if count < 100 {
        count + 5
    } else {
        count
    }
}
