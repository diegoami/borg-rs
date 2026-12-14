//! The dynamic power, preparedness and restock values the formulas compute.
//!
//! Moved from `borg_formulas.rs` (Track O2, O14), no body changed.

use super::*;

/// `check_condition()`
pub(super) fn check_condition<E: FormulaEnv>(env: &mut E, condition: MathSection, range: i32) -> bool {
    // not sure why you would ever do this
    if !condition.is_calculation {
        return condition.calculation_index != 0;
    }

    calculate(env, condition.calculation_index, range) != 0
}

/// One reward: the number, or the formula's value at `range_index`.
pub(super) fn reward_value<E: FormulaEnv>(env: &mut E, reward: MathSection, range_index: i32) -> i32 {
    if reward.is_calculation {
        calculate(env, reward.calculation_index, range_index)
    } else {
        reward.calculation_index
    }
}

/// `calc_power()`: get a single value from a power line.
pub(super) fn calc_power<E: FormulaEnv>(env: &mut E, p: &PowerLine) -> i32 {
    let mut total: i32 = 0;
    if let Some(condition) = p.condition {
        if !check_condition(env, condition, 0) {
            return 0;
        }
    }

    if let Some(range) = p.range {
        // loop from the "from" to the count or the "to", whichever is lower
        let value = p.value.expect("range() comes with value()");
        let end = env.value(&value, 0).min(range.to);
        let mut i = range.from;
        while i <= end {
            total = total.wrapping_add(reward_value(env, p.reward, i - 1));
            i += 1;
        }
        return total;
    }

    total.wrapping_add(reward_value(env, p.reward, 0))
}

/// `used_immediately` reading the Borg's own records from `me` (Track O, O4).
pub(super) fn used_immediately_as(item_val: &crate::borg_item_val::ItemValState, me: &Me, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
    let iv = &item_val;
    let sval = i32::from(item.sval);
    let tval = u32::from(item.tval);
    item.iqty != 0
        && item.aware
        && ((tval == TV_SCROLL
            && ((sval == iv.sv_scroll_enchant_armor
                && me.borg.tr(BI_AENCH_ARM) < 1000
                && me.borg.tr(BI_NEED_ENCHANT_TO_A) != 0)
                || (sval == iv.sv_scroll_enchant_weapon_to_hit
                    && me.borg.tr(BI_AENCH_TOH) < 1000
                    && me.borg.tr(BI_NEED_ENCHANT_TO_H) != 0)
                || (sval == iv.sv_scroll_enchant_weapon_to_dam
                    && me.borg.tr(BI_AENCH_TOD) < 1000
                    && me.borg.tr(BI_NEED_ENCHANT_TO_D) != 0)
                || sval == iv.sv_scroll_star_enchant_weapon
                || sval == iv.sv_scroll_star_enchant_armor))
            || (tval == TV_POTION
                && (sval == iv.sv_potion_inc_str
                    || sval == iv.sv_potion_inc_int
                    || sval == iv.sv_potion_inc_wis
                    || sval == iv.sv_potion_inc_dex
                    || sval == iv.sv_potion_inc_con
                    || sval == iv.sv_potion_inc_all)))
}

/// `total - (n * k)` computed in `long` and stored back in an `int32_t`.
/// `borg_get_spell_entry(book, entry)` (borg-magic.c): the spell's
/// `(level, power)`, or `None` for NULL.
pub(super) fn spell_entry(game: &crate::game_view::LiveGame, magic: &crate::borg_magic::MagicState, book: crate::borg_types::BookIdx, entry: i32) -> Option<(u8, u8)> {
    crate::borg_magic::borg_get_spell_entry(&game, &magic, book, entry).map(|i| {
        let m = &magic.magics[i];
        (m.level, m.power)
    })
}

pub(super) fn sub_long(total: i32, n: i32, k: i64) -> i32 {
    (i64::from(total) - i64::from(n) * k) as i32
}

