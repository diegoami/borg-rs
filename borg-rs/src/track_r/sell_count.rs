//! Sellable-pack counting for the dungeon return and town departure policies.

#[derive(Clone, Copy, Debug)]
pub(crate) struct SellGreed {
    pub gold: i32,
    pub level: i32,
    pub max_depth: i32,
}

impl SellGreed {
    pub(crate) fn threshold(self) -> i32 {
        let baseline = self.gold / 100;
        match self.level {
            ..=4 => baseline,
            5..=9 => baseline + 5,
            10..=12 => baseline + 10,
            13..=14 => baseline + 20,
            15..=19 => baseline + 35,
            20..=24 => baseline + 50,
            25.. if self.max_depth >= 50 => 75_000,
            25.. => (baseline + 100).clamp(1_000, 25_000),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SaleSupply {
    Healing,
    Speed,
    Escape,
    AttackWand,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SellCountCheck {
    HasValue { quantity: u8, value: i32 },
    KeepGear { swap: bool, ammo: bool },
    KeepSupply(SaleSupply),
    Cheap { unit_price: i32, quantity: u8, threshold: i32 },
    KeepPower { before: i32, after: i32 },
}

impl SellCountCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::HasValue { quantity, value } => quantity != 0 && value > 0,
            Self::KeepGear { swap, ammo } => swap || ammo,
            Self::KeepSupply(supply) => !matches!(supply, SaleSupply::Other),
            Self::Cheap { unit_price, quantity, threshold } => i32::from(quantity) * unit_price < threshold,
            Self::KeepPower { before, after } => before <= after.wrapping_add(50),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_level_greed_overrides_the_deep_fixed_threshold() {
        let input = SellGreed { gold: 199, level: 25, max_depth: 50 };
        assert_eq!(input.threshold(), 75_000);
        assert_eq!(SellGreed { level: 24, ..input }.threshold(), 51);
        assert_eq!(SellGreed { level: 4, ..input }.threshold(), 1);
        assert_eq!(SellGreed { max_depth: 49, ..input }.threshold(), 1_000);
    }

    #[test]
    fn power_tolerance_is_inclusive_and_wraps() {
        let accepts = |after| SellCountCheck::KeepPower { before: 100, after }.applies();
        assert!(!accepts(49));
        assert!(accepts(50));
        assert!(!accepts(i32::MAX));
    }
}
