//! Priorities for the ordered sections of the dungeon driver.

use std::fmt;

/// Exploration turns by item feeling. Zero means no feeling yet.
pub(crate) const BORG_STUFF_FEELING: [i32; 12] = [
    50000, 8000, 8000, 8000, 8000, 5000, 5000, 100, 100, 100, 100, 0,
];

#[derive(Clone, Copy, Debug)]
pub(crate) enum LevelStay {
    EarlyLevel { level: i32 },
    LowFood { regenerates: bool },
    AwaitFeeling { minimum_squares: u16 },
    ItemFeeling { index: usize, bored: bool },
}

impl LevelStay {
    pub(crate) fn turns(self) -> i32 {
        match self {
            Self::EarlyLevel { level } => level.wrapping_mul(50),
            Self::LowFood { regenerates: true } => 2000,
            Self::LowFood { regenerates: false } => 2500,
            Self::AwaitFeeling { minimum_squares } => i32::from(minimum_squares) * 10,
            Self::ItemFeeling { index, bored } => {
                let turns = BORG_STUFF_FEELING[index];
                if bored { turns / 10 } else { turns }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LevelTimeout {
    pub elapsed: i32,
    pub budget: i32,
    pub max_depth: i32,
    pub tracking_unique: bool,
    pub avoid_descent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TimeoutAction {
    Stay,
    Ascend,
    RandomStair,
}

impl fmt::Display for TimeoutAction {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl LevelTimeout {
    pub(crate) fn action(self) -> TimeoutAction {
        if self.elapsed <= self.budget || (self.max_depth >= 99 && self.tracking_unique) {
            TimeoutAction::Stay
        } else if self.avoid_descent {
            TimeoutAction::Ascend
        } else {
            TimeoutAction::RandomStair
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShopRotationHold {
    pub level: i32,
    pub depth: i32,
    pub elapsed: i32,
    pub ascending: bool,
    pub food: i32,
}

impl ShopRotationHold {
    pub(crate) fn applies(self) -> bool {
        self.ascending && self.depth == 1 && self.level > 10 && self.elapsed < 200 && self.food > 1
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LevelExitStart {
    pub depth: i32,
    pub recalling: bool,
    pub morgoth_nearby: bool,
    pub since_morgoth: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExitStartAction {
    WaitForRecall,
    ResetLeavingGoals,
    Continue,
}

impl fmt::Display for ExitStartAction {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl LevelExitStart {
    pub(crate) fn action(self) -> ExitStartAction {
        if self.recalling && self.depth != 1 {
            ExitStartAction::WaitForRecall
        } else if self.depth == 100 && self.morgoth_nearby && self.since_morgoth < 5000 {
            ExitStartAction::ResetLeavingGoals
        } else {
            ExitStartAction::Continue
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlowGoal {
    Kill,
    Take,
    Misc,
    Dark,
    Extra,
    Bore,
    Vault,
    Recover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DungeonAction {
    Learn,
    ArmDigger,
    ArmUnarmed,
    DigCorridor,
    Attack,
    Wear,
    SwapRings,
    WearRings,
    Continue(FlowGoal),
    Collect { visible: bool, range: i32 },
    RemoveEquipment,
    DumpQuiver,
    CheckLight,
    RecoverNow,
    FindRecovery(i32),
    Buff,
    Vein { visible: bool, range: i32 },
    Hunt { visible: bool, range: i32 },
    Aim,
    UseItems,
    Identify,
    Enchant,
    Recharge,
    DropJunk,
    MakeSpace,
    DropHeavy,
    HuntVaultRange,
    ExcavateVault,
    FindVault(i32),
    ExploreNearby,
    BraveAttack,
    LightBeam,
    ExploreFar,
    LightForDoors,
    LeaveBored,
    SearchDoors,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DungeonPhase {
    Encounter,
    Resources,
    ResumeExploration,
    VaultSearch,
    DeepSearch,
    BraveContact,
    BraveVault,
    BraveSearch,
    BraveExplore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DungeonPlan(pub &'static [DungeonAction]);

impl fmt::Display for DungeonPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

impl DungeonPhase {
    pub(crate) fn plan(self) -> DungeonPlan {
        use DungeonAction::*;
        use FlowGoal::*;
        DungeonPlan(match self {
            DungeonPhase::Encounter => &[
                Learn,
                ArmDigger,
                ArmUnarmed,
                DigCorridor,
                Attack,
                Wear,
                SwapRings,
                WearRings,
                Continue(Take),
                Collect { visible: true, range: 5 },
                WearRings,
                RemoveEquipment,
                DumpQuiver,
                CheckLight,
                Continue(Recover),
                RecoverNow,
                FindRecovery(50),
                Buff,
            ],
            DungeonPhase::Resources => &[
                Continue(Take),
                Collect { visible: false, range: 5 },
                Vein { visible: true, range: 5 },
                Continue(Kill),
                Hunt { visible: true, range: 20 },
                Continue(Take),
                Collect { visible: false, range: 10 },
                Vein { visible: false, range: 10 },
                Continue(Kill),
                Continue(Vault),
                Aim,
                UseItems,
                Identify,
                Enchant,
                Recharge,
                DropJunk,
                MakeSpace,
                DropHeavy,
                Continue(Take),
                Collect { visible: true, range: 250 },
                Vein { visible: true, range: 250 },
            ],
            DungeonPhase::ResumeExploration => &[
                Continue(Misc),
                Continue(Dark),
                Continue(Extra),
                Continue(Bore),
                Continue(Vault),
            ],
            DungeonPhase::VaultSearch => &[
                HuntVaultRange,
                Collect { visible: false, range: 35 },
                Vein { visible: false, range: 35 },
                ExcavateVault,
                FindVault(35),
                ExploreNearby,
            ],
            DungeonPhase::DeepSearch => &[
                Hunt { visible: false, range: 250 },
                Collect { visible: false, range: 250 },
                Vein { visible: false, range: 250 },
                ExploreNearby,
            ],
            DungeonPhase::BraveContact => &[
                BraveAttack,
                LightBeam,
            ],
            DungeonPhase::BraveVault => &[
                Continue(Kill),
                Hunt { visible: true, range: 35 },
                Continue(Take),
                Collect { visible: true, range: 35 },
                Vein { visible: true, range: 35 },
                Continue(Vault),
                FindVault(35),
            ],
            DungeonPhase::BraveSearch => &[
                Continue(Kill),
                Hunt { visible: true, range: 250 },
                Continue(Take),
                Collect { visible: true, range: 250 },
                Vein { visible: true, range: 250 },
            ],
            DungeonPhase::BraveExplore => &[
                Continue(Misc),
                Continue(Dark),
                Continue(Extra),
                Continue(Bore),
                ExploreNearby,
                ExploreFar,
                LightForDoors,
                Collect { visible: false, range: 250 },
                Vein { visible: false, range: 250 },
                Hunt { visible: false, range: 250 },
                LightForDoors,
                LeaveBored,
                SearchDoors,
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ExitStartAction, LevelExitStart, LevelStay, LevelTimeout, ShopRotationHold, TimeoutAction};

    #[test]
    fn exploration_budget_uses_the_selected_donor_rule() {
        assert_eq!(LevelStay::EarlyLevel { level: 9 }.turns(), 450);
        assert_eq!(LevelStay::LowFood { regenerates: true }.turns(), 2000);
        assert_eq!(LevelStay::LowFood { regenerates: false }.turns(), 2500);
        assert_eq!(LevelStay::AwaitFeeling { minimum_squares: 100 }.turns(), 1000);
        assert_eq!(LevelStay::ItemFeeling { index: 0, bored: false }.turns(), 50000);
        assert_eq!(LevelStay::ItemFeeling { index: 7, bored: true }.turns(), 10);
        assert_eq!(LevelStay::ItemFeeling { index: 11, bored: false }.turns(), 0);
    }

    #[test]
    fn timeout_keeps_the_strict_budget_and_endgame_unique_exception() {
        let timeout = LevelTimeout {
            elapsed: 150,
            budget: 150,
            max_depth: 98,
            tracking_unique: true,
            avoid_descent: false,
        };
        assert_eq!(timeout.action(), TimeoutAction::Stay);

        let overdue = LevelTimeout { elapsed: 151, ..timeout };
        assert_eq!(overdue.action(), TimeoutAction::RandomStair);
        assert_eq!(LevelTimeout { max_depth: 99, ..overdue }.action(), TimeoutAction::Stay);
        assert_eq!(
            LevelTimeout { max_depth: 99, tracking_unique: false, avoid_descent: true, ..overdue }.action(),
            TimeoutAction::Ascend
        );
    }

    #[test]
    fn shop_rotation_holds_only_a_qualifying_ascent_from_depth_one() {
        let hold = ShopRotationHold {
            level: 11,
            depth: 1,
            elapsed: 199,
            ascending: true,
            food: 2,
        };
        assert!(hold.applies());
        assert!(!ShopRotationHold { level: 10, ..hold }.applies());
        assert!(!ShopRotationHold { depth: 2, ..hold }.applies());
        assert!(!ShopRotationHold { elapsed: 200, ..hold }.applies());
        assert!(!ShopRotationHold { ascending: false, ..hold }.applies());
        assert!(!ShopRotationHold { food: 1, ..hold }.applies());
    }

    #[test]
    fn level_exit_waits_for_recall_before_considering_morgoth() {
        let start = LevelExitStart {
            depth: 100,
            recalling: true,
            morgoth_nearby: true,
            since_morgoth: 4999,
        };
        assert_eq!(start.action(), ExitStartAction::WaitForRecall);
        assert_eq!(LevelExitStart { depth: 1, ..start }.action(), ExitStartAction::Continue);

        let sighting = LevelExitStart { recalling: false, ..start };
        assert_eq!(sighting.action(), ExitStartAction::ResetLeavingGoals);
        assert_eq!(LevelExitStart { depth: 99, ..sighting }.action(), ExitStartAction::Continue);
        assert_eq!(LevelExitStart { since_morgoth: 5000, ..sighting }.action(), ExitStartAction::Continue);
        assert_eq!(LevelExitStart { morgoth_nearby: false, ..sighting }.action(), ExitStartAction::Continue);
    }
}
