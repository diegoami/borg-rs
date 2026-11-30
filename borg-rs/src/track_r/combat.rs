//! Combat selection over scores already obtained by the native caller.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum CombatDomain {
    Attack,
    Defence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CombatChoice {
    pub(crate) index: i32,
    pub(crate) score: i32,
}

impl CombatChoice {
    pub(crate) const NONE: Self = Self { index: -1, score: 0 };
}

impl fmt::Display for CombatChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"index\":{},\"score\":{}}}", self.index, self.score)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CombatSelection {
    pub(crate) domain: CombatDomain,
    pub(crate) best: CombatChoice,
    pub(crate) candidate: CombatChoice,
}

impl CombatSelection {
    pub(crate) fn winner(self) -> CombatChoice {
        if self.candidate.score > self.best.score {
            self.candidate
        } else {
            self.best
        }
    }
}

pub(crate) fn native_combat_selection(input: CombatSelection) -> CombatChoice {
    if input.candidate.score <= input.best.score {
        return input.best;
    }
    input.candidate
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeScore {
    pub(crate) damage: i32,
    pub(crate) danger: i32,
    pub(crate) partial_at_high_level: bool,
}

impl MeleeScore {
    pub(crate) fn score(self) -> i32 {
        let danger = if self.partial_at_high_level { self.danger / 10 } else { self.danger };
        self.damage + danger
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeTarget {
    pub(crate) previous: Option<i32>,
    pub(crate) score: i32,
}

impl MeleeTarget {
    pub(crate) fn preferred(self) -> bool {
        self.previous.is_none_or(|best| self.score >= best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_combat_selection_keeps_first_positive_best_score() {
        for domain in [CombatDomain::Attack, CombatDomain::Defence] {
            let mut best = CombatChoice::NONE;
            for (index, score, expected) in [(0, -3, -1), (1, 0, -1), (2, 5, 2), (3, 5, 2), (4, 6, 4)] {
                let selection = CombatSelection {
                    domain, best, candidate: CombatChoice { index, score },
                };
                best = selection.winner();
                assert_eq!(native_combat_selection(selection), best);
                assert_eq!(best.index, expected);
            }
        }
    }
}
