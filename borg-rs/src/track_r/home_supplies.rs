//! Home counter resets and supply counts.
//!
//! Patched-v16 donor: `angband/src/borg/borg-home-notice.c`, lines 146–278, 558–576, and 641–790.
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

use super::home_equipment::add;
use crate::borg_headers::borg_trait_h::{BI_AMMO_TVAL, BI_CLEVEL};
use crate::borg_home_notice::HomeState;
use crate::borg_item::BorgItem;
use crate::borg_item_val::ItemValState;
use crate::headers::list_stats_h::*;
use crate::headers::list_tvals_h::*;

/// Reset the home counters for a full, hypothetical, or empty scan.
pub(crate) fn clear_counts(h: &mut HomeState, in_item: bool, no_items: bool) {
    // *** Reset counters ***

    // Reset basic
    h.num_food = 0;
    h.num_fuel = 0;
    h.num_mold = 0;
    h.num_ident = 0;
    h.num_recall = 0;
    h.num_phase = 0;
    h.num_escape = 0;
    h.num_tele_staves = 0;
    h.num_teleport = 0;
    h.num_teleport_level = 0;
    h.num_recharge = 0;

    h.num_artifact = 0;
    h.num_ego = 0;

    h.num_invisible = 0;
    h.num_pfe = 0;
    h.num_glyph = 0;
    h.num_genocide = 0;
    h.num_mass_genocide = 0;
    h.num_berserk = 0;
    h.num_pot_rheat = 0;
    h.num_pot_rcold = 0;
    h.num_speed = 0;

    h.num_slow_digest = 0;
    h.num_regenerate = 0;
    h.num_telepathy = 0;
    h.num_see_inv = 0;
    h.num_ffall = 0;
    h.num_free_act = 0;
    h.num_hold_life = 0;
    h.num_immune_acid = 0;
    h.num_immune_elec = 0;
    h.num_immune_fire = 0;
    h.num_immune_cold = 0;
    h.num_resist_acid = 0;
    h.num_resist_elec = 0;
    h.num_resist_fire = 0;
    h.num_resist_cold = 0;
    h.num_resist_pois = 0;
    h.num_resist_conf = 0;
    h.num_resist_sound = 0;
    h.num_resist_LIGHT = 0;
    h.num_resist_dark = 0;
    h.num_resist_chaos = 0;
    h.num_resist_disen = 0;
    h.num_resist_shard = 0;
    h.num_resist_nexus = 0;
    h.num_resist_blind = 0;
    h.num_resist_neth = 0;
    h.num_sustain_str = 0;
    h.num_sustain_int = 0;
    h.num_sustain_wis = 0;
    h.num_sustain_dex = 0;
    h.num_sustain_con = 0;
    h.num_sustain_all = 0;

    h.home_stat_add[STAT_STR as usize] = 0;
    h.home_stat_add[STAT_INT as usize] = 0;
    h.home_stat_add[STAT_WIS as usize] = 0;
    h.home_stat_add[STAT_DEX as usize] = 0;
    h.home_stat_add[STAT_CON as usize] = 0;

    h.num_weapons = 0;

    h.num_bow = 0;
    h.num_rings = 0;
    h.num_neck = 0;
    h.num_armor = 0;
    h.num_cloaks = 0;
    h.num_shields = 0;
    h.num_hats = 0;
    h.num_gloves = 0;
    h.num_boots = 0;
    h.num_LIGHT = 0;
    h.num_speed = 0;
    h.num_edged_weapon = 0;
    h.num_bad_gloves = 0;

    // Reset healing
    h.num_cure_critical = 0;
    h.num_cure_serious = 0;
    h.num_fix_exp = 0;
    h.num_mana = 0;
    h.num_heal = 0;
    h.num_ezheal = 0;
    h.num_life = 0;
    if !in_item && !no_items {
        h.num_ezheal_true = 0;
        h.num_heal_true = 0;
        h.num_life_true = 0;
    }

    // Reset missiles
    h.num_missile = 0;

    // Reset books
    h.num_book = [0; 9];

    // Reset various
    h.num_fix_stat[STAT_STR as usize] = 0;
    h.num_fix_stat[STAT_INT as usize] = 0;
    h.num_fix_stat[STAT_WIS as usize] = 0;
    h.num_fix_stat[STAT_DEX as usize] = 0;
    h.num_fix_stat[STAT_CON as usize] = 0;

    // Reset enchantment
    h.num_enchant_to_a = 0;
    h.num_enchant_to_d = 0;
    h.num_enchant_to_h = 0;

    h.home_slot_free = 0;
    h.home_damage = 0;
    h.home_un_id = 0;

    h.num_duplicate_items = 0;
}