/// `borg_power_dynamic` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_power_dynamic_as(st: &mut BorgState, me: &Me) -> i32 {
    let mut total: i32 = 0;

    for i in 0..st.formulas.power.len() {
        let p = st.formulas.power[i];
        total = total.wrapping_add(calc_power(&mut MeEnv { st, me }, &p));
    }

    // HUGE HACK need some extra stuff that is hard to make dynamic
    if crate::borg_magic::borg_spell_stat(&st.game) > 0 {
        let chance = i32::from(st.game.spell_chance(crate::borg_types::SpellIdx(0)));
        total = total.wrapping_add((100 - chance).wrapping_mul(100));
    }

    // should try to get min fail to 0
    if st.game.has(PF_ZERO_FAIL) {
        // other fail rates
        if i32::from(st.game.spell_chance(crate::borg_types::SpellIdx(0))) < 1 {
            total = total.wrapping_add(30000);
        }
    }

    let pack_size = i32::from(crate::knowledge::z_info().pack_size);
    let inven_wield = pack_size;
    let inven_body = pack_size + 6;
    let inven_outer = pack_size + 7;
    let inven_arm = pack_size + 8;
    let inven_head = pack_size + 9;
    let inven_hands = pack_size + 10;
    let inven_feet = pack_size + 11;

    // Hack-- Reward the borg for carrying a NON-ID items that have random
    // powers
    let outer = me.items[inven_outer as usize];
    if outer.iqty != 0 && borg_ego_has_random_power(outer.ego_idx) && !outer.ident {
        total = total.wrapping_add(999999);
    }

    // Penalize armor weight
    if me.borg.tr(BI_STR_INDEX) < 15 {
        let body = i32::from(crate::borg_item::borg_item_weight(&me.items[inven_body as usize]));
        if body > 200 {
            total = total.wrapping_sub((body - 200) * 15);
        }
        if i32::from(crate::borg_item::borg_item_weight(&me.items[inven_head as usize])) > 30 {
            total = total.wrapping_sub(250);
        }
        if i32::from(crate::borg_item::borg_item_weight(&me.items[inven_arm as usize])) > 10 {
            total = total.wrapping_sub(250);
        }
        if i32::from(crate::borg_item::borg_item_weight(&me.items[inven_feet as usize])) > 50 {
            total = total.wrapping_sub(250);
        }
    }

    // Compute the total armor weight
    let mut cur_wgt: i32 = 0;
    for slot in [
        inven_body,
        inven_head,
        inven_arm,
        inven_outer,
        inven_hands,
        inven_feet,
    ] {
        cur_wgt += i32::from(crate::borg_item::borg_item_weight(&me.items[slot as usize]));
    }

    // Determine the weight allowance
    let max_wgt = st.game.class().spell_weight;

    // HACK: Heavy armor hurts magic
    if crate::borg_magic::borg_can_cast(&st.game) && (cur_wgt - max_wgt) / 10 > 0 {
        let lost = (cur_wgt - max_wgt) / 10;
        // max sp must be calculated in case it changed with the armor
        let mut max_sp = me.borg.tr(BI_SP_ADJ) / 100 + 1;
        max_sp -= lost;
        // Mega-Hack -- Penalize heavy armor which hurts mana
        if (300..=350).contains(&max_sp) {
            total = sub_long(total, lost, 400);
        }
        if (200..=299).contains(&max_sp) {
            total = sub_long(total, lost, 800);
        }
        if (100..=199).contains(&max_sp) {
            total = sub_long(total, lost, 1600);
        }
        if max_sp <= 99 {
            total = sub_long(total, lost, 3200);
        }
    }

    // SECOND MAJOR HACK for inventory

    // Reward carrying a shovel if low level
    if me.borg.tr(BI_MAXDEPTH) <= 40
        && me.borg.tr(BI_MAXDEPTH) >= 25
        && me.borg.tr(BI_GOLD) < 100000
        && u32::from(me.items[inven_wield as usize].tval) != TV_DIGGING
        && me.borg.tr(BI_ADIGGER) == 1
    {
        total = total.wrapping_add(5000);
    }

    // HACK: Books: reward books
    for book in 0..9i32 {
        let amt = i32::from(me.borg.amt_book[book as usize]);
        // No copies
        if amt == 0 {
            continue;
        }

        if st.game.class().book(crate::borg_types::BookIdx(book)).dungeon {
            // The "hard" books: scan the spells
            for what in 0..9 {
                let Some((level, power)) = spell_entry(&st.game, &st.magic, crate::borg_types::BookIdx(book), what) else {
                    break;
                };

                // Track minimum level
                if i32::from(level) > me.borg.tr(BI_MAXCLEVEL) {
                    continue;
                }

                // Track Mana req.
                if i32::from(power) > me.borg.tr(BI_MAXSP) {
                    continue;
                }

                // Reward the book based on the spells I can cast
                total = total.wrapping_add(15000);
            }
        } else {
            // The "easy" books: scan the spells
            let mut when: i32 = 99;
            for what in 0..9 {
                let Some((level, _power)) = spell_entry(&st.game, &st.magic, crate::borg_types::BookIdx(book), what) else {
                    break;
                };

                // Track minimum level
                if i32::from(level) < when {
                    when = i32::from(level);
                }
            }

            // HACK: Ignore "difficult" normal books
            if when > 5 && when >= me.borg.tr(BI_MAXCLEVEL) + 2 {
                continue;
            }

            // Reward the book
            let mut k = 0;
            while k < 1 && k < amt {
                total = total.wrapping_add(500000);
                k += 1;
            }
            if me.borg.tr(BI_STR) > 5 {
                while k < 2 && k < amt {
                    total = total.wrapping_add(10000);
                    k += 1;
                }
            }
        }
    }

    // HACK: Apply "encumbrance" from weight
    if me.borg.tr(BI_WEIGHT) > me.borg.tr(BI_CARRY) / 2 {
        // *HACK* when testing items, the borg puts them in the last empty
        // slot so this is POSSIBLY just a test item
        let mut item = None;
        let mut i = pack_size - me.borg.tr(BI_QUIVER_SLOTS);
        while i >= 0 {
            let it = me.items[i as usize];
            if it.iqty != 0 {
                item = Some(it);
                break;
            }
            i -= 1;
        }

        // Some items will be used immediately and should not contribute to
        // encumbrance
        if !item.is_some_and(|it| used_immediately_as(&st.item_val, me, &it)) {
            let carry = me.borg.tr(BI_CARRY);
            let over = (me.borg.tr(BI_WEIGHT) - carry / 2) / (carry / 10);
            total = sub_long(total, over, 1000);
        }
    }
    // END SECOND MAJOR HACK

    total
}

