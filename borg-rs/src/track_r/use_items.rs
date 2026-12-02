//! Useful item and recharge decisions. Item identities and effects are resolved by the adapter.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UseAction {
    UnholyReprieve,
    DrinkRestoreLife,
    DrinkSlimeMold,
    RestoreExp,
    RestoreStLev,
    RestoreLife,
    RestoreAll,
    Purging,
    Restoring,
    ActivatePurging,
    ActivateWaybread,
    RechargeScroll,
    RechargeSpell,
    RechargeActivation,
    Revitalize,
    Remembrance,
    RemoveHunger,
    HerbalCuring,
    GainStr,
    ActivateRestoreStr,
    GainInt,
    ActivateRestoreInt,
    GainWis,
    ActivateRestoreWis,
    GainDex,
    ActivateRestoreDex,
    GainCon,
    ActivateRestoreCon,
    EatSlimeMold,
    EatSlice,
    EatApple,
    EatPint,
    EatHandful,
    EatHoneyCake,
    EatRation,
    EatWaybread,
    EatDraught,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UseStage {
    Experience,
    StatGains,
    RestoreStr,
    RestoreInt,
    RestoreWis,
    RestoreDex,
    RestoreCon,
    Hunger,
    Immediate,
    Recharge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct UsePlan(pub &'static [UseAction]);

impl fmt::Display for UsePlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct UseOrder(pub &'static [UseStage]);

impl fmt::Display for UseOrder {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn utility_order() -> UseOrder {
    use UseStage::*;
    UseOrder(&[
        Experience, StatGains,
        RestoreStr, RestoreInt, RestoreWis, RestoreDex, RestoreCon,
        Immediate, Hunger,
    ])
}

impl UseStage {
    pub(crate) fn plan(self) -> UsePlan {
        use UseAction::*;
        use UseStage::{Experience, Hunger, Immediate, Recharge, RestoreCon, RestoreDex, RestoreInt, RestoreStr, RestoreWis, StatGains};
        UsePlan(match self {
        Experience => &[
            Revitalize, Remembrance, UnholyReprieve, RestoreExp,
            RestoreStLev, RestoreLife, DrinkRestoreLife,
        ],
        StatGains => &[GainStr, GainInt, GainWis, GainDex, GainCon],
        RestoreStr => &[GainStr, Purging, ActivatePurging, ActivateRestoreStr, RestoreAll, Restoring],
        RestoreInt => &[GainInt, ActivateRestoreInt, RestoreAll, Restoring],
        RestoreWis => &[GainWis, ActivateRestoreWis, RestoreAll, Restoring],
        RestoreDex => &[GainDex, ActivateRestoreDex, RestoreAll, Restoring],
        RestoreCon => &[GainCon, ActivateRestoreCon, RestoreAll, Purging, ActivatePurging, Restoring],
        Hunger => &[
            RemoveHunger, HerbalCuring, DrinkSlimeMold, EatSlimeMold,
            EatSlice, EatApple, EatPint, EatHandful,
            EatHoneyCake, EatRation, EatWaybread, EatDraught,
            ActivateWaybread,
        ],
        Immediate => &[],
        Recharge => &[RechargeScroll, RechargeSpell, RechargeActivation],
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UseCheck {
    CanRead { blind: bool, confused: bool },
    Known { quantity: u8, aware: bool },
    RechargeKnown { quantity: u8, aware: bool, identified: bool },
    RechargeWand { charges: i32 },
    RechargeStaff { charges: i32, quantity: u8, teleport_in_town: bool },
    ImmediatePotion { enlightenment: bool, augmentation: bool, in_dungeon: bool },
    ImmediateScroll { useful: bool, in_dungeon: bool },
}

impl UseCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::CanRead { blind, confused } => !(blind || confused),
            Self::Known { quantity, aware } => aware && quantity != 0,
            Self::RechargeKnown { quantity, aware, identified } => identified && aware && quantity != 0,
            Self::RechargeWand { charges } => charges <= 1,
            Self::RechargeStaff { charges, quantity, teleport_in_town } => {
                let allowed = charges <= 1 || teleport_in_town;
                let stacked = charges >= 1 && charges + i32::from(quantity) >= 4;
                allowed && !stacked
            }
            Self::ImmediatePotion { enlightenment, augmentation, in_dungeon } => {
                if enlightenment { in_dungeon } else { augmentation }
            }
            Self::ImmediateScroll { useful, in_dungeon } => useful && in_dungeon,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacked_staves_override_the_town_teleport_allowance() {
        let eligible = |charges, quantity, teleport_in_town| {
            UseCheck::RechargeStaff { charges, quantity, teleport_in_town }.applies()
        };
        assert!(eligible(2, 1, true));
        assert!(!eligible(2, 2, true));
        assert!(!eligible(2, 1, false));
        assert!(eligible(0, 4, false));
        assert!(!eligible(1, 3, false));
    }

    #[test]
    fn phase_and_source_orders_keep_the_donor_precedence() {
        let order = utility_order().0;
        assert_eq!(order.first(), Some(&UseStage::Experience));
        assert_eq!(&order[7..], &[UseStage::Immediate, UseStage::Hunger]);
        assert_eq!(UseStage::Recharge.plan().0, &[
            UseAction::RechargeScroll, UseAction::RechargeSpell, UseAction::RechargeActivation,
        ]);
        assert_eq!(UseStage::RestoreCon.plan().0[2..], [
            UseAction::RestoreAll, UseAction::Purging, UseAction::ActivatePurging, UseAction::Restoring,
        ]);
    }
}
