//! Last-resort movement policy. Observations and random draws stay in the adapter.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    PhaseDoor,
    Portal,
    ShadowShift,
    PhaseActivation,
    LongActivation,
    Scroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub [Method; 6]);

impl fmt::Display for Methods {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods() -> Methods {
    use Method::*;
    Methods([
        PhaseDoor,
        Portal,
        ShadowShift,
        PhaseActivation,
        LongActivation,
        Scroll,
    ])
}

pub(crate) const VALID_DRAW_BUDGET: i32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Draw {
    Ignore,
    Candidate,
    Exhausted,
}

impl fmt::Display for Draw {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn draw(direction: i32, remaining: i32) -> Draw {
    match (direction, remaining) {
        (0 | 5, _) => Draw::Ignore,
        (_, 0) => Draw::Exhausted,
        _ => Draw::Candidate,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cell {
    pub fallback: bool,
    pub wall: bool,
    pub permanent: bool,
    pub occupied: bool,
    pub afraid_of_wall: bool,
    pub afraid_of_monster: bool,
}

impl Cell {
    pub(crate) fn passable(self) -> bool {
        if self.wall && !(self.fallback && self.afraid_of_wall && !self.permanent) {
            return false;
        }
        !self.occupied || !self.afraid_of_monster
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Rest,
    Direction { direction: i32, dig_first: bool },
}

impl fmt::Display for Move {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn movement(direction: i32, afraid: bool, boxed: bool) -> Move {
    if boxed {
        Move::Rest
    } else {
        Move::Direction {
            direction,
            dig_first: afraid,
        }
    }
}
