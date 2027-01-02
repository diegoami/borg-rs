//! Port of `borg-home-notice.c`: extract the bonuses for items in the home.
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
//! Integer semantics: the counters are `int16_t` globals. Every C
//! `n += x` is done in `int` and truncated back to `int16_t` (`add`).

use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_TODAM};
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_use::borg_equips_item;
use crate::borg_magic::{borg_spell_legal, borg_spell_legal_fail};
use crate::engine;
use crate::headers::list_kind_flags_h::KF_GOOD;
use crate::headers::list_object_flags_h::OF_BLESSED;
use crate::headers::list_player_flags_h::PF_BLESS_WEAPON;
use crate::headers::list_tvals_h::{
    TV_FLASK, TV_HAFTED, TV_LIGHT, TV_MAGIC_BOOK, TV_NATURE_BOOK, TV_OTHER_BOOK, TV_POLEARM,
    TV_PRAYER_BOOK, TV_SHADOW_BOOK, TV_SWORD,
};
use crate::state::BorgState;
use crate::track_r::home_capabilities::{
    record_player_properties, record_stat_needs, HomeProbe, HOME_CAPABILITIES,
};
use crate::track_r::home_equipment::{
    add, duplicate_count, record_equipment, record_properties, weapon_damage,
};
use crate::track_r::home_supplies::{clear_counts, record_book, record_light, record_stock};

/// `BORG_HOME` (borg-store.h): the home's index in `borg_shops`.
pub const BORG_HOME: usize = 7;

/// `STAT_MAX`
const STAT_MAX: usize = 5;

/// Various "amounts" (for the home). Field names are the C globals'
/// (hence `num_LIGHT` and `num_resist_LIGHT`).
#[allow(non_snake_case)]
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct HomeState {
    pub num_food: i16,
    pub num_fuel: i16,
    pub num_mold: i16,
    pub num_ident: i16,
    pub num_recall: i16,
    pub num_phase: i16,
    pub num_escape: i16,
    pub num_tele_staves: i16,
    pub num_teleport: i16,
    pub num_berserk: i16,
    pub num_teleport_level: i16,
    pub num_recharge: i16,

    pub num_cure_critical: i16,
    pub num_cure_serious: i16,

    pub num_pot_rheat: i16,
    pub num_pot_rcold: i16,

    pub num_missile: i16,

    pub num_book: [i16; 9],

    pub num_fix_stat: [i16; STAT_MAX],
    pub home_stat_add: [i16; STAT_MAX],

    pub num_fix_exp: i16,
    pub num_mana: i16,
    pub num_heal: i16,
    pub num_heal_true: i16,
    pub num_ezheal: i16,
    pub num_ezheal_true: i16,
    pub num_life: i16,
    pub num_life_true: i16,
    pub num_pfe: i16,
    pub num_glyph: i16,
    pub num_mass_genocide: i16,
    pub num_speed: i16,

    pub num_enchant_to_a: i16,
    pub num_enchant_to_d: i16,
    pub num_enchant_to_h: i16,
    /// brand bolts (never set in C)
    pub num_brand_weapon: i16,
    /// never counted in C (C bug 12)
    pub num_genocide: i16,

    pub num_artifact: i16,
    pub num_ego: i16,

    pub home_slot_free: i16,
    pub home_un_id: i16,
    pub home_damage: i16,
    pub num_duplicate_items: i16,
    pub num_slow_digest: i16,
    pub num_regenerate: i16,
    pub num_telepathy: i16,
    pub num_LIGHT: i16,
    pub num_see_inv: i16,
    pub num_invisible: i16,

    pub num_ffall: i16,
    pub num_free_act: i16,
    pub num_hold_life: i16,
    pub num_immune_acid: i16,
    pub num_immune_elec: i16,
    pub num_immune_fire: i16,
    pub num_immune_cold: i16,
    pub num_resist_acid: i16,
    pub num_resist_elec: i16,
    pub num_resist_fire: i16,
    pub num_resist_cold: i16,
    pub num_resist_pois: i16,
    pub num_resist_conf: i16,
    pub num_resist_sound: i16,
    pub num_resist_LIGHT: i16,
    pub num_resist_dark: i16,
    pub num_resist_chaos: i16,
    pub num_resist_disen: i16,
    pub num_resist_shard: i16,
    pub num_resist_nexus: i16,
    pub num_resist_blind: i16,
    pub num_resist_neth: i16,
    pub num_sustain_str: i16,
    pub num_sustain_int: i16,
    pub num_sustain_wis: i16,
    pub num_sustain_dex: i16,
    pub num_sustain_con: i16,
    pub num_sustain_all: i16,

    pub num_edged_weapon: i16,
    pub num_bad_gloves: i16,
    pub num_weapons: i16,
    pub num_bow: i16,
    pub num_rings: i16,
    pub num_neck: i16,
    pub num_armor: i16,
    pub num_cloaks: i16,
    pub num_shields: i16,
    pub num_hats: i16,
    pub num_gloves: i16,
    pub num_boots: i16,
}

