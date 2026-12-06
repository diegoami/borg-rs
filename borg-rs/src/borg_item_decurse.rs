//! Port of `borg-item-decurse.c`: handle removing curses.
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
//! The three functions share the same "can we remove a curse" test and
//! the same "start removing it" chain (scroll, staff, spell, *scroll*,
//! activations, in C's order); they only differ in the item they pick.

use crate::borg_danger::Means;
use crate::borg_types::Slot;
use crate::borg_inventory::borg_slot;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_item::{inven_wield, quiver_start};
use crate::borg_item_use::{
    borg_activate_item, borg_equips_item, borg_equips_staff_fail, borg_read_scroll, borg_use_staff,
};
use crate::borg_magic::{borg_spell, borg_spell_okay_fail};
use crate::borg_headers::borg_magic_h::REMOVE_CURSE;
use crate::borg_headers::borg_trait_h::{BI_FIRST_CURSED, BI_WHERE_CURSED, BORG_EQUIP, BORG_INVEN};
use crate::headers::list_tvals_h::TV_SCROLL;
use crate::state::BorgState;

/// The "Ability for curses" test: false when the Borg has no scroll,
/// staff, spell or activation that removes a curse.
fn can_decurse(m: &Means) -> bool {
    let sv_scroll = m.item_val.sv_scroll_remove_curse;
    let sv_staff = m.item_val.sv_staff_remove_curse;
    let sv_star = m.item_val.sv_scroll_star_remove_curse;
    let (act1, act2) = (m.act.remove_curse, m.act.remove_curse2);

    !(borg_slot(m, TV_SCROLL as i32, sv_scroll).is_none()
        && !borg_equips_staff_fail(m, sv_staff)
        && !borg_spell_okay_fail(m, REMOVE_CURSE, 40)
        && borg_slot(m, TV_SCROLL as i32, sv_star).is_none()
        && !borg_equips_item(m, act1, true)
        && !borg_equips_item(m, act2, true))
}

/// "remove the curse": read, use, cast or activate the first thing that
/// works (C's `||` chain, same order).
fn start_decurse(st: &mut BorgState) -> bool {
    let sv_scroll = st.item_val.sv_scroll_remove_curse;
    let sv_staff = st.item_val.sv_staff_remove_curse;
    let sv_star = st.item_val.sv_scroll_star_remove_curse;
    let (act1, act2) = (st.act.remove_curse, st.act.remove_curse2);

    borg_read_scroll(st, sv_scroll)
        || borg_use_staff(st, sv_staff)
        || borg_spell(st, REMOVE_CURSE)
        || borg_read_scroll(st, sv_star)
        || borg_activate_item(st, act1)
        || borg_activate_item(st, act2)
}

/// Remove the curse of a swap item in pack slot `swap - 1`.
fn decurse_swap(st: &mut BorgState, swap: fn(&BorgState) -> i32) -> bool {
    /* Ability for curses */
    if !can_decurse(&Means::of(st)) {
        return false;
    }

    /* remove the curse */
    if start_decurse(st) {
        /* pick the item */
        let i = swap(st) - 1;
        borg_execute(&st.cmds, Command::ChoosePack(Slot(i)));
        /* pick first curse */
        borg_execute(&st.cmds, Command::Accept);

        /* Shekockazol! */
        return true;
    }

    /* Nothing to do */
    false
}

/// Remove Curse swap armour
pub fn borg_decurse_armour(st: &mut BorgState) -> bool {
    /* Nothing to decurse */
    if !crate::borg_trait::borg_uses_swaps(st) || !st.trait_swap.armour.decurse {
        return false;
    }

    decurse_swap(st, |st| st.trait_swap.armour_swap)
}

/// Remove Curse swap weapon
pub fn borg_decurse_weapon(st: &mut BorgState) -> bool {
    /* Nothing to decurse */
    if !crate::borg_trait::borg_uses_swaps(st) || !st.trait_swap.weapon.decurse {
        return false;
    }

    decurse_swap(st, |st| st.trait_swap.weapon_swap)
}

/// Remove Curse any
pub fn borg_decurse_any(st: &mut BorgState) -> bool {
    if st.borg.tr(BI_FIRST_CURSED) != 0 {
        if !can_decurse(&Means::of(st)) {
            return false;
        }

        /* remove the curse */
        if start_decurse(st) {
            /* pick the item */
            let first = st.borg.tr(BI_FIRST_CURSED);
            let where_ = st.borg.tr(BI_WHERE_CURSED);
            if first <= inven_wield() {
                borg_execute(&st.cmds, Command::ChoosePack(Slot(first - 1)));
            } else if first <= quiver_start() {
                let switch = where_ & BORG_INVEN as i32 != 0;
                borg_execute(&st.cmds, Command::ChooseEquip { slot: Slot(first - 1), switch });
            } else {
                let switch = where_ & 1 != 0 || where_ & BORG_EQUIP as i32 != 0;
                borg_execute(&st.cmds, Command::ChooseQuiver { slot: Slot(first - 1), switch });
            }
            /* pick first curse */
            borg_execute(&st.cmds, Command::Accept);

            /* Shekockazol! */
            return true;
        }
    }

    /* Nothing to do */
    false
}
