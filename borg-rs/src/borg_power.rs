//! Port of `borg-power.c`: the calculations to determine how powerful the
//! Borg thinks it is given the value arrays (`borg.trait`/`has`/`activation`).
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
//! Integer semantics: `value` is an `int32_t`. A C `value += x` with `x` a
//! `long` expression is done in i64 and truncated back (`add`/`sub`); with
//! `x` an `int` expression it is a wrapping i32 add (`addi`/`subi`).
//! Products are formed in the width C forms them (`int` products wrap,
//! `... * 100L` products are i64), and divisions are done after them in
//! that same width. The callers compare the results for ties (what-if
//! loops in wear/junk/store code), so the order of additions is kept too.

use crate::borg_home_notice::HomeState;
use crate::borg_formulas::borg_power_dynamic_as;
use crate::borg_danger::Me;
use crate::borg_item::borg_item_weight;
use crate::borg_item_activation::ActivationIds;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_magic::{borg_get_spell_entry, borg_spell_stat};
use crate::borg_prepared::{borg_prepared_as, write_buffer, Reason};
use crate::borg_headers::borg_h::{
    BORG_USES_DYNAMIC_CALCS, BORG_WORSHIPS_AC,
    BORG_WORSHIPS_DAMAGE, BORG_WORSHIPS_HP, BORG_WORSHIPS_MANA, BORG_WORSHIPS_SPEED,
};
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_player_flags_h::PF_ZERO_FAIL;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};
use crate::headers::list_tvals_h::{TV_ARROW, TV_DIGGING, TV_POTION, TV_SCROLL};
use crate::headers::player_h::STAT_MAX;
use crate::state::BorgState;

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;
const CLASS_ROGUE: i32 = 6;
const CLASS_RANGER: i32 = 7;
const CLASS_BLACKGUARD: i32 = 8;

/// `INVEN_WIELD + off` (`z_info->pack_size + off`): an equipment slot of
/// `borg_items`.
fn inven(off: usize) -> usize {
    usize::from(crate::knowledge::z_info().pack_size) + off
}

const WIELD: usize = 0;
const BOW: usize = 1;
const BODY: usize = 6;
const OUTER: usize = 7;
const ARM: usize = 8;
const HEAD: usize = 9;
const HANDS: usize = 10;
const FEET: usize = 11;

/// `value += x` with `x` a C `long` expression.
fn add(value: i32, x: i64) -> i32 {
    (i64::from(value) + x) as i32
}

/// `value -= x` with `x` a C `long` expression.
fn sub(value: i32, x: i64) -> i32 {
    (i64::from(value) - x) as i32
}

/// `value += x` with `x` a C `int` expression.
fn addi(value: i32, x: i32) -> i32 {
    value.wrapping_add(x)
}

/// `value -= x` with `x` a C `int` expression.
fn subi(value: i32, x: i32) -> i32 {
    value.wrapping_sub(x)
}

/// `for (; k < lim && k < n; k++) value += each;` (`each` a C `long`
/// constant). `k` carries over, as C reuses it between loops.
fn count_up(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = add(*value, each);
        *k += 1;
    }
}

/// `for (; k < lim && k < n; k++) value -= each;`
fn count_down(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = sub(*value, each);
        *k += 1;
    }
}

/// Calculate the "power" of the Borg
pub fn borg_power(st: &mut BorgState) -> i32 {
    let mut kit = crate::borg_trait::Kit::copy_of(st);
    let (me, home) = kit.split();
    let r = borg_power_as(st, &me, home);
    // The home counts the preparedness recomputed (`borg_notice_home`).
    st.home = kit.home;
    r
}