/// `of_has(item->flags, flag)`
fn of_has(item: &borg_item, flag: u32) -> bool {
    engine::flag_has(&item.flags, flag as i32)
}

/// `z_info->store_inven_max`
fn store_inven_max() -> i32 {
    i32::from(engine::z_info().store_inven_max)
}

/// `INVEN_WIELD` (`z_info->pack_size`)
fn inven_wield() -> i32 {
    i32::from(engine::z_info().pack_size)
}

/// `INVEN_TOTAL - INVEN_WIELD`
const INVEN_EQUIP: i32 = 12;

/// `INVEN_LIGHT` (`z_info->pack_size + 5`)
fn inven_light() -> usize {
    usize::from(engine::z_info().pack_size) + 5
}

/// Item `i` of the home scan: the home's wares, then the equipment.
fn home_item(st: &mut BorgState, i: i32) -> borg_item {
    if i < store_inven_max() {
        st.store.shops[BORG_HOME].ware[i as usize]
    } else {
        st.items.items[(i - store_inven_max() + inven_wield()) as usize]
    }
}

/// Record duplicates against items already visited by the home scan.
fn borg_notice_home_dupe(
    home: &mut HomeState,
    scan: &[borg_item],
    item: &borg_item,
    check_sval: bool,
) {
    if borg_ego_has_random_power(usize::from(item.ego_idx)) || item.needs_ident {
        return;
    }
    add(
        &mut home.num_duplicate_items,
        duplicate_count(scan, item, check_sval),
    );
}

/// Helper function -- notice the home inventory
fn borg_notice_home_aux(st: &mut BorgState, in_item: Option<&borg_item>, no_items: bool) {
    let n = store_inven_max() + INVEN_EQUIP;

    // The scanned items, copied once (see borg_notice_home_dupe). Only the
    // full scan reads them.
    let scan: Vec<borg_item> = if in_item.is_none() && !no_items {
        (0..n).map(|i| home_item(st, i)).collect()
    } else {
        Vec::new()
    };

    // *** Process the inventory ***

    // Scan the home
    for i in 0..n {
        if no_items {
            break;
        }

        let item: &borg_item = match in_item {
            None => &scan[i as usize],
            Some(it) => it,
        };
        let iqty = i32::from(item.iqty);

        // Skip empty items
        if item.iqty == 0 {
            if i < store_inven_max() {
                add(&mut st.home.home_slot_free, 1);
            }
            continue;
        }

        // Skip un-aware items
        if !item.aware {
            continue;
        }

        record_properties(&mut st.home, item, |flag| of_has(item, flag));
        // count egos that need *ID*
        if borg_ego_has_random_power(usize::from(item.ego_idx)) && item.needs_ident {
            add(&mut st.home.num_ego, iqty);
        }

        // count up unidentified stuff
        if item.needs_ident && i < store_inven_max() {
            add(&mut st.home.home_un_id, 1);
        }

        // Analyze the item
        match u32::from(item.tval) {
            TV_FLASK | TV_LIGHT => {
                let light_sval = i32::from(st.items.items[inven_light()].sval);
                record_light(&mut st.home, item, &st.item_val, light_sval);
            }

            TV_SWORD | TV_POLEARM | TV_HAFTED => {
                // case TV_DIGGING:
                add(&mut st.home.num_weapons, iqty);
                //  most edged weapons hurt magic for priests
                // Penalize non-blessed edged weapons
                if engine::player_has(PF_BLESS_WEAPON)
                    && !(u32::from(item.tval) == TV_HAFTED || of_has(item, OF_BLESSED))
                {
                    add(&mut st.home.num_edged_weapon, iqty);
                }

                let num_blow = crate::borg_trait::borg_calc_blows(st, item) as i16;
                let damage = weapon_damage(
                    item,
                    num_blow,
                    || st.borg.tr(BI_CLEVEL),
                    || st.borg.tr(BI_TODAM),
                );
                add(&mut st.home.home_damage, damage);

                borg_notice_home_dupe(&mut st.home, &scan[..i as usize], item, false);
            }

            TV_MAGIC_BOOK | TV_PRAYER_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK => {
                let kind = item.kind as usize;
                record_book(
                    &mut st.home,
                    item,
                    || engine::obj_kind_can_browse(kind),
                    || engine::flag_has(&engine::kind(kind).kind_flags, KF_GOOD as i32),
                );
            }

            _ => {
                if !record_stock(
                    &mut st.home,
                    item,
                    &st.item_val,
                    in_item.is_none(),
                    |trait_id| st.borg.tr(trait_id),
                ) {
                    if let Some(check_sval) = record_equipment(&mut st.home, item) {
                        borg_notice_home_dupe(&mut st.home, &scan[..i as usize], item, check_sval);
                    }
                }
            }
        }

        // if only doing one item, break.
        if in_item.is_some() {
            break;
        }
    }

    for rule in HOME_CAPABILITIES {
        let available = rule.any.iter().copied().any(|probe| match probe {
            HomeProbe::Spell(spell) => borg_spell_legal(st, spell),
            HomeProbe::SpellFailure(spell, chance) => borg_spell_legal_fail(st, spell, chance),
            HomeProbe::GlyphActivation => borg_equips_item(st, st.act.glyph, false),
        });
        if available {
            (rule.apply)(&mut st.home);
        }
    }

    record_stat_needs(&mut st.home, |trait_id| st.borg.tr(trait_id));
    let flags = engine::player_flags();
    record_player_properties(
        &mut st.home,
        |flag| engine::flag_has(&flags, flag as i32),
        engine::player_race_res_level,
    );
}

