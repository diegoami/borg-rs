//! Port of `borg-item-use.c`: use potions, scrolls, rods, wands, staffs
//! and rings.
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

use crate::borg::BorgTime;
use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, borg_note_bytes, ESCAPE};
use crate::borg_item::inven_wield;
use crate::borg_item_analyze::borg_obj_has_effect;
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::engine;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{
    HERBAL_CURING, RECHARGING, REMEMBRANCE, REMOVE_HUNGER, REVITALIZE, UNHOLY_REPRIEVE,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_CDEPTH, BI_CURHP, BI_DEV, BI_FRACT, BI_ISBLIND, BI_ISCONFUSED, BI_ISFIXCON,
    BI_ISFIXDEX, BI_ISFIXEXP, BI_ISFIXINT, BI_ISFIXSTR, BI_ISFIXWIS, BI_ISFORGET, BI_ISHUNGRY,
    BI_MAXHP, BI_RBLIND, BI_RCONF,
};
use crate::headers::list_effects_h::EF_NOURISH;
use crate::headers::list_tvals_h::{
    TV_DRAG_ARMOR, TV_FOOD, TV_MUSHROOM, TV_POTION, TV_RING, TV_ROD, TV_SCROLL, TV_STAFF, TV_WAND,
};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::consumable_attempts::Check as Consumable;
use crate::track_r::consumable_check as check_consumable;
use crate::track_r::effects::Effect;
use crate::track_r::use_items::{UseAction, UseCheck, UseOrder, UsePlan, UseStage};
use crate::track_r::item::{ActivationItem, ActivationRule, DeviceFailure, DeviceUse};