/// `borg_power` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_power_as(st: &mut BorgState, me: &Me, home: &mut HomeState) -> i32 {
    let mut value: i32 = 0;

    if st.cfg(BORG_USES_DYNAMIC_CALCS) != 0 {
        value = value.wrapping_add(borg_power_dynamic_as(st, me));
    } else {
        // Process the equipment
        value = value.wrapping_add(borg_power_equipment_as(st, me));

        // Process the inventory
        value = value.wrapping_add(borg_power_inventory_as(&st.game, &st.item_val, &st.magic, me));
    }

    let mut ready_morgoth = st.borg.ready_morgoth;
    let (depth, reason) = deepest_prepared(st, me, home, &mut ready_morgoth);
    st.borg.ready_morgoth = ready_morgoth;
    if let Some(Reason::Formatted(bytes)) = reason {
        write_buffer(&mut st.prepared, &bytes);
    }
    value = add(value, i64::from(depth) * 40000);

    // Add the value for the swap items
    value = value.wrapping_add(me.trait_swap.weapon_swap_value);
    value = value.wrapping_add(me.trait_swap.armour_swap_value);

    // Return the value
    value
}

/// Scan the supplied loadout until the first refusal. Later depths read
/// the same readiness and home counts that earlier depths updated.
fn deepest_prepared(
    st: &BorgState, me: &Me, home: &mut HomeState, ready_morgoth: &mut i32,
) -> (i32, Option<Reason>) {
    let mut depth = 1;
    while depth <= me.borg.tr(BI_MAXDEPTH) + 50 {
        if let Some(reason) = borg_prepared_as(st, me, home, depth, ready_morgoth) {
            return (depth - 1, Some(reason));
        }
        depth += 1;
    }
    (depth - 1, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_int_adds() {
        assert_eq!(add(i32::MAX, 1), i32::MIN);
        assert_eq!(sub(0, 9999999), -9999999);
        assert_eq!(addi(i32::MAX, 1), i32::MIN);
        assert_eq!(subi(i32::MIN, 1), i32::MAX);
    }

    #[test]
    fn count_loops_carry_k() {
        let mut v = 0;
        let mut k = 0;
        count_up(&mut v, &mut k, 3, 10, 5);
        assert_eq!((v, k), (15, 3));
        count_up(&mut v, &mut k, 5, 4, 1);
        assert_eq!((v, k), (16, 4));
        count_down(&mut v, &mut k, 10, 6, 2);
        assert_eq!((v, k), (12, 6));
    }

    #[test]
    fn activation_chain_first_match() {
        let mut a = ActivationIds::default();
        use crate::borg_types::ActIdx;
        // Unset ids are 0 and never match `act >= 1`.
        assert_eq!(activation_bonus(&a, CLASS_WARRIOR, 1, ActIdx(5)), 0);
        a.mapping = ActIdx(5);
        a.dragon_power = ActIdx(5);
        assert_eq!(activation_bonus(&a, CLASS_WARRIOR, 1, ActIdx(5)), 550);
        a.mapping = ActIdx(0);
        assert_eq!(activation_bonus(&a, CLASS_WARRIOR, 1, ActIdx(5)), 5150);
        a.tele_other = ActIdx(7);
        assert_eq!(activation_bonus(&a, CLASS_MAGE, 1, ActIdx(7)), 500);
        assert_eq!(activation_bonus(&a, CLASS_WARRIOR, 1, ActIdx(7)), 1000);
        a.dispel_evil = ActIdx(8);
        assert_eq!(activation_bonus(&a, CLASS_WARRIOR, 21, ActIdx(8)), 500 + 10 + 52);
    }
}

/// Power on recorded game facts, without the engine (Track O, O9): the
/// bare-handed level 10 Warrior of the test room (`test_state`).
#[cfg(test)]
mod engine_free_tests {
    use crate::borg_headers::borg_h::{BORG_USES_DYNAMIC_CALCS, BORG_WORSHIPS_SPEED};
    use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_MAXDEPTH, BI_SPEED};
    use crate::headers::list_player_timed_h::TMD_FOOD;
    use crate::state::BorgState;

    fn test_power(st: &mut BorgState) -> i32 {
        crate::borg_trait::borg_notice(st, true);
        super::borg_power(st)
    }

    #[test]
    fn trial_power_publishes_preparedness_without_installing_the_trial_traits() {
        use crate::borg_headers::borg_h::BORG_NO_DEEPER;
        use crate::borg_headers::borg_trait_h::{BI_FOOD, BI_LIGHT};

        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 0;
        st.core.cfg[BORG_NO_DEEPER as usize] = 2;
        st.borg.trait_[BI_LIGHT as usize] = 1;
        st.borg.trait_[BI_FOOD as usize] = 5;
        let mut kit = crate::borg_trait::Kit::copy_of(&st);
        st.borg.trait_[BI_FOOD as usize] = 0;
        st.borg.ready_morgoth = -1;
        st.prepared.buffer = b"previous reason".to_vec();

        let score = kit.power(&mut st);
        assert_eq!(st.borg.ready_morgoth, 0);
        assert_eq!(st.prepared.buffer, b"No deeper 2.");
        assert_eq!(st.borg.tr(BI_FOOD), 0);
        assert_eq!(kit.me().borg.tr(BI_FOOD), 5);
        assert_eq!(kit.power(&mut st), score);

        kit.borg.trait_[BI_FOOD as usize] = 2;
        st.prepared.buffer = b"keep this reason".to_vec();
        let _ = kit.power(&mut st);
        assert_eq!(st.prepared.buffer, b"keep this reason");
    }

    #[test]
    fn preparedness_scan_stops_at_fifty_beyond_the_trial_max_depth() {
        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        let mut kit = crate::borg_trait::Kit::copy_of(&st);
        kit.borg.trait_[BI_MAXDEPTH as usize] = 3;
        let (me, home) = kit.split();
        let mut ready_morgoth = -1;

        assert_eq!(
            super::deepest_prepared(&st, &me, home, &mut ready_morgoth),
            (53, None)
        );
    }

    #[test]
    fn trial_power_awards_the_bonus_for_the_last_prepared_depth() {
        let mut st = crate::test_state::warrior_in_a_room();
        let mut formulas = crate::borg_formulas::tests::TestEnv::new(true);
        assert!(!formulas.load(
            "Depth Requirement\n[\ndepth(4):condition(1);\n]\n[END FORMULA SECTION]\n"
        ));
        st.formulas = formulas.st.formulas;
        st.formulas_calc = formulas.st.formulas_calc;
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        let mut kit = crate::borg_trait::Kit::copy_of(&st);
        let me = kit.me();
        let loadout_score = super::borg_power_dynamic_as(&st, &me)
            .wrapping_add(me.trait_swap.weapon_swap_value)
            .wrapping_add(me.trait_swap.armour_swap_value);

        assert_eq!(kit.power(&mut st), loadout_score.wrapping_add(3 * 40_000));
    }

    #[test]
    fn power_is_a_function_of_the_state() {
        let mut a = crate::test_state::warrior_in_a_room();
        let mut b = crate::test_state::warrior_in_a_room();
        assert_eq!(test_power(&mut a), test_power(&mut b));
    }

    #[test]
    fn a_speed_worshipper_values_normal_speed_more() {
        // At speed 110 the reward is 55000, or 65000 with
        // borg_worships_speed; nothing else reads the setting.
        let mut st = crate::test_state::warrior_in_a_room();
        let plain = test_power(&mut st);
        assert_eq!(st.borg.tr(BI_SPEED), 110);
        st.core.cfg[BORG_WORSHIPS_SPEED as usize] = 1;
        assert_eq!(test_power(&mut st) - plain, 10000);
    }

    #[test]
    fn being_gorged_costs_the_speed_it_takes() {
        // Gorged (food at its maximum) the Warrior moves at 100: the speed
        // reward falls from 55000 to (100 - 110) * 2500.
        let mut st = crate::test_state::warrior_in_a_room();
        let fed = test_power(&mut st);
        st.game.timed[TMD_FOOD as usize] = crate::test_tables::FOOD_LEVELS.3 as _;
        let gorged = test_power(&mut st);
        assert_eq!(st.borg.tr(BI_SPEED), 100);
        assert_eq!(fed - gorged, 55000 + 25000);
    }
}

// The parts of this module (Track O2, O14).
mod borg_power_equipment;
#[allow(unused_imports)]
pub use borg_power_equipment::*;
mod borg_power_inventory;
#[allow(unused_imports)]
pub use borg_power_inventory::*;