/// Count fuel for the worn light and artifacts in the light category.
pub(crate) fn record_light(h: &mut HomeState, item: &BorgItem, v: &ItemValState, worn_sval: i32) {
    let iqty = i32::from(item.iqty);
    if u32::from(item.tval) == TV_FLASK {
        if worn_sval == v.sv_light_lantern {
            add(&mut h.num_fuel, iqty);
        }
    } else {
        if worn_sval == v.sv_light_torch {
            add(&mut h.num_fuel, iqty);
        }
        if item.art_idx != 0 {
            add(&mut h.num_LIGHT, iqty);
        }
    }
}

/// Count books the player can browse, excluding dungeon books.
pub(crate) fn record_book(
    h: &mut HomeState,
    item: &BorgItem,
    can_browse: impl FnOnce() -> bool,
    dungeon_book: impl FnOnce() -> bool,
) {
    if can_browse() && !dungeon_book() {
        add(
            &mut h.num_book[usize::from(item.sval)],
            i32::from(item.iqty),
        );
    }
}

/// Count stock of a supported supply type. Other types reach the equipment rules.
pub(crate) fn record_stock(
    h: &mut HomeState,
    item: &BorgItem,
    v: &ItemValState,
    real_stock: bool,
    trait_value: impl FnOnce(u32) -> i32,
) -> bool {
    let iqty = i32::from(item.iqty);
    match u32::from(item.tval) {
        // Food
        TV_FOOD => {
            let sval = i32::from(item.sval);
            if sval == v.sv_food_ration {
                add(&mut h.num_food, iqty);
            } else if sval == v.sv_food_slime_mold {
                add(&mut h.num_mold, iqty);
            } else if sval == v.sv_mush_purging {
                add(&mut h.num_fix_stat[STAT_CON as usize], iqty);
                add(&mut h.num_fix_stat[STAT_STR as usize], iqty);
            } else if sval == v.sv_mush_restoring {
                add(&mut h.num_fix_stat[STAT_STR as usize], iqty);
                add(&mut h.num_fix_stat[STAT_INT as usize], iqty);
                add(&mut h.num_fix_stat[STAT_WIS as usize], iqty);
                add(&mut h.num_fix_stat[STAT_DEX as usize], iqty);
                add(&mut h.num_fix_stat[STAT_CON as usize], iqty);
            }
        }

        // Potions
        TV_POTION => {
            let sval = i32::from(item.sval);

            // Analyze
            if sval == v.sv_potion_cure_critical {
                add(&mut h.num_cure_critical, iqty);
            } else if sval == v.sv_potion_cure_serious {
                add(&mut h.num_cure_serious, iqty);
            } else if sval == v.sv_potion_resist_heat {
                add(&mut h.num_pot_rheat, iqty);
            } else if sval == v.sv_potion_resist_cold {
                add(&mut h.num_pot_rcold, iqty);
            } else if sval == v.sv_potion_restore_life {
                add(&mut h.num_fix_exp, iqty);
            } else if sval == v.sv_potion_restore_mana {
                add(&mut h.num_mana, iqty);
            } else if sval == v.sv_potion_healing {
                add(&mut h.num_heal, iqty);
                if real_stock {
                    add(&mut h.num_heal_true, iqty);
                }
            } else if sval == v.sv_potion_star_healing {
                add(&mut h.num_ezheal, iqty);
                if real_stock {
                    add(&mut h.num_ezheal_true, iqty);
                }
            } else if sval == v.sv_potion_life {
                add(&mut h.num_life, iqty);
                if real_stock {
                    add(&mut h.num_life_true, iqty);
                }
            } else if sval == v.sv_potion_berserk {
                add(&mut h.num_berserk, iqty);
            } else if sval == v.sv_potion_speed {
                add(&mut h.num_speed, iqty);
            }
        }

        // Scrolls
        TV_SCROLL => {
            let sval = i32::from(item.sval);

            // Analyze the scroll
            if sval == v.sv_scroll_identify {
                add(&mut h.num_ident, iqty);
            } else if sval == v.sv_scroll_phase_door {
                add(&mut h.num_phase, iqty);
            } else if sval == v.sv_scroll_teleport {
                add(&mut h.num_teleport, iqty);
            } else if sval == v.sv_scroll_word_of_recall {
                add(&mut h.num_recall, iqty);
            } else if sval == v.sv_scroll_enchant_armor {
                add(&mut h.num_enchant_to_a, iqty);
            } else if sval == v.sv_scroll_enchant_weapon_to_hit {
                add(&mut h.num_enchant_to_h, iqty);
            } else if sval == v.sv_scroll_enchant_weapon_to_dam {
                add(&mut h.num_enchant_to_d, iqty);
            } else if sval == v.sv_scroll_protection_from_evil {
                add(&mut h.num_pfe, iqty);
            } else if sval == v.sv_scroll_rune_of_protection {
                add(&mut h.num_glyph, iqty);
            } else if sval == v.sv_scroll_teleport_level {
                add(&mut h.num_teleport_level, iqty);
            } else if sval == v.sv_scroll_recharging {
                add(&mut h.num_recharge, iqty);
            } else if sval == v.sv_scroll_banishment {
                add(&mut h.num_genocide, iqty);
            } else if sval == v.sv_scroll_mass_banishment {
                add(&mut h.num_mass_genocide, iqty);
            }
        }

        // Rods
        TV_ROD => {
            // Analyze
            if i32::from(item.sval) == v.sv_rod_recall {
                add(&mut h.num_recall, iqty * 100);
            }
        }

        // Staffs
        TV_STAFF => {
            // only collect staves with more than 3 charges at high level
            let skip = item.pval <= 3 && trait_value(BI_CLEVEL) > 30;

            // Analyze
            if !skip && i32::from(item.sval) == v.sv_staff_teleportation {
                add(&mut h.num_escape, i32::from(item.pval) * iqty);
                add(&mut h.num_tele_staves, 1);
            }
        }

        // Missiles
        // Ignore invalid missiles
        // !FIX !TODO: be willing to switch to a better weapon.
        // Ignore worthless missiles
        TV_SHOT | TV_ARROW | TV_BOLT => {
            if i32::from(item.tval) == trait_value(BI_AMMO_TVAL) && item.value > 0 {
                add(&mut h.num_missile, iqty);
            }
        }

        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn supplies_keep_staff_charge_threshold_and_trait_read_order() {
        let v = ItemValState {
            sv_staff_teleportation: 8,
            ..Default::default()
        };
        let mut h = HomeState::default();
        let mut staff = blank_item();
        staff.tval = TV_STAFF as u8;
        staff.sval = 8;
        staff.iqty = 2;
        staff.pval = 3;

        assert!(record_stock(&mut h, &staff, &v, true, |id| {
            assert_eq!(id, BI_CLEVEL);
            31
        }));
        assert_eq!((h.num_escape, h.num_tele_staves), (0, 0));
        assert!(record_stock(&mut h, &staff, &v, true, |_| 30));
        assert_eq!((h.num_escape, h.num_tele_staves), (6, 1));
        staff.pval = 4;
        assert!(record_stock(&mut h, &staff, &v, true, |_| panic!(
            "skip level read"
        )));
        assert_eq!((h.num_escape, h.num_tele_staves), (14, 2));
    }

    #[test]
    fn books_only_read_dungeon_flag_when_browsable() {
        let mut h = HomeState::default();
        let mut book = blank_item();
        book.iqty = 2;
        book.sval = 3;
        record_book(&mut h, &book, || false, || panic!("skip kind flag read"));
        record_book(&mut h, &book, || true, || true);
        assert_eq!(h.num_book, [0; 9]);
        record_book(&mut h, &book, || true, || false);
        assert_eq!(h.num_book[3], 2);
    }
}