/// Extract the bonuses for items in the home.
///
/// `in_item` is passed in if you want to pretend that `in_item` is the
/// only item in the home. `no_items` is passed in as true if you want to
/// pretend that the home is empty.
pub fn borg_notice_home(st: &mut BorgState, in_item: Option<&borg_item>, no_items: bool) {
    // Notice the home equipment
    clear_counts(&mut st.home, in_item.is_some(), no_items);

    // Notice the home inventory
    borg_notice_home_aux(st, in_item, no_items);
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_home_equipment(st: &mut BorgState) {
    use crate::borg_item::blank_item;
    use crate::headers::list_elements_h::ELEM_FIRE;
    use crate::headers::list_stats_h::STAT_STR;

    let stock = st.store.shops[BORG_HOME].ware.clone();
    let equipment = st.items.items.clone();
    let counters = st.home.clone();
    let wield = inven_wield() as usize;
    let limit = store_inven_max() as usize;
    st.store.shops[BORG_HOME].ware.fill(blank_item());
    st.items.items[wield..wield + INVEN_EQUIP as usize].fill(blank_item());

    borg_notice_home(st, None, true);
    let baseline = st.home.clone();
    let mut ring = blank_item();
    ring.tval = crate::headers::list_tvals_h::TV_RING as u8;
    ring.sval = 4;
    ring.iqty = 2;
    ring.aware = true;
    ring.modifiers[crate::headers::list_stats_h::OBJ_MOD_STR as usize] = 4;
    ring.el_info[ELEM_FIRE as usize].res_level = 3;
    let mut single = ring;
    single.iqty = 1;
    single.modifiers.fill(0);
    single.el_info[ELEM_FIRE as usize].res_level = 0;
    let mut other_subtype = single;
    other_subtype.sval = 5;
    let mut needs_ident = single;
    needs_ident.needs_ident = true;
    let mut unknown = single;
    unknown.aware = false;
    st.store.shops[BORG_HOME].ware[..5].copy_from_slice(&[
        ring,
        single,
        other_subtype,
        needs_ident,
        unknown,
    ]);
    st.items.items[wield] = single;

    borg_notice_home(st, None, false);
    assert_eq!(st.home.home_slot_free, (limit - 5) as i16);
    assert_eq!(st.home.home_un_id, 1);
    assert_eq!(st.home.num_rings, 6);
    assert_eq!(st.home.num_duplicate_items, 2);
    assert_eq!(st.home.num_immune_fire, baseline.num_immune_fire + 2);
    assert_eq!(st.home.num_resist_fire, baseline.num_resist_fire + 2);
    assert_eq!(st.home.home_stat_add[STAT_STR as usize], 8);

    borg_notice_home(st, Some(&ring), false);
    assert_eq!(st.home.num_rings, 2);
    assert_eq!(st.home.num_duplicate_items, 0);

    st.store.shops[BORG_HOME].ware = stock;
    st.items.items = equipment;
    st.home = counters;
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_home_supplies(st: &mut BorgState) {
    use crate::borg_item::blank_item;
    use crate::headers::list_tvals_h::{TV_POTION, TV_SCROLL, TV_STAFF};

    let stock = st.store.shops[BORG_HOME].ware.clone();
    let counters = st.home.clone();
    let level = st.borg.tr(BI_CLEVEL);
    let glyph = usize::try_from(st.act.glyph).expect("glyph activation is initialized");
    assert_ne!(glyph, 0);
    let equipped_glyph = st.borg.activation[glyph];
    st.store.shops[BORG_HOME].ware.fill(blank_item());
    st.borg.trait_[BI_CLEVEL as usize] = 31;
    st.borg.activation[glyph] = 0;

    let stock_item = |tval: u32, sval, iqty, pval| {
        let mut item = blank_item();
        item.tval = tval as u8;
        item.sval = u8::try_from(sval).expect("supply subtype is initialized");
        item.iqty = iqty;
        item.pval = pval;
        item.aware = true;
        item
    };
    let healing = stock_item(TV_POTION, st.item_val.sv_potion_healing, 3, 0);
    let banishment = stock_item(TV_SCROLL, st.item_val.sv_scroll_banishment, 2, 0);
    let low_staff = stock_item(TV_STAFF, st.item_val.sv_staff_teleportation, 1, 3);
    let high_staff = stock_item(TV_STAFF, st.item_val.sv_staff_teleportation, 2, 4);
    st.store.shops[BORG_HOME].ware[..4]
        .copy_from_slice(&[healing, banishment, low_staff, high_staff]);

    borg_notice_home(st, None, false);
    assert_eq!((st.home.num_heal, st.home.num_heal_true), (3, 3));
    assert_eq!(st.home.num_genocide, 2);
    assert_eq!((st.home.num_escape, st.home.num_tele_staves), (8, 1));
    assert_eq!(st.home.num_glyph, 0);

    st.borg.trait_[BI_CLEVEL as usize] = 30;
    st.borg.activation[glyph] = 1;
    borg_notice_home(st, None, false);
    assert_eq!((st.home.num_escape, st.home.num_tele_staves), (11, 2));
    assert_eq!(st.home.num_glyph, 1000);

    let mut trial = healing;
    trial.iqty = 7;
    borg_notice_home(st, Some(&trial), false);
    assert_eq!((st.home.num_heal, st.home.num_heal_true), (7, 3));
    assert_eq!(st.home.num_genocide, 0);
    borg_notice_home(st, None, true);
    assert_eq!((st.home.num_heal, st.home.num_heal_true), (0, 3));
    assert_eq!(st.home.num_glyph, 1000);

    st.store.shops[BORG_HOME].ware = stock;
    st.home = counters;
    st.borg.trait_[BI_CLEVEL as usize] = level;
    st.borg.activation[glyph] = equipped_glyph;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_truncates_like_int16() {
        let mut n: i16 = i16::MAX;
        add(&mut n, 1);
        assert_eq!(n, i16::MIN);
        let mut n: i16 = 30000;
        add(&mut n, 1000 * 100);
        assert_eq!(n, (30000i32 + 100_000) as i16);
    }

    #[test]
    fn clear_keeps_true_counts_for_pretend_calls() {
        let mut h = HomeState {
            num_heal_true: 3,
            num_ezheal_true: 4,
            num_life_true: 5,
            num_food: 7,
            num_brand_weapon: 2,
            ..HomeState::default()
        };
        clear_counts(&mut h, true, false);
        assert_eq!(
            (h.num_heal_true, h.num_ezheal_true, h.num_life_true),
            (3, 4, 5)
        );
        assert_eq!(h.num_food, 0);
        clear_counts(&mut h, false, true);
        assert_eq!(
            (h.num_heal_true, h.num_ezheal_true, h.num_life_true),
            (3, 4, 5)
        );
        clear_counts(&mut h, false, false);
        assert_eq!(
            (h.num_heal_true, h.num_ezheal_true, h.num_life_true),
            (0, 0, 0)
        );
        // never touched by C
        assert_eq!(h.num_brand_weapon, 2);
    }
}
