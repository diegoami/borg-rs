//! Equipment contributions during the home inventory scan.
//!
//! Patched-v16 donor: `angband/src/borg/borg-home-notice.c`, lines 283–339 and 381–639.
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
use crate::borg_home_notice::HomeState;
use crate::borg_item::BorgItem;
use crate::headers::list_elements_h::*;
use crate::headers::list_object_flags_h::*;
use crate::headers::list_object_modifiers_h::OBJ_MOD_SPEED;
use crate::headers::list_stats_h::*;
use crate::headers::list_tvals_h::*;

/// C's `n += x` on an `int16_t` counter: `int` addition, truncated.
pub(crate) fn add(n: &mut i16, x: i32) {
    *n = i32::from(*n).wrapping_add(x) as i16;
}

/// `item->el_info[elem].res_level`
fn res_level(item: &BorgItem, elem: u32) -> i16 {
    item.el_info[elem as usize].res_level
}

/// Count this stack's excess and matching earlier stacks in scan order.
/// The caller has already checked the current item's ego and identification.
pub(crate) fn duplicate_count(earlier: &[BorgItem], item: &BorgItem, check_sval: bool) -> i32 {
    // if this is a stack of items then all after the first are a
    // duplicate
    let mut dupe_count: i32 = i32::from(item.iqty) - 1;

    // Look for other items before this one that are the same
    for item2 in earlier {
        // skip zero quantity or unknown items
        if item2.iqty == 0 || !item2.aware {
            continue;
        }

        // if everything matches it is a duplicate item
        // Note that we only check sval on certain items.  This
        // is because, for example, two pairs of dragon armor
        // are not the same unless their subtype (color) matches
        // but a defender is a defender even if one is a dagger and
        // one is a mace
        if item.tval == item2.tval
            && (!check_sval || item.sval == item2.sval)
            && item.art_idx == item2.art_idx
            && item.ego_idx == item2.ego_idx
        {
            dupe_count += 1;
        }
    }

    // there can be one dupe of rings because there are two ring slots.
    if u32::from(item.tval) == TV_RING && dupe_count != 0 {
        dupe_count -= 1;
    }

    dupe_count
}