/// borg-item-use.c function statics.
#[derive(Default)]
pub struct ItemUseState {
    /// `when_last_quaff` (static in `borg_quaff_crit`).
    pub when_last_quaff: BorgTime,
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// The item description up to its NUL (`%s` of `item->desc`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format("<pre>%s<post>", item->desc))`.
fn note_desc(st: &mut BorgState, pre: &[u8], item_idx: usize, post: &[u8]) {
    let mut note = pre.to_vec();
    note.extend_from_slice(&desc(&st.items.items[item_idx]));
    note.extend_from_slice(post);
    borg_note_bytes(st, &note);
}

/// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1;`
fn clear_shop_goals(st: &mut BorgState) {
    st.borg.goal.item = -1;
    st.borg.goal.ware = st.borg.goal.item;
    st.borg.goal.shop = st.borg.goal.ware;
}

/// The donor guards the zero divisor for dragon armour only.
fn native_device_failure(input: DeviceFailure) -> i32 {
    let mut skill = input.skill;
    if input.confused {
        skill = skill * 75 / 100;
    }

    let lev = input.item_level;
    let numerator = (skill - lev) - (141 - 1);
    let mut denominator = (lev - skill) - (100 - 10);
    if input.dragon_armour && denominator == 0 {
        denominator = if numerator > 0 { 1 } else { -1 };
    }
    (100 * numerator) / denominator
}

fn item_failure(st: &BorgState, item: &borg_item, dragon_armour: bool) -> i32 {
    let input = DeviceFailure {
        skill: st.borg.tr(BI_DEV),
        confused: st.borg.tr(BI_ISCONFUSED) != 0,
        item_level: i32::from(item.level),
        dragon_armour,
    };
    track_r::device_failure(input, native_device_failure)
}

fn native_device_ready(purpose: DeviceUse, failure: i32) -> bool {
    match purpose {
        DeviceUse::Ordinary => {
            if failure > 500 {
                return false;
            }
        }
        DeviceUse::ZapRod { recall } => {
            if !recall && failure > 500 {
                return false;
            }
        }
        DeviceUse::UseStaff { teleport, cannot_read } => {
            if failure > 500 {
                if !teleport {
                    return false;
                }
                if !cannot_read {
                    return false;
                }
            }
        }
        DeviceUse::CheckStaff { destruction, teleport, confused } => {
            if destruction {
                return true;
            }
            if failure > 500 {
                if !teleport {
                    return false;
                }
                if !confused && failure < 650 {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_activation_check_and_execution_keep_distinct_slot_rules() {
        let ring = ActivationItem {
            quantity: 0, aware: true, identified: true, tval: TV_RING as u8,
            sval: 2, activation: 3, timeout: 0,
        };
        let negative_timeout = ActivationItem { quantity: 1, timeout: -1, ..ring };
        let cases = [
            (ActivationRule::CheckRing(2), ring, false),
            (ActivationRule::UseRing(2), ring, true),
            (ActivationRule::CheckItem(3), negative_timeout, true),
            (ActivationRule::UseItem(3), negative_timeout, false),
        ];
        for (rule, item, expected) in cases {
            assert_eq!(native_activation_match(rule, item), expected);
            assert_eq!(rule.matches(item), expected);
        }
    }

    #[test]
    fn track_r_device_readiness_matches_donor_at_exception_boundaries() {
        let purposes = [
            DeviceUse::Ordinary,
            DeviceUse::ZapRod { recall: false },
            DeviceUse::ZapRod { recall: true },
            DeviceUse::UseStaff { teleport: false, cannot_read: true },
            DeviceUse::UseStaff { teleport: true, cannot_read: true },
            DeviceUse::UseStaff { teleport: true, cannot_read: false },
            DeviceUse::CheckStaff { destruction: false, teleport: true, confused: false },
            DeviceUse::CheckStaff { destruction: false, teleport: true, confused: true },
            DeviceUse::CheckStaff { destruction: false, teleport: false, confused: true },
            DeviceUse::CheckStaff { destruction: true, teleport: false, confused: false },
        ];
        for purpose in purposes {
            for failure in [-1, 499, 500, 501, 649, 650, 651] {
                assert_eq!(purpose.ready(failure), native_device_ready(purpose, failure));
            }
        }
    }

    #[test]
    fn track_r_device_failure_matches_rounding_and_dragon_divisor_fallback() {
        for confused in [false, true] {
            for skill in [0, 1, 17, 40, 100] {
                for item_level in [0, 1, 20, 89, 90, 91, 100, 130, 165, 190] {
                    let input = DeviceFailure { skill, confused, item_level, dragon_armour: true };
                    assert_eq!(input.chance(), native_device_failure(input), "{input:?}");
                }
            }
        }
    }
}

/// Index of the last item in the pack that is not empty, has the given
/// tval test true and is not aware (the `*_unknown` scans), or -1.
fn last_unaware(st: &BorgState, tval_ok: impl Fn(u32) -> bool) -> i32 {
    let mut n = -1;

    /* Scan the pack */
    for i in 0..i32::from(engine::z_info().pack_size) {
        let item = &st.items.items[i as usize];

        let quantity = item.iqty;
        let type_matches = quantity != 0 && tval_ok(u32::from(item.tval));
        let aware = item.aware;
        if !check_consumable(
            Consumable::UnknownMatch { quantity, type_matches, aware },
            || quantity != 0 && type_matches && !aware,
        ) {
            continue;
        }

        /* Save this item */
        n = i;
    }
    n
}

/// Quaff a potion of cure critical wounds. This is a special case
/// for several reasons.
///   1) it is usually the only healing potion we have on us
///   2) we should try to conserve a couple for when we really need them
///   3) if we are burning through them fast we should probably teleport out
///      of the fight.
///   4) When it is the only/best way out of danger, drink away
pub fn borg_quaff_crit(st: &mut BorgState, no_check: bool) -> bool {
    if no_check {
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
            st.item_use.when_last_quaff = st.borg.time.now;
            return true;
        }
        return false;
    }

    /* Avoid drinking CCW twice in a row. */
    let last = st.item_use.when_last_quaff;
    let elapsed = st.borg.time.now - last;
    let vanilla = cfg!(feature = "vanilla-angband");
    let native = || if vanilla { elapsed > 4 } else { last != 0 && (1..=4).contains(&elapsed) };
    if check_consumable(Consumable::CriticalRation { vanilla, last, elapsed }, native) {
        let draw = engine::randint0(100);
        track_r::observe(Effect::CriticalPotionRoll { draw });
        if check_consumable(Consumable::CriticalRoll(draw), || draw + 1 < 75) {
            return false;
        }
    }

    /* Save the last two for when we really need them */
    let quantity = st.borg.tr(BI_ACCW);
    if !check_consumable(Consumable::CriticalStock(quantity), || quantity >= 2) {
        return false;
    }

    if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
        st.item_use.when_last_quaff = st.borg.time.now;
        return true;
    }
    false
}

/// Attempt to quaff the given potion (by sval).
pub fn borg_quaff_potion(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that potion */
    let i = borg_slot(st, TV_POTION as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Quaffing ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "quaff", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'q'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals. Inventory changed so goals need to be redone. */
    clear_shop_goals(st);

    /* Success */
    true
}

/// Attempt to quaff an unknown potion.
pub fn borg_quaff_unknown(st: &mut BorgState) -> bool {
    let n = last_unaware(st, |t| t == TV_POTION);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Quaffing unknown potion ", n as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "quaff", &st.items.items[n as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'q'));
    borg_keypress(st, letter(n));

    /* Clear "shop" goals. Inventory changed so goals need to be redone. */
    clear_shop_goals(st);

    st.borg.trying_unknown = true;

    /* Success */
    true
}

fn can_read_scroll(st: &BorgState, unknown: bool) -> bool {
    let dark = engine::no_light();
    let blind = !dark && st.borg.tr(BI_ISBLIND) != 0;
    let confused = !dark && !blind && st.borg.tr(BI_ISCONFUSED) != 0;
    let forgetful = !unknown && !dark && !blind && !confused && st.borg.tr(BI_ISFORGET) != 0;
    check_consumable(
        Consumable::Read { dark, blind, confused, forgetful, unknown },
        || !dark && !blind && !confused && !forgetful,
    )
}

/// Attempt to read the given scroll (by sval).
pub fn borg_read_scroll(st: &mut BorgState, sval: i32) -> bool {
    if !can_read_scroll(st, false) {
        return false;
    }

    /* Look for that scroll */
    let i = borg_slot(st, TV_SCROLL as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Reading ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "read", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, ESCAPE);
    borg_keypress(st, ESCAPE);
    borg_keypress(st, key(b'r'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals */
    clear_shop_goals(st);

    /* Success */
    true
}

/// Attempt to read an unknown scroll.
pub fn borg_read_unknown(st: &mut BorgState) -> bool {
    let n = last_unaware(st, |t| t == TV_SCROLL);

    /* None available */
    if n < 0 {
        return false;
    }

    if !can_read_scroll(st, true) {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Reading unknown scroll ", n as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "read", &st.items.items[n as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'r'));
    borg_keypress(st, letter(n));

    /* In case it is ID scroll, ESCAPE out. */
    borg_keypress(st, ESCAPE);

    /* Clear "shop" goals */
    clear_shop_goals(st);

    st.borg.trying_unknown = true;

    /* Success */
    true
}

/// Attempt to eat the given food or mushroom.
pub fn borg_eat(st: &mut BorgState, tval: i32, sval: i32) -> bool {
    /* Look for that food */
    let i = borg_slot(st, tval, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Eating ", i as usize, b".");

    /* Perform the action */
    borg_keypress(st, key(b'E'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals */
    clear_shop_goals(st);

    /* Success */
    true
}

/// Attempt to eat an unknown food/mushroom. This is done in emergencies.
pub fn borg_eat_unknown(st: &mut BorgState) -> bool {
    let n = last_unaware(st, |t| t == TV_FOOD || t == TV_MUSHROOM);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Eating unknown mushroom ", n as usize, b".");

    /* Perform the action */
    borg_keypress(st, key(b'E'));
    borg_keypress(st, letter(n));

    /* Clear "shop" goals */
    clear_shop_goals(st);

    st.borg.trying_unknown = true;

    /* Success */
    true
}

/// Prevent starvation by any means possible.
pub fn borg_eat_food_any(st: &mut BorgState) -> bool {
    let pack_size = usize::from(engine::z_info().pack_size);

    /* Scan the inventory for "normal" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        let quantity = item.iqty;
        let aware = item.aware;
        let tval = u32::from(item.tval);
        let edible = tval == TV_FOOD;
        if !check_consumable(
            Consumable::Food { quantity, aware, edible },
            || quantity != 0 && aware && edible,
        ) {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /* Scan the inventory for "okay" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        let quantity = item.iqty;
        let aware = item.aware;
        let tval = u32::from(item.tval);
        let edible = tval == TV_FOOD || tval == TV_MUSHROOM;
        if !check_consumable(
            Consumable::Food { quantity, aware, edible },
            || quantity != 0 && aware && edible,
        ) {
            continue;
        }

        /* Skip non-food */
        if !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 0)
            && !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 2)
            && !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 3)
        {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /*
     * Try potions that can provide nutrition.  First try ones that are
     * pure nutrition without additional effects.
     */
    if borg_quaff_potion(st, st.item_val.sv_potion_slime_mold) {
        return true;
    }
    /*
     * Then try those that, besides the nourishment, only have negative
     * effects.  But only try if there's protection against the negative effect.
     */
    if (st.borg.tr(BI_FRACT) != 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_sleep)
            || borg_quaff_potion(st, st.item_val.sv_potion_slowness)))
        || (st.borg.tr(BI_RBLIND) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_blindness))
        || (st.borg.tr(BI_RCONF) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_confusion))
    {
        return true;
    }
    /* Consume in order, when hurting */
    if (st.borg.tr(BI_CURHP) < 4 || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP))
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing))
    {
        return true;
    }

    /* Nothing */
    false
}

/// Checks rod (by sval) and make a fail check on it.
pub fn borg_equips_rod(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that staff */
    let i = borg_slot(st, TV_ROD as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    let failure = item_failure(st, &st.items.items[i as usize], false);
    track_r::device_ready(DeviceUse::Ordinary, failure, native_device_ready)
}

/// Attempt to zap the given (charged) rod (by sval).
pub fn borg_zap_rod(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that rod */
    let i = borg_slot(st, TV_ROD as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Still charging */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    let failure = item_failure(st, &st.items.items[i as usize], false);
    let purpose = DeviceUse::ZapRod { recall: sval == st.item_val.sv_rod_recall };
    if !track_r::device_ready(purpose, failure, native_device_ready) {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Zapping ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "zap", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'z'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// Attempt to use the given (charged) staff (by sval).
pub fn borg_use_staff(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that staff */
    let i = borg_slot(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Using ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "use", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'u'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// Attempt to use an unknown staff. This is done in emergencies.
pub fn borg_use_unknown(st: &mut BorgState) -> bool {
    let n = last_unaware(st, |t| t == TV_STAFF);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Using unknown Staff ", n as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "use", &st.items.items[n as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'u'));
    borg_keypress(st, letter(n));

    /* In case it is ID staff, ESCAPE out. */
    borg_keypress(st, ESCAPE);

    st.borg.trying_unknown = true;

    /* Success */
    true
}

/// Attempt to use the given (charged) staff (by sval) and make a fail
/// check on it.
pub fn borg_use_staff_fail(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that staff */
    let i = borg_slot(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    let failure = item_failure(st, &st.items.items[i as usize], false);
    let purpose = DeviceUse::UseStaff {
        teleport: sval == st.item_val.sv_staff_teleportation,
        cannot_read: st.borg.tr(BI_ISCONFUSED) != 0 || st.borg.tr(BI_ISBLIND) != 0,
    };
    if !track_r::device_ready(purpose, failure, native_device_ready) {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Using ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "use", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'u'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// Checks staff (by sval) and make a fail check on it.
pub fn borg_equips_staff_fail(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that staff */
    let i = borg_slot(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    let failure = item_failure(st, &st.items.items[i as usize], false);
    let purpose = DeviceUse::CheckStaff {
        destruction: sval == st.item_val.sv_staff_destruction,
        teleport: sval == st.item_val.sv_staff_teleportation,
        confused: st.borg.tr(BI_ISCONFUSED) != 0,
    };
    track_r::device_ready(purpose, failure, native_device_ready)
}

/// Attempt to aim the given (charged) wand (by sval).
pub fn borg_aim_wand(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that wand */
    let i = borg_slot(st, TV_WAND as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Aiming ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "aim", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, key(b'a'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `INVEN_BODY`
fn inven_body() -> i32 {
    inven_wield() + 6
}

/// `INVEN_TOTAL`: `INVEN_WIELD + 12` (the c2rust constant).
fn inven_total() -> i32 {
    inven_wield() + 12
}

fn native_activation_match(rule: ActivationRule, item: ActivationItem) -> bool {
    match rule {
        ActivationRule::CheckRing(sval) => {
            if item.quantity == 0 || !item.aware {
                return false;
            }
            if u32::from(item.tval) != TV_RING || i32::from(item.sval) != sval {
                return false;
            }
            item.timeout == 0 && item.identified
        }
        ActivationRule::UseRing(sval) => {
            if !item.aware || u32::from(item.tval) != TV_RING || i32::from(item.sval) != sval {
                return false;
            }
            item.timeout == 0 && item.identified
        }
        ActivationRule::DragonArmour(sval) => {
            if item.quantity == 0 || !item.aware {
                return false;
            }
            if u32::from(item.tval) != TV_DRAG_ARMOR || i32::from(item.sval) != sval {
                return false;
            }
            item.timeout == 0 && item.identified
        }
        ActivationRule::CheckItem(index) | ActivationRule::UseItem(index) => {
            if item.quantity == 0 || item.activation != index {
                return false;
            }
            match rule {
                ActivationRule::CheckItem(_) => item.timeout <= 0,
                _ => item.timeout == 0,
            }
        }
    }
}

fn activation_matches(rule: ActivationRule, item: &borg_item) -> bool {
    let candidate = ActivationItem {
        quantity: item.iqty,
        aware: item.aware,
        identified: item.ident,
        tval: item.tval,
        sval: item.sval,
        activation: item.activ_idx,
        timeout: i32::from(item.timeout),
    };
    track_r::activation_match(rule, candidate, native_activation_match)
}

fn queue_activation(st: &mut BorgState, slot: i32, note: &[u8]) -> bool {
    note_desc(st, note, slot as usize, b".");
    crate::borg_object_log::log_use(st, "activate", &st.items.items[slot as usize]);
    borg_keypress(st, key(b'A'));
    borg_keypress(st, letter(slot - inven_wield()));
    true
}

/// Check if the Borg is wearing a charged ring and passes the fail check.
pub fn borg_equips_ring(st: &mut BorgState, ring_sval: i32) -> bool {
    let rule = ActivationRule::CheckRing(ring_sval);
    for i in inven_right()..=inven_left() {
        let item = &st.items.items[i as usize];
        if !activation_matches(rule, item) {
            continue;
        }

        let failure = item_failure(st, item, false);
        if track_r::device_ready(DeviceUse::Ordinary, failure, native_device_ready) {
            return true;
        }
    }
    false
}

/// Attempt to use the given ring.
pub fn borg_activate_ring(st: &mut BorgState, ring_sval: i32) -> bool {
    let rule = ActivationRule::UseRing(ring_sval);
    for i in inven_right()..=inven_left() {
        if activation_matches(rule, &st.items.items[i as usize]) {
            return queue_activation(st, i, b"# Activating ring ");
        }
    }
    false
}

/// Check if the Borg is wearing charged dragon armour and passes the fail check.
pub fn borg_equips_dragon(st: &mut BorgState, drag_sval: i32) -> bool {
    let item = &st.items.items[inven_body() as usize];
    if !activation_matches(ActivationRule::DragonArmour(drag_sval), item) {
        return false;
    }

    let failure = item_failure(st, item, true);
    track_r::device_ready(DeviceUse::Ordinary, failure, native_device_ready)
}

/// Attempt to use the given dragon armour.
pub fn borg_activate_dragon(st: &mut BorgState, drag_sval: i32) -> bool {
    let slot = inven_body();
    if !activation_matches(ActivationRule::DragonArmour(drag_sval), &st.items.items[slot as usize]) {
        return false;
    }
    queue_activation(st, slot, b"# Activating dragon scale ")
}

/// Attempt to use the given artifact.
pub fn borg_activate_item(st: &mut BorgState, activation: i32) -> bool {
    if st.borg.activation[activation as usize] == 0 {
        return false;
    }

    let rule = ActivationRule::UseItem(activation);
    for i in inven_wield()..inven_total() {
        if activation_matches(rule, &st.items.items[i as usize]) {
            return queue_activation(st, i, b"# Activating item ");
        }
    }
    false
}

/// Check and see if borg is wielding an item with this activation.
pub fn borg_equips_item(st: &mut BorgState, activation: i32, check_charge: bool) -> bool {
    if st.borg.activation[activation as usize] == 0 {
        return false;
    } else if !check_charge {
        return true;
    }

    let rule = ActivationRule::CheckItem(activation);
    (inven_wield()..inven_total()).any(|i| activation_matches(rule, &st.items.items[i as usize]))
}

/// Return the relative chance for failure to activate an item.
/// The lower the number, the better the chance of success
/// 200 is 80% of success
/// 600 is 40% chance of success
pub fn borg_activate_failure(st: &mut BorgState, tval: i32, sval: i32) -> i32 {
    /* Look for that item */
    let i = borg_slot(st, tval, sval);

    /* None available */
    if i < 0 {
        return 100;
    }

    let item = &st.items.items[i as usize];

    /* No charges */
    if item.pval == 0 {
        return 100;
    }

    /* no known activation */
    if item.activ_idx == 0 {
        return 100;
    }

    item_failure(st, item, false)
}

fn native_use_plan(stage: UseStage) -> UsePlan {
    use UseAction::*;
    use UseStage::*;
    UsePlan(match stage {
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

fn run_use_plan(st: &mut BorgState, stage: UseStage) -> bool {
    use UseAction::*;
    let plan = track_r::use_plan(stage, native_use_plan);
    plan.0.iter().any(|action| match action {
        UnholyReprieve => st.borg.tr(BI_CURHP) > 90 && borg_spell(st, UNHOLY_REPRIEVE),
        DrinkRestoreLife => borg_quaff_potion(st, st.item_val.sv_potion_restore_life),
        DrinkSlimeMold => borg_quaff_potion(st, st.item_val.sv_potion_slime_mold),
        RestoreExp => borg_activate_item(st, st.act.restore_exp),
        RestoreStLev => borg_activate_item(st, st.act.restore_st_lev),
        RestoreLife => borg_activate_item(st, st.act.restore_life),
        RestoreAll => borg_activate_item(st, st.act.restore_all),
        Purging => borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_purging),
        Restoring => borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_restoring),
        ActivatePurging => borg_activate_item(st, st.act.shroom_purging),
        ActivateWaybread => borg_activate_item(st, st.act.food_waybread),
        RechargeScroll => borg_read_scroll(st, st.item_val.sv_scroll_recharging),
        RechargeSpell => borg_spell_fail(st, RECHARGING, 96),
        RechargeActivation => borg_activate_item(st, st.act.recharge),
        Revitalize => borg_spell(st, REVITALIZE),
        Remembrance => borg_spell(st, REMEMBRANCE),
        RemoveHunger => borg_spell(st, REMOVE_HUNGER),
        HerbalCuring => borg_spell(st, HERBAL_CURING),
        GainStr => borg_quaff_potion(st, st.item_val.sv_potion_inc_str),
        ActivateRestoreStr => borg_activate_item(st, st.act.restore_str),
        GainInt => borg_quaff_potion(st, st.item_val.sv_potion_inc_int),
        ActivateRestoreInt => borg_activate_item(st, st.act.restore_int),
        GainWis => borg_quaff_potion(st, st.item_val.sv_potion_inc_wis),
        ActivateRestoreWis => borg_activate_item(st, st.act.restore_wis),
        GainDex => borg_quaff_potion(st, st.item_val.sv_potion_inc_dex),
        ActivateRestoreDex => borg_activate_item(st, st.act.restore_dex),
        GainCon => borg_quaff_potion(st, st.item_val.sv_potion_inc_con),
        ActivateRestoreCon => borg_activate_item(st, st.act.restore_con),
        EatSlimeMold => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_slime_mold),
        EatSlice => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_slice),
        EatApple => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_apple),
        EatPint => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_pint),
        EatHandful => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_handful),
        EatHoneyCake => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_honey_cake),
        EatRation => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_ration),
        EatWaybread => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_waybread),
        EatDraught => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_draught),
    })
}

fn can_read_for_use(st: &BorgState) -> bool {
    let blind = st.borg.tr(BI_ISBLIND) != 0;
    let confused = !blind && st.borg.tr(BI_ISCONFUSED) != 0;
    track_r::use_check(UseCheck::CanRead { blind, confused }, || !blind && !confused)
}

/// Use things in a useful, but non-essential, manner.
pub fn borg_use_things(st: &mut BorgState) -> bool {
    use UseStage::*;
    let order = track_r::use_order(|| UseOrder(&[
        Experience, StatGains,
        RestoreStr, RestoreInt, RestoreWis, RestoreDex, RestoreCon,
        Immediate, Hunger,
    ]));
    for &stage in order.0 {
        let eligible = match stage {
            Experience => st.borg.tr(BI_ISFIXEXP) != 0,
            StatGains => true,
            RestoreStr => st.borg.tr(BI_ISFIXSTR) != 0,
            RestoreInt => st.borg.tr(BI_ISFIXINT) != 0,
            RestoreWis => st.borg.tr(BI_ISFIXWIS) != 0,
            RestoreDex => st.borg.tr(BI_ISFIXDEX) != 0,
            RestoreCon => st.borg.tr(BI_ISFIXCON) != 0,
            Hunger => st.borg.tr(BI_ISHUNGRY) != 0,
            Immediate => {
                if use_immediate_items(st) {
                    return true;
                }
                continue;
            }
            Recharge => unreachable!("recharging has its own entry point"),
        };
        if eligible && run_use_plan(st, stage) {
            return true;
        }
    }

    false
}

fn use_immediate_items(st: &mut BorgState) -> bool {
    for i in 0..usize::from(engine::z_info().pack_size) {
        let item = &st.items.items[i];
        if !track_r::use_check(
            UseCheck::Known { quantity: item.iqty, aware: item.aware },
            || item.iqty != 0 && item.aware,
        ) {
            continue;
        }

        let sval = i32::from(item.sval);
        match u32::from(item.tval) {
            TV_POTION => {
                let enlightenment = sval == st.item_val.sv_potion_enlightenment;
                let augmentation = !enlightenment && sval == st.item_val.sv_potion_inc_all;
                let in_dungeon = enlightenment && st.borg.tr(BI_CDEPTH) != 0;
                if track_r::use_check(
                    UseCheck::ImmediatePotion { enlightenment, augmentation, in_dungeon },
                    || (enlightenment && in_dungeon) || augmentation,
                ) && borg_quaff_potion(st, sval) {
                    track_r::observe(Effect::UsedImmediateItem { scroll: false });
                    return true;
                }
            }
            TV_SCROLL => {
                if !can_read_for_use(st) {
                    continue;
                }
                let useful = sval == st.item_val.sv_scroll_mapping
                    || sval == st.item_val.sv_scroll_acquirement
                    || sval == st.item_val.sv_scroll_star_acquirement;
                let in_dungeon = useful && st.borg.tr(BI_CDEPTH) != 0;
                if track_r::use_check(
                    UseCheck::ImmediateScroll { useful, in_dungeon }, || useful && in_dungeon,
                ) && borg_read_scroll(st, sval) {
                    track_r::observe(Effect::UsedImmediateItem { scroll: true });
                    return true;
                }
            }
            _ => {}
        }
    }

    false
}

/// Recharge things.
///
/// XXX XXX XXX Prioritize available items
pub fn borg_recharging(st: &mut BorgState) -> bool {
    if !can_read_for_use(st) {
        return false;
    }

    for i in 0..i32::from(engine::z_info().pack_size) {
        let item = st.items.items[i as usize];
        if !track_r::use_check(
            UseCheck::RechargeKnown { quantity: item.iqty, aware: item.aware, identified: item.ident },
            || item.iqty != 0 && item.ident && item.aware,
        ) {
            continue;
        }

        let sval = i32::from(item.sval);
        let charges = i32::from(item.pval);
        let eligible = match u32::from(item.tval) {
            TV_WAND => track_r::use_check(UseCheck::RechargeWand { charges }, || charges <= 1),
            TV_STAFF => {
                let teleport_in_town = sval == st.item_val.sv_staff_teleportation
                    && charges < 3 && st.borg.tr(BI_CDEPTH) == 0;
                track_r::use_check(
                    UseCheck::RechargeStaff { charges, quantity: item.iqty, teleport_in_town },
                    || {
                        // Keep the spell query in the donor comparison. Low charges
                        // already qualify under the typed rule.
                        let spell_allows = charges < 2 && borg_spell_okay_fail(st, RECHARGING, 96)
                            && sval < st.item_val.sv_staff_power;
                        let enough = i32::from(item.iqty) + charges >= 4 && charges >= 1;
                        (spell_allows || charges <= 1 || teleport_in_town) && !enough
                    },
                )
            }
            _ => false,
        };
        if !eligible {
            continue;
        }

        if !run_use_plan(st, UseStage::Recharge) {
            // The first eligible device ends the scan even if all methods fail.
            break;
        }

        let mut note = b"Recharging ".to_vec();
        note.extend_from_slice(&desc(&st.items.items[i as usize]));
        note.extend_from_slice(
            format!(" with current charge of {}", st.items.items[i as usize].pval).as_bytes(),
        );
        borg_note_bytes(st, &note);

        let start = track_r::observing().then(|| st.io.queued_position());
        let target = letter(i);
        borg_keypress(st, target);
        if let Some(start) = start {
            track_r::observe(Effect::RechargeSelection {
                staff: u32::from(item.tval) == TV_STAFF,
                queue_matches: st.io.queued_since(start).eq([target]),
            });
        }
        return true;
    }

    false
}
