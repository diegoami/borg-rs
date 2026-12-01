//! Pure departure policy for dungeon heading, town return, and Recall.
//!
//! Preparation, restocking, command attempts, and notes are evaluated at the
//! existing call sites. In particular, a preparation call can replace the
//! reason buffer and update endgame readiness.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum HeadingCheck {
    BlockDescent { sellable: i32, drained: bool },
    BoredUnprepared { bored: bool, next_unprepared: bool },
    BoredUnsafe { bored: bool, avoidance: i32, hp: i32 },
    DiveShallow { sellable: i32 },
    DiveDeep { next_ready: bool, depth: i32 },
    ScumBeforeMorgoth { depth: i32, sauron_dead: bool, ready_morgoth: i32 },
    EndgameDive { king: bool, ready_for_99: bool },
    DepthLimit { direction: i32, depth: i32, limit: i32 },
    ReturnUp { direction: i32, rising: bool },
}

impl HeadingCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::BlockDescent { sellable, drained } => sellable >= 12 || drained,
            Self::BoredUnprepared { bored, next_unprepared } => bored && next_unprepared,
            Self::BoredUnsafe { bored, avoidance, hp } => bored && avoidance > hp,
            Self::DiveShallow { sellable } => sellable < 13,
            Self::DiveDeep { next_ready, depth } => next_ready && (75..100).contains(&depth),
            Self::ScumBeforeMorgoth { depth, sauron_dead, ready_morgoth } => {
                depth == 99
                    && sauron_dead
                    && ready_morgoth != 1
            }
            Self::EndgameDive { king, ready_for_99 } => king || ready_for_99,
            Self::DepthLimit { direction, depth, limit } => direction == 0 && depth > limit,
            Self::ReturnUp { direction, rising } => rising && direction == 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReturnCheck {
    ClimbUnprepared { tracking_unique: bool },
    ReturnUnprepared { max_depth: i32 },
    RecallDeeper { max_depth: i32, depth: i32, recalls: i32, gold: i32 },
    SellForGold { worships_gold: bool, max_level: i32, sellable: i32 },
    SellWhenBored { bored: bool, max_level: i32, sellable: i32 },
    FixExperience { bored: bool, drained: bool, level: i32 },
    MissHome {
        rising: bool,
        bored: bool,
        vault: bool,
        unique_nearby: bool,
        turns: i32,
        max_depth: i32,
        tracking_unique: bool,
    },
    ScummedLongEnough { max_depth: i32, depth: i32, turns: i32 },
    DepositPotions { vault: bool, final_fight: bool, extra_heal: i32, life: i32 },
}

impl ReturnCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::ClimbUnprepared { tracking_unique } => !tracking_unique,
            Self::ReturnUnprepared { max_depth } => max_depth > 65,
            Self::RecallDeeper { max_depth, depth, recalls, gold } => {
                max_depth > depth + 20
                    && (recalls >= 3 || gold > 2000)
            }
            Self::SellForGold { worships_gold, max_level, sellable } => {
                max_level <= 25
                    && (worships_gold || max_level < 15)
                    && sellable >= 12
            }
            Self::SellWhenBored { bored, max_level, sellable } => {
                bored
                    && max_level >= 26
                    && sellable >= 12
            }
            Self::FixExperience { bored, drained, level } => bored && drained && level != 50,
            Self::MissHome {
                rising,
                bored,
                vault,
                unique_nearby,
                turns,
                max_depth,
                tracking_unique,
            } => {
                !rising
                    && bored
                    && !vault
                    && !unique_nearby
                    && turns > 8000
                    && !(max_depth >= 99
                    && tracking_unique)
            }
            Self::ScummedLongEnough { max_depth, depth, turns } => {
                depth <= 12
                    && max_depth >= depth + 10
                    && turns > 3500
            }
            Self::DepositPotions { vault, final_fight, extra_heal, life } => {
                final_fight
                    && !vault
                    && (extra_heal >= 3 || life >= 1)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TravelCheck {
    MarkUpstairs { forced_descent: bool },
    RecallRising { rising: bool, turns: i32, depth: i32 },
    RecallRestock { need_restock: bool, depth: i32 },
    RecallNoStairs { rising: bool, bored: bool, turns: i32 },
    FallbackDown { upstairs: i16 },
}

impl TravelCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::MarkUpstairs { forced_descent } => !forced_descent,
            Self::RecallRising { rising, turns, depth } => depth >= 5 && rising && turns > 200,
            Self::RecallRestock { need_restock, depth } => depth >= 5 && need_restock,
            Self::RecallNoStairs { rising, bored, turns } => bored && rising && turns >= 1000,
            Self::FallbackDown { upstairs } => upstairs == 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TownRestock {
    pub max_depth: i32,
    pub risky: bool,
}

impl TownRestock {
    pub(crate) fn applies(self) -> bool {
        !self.risky && self.max_depth == 100
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TownRecall {
    pub max_depth: i32,
    pub recalls: i32,
    pub worships_gold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TownRecallStatus {
    Shallow,
    LowStock,
    CheckPreparation,
}

impl fmt::Display for TownRecallStatus {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl TownRecall {
    pub(crate) fn status(self) -> TownRecallStatus {
        let minimum = if self.worships_gold { 10 } else { 8 };
        if self.max_depth < minimum {
            TownRecallStatus::Shallow
        } else if self.recalls < 3 {
            TownRecallStatus::LowStock
        } else {
            TownRecallStatus::CheckPreparation
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn town_recall_keeps_depth_priority_and_gold_threshold() {
        let input = TownRecall { max_depth: 8, recalls: 3, worships_gold: false };
        assert_eq!(input.status(), TownRecallStatus::CheckPreparation);
        assert_eq!(TownRecall { recalls: 2, ..input }.status(), TownRecallStatus::LowStock);
        assert_eq!(TownRecall { max_depth: 7, recalls: 2, ..input }.status(), TownRecallStatus::Shallow);
        let worship = TownRecall { worships_gold: true, ..input };
        assert_eq!(worship.status(), TownRecallStatus::Shallow);
        assert_eq!(TownRecall { max_depth: 10, ..worship }.status(), TownRecallStatus::CheckPreparation);
        assert!(TownRestock { max_depth: 100, risky: false }.applies());
        assert!(!TownRestock { max_depth: 100, risky: true }.applies());
        assert!(!TownRestock { max_depth: 99, risky: false }.applies());
    }

    #[test]
    fn deep_dive_and_recall_attempts_keep_their_distinct_cutoffs() {
        assert!(!HeadingCheck::DiveDeep { next_ready: true, depth: 74 }.applies());
        assert!(HeadingCheck::DiveDeep { next_ready: true, depth: 75 }.applies());
        assert!(HeadingCheck::DiveDeep { next_ready: true, depth: 99 }.applies());
        assert!(!HeadingCheck::DiveDeep { next_ready: true, depth: 100 }.applies());
        assert!(!TravelCheck::RecallRising { rising: true, turns: 200, depth: 5 }.applies());
        assert!(TravelCheck::RecallRising { rising: true, turns: 201, depth: 5 }.applies());
        assert!(!TravelCheck::RecallRising { rising: true, turns: 201, depth: 4 }.applies());
        assert!(!TravelCheck::RecallNoStairs { rising: true, bored: true, turns: 999 }.applies());
        assert!(TravelCheck::RecallNoStairs { rising: true, bored: true, turns: 1000 }.applies());
    }
}
