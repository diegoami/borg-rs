//! Tight-finger protection and initial ring valuation.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Fingers {
    pub loose: bool,
    pub tight: bool,
    pub loose_one_ring: bool,
    pub tight_one_ring: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Swap {
    Keep,
    RemoveLoose,
    Compare,
}

impl fmt::Display for Swap {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Fingers {
    pub(crate) fn swap(self) -> Swap {
        match (
            self.loose && !self.loose_one_ring,
            self.tight,
            self.tight_one_ring,
        ) {
            (true, false, _) => Swap::RemoveLoose,
            (_, true, false) => Swap::Compare,
            _ => Swap::Keep,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    SwapWindow {
        level_age: i32,
        depth: i32,
    },
    TwoPackSlots {
        hole: i32,
        slots: i32,
    },
    EmptyFingers {
        loose: bool,
        tight: bool,
    },
    InitialWindow {
        next_slot_empty: bool,
        hungry: bool,
        weak: bool,
        level_age: i32,
    },
    Candidate {
        present: bool,
        aware: bool,
        value: i32,
    },
    RingKind {
        randarts: bool,
        artifact: bool,
        identified: bool,
        ring: bool,
    },
    ReplaceBest {
        score: i32,
        best: i32,
        existing: bool,
    },
    Improves {
        score: i32,
        power: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::SwapWindow { level_age, depth } => depth == 0 && level_age <= 1000,
            Self::TwoPackSlots { hole, slots } => hole != -1 && hole + 1 < slots,
            Self::EmptyFingers { loose, tight } => !loose && !tight,
            Self::InitialWindow {
                next_slot_empty,
                hungry,
                weak,
                level_age,
            } => next_slot_empty && !hungry && !weak && level_age <= 2000,
            Self::Candidate {
                present,
                aware,
                value,
            } => present && aware && value != 0,
            Self::RingKind {
                randarts,
                artifact,
                identified,
                ring,
            } => ring && (!randarts || !artifact || identified),
            Self::ReplaceBest {
                score,
                best,
                existing,
            } => !existing || score >= best,
            Self::Improves { score, power } => score > power,
        }
    }
}

pub(crate) fn score(one_ring: bool, measured: i32, baseline: i32) -> i32 {
    if one_ring {
        baseline.wrapping_mul(2)
    } else {
        measured
    }
}