/// Apply the properties of one nonempty, aware item to the home counters.
pub(crate) fn record_properties(
    h: &mut HomeState,
    item: &BorgItem,
    mut has: impl FnMut(u32) -> bool,
) {
    let iqty = i32::from(item.iqty);
    if has(OF_SLOW_DIGEST) {
        add(&mut h.num_slow_digest, iqty);
    }
    if has(OF_REGEN) {
        add(&mut h.num_regenerate, iqty);
    }
    if has(OF_TELEPATHY) {
        add(&mut h.num_telepathy, iqty);
    }
    if has(OF_SEE_INVIS) {
        add(&mut h.num_see_inv, iqty);
    }
    if has(OF_FEATHER) {
        add(&mut h.num_ffall, iqty);
    }
    if has(OF_FREE_ACT) {
        add(&mut h.num_free_act, iqty);
    }
    if has(OF_HOLD_LIFE) {
        add(&mut h.num_hold_life, iqty);
    }
    if has(OF_PROT_CONF) {
        add(&mut h.num_resist_conf, iqty);
    }
    if has(OF_PROT_BLIND) {
        add(&mut h.num_resist_blind, iqty);
    }
    if res_level(item, ELEM_FIRE) == 3 {
        add(&mut h.num_immune_fire, iqty);
        add(&mut h.num_resist_fire, iqty);
    }
    if res_level(item, ELEM_ACID) == 3 {
        add(&mut h.num_immune_acid, iqty);
        add(&mut h.num_resist_acid, iqty);
    }
    if res_level(item, ELEM_COLD) == 3 {
        add(&mut h.num_immune_cold, iqty);
        add(&mut h.num_resist_cold, iqty);
    }
    if res_level(item, ELEM_ELEC) == 3 {
        add(&mut h.num_immune_elec, iqty);
        add(&mut h.num_resist_elec, iqty);
    }
    if res_level(item, ELEM_ACID) == 1 {
        add(&mut h.num_resist_acid, iqty);
    }
    if res_level(item, ELEM_ELEC) == 1 {
        add(&mut h.num_resist_elec, iqty);
    }
    if res_level(item, ELEM_FIRE) == 1 {
        add(&mut h.num_resist_fire, iqty);
    }
    if res_level(item, ELEM_COLD) == 1 {
        add(&mut h.num_resist_cold, iqty);
    }
    if res_level(item, ELEM_POIS) == 1 {
        add(&mut h.num_resist_pois, iqty);
    }
    if res_level(item, ELEM_SOUND) == 1 {
        add(&mut h.num_resist_sound, iqty);
    }
    if res_level(item, ELEM_LIGHT) == 1 {
        add(&mut h.num_resist_LIGHT, iqty);
    }
    if res_level(item, ELEM_DARK) == 1 {
        add(&mut h.num_resist_dark, iqty);
    }
    if res_level(item, ELEM_CHAOS) == 1 {
        add(&mut h.num_resist_chaos, iqty);
    }
    if res_level(item, ELEM_DISEN) == 1 {
        add(&mut h.num_resist_disen, iqty);
    }
    if res_level(item, ELEM_SHARD) == 1 {
        add(&mut h.num_resist_shard, iqty);
    }
    if res_level(item, ELEM_NEXUS) == 1 {
        add(&mut h.num_resist_nexus, iqty);
    }
    if res_level(item, ELEM_NETHER) == 1 {
        add(&mut h.num_resist_neth, iqty);
    }

    // Count Sustains
    // C bug 12: every item sustain is counted in num_sustain_str.
    if has(OF_SUST_STR) {
        add(&mut h.num_sustain_str, iqty);
    }
    if has(OF_SUST_INT) {
        add(&mut h.num_sustain_str, iqty);
    }
    if has(OF_SUST_WIS) {
        add(&mut h.num_sustain_str, iqty);
    }
    if has(OF_SUST_DEX) {
        add(&mut h.num_sustain_str, iqty);
    }
    if has(OF_SUST_CON) {
        add(&mut h.num_sustain_str, iqty);
    }
    if has(OF_SUST_STR)
        && has(OF_SUST_INT)
        && has(OF_SUST_WIS)
        && has(OF_SUST_DEX)
        && has(OF_SUST_CON)
    {
        add(&mut h.num_sustain_all, iqty);
    }

    // count up bonus to stats
    // HACK only collect stat rings above +3
    for (m, s) in [
        (OBJ_MOD_STR, STAT_STR),
        (OBJ_MOD_INT, STAT_INT),
        (OBJ_MOD_WIS, STAT_WIS),
        (OBJ_MOD_DEX, STAT_DEX),
        (OBJ_MOD_CON, STAT_CON),
    ] {
        let modifier = i32::from(item.modifiers[m as usize]);
        if modifier != 0 && (u32::from(item.tval) != TV_RING || modifier > 3) {
            add(&mut h.home_stat_add[s as usize], modifier * iqty);
        }
    }

    // count up bonus to speed
    add(
        &mut h.num_speed,
        i32::from(item.modifiers[OBJ_MOD_SPEED as usize]) * iqty,
    );

    // count artifacts
    if item.art_idx != 0 {
        add(&mut h.num_artifact, iqty);
    }
}

/// Count supported equipment and return whether duplicate matching uses sval.
pub(crate) fn record_equipment(h: &mut HomeState, item: &BorgItem) -> Option<bool> {
    let (counter, check_sval) = match u32::from(item.tval) {
        TV_SOFT_ARMOR | TV_HARD_ARMOR => (&mut h.num_armor, false),
        TV_DRAG_ARMOR => (&mut h.num_armor, true),
        TV_CLOAK => (&mut h.num_cloaks, false),
        TV_SHIELD => (&mut h.num_shields, false),
        TV_HELM | TV_CROWN => (&mut h.num_hats, false),
        TV_GLOVES => (&mut h.num_gloves, false),
        TV_BOOTS => (&mut h.num_boots, false),
        TV_BOW => (&mut h.num_bow, false),
        TV_RING => (&mut h.num_rings, true),
        TV_AMULET => (&mut h.num_neck, true),
        _ => return None,
    };
    add(counter, i32::from(item.iqty));
    if u32::from(item.tval) == TV_GLOVES {
        add(&mut h.home_damage, i32::from(item.to_d) * 3);
    }
    Some(check_sval)
}

