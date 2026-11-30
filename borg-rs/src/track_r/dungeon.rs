//! Priorities for the ordered sections of the dungeon driver.

use std::fmt;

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
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DungeonPhase {
    Encounter,
    Resources,
    ResumeExploration,
    VaultSearch,
    DeepSearch,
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
        })
    }
}
