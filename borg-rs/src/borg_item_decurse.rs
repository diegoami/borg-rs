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

use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, KC_ENTER};
use crate::borg_item::{inven_wield, quiver_start};
use crate::borg_item_use::{
    borg_activate_item, borg_equips_item, borg_equips_staff_fail, borg_read_scroll, borg_use_staff,
};
use crate::borg_magic::{borg_spell, borg_spell_okay_fail};
use crate::engine;
use crate::borg_headers::borg_magic_h::REMOVE_CURSE;
use crate::borg_headers::borg_trait_h::{BI_FIRST_CURSED, BI_WHERE_CURSED, BORG_EQUIP, BORG_INVEN};
use crate::headers::list_tvals_h::TV_SCROLL;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::decurse::{Eligibility, Method, Methods, Phase, Request, Target};

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`). `i` is -1 only for a swap index of 0 (a decurse flag
/// without a swap, which `borg_notice_*_swap` never leaves behind). C then
/// reads the byte before the array, which is alignment padding (0) in
/// both harness binaries (see `borg_item_wear::swap_letter` and
/// docs/c-bugs.md sections 21 and 22), so the key is 0.
fn letter(i: i32) -> keycode_t {
    if i == -1 {
        return 0;
    }
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// Item identities are observed separately for the availability and action
/// chains, as in the donor.
struct DecurseSources {
    scroll: i32,
    staff: i32,
    star: i32,
    activation: i32,
    second_activation: i32,
}

impl DecurseSources {
    fn observe(st: &BorgState) -> Self {
        Self {
            scroll: st.item_val.sv_scroll_remove_curse,
            staff: st.item_val.sv_staff_remove_curse,
            star: st.item_val.sv_scroll_star_remove_curse,
            activation: st.act.remove_curse,
            second_activation: st.act.remove_curse2,
        }
    }
}

const NATIVE_METHODS: Methods = Methods(&[
    Method::Scroll, Method::Staff, Method::Spell, Method::StarScroll,
    Method::Activation, Method::SecondActivation,
]);

fn can_decurse(st: &mut BorgState) -> bool {
    let source = DecurseSources::observe(st);
    track_r::decurse_methods(Phase::Availability, || NATIVE_METHODS).0.iter().any(|method| match method {
        Method::Scroll => borg_slot(st, TV_SCROLL as i32, source.scroll) != -1,
        Method::Staff => borg_equips_staff_fail(st, source.staff),
        Method::Spell => borg_spell_okay_fail(st, REMOVE_CURSE, 40),
        Method::StarScroll => borg_slot(st, TV_SCROLL as i32, source.star) != -1,
        Method::Activation => borg_equips_item(st, source.activation, true),
        Method::SecondActivation => borg_equips_item(st, source.second_activation, true),
    })
}

fn start_decurse(st: &mut BorgState) -> Option<Method> {
    let source = DecurseSources::observe(st);
    track_r::decurse_methods(Phase::Execute, || NATIVE_METHODS).0.iter().copied().find(|method| match method {
        Method::Scroll => borg_read_scroll(st, source.scroll),
        Method::Staff => borg_use_staff(st, source.staff),
        Method::Spell => borg_spell(st, REMOVE_CURSE),
        Method::StarScroll => borg_read_scroll(st, source.star),
        Method::Activation => borg_activate_item(st, source.activation),
        Method::SecondActivation => borg_activate_item(st, source.second_activation),
    })
}

fn queue_target(st: &mut BorgState, target: Target, method: Method) {
    let (prefix, selection) = match target {
        Target::Pack(slot) => (None, letter(slot)),
        Target::Equipment { offset, prefix } => (prefix.then_some(key(b'/')), letter(offset)),
        Target::Quiver { offset, prefix } => (prefix.then_some(key(b'|')), (i32::from(b'0') + offset) as keycode_t),
    };
    let start = track_r::observing().then(|| st.io.queued_position());
    let keys = prefix.into_iter().chain([selection, KC_ENTER]);
    for key in keys.clone() {
        borg_keypress(st, key);
    }
    if let Some(start) = start {
        track_r::observe(Effect::DecurseSelection {
            method,
            queue_matches: st.io.queued_since(start).eq(keys),
        });
    }
}

/// Remove the curse of a swap item in pack slot `swap - 1`.
fn decurse_swap(st: &mut BorgState, swap: fn(&BorgState) -> i32) -> bool {
    if !can_decurse(st) {
        return false;
    }
    let Some(method) = start_decurse(st) else { return false; };
    let one_based = swap(st);
    let target = track_r::decurse_target(Request::Swap { one_based }, || Target::Pack(one_based - 1));
    queue_target(st, target, method);
    true
}

pub fn borg_decurse_armour(st: &mut BorgState) -> bool {
    let enabled = crate::borg_trait::borg_uses_swaps(st);
    let cursed = enabled && st.trait_swap.armour.decurse;
    track_r::decurse_eligibility(Eligibility::Swap { enabled, cursed }, || enabled && cursed)
        && decurse_swap(st, |st| st.trait_swap.armour_swap)
}

pub fn borg_decurse_weapon(st: &mut BorgState) -> bool {
    let enabled = crate::borg_trait::borg_uses_swaps(st);
    let cursed = enabled && st.trait_swap.weapon.decurse;
    track_r::decurse_eligibility(Eligibility::Swap { enabled, cursed }, || enabled && cursed)
        && decurse_swap(st, |st| st.trait_swap.weapon_swap)
}

pub fn borg_decurse_any(st: &mut BorgState) -> bool {
    let first = st.borg.tr(BI_FIRST_CURSED);
    if !track_r::decurse_eligibility(Eligibility::FirstCursed(first), || first != 0) || !can_decurse(st) {
        return false;
    }
    let Some(method) = start_decurse(st) else { return false; };

    // The donor rereads the slot and menu flags after starting the effect.
    let first = st.borg.tr(BI_FIRST_CURSED);
    let where_ = st.borg.tr(BI_WHERE_CURSED);
    let equipment_start = inven_wield();
    let quiver_start = if first > equipment_start { quiver_start() } else { equipment_start };
    let pack_shown = where_ & BORG_INVEN as i32 != 0;
    let equipment_shown = where_ & BORG_EQUIP as i32 != 0;
    let native = || if first <= equipment_start {
        Target::Pack(first - 1)
    } else if first <= quiver_start {
        Target::Equipment { offset: first - equipment_start - 1, prefix: pack_shown }
    } else {
        Target::Quiver { offset: first - 1 - quiver_start, prefix: where_ & 1 != 0 || equipment_shown }
    };
    let target = track_r::decurse_target(Request::First {
        one_based: first, equipment_start, quiver_start, pack_shown, equipment_shown,
    }, native);
    queue_target(st, target, method);
    true
}
