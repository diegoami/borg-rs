//! Stat bonuses applied before examining the bow and main weapon.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::*;

/// `borg_adj_dex_ta`
const BORG_ADJ_DEX_TA: [i32; 38] = [
    -4, -3, -2, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 4, 5, 6, 7, 8, 9, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

/// Stat Table (STR) -- bonus to dam (`borg_adj_str_td`)
const BORG_ADJ_STR_TD: [i32; 38] = [
    -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 5, 5, 6, 7, 8, 9, 10,
    11, 12, 13, 14, 15, 16, 18, 20,
];

/// Stat Table (DEX) -- bonus to hit (`borg_adj_dex_th`)
const BORG_ADJ_DEX_TH: [i32; 38] = [
    -3, -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 6, 7, 8, 9, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

/// Stat Table (STR) -- bonus to hit (`borg_adj_str_th`)
const BORG_ADJ_STR_TH: [i32; 38] = [
    -3, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

/// `borg_adj_str_dig`
const BORG_ADJ_STR_DIG: [i32; 38] = [
    0, 0, 1, 2, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 10, 12, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60,
    65, 70, 75, 80, 85, 90, 95, 100, 100, 100,
];

pub(crate) struct StatModifiers {
    gorged: bool,
    dexterity: usize,
    strength: usize,
}

impl StatModifiers {
    pub(crate) fn from_values(trait_value: impl Fn(u32) -> i32) -> Self {
        Self {
            gorged: trait_value(BI_ISGORGED) != 0,
            dexterity: trait_value(BI_DEX_INDEX) as usize,
            strength: trait_value(BI_STR_INDEX) as usize,
        }
    }

    /// Apply the writes in donor order, including the hold read before digging.
    pub(super) fn apply(
        self,
        mut write: impl FnMut(Write),
        strength_hold: impl FnOnce(usize) -> i32,
    ) -> i32 {
        if self.gorged {
            write(Write::Add(BI_SPEED, -10));
        }
        write(Write::Add(BI_ARMOR, BORG_ADJ_DEX_TA[self.dexterity]));
        write(Write::Add(BI_TODAM, BORG_ADJ_STR_TD[self.strength]));
        write(Write::Add(BI_TOHIT, BORG_ADJ_DEX_TH[self.dexterity]));
        write(Write::Add(BI_TOHIT, BORG_ADJ_STR_TH[self.strength]));

        let hold = strength_hold(self.strength);
        write(Write::Add(BI_DIG, BORG_ADJ_STR_DIG[self.strength]));
        hold
    }
}
