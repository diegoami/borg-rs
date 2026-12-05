//! Port of `borg-home-power.c`: determine the power value of the home.
//! This is used to decide what items are best to keep at home.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!
//! Integer semantics: `value` is an `int32_t`; every C `value += x * 5L`
//! is done in `long` (i64) and truncated back to i32 (`add`). The
//! counters are the `int16_t` `st.home` fields (borg_home_notice), promoted
//! to `int`.

use crate::borg_headers::borg_trait_h::{
    BI_AID, BI_CLASS, BI_CLEVEL, BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXSP,
};
use crate::headers::list_tvals_h::{TV_FOOD, TV_POTION, TV_SCROLL, TV_STAFF};
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::home_power::{HomeEquipment, HomeInventory, HomeStackLimits};
use crate::engine;

/// `CLASS_WARRIOR` (borg-trait.h).
const CLASS_WARRIOR: i32 = 0;

/// `value += x` with `x` a C `long` expression: computed in i64, then
/// truncated to `int32_t`.
#[cfg(test)]
fn add(value: i32, x: i64) -> i32 {
    (i64::from(value) + x) as i32
}

/// `value -= x` with `x` a C `long` expression.
#[cfg(test)]
fn sub(value: i32, x: i64) -> i32 {
    (i64::from(value) - x) as i32
}

/// The "spare item" tiers used for most flags in `borg_power_home_aux1`:
/// ```c
/// if (n == 1) value += one;
/// else if (n == 2) value += two;
/// else if (n > 2) value += two + (n - 2) * each;
/// ```
#[cfg(test)]
fn spare(value: i32, n: i32, one: i64, two: i64, each: i64) -> i32 {
    if n == 1 {
        add(value, one)
    } else if n == 2 {
        add(value, two)
    } else if n > 2 {
        add(value, two + i64::from(n - 2) * each)
    } else {
        value
    }
}

/// The stat-gain tiers:
/// ```c
/// if (s < lo) value += s * a;
/// else if (s < hi) value += base2 + (s - lo) * b;
/// else value += base3 + (s - hi) * c;
/// ```
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn stat_tiers(
    value: i32,
    s: i32,
    lo: i32,
    hi: i32,
    a: i64,
    base2: i64,
    b: i64,
    base3: i64,
    c: i64,
) -> i32 {
    if s < lo {
        add(value, i64::from(s) * a)
    } else if s < hi {
        add(value, base2 + i64::from(s - lo) * b)
    } else {
        add(value, base3 + i64::from(s - hi) * c)
    }
}

/// `kb_info[tval].max_stack`
fn max_stack(tval: u32) -> i32 {
    engine::kb_info()[tval as usize].max_stack
}

/// `for (k = 0; k < lim && k < n; k++) value += base - k * step;`
#[cfg(test)]
fn stack(value: i32, lim: i32, n: i32, base: i64, step: i64) -> i32 {
    let mut value = value;
    let mut k = 0;
    while k < lim && k < n {
        value = add(value, base - i64::from(k) * step);
        k += 1;
    }
    value
}

/// Calculate the "power" of the home
pub fn borg_power_home(st: &BorgState) -> i32 {
    let spell_stat = crate::borg_magic::borg_spell_stat();
    let equipment = HomeEquipment {
        counts: &st.home,
        casting_bonus: (spell_stat >= 0).then(|| st.home.home_stat_add[spell_stat as usize]),
    };
    let equipment_score = track_r::home_equipment(equipment);

    let tr = |i| st.borg.tr(i);
    let max_level = tr(BI_MAXCLEVEL);
    let inventory = HomeInventory {
        counts: &st.home,
        limits: HomeStackLimits {
            food: if max_level < 10 { max_stack(TV_FOOD) } else { 0 },
            scroll: max_stack(TV_SCROLL),
            potion: max_stack(TV_POTION),
            staff: max_stack(TV_STAFF),
        },
        warrior: tr(BI_CLASS) == CLASS_WARRIOR,
        level: tr(BI_CLEVEL),
        max_level,
        max_depth: tr(BI_MAXDEPTH),
        max_mana: tr(BI_MAXSP),
        identify: tr(BI_AID),
    };
    equipment_score.wrapping_add(track_r::home_inventory(inventory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spare_tiers() {
        assert_eq!(spare(0, 0, 150, 170, 5), 0);
        assert_eq!(spare(0, -1, 150, 170, 5), 0);
        assert_eq!(spare(0, 1, 150, 170, 5), 150);
        assert_eq!(spare(0, 2, 150, 170, 5), 170);
        assert_eq!(spare(0, 4, 150, 170, 5), 180);
    }

    #[test]
    fn spell_stat_tiers_keep_c_bug() {
        let f = |s| stat_tiers(0, s, 20, 26, 400, 20 * 400, 300, 20 * 100 + 6 * 300, 5);
        assert_eq!(f(19), 7600);
        assert_eq!(f(25), 8000 + 1500);
        // C bug 8: drops at 26.
        assert_eq!(f(26), 3800);
        assert_eq!(f(30), 3820);
    }

    #[test]
    fn stack_loops() {
        // value -= 1500L - k * 10L, three items
        assert_eq!(stack(0, 90, 3, -1500, -10), -(1500 + 1490 + 1480));
        assert_eq!(stack(0, 2, 5, 500, 10), 990);
        assert_eq!(stack(7, 5, 0, 500, 10), 7);
    }

    #[test]
    fn long_arithmetic_truncates() {
        assert_eq!(add(i32::MAX, 1), i32::MIN);
        assert_eq!(sub(i32::MIN, 1), i32::MAX);
    }
}