/// The depth (or restock) lines.
pub(super) fn depth_lines(formulas: &crate::borg_formulas::FormulasState, restock: bool) -> &[DepthLine] {
    if restock {
        &formulas.restock
    } else {
        &formulas.depth
    }
}

/// The index of the first depth (or restock) line at or above `depth`
/// whose condition holds.
pub(super) fn dynamic_reason<E: FormulaEnv>(env: &mut E, restock: bool, depth: i32) -> Option<usize> {
    let mut i = 0;
    while let Some(d) = depth_lines(&(env.st()).formulas, restock).get(i) {
        let (dlevel, condition) = (d.dlevel, d.condition);
        if dlevel > depth {
            break;
        }
        if check_condition(env, condition, depth) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// `borg_prepared_dynamic` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_prepared_dynamic_as<'s>(st: &'s mut BorgState, me: &Me, depth: i32) -> Option<&'s CStr> {
    let i = dynamic_reason(&mut MeEnv { st, me }, false, depth)?;
    Some(st.formulas.depth[i].reason.as_c_str())
}

/// `borg_restock_dynamic` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_restock_dynamic_as<'s>(st: &'s mut BorgState, me: &Me, depth: i32) -> Option<&'s CStr> {
    let i = dynamic_reason(&mut MeEnv { st, me }, true, depth)?;
    Some(st.formulas.restock[i].reason.as_c_str())
}
