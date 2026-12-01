//! Shop choice and the ordering of town inventory attempts.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShopNeeds {
    pub cut: bool,
    pub poisoned: bool,
    pub food: i32,
    pub light: i32,
    pub level: i32,
    pub gold: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShopUrgency {
    pub alchemist: bool,
    pub general_store: bool,
    pub immediate: bool,
}

impl fmt::Display for ShopUrgency {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out, "{{\"alchemist\":{},\"general_store\":{},\"immediate\":{}}}",
            self.alchemist, self.general_store, self.immediate
        )
    }
}

impl ShopNeeds {
    pub(crate) fn urgency(self) -> ShopUrgency {
        let alchemist = self.cut || self.poisoned;
        let upgrade_light = self.light == 1 && self.gold >= 100;
        ShopUrgency {
            alchemist,
            general_store: self.food == 0 || (self.light == 0 && self.level >= 2)
                || upgrade_light,
            immediate: alchemist || self.light == 0 || self.food == 0
                || (upgrade_light && self.level < 10),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ShopGuard {
    Visit { depth: i32 },
    Overdue { dwell: i32, bounces: i16 },
    KeepGoal { shop: i16, ware: i16 },
    PlayerMoneyScum { gold: i32, target: i32, depth: i32, light: i32, self_scum: bool },
    StockHome { target: i32 },
    StoreClock { dwell: i32 },
    WieldingDigger { digger: bool, artifact: bool },
}

impl ShopGuard {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Visit { depth } => depth == 0,
            Self::Overdue { dwell, bounces } => dwell > 2_000 || bounces > 1_350,
            Self::KeepGoal { shop, ware } => shop != -1 && ware != -1,
            Self::PlayerMoneyScum { gold, target, depth, light, self_scum } => {
                !self_scum && target != 0 && gold < target && depth == 0 && light != 0
            }
            Self::StockHome { target } => target == 0,
            Self::StoreClock { dwell } => (20_000..=20_010).contains(&dwell),
            Self::WieldingDigger { digger, artifact } => digger && !artifact,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ShopPhase {
    Urgent,
    MoneyScum,
    Routine,
    StockHome,
    Transact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShopAttempt {
    UrgentPurchase,
    UrgentHomeRetrieval,
    ScumPurchase,
    Deposit,
    Sell,
    Purchase,
    Retrieve,
    ClearHome,
    StockHome,
    WeaponBackup,
    ArmorBackup,
    SellCurrent,
    BuyCurrent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShopPlan(pub &'static [ShopAttempt]);

impl fmt::Display for ShopPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

impl ShopPhase {
    pub(crate) fn plan(self) -> ShopPlan {
        use ShopAttempt::*;
        ShopPlan(match self {
            Self::Urgent => &[UrgentPurchase, UrgentHomeRetrieval],
            Self::MoneyScum => &[ScumPurchase],
            Self::Routine => &[Deposit, Sell, Purchase, Retrieve, ClearHome],
            Self::StockHome => &[StockHome, WeaponBackup, ArmorBackup],
            Self::Transact => &[SellCurrent, BuyCurrent],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immediate_need_distinguishes_weak_light_from_a_lantern_upgrade() {
        let light = ShopNeeds { cut: false, poisoned: false, food: 1, light: 1, level: 9, gold: 100 };
        assert_eq!(light.urgency(), ShopUrgency { alchemist: false, general_store: true, immediate: true });
        assert!(!ShopNeeds { level: 10, ..light }.urgency().immediate);
        assert!(!ShopNeeds { gold: 99, ..light }.urgency().general_store);
        assert_eq!(ShopNeeds { cut: true, food: 0, ..light }.urgency(),
            ShopUrgency { alchemist: true, general_store: true, immediate: true });
    }

    #[test]
    fn ordinary_shopping_clears_the_home_before_trying_to_stock_it() {
        use ShopAttempt::*;
        assert_eq!(ShopPhase::Routine.plan().0, &[Deposit, Sell, Purchase, Retrieve, ClearHome]);
        assert_eq!(ShopPhase::StockHome.plan().0, &[StockHome, WeaponBackup, ArmorBackup]);
    }
}
