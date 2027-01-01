//! Port of `borg-item-analyze.c`: evaluate items to determine what powers
//! the borg knows about.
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

use crate::borg_item_activation::ActivationIds;
use crate::borg_item_val::ItemValState;
use crate::engine::{self, GameObject};
use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_kind_flags_h::{
    KF_RAND_BASE_RES, KF_RAND_HI_RES, KF_RAND_POWER, KF_RAND_RES_POWER, KF_RAND_SUSTAIN,
};
use crate::headers::obj_properties_h::OBJ_MOD_MAX;
use crate::headers::object_h::ELEM_MAX;
use crate::track_r::item_activation::record_activation;
use crate::track_r::item_analysis::resolve_pval;
use crate::track_r::item_price::{analyzed_value, known_value, KindPrice};
use crate::track_r::item_traits::{has_negative_flag, record_curses, record_slays};

/// `sizeof(item->desc)`
const DESC_SIZE: usize = 80;

fn borg_object_value_known(iv: &ItemValState, item: &borg_item) -> i32 {
    let kind = engine::kind(item.kind as usize);
    known_value(
        item,
        KindPrice { cost: kind.cost, dd: kind.dd, ds: kind.ds },
        iv.sv_ring_dog,
        |idx| engine::artifact(idx).cost,
        |idx| engine::ego(idx).cost,
    )
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_item_price(iv: &ItemValState, sword: u32, artifact: u8, ego: u8, dog: u32) {
    use crate::headers::list_tvals_h::{TV_RING, TV_SWORD};

    let kind = engine::kind(sword as usize);
    let artifact_cost = engine::artifact(usize::from(artifact)).cost;
    let ego_cost = engine::ego(usize::from(ego)).cost;

    let mut item = crate::borg_item::blank_item();
    item.kind = sword;
    item.tval = TV_SWORD as u8;
    item.dd = (kind.dd + 1) as u8;
    item.ds = kind.ds as u8;
    let dice_bonus = kind.ds * 200;
    assert_eq!(borg_object_value_known(iv, &item), kind.cost + dice_bonus);

    item.ego_idx = ego;
    assert_eq!(borg_object_value_known(iv, &item), kind.cost + ego_cost + dice_bonus);
    item.ego_idx = 0;
    item.art_idx = artifact;
    assert_eq!(borg_object_value_known(iv, &item), artifact_cost + dice_bonus);

    let kind = engine::kind(dog as usize);
    item = crate::borg_item::blank_item();
    item.kind = dog;
    item.tval = TV_RING as u8;
    item.sval = u8::try_from(kind.sval).expect("dog ring subtype fits");
    assert!(kind.cost > 0);
    assert_eq!(borg_object_value_known(iv, &item), 0);
    item.sval += 1;
    assert_eq!(borg_object_value_known(iv, &item), kind.cost);
}

/// Analyze an item, also given its name (`borg_item_analyze`).
///
/// This cheats all the information, and maybe is getting information
/// that the player doesn't always get. The best way to fix this is to
/// refactor the main game code to get it to make a 'fake' object that
/// contains only known info and copy from that.
///
/// `desc` is the description (C string semantics: it ends at the first
/// NUL, if any); at most 79 bytes of it are kept. The item's `note` is
/// pointed at its inscription (or the end) within the item's own `desc`;
/// `origin` names the live element `item` is (C's pointer target).
pub fn borg_item_analyze(
    item: &mut borg_item,
    origin: crate::borg_item::NoteOrigin,
    real_item: GameObject,
    desc: &[u8],
    in_store: bool,
    act: &ActivationIds,
    iv: &ItemValState,
) {
    /* Wipe the item */
    *item = crate::borg_item::blank_item();

    /* Non-item */
    if !real_item.has_kind() || real_item.number() == 0 {
        return;
    }

    /* see if the object is fully identified.  If it is, use the base object */
    item.ident = real_item.fully_known();
    let o = if item.ident {
        real_item
    } else {
        /* this needs to be a good pointer or object_flags_know will crash */
        real_item.known().unwrap_or(real_item)
    };
    item.needs_ident = !real_item.runes_known();

    /* Extract data from the game */
    item.flags = real_item.flags_known();

    /* Save the item description */
    let len = desc.iter().position(|&b| b == 0).unwrap_or(desc.len()).min(DESC_SIZE - 1);
    for (d, &s) in item.desc.iter_mut().zip(&desc[..len]) {
        *d = s as core::ffi::c_char;
    }
    item.desc[len] = 0;

    /* Advance to the "inscription" or end of string and save */
    let scan = item.desc.iter().position(|&c| c == 0 || c as u8 == b'{').expect("NUL-terminated");
    crate::borg_item::set_item_note(item, origin, scan);

    /* Get various info */
    item.tval = real_item.tval();
    item.sval = real_item.sval();
    item.iqty = real_item.number();
    item.weight = real_item.weight_one();
    item.timeout = real_item.timeout();
    item.level = real_item.kind_level() as u8;

    /* always aware of items in the store */
    item.aware = in_store || real_item.flavor_is_aware();
    item.flavour_aware = real_item.flavor_is_aware();

    /* get info from the known part of the object */
    item.ac = o.ac();
    item.dd = o.dd();
    item.ds = o.ds();
    item.to_h = o.to_h();
    item.to_d = o.to_d();
    item.to_a = o.to_a();

    /* copy modifiers that are known */
    let mods = o.modifiers();
    item.modifiers[..OBJ_MOD_MAX as usize].copy_from_slice(&mods[..OBJ_MOD_MAX as usize]);

    let el = o.el_info();
    for (d, s) in item.el_info.iter_mut().zip(&el).take(ELEM_MAX as usize) {
        d.res_level = s.res_level;
        d.flags = s.flags;
    }

    if let Some(powers) = o.curse_powers() {
        record_curses(item, &powers, engine::curse_name);
    }

    /* If any of the flags are negative, count the object as cursed */
    if has_negative_flag(|start| engine::flag_next(&item.flags, start), engine::obj_flag_power) {
        item.cursed = true;
    }

    if let Some(slays) = o.slays() {
        record_slays(item, &slays, engine::slay_race_flag_multiplier);
    }

    if let Some(brands) = o.brands() {
        item.brands[..brands.len()].copy_from_slice(&brands);
    }

    record_activation(item, o.activation_index(), act, iv);

    item.pval = resolve_pval(
        item,
        || o.pval(),
        || real_item.pval(),
        || real_item.timeout(),
        || real_item.kind_time_min(),
    );

    /* Kind index -- Only if we are aware of its kind */
    if item.aware {
        item.kind = o.kind_kidx();
    }

    if let Some(aidx) = o.artifact_aidx() {
        item.art_idx = aidx as u8;
    }

    if let Some(eidx) = o.ego_eidx() {
        item.ego_idx = eidx as u8;
    }

    item.value = analyzed_value(item, || borg_object_value_known(iv, item), || o.kind_cost());
}

/// Helper to see if an object kind does a certain thing
/// (`borg_obj_has_effect`): `index` is the effect index, `subtype` its
/// subtype (-1: any).
pub fn borg_obj_has_effect(kind: u32, index: i32, subtype: i32) -> bool {
    engine::kind_effects(kind as usize)
        .into_iter()
        .any(|(i, s)| i32::from(i) == index && (s == subtype || subtype == -1))
}

/// Does an ego with these kind flags have a random power or sustain? (the
/// test of `borg_ego_has_random_power`)
pub fn ego_kind_flags_have_random_power(kind_flags: &[u8]) -> bool {
    [KF_RAND_POWER, KF_RAND_SUSTAIN, KF_RAND_BASE_RES, KF_RAND_HI_RES, KF_RAND_RES_POWER]
        .into_iter()
        .any(|f| engine::flag_has(kind_flags, f as i32))
}

/// This checks if an item has a random power or sustain
/// (`borg_ego_has_random_power(&e_info[ego_idx])`).
pub fn borg_ego_has_random_power(ego_idx: usize) -> bool {
    ego_kind_flags_have_random_power(&engine::ego(ego_idx).kind_flags)
}