/// Value damage per turn with the donor's late-game enchantment floor.
pub(crate) fn weapon_damage(
    item: &BorgItem,
    blows: i16,
    level: impl FnOnce() -> i32,
    player_to_d: impl FnOnce() -> i32,
) -> i32 {
    let dice = i32::from(item.dd) * i32::from(item.ds);
    let to_d = if item.to_d > 8 || level() < 15 {
        i32::from(item.to_d)
    } else {
        8
    };
    i32::from(blows) * (dice + (player_to_d() + to_d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn properties_keep_donor_immunity_sustain_and_ring_bonus_rules() {
        let mut item = blank_item();
        item.tval = TV_RING as u8;
        item.iqty = 2;
        item.art_idx = 1;
        item.el_info[ELEM_FIRE as usize].res_level = 3;
        item.el_info[ELEM_COLD as usize].res_level = 2;
        item.el_info[ELEM_ACID as usize].res_level = 1;
        item.modifiers[OBJ_MOD_STR as usize] = 3;
        item.modifiers[OBJ_MOD_INT as usize] = 4;
        item.modifiers[OBJ_MOD_SPEED as usize] = -2;

        let mut home = HomeState::default();
        record_properties(&mut home, &item, |flag| {
            matches!(
                flag,
                OF_SUST_STR | OF_SUST_INT | OF_SUST_WIS | OF_SUST_DEX | OF_SUST_CON
            )
        });
        assert_eq!(
            (
                home.num_immune_fire,
                home.num_resist_fire,
                home.num_resist_acid
            ),
            (2, 2, 2)
        );
        assert_eq!(home.num_resist_cold, 0);
        assert_eq!(
            (
                home.num_sustain_str,
                home.num_sustain_int,
                home.num_sustain_all
            ),
            (10, 0, 2)
        );
        assert_eq!(home.home_stat_add[STAT_STR as usize], 0);
        assert_eq!(home.home_stat_add[STAT_INT as usize], 8);
        assert_eq!((home.num_speed, home.num_artifact), (-4, 2));
    }

    #[test]
    fn duplicate_matching_reserves_one_extra_ring_and_checks_selected_subtypes() {
        let mut ring = blank_item();
        ring.tval = TV_RING as u8;
        ring.sval = 4;
        ring.iqty = 2;
        ring.aware = true;
        let mut matching = ring;
        matching.iqty = 5;
        let mut other_subtype = ring;
        other_subtype.sval = 5;
        let mut unknown = ring;
        unknown.aware = false;
        let mut wrong_ego = ring;
        wrong_ego.ego_idx = 2;
        let mut empty = ring;
        empty.iqty = 0;
        let earlier = [matching, other_subtype, unknown, wrong_ego, empty];

        assert_eq!(duplicate_count(&[], &ring, true), 0);
        assert_eq!(duplicate_count(&earlier, &ring, true), 1);
        assert_eq!(duplicate_count(&earlier, &ring, false), 2);
    }

    #[test]
    fn gloves_and_weapons_keep_distinct_damage_formulas() {
        let mut item = blank_item();
        item.tval = TV_GLOVES as u8;
        item.iqty = 2;
        item.to_d = -2;
        let mut home = HomeState::default();
        assert_eq!(record_equipment(&mut home, &item), Some(false));
        assert_eq!((home.num_gloves, home.home_damage), (2, -6));

        item.tval = TV_SWORD as u8;
        item.dd = 2;
        item.ds = 4;
        assert_eq!(record_equipment(&mut home, &item), None);
        assert_eq!(weapon_damage(&item, 2, || 14, || 3), 18);
        assert_eq!(weapon_damage(&item, 2, || 15, || 3), 38);
        item.to_d = 9;
        assert_eq!(
            weapon_damage(&item, 2, || panic!("skip level read"), || 3),
            40
        );
    }
}
