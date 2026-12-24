//! Inventory counters for scrolls.
//! The corresponding scroll rules are in `angband/src/borg/borg-trait.c:2414-2447`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_AENCH_ARM, BI_AENCH_SARM, BI_AENCH_SWEP, BI_AENCH_TOD, BI_AENCH_TOH, BI_AGLYPH, BI_AID,
    BI_AMASSBAN, BI_APFE, BI_APHASE, BI_ARECHARGE, BI_ATELEPORT, BI_ATELEPORTLVL, BI_RECALL,
};
use crate::borg_item_val::ItemValState;

pub(super) fn observe(
    sval: i32,
    quantity: i32,
    kinds: &ItemValState,
    remove_hunger: &mut i32,
    mut write: impl FnMut(Write),
) {
    // The first matching subtype wins when the lookup IDs overlap.
    let counter = match sval {
        s if s == kinds.sv_scroll_identify => BI_AID,
        s if s == kinds.sv_scroll_satisfy_hunger => {
            *remove_hunger += quantity;
            return;
        }
        s if s == kinds.sv_scroll_recharging => BI_ARECHARGE,
        s if s == kinds.sv_scroll_phase_door => BI_APHASE,
        s if s == kinds.sv_scroll_teleport => BI_ATELEPORT,
        s if s == kinds.sv_scroll_word_of_recall => BI_RECALL,
        s if s == kinds.sv_scroll_enchant_armor => BI_AENCH_ARM,
        s if s == kinds.sv_scroll_star_enchant_armor => BI_AENCH_SARM,
        s if s == kinds.sv_scroll_enchant_weapon_to_hit => BI_AENCH_TOH,
        s if s == kinds.sv_scroll_enchant_weapon_to_dam => BI_AENCH_TOD,
        s if s == kinds.sv_scroll_star_enchant_weapon => BI_AENCH_SWEP,
        s if s == kinds.sv_scroll_protection_from_evil => BI_APFE,
        s if s == kinds.sv_scroll_rune_of_protection => BI_AGLYPH,
        s if s == kinds.sv_scroll_teleport_level => {
            write(Write::Add(BI_ATELEPORTLVL, quantity));
            // Each stack contributes one to general teleport availability.
            write(Write::Add(BI_ATELEPORT, 1));
            return;
        }
        s if s == kinds.sv_scroll_mass_banishment => BI_AMASSBAN,
        _ => return,
    };
    write(Write::Add(counter, quantity));
}

#[cfg(test)]
mod tests {
    use super::*;

    // Previous inline Rust scroll scan at 97862108, with trait writes traced.
    fn donor(
        sval: i32,
        iqty: i32,
        v: &ItemValState,
        remove_hunger: &mut i32,
        mut write: impl FnMut(Write),
    ) {
        if sval == v.sv_scroll_identify {
            write(Write::Add(BI_AID, iqty));
        } else if sval == v.sv_scroll_satisfy_hunger {
            *remove_hunger += iqty;
        } else if sval == v.sv_scroll_recharging {
            write(Write::Add(BI_ARECHARGE, iqty));
        } else if sval == v.sv_scroll_phase_door {
            write(Write::Add(BI_APHASE, iqty));
        } else if sval == v.sv_scroll_teleport {
            write(Write::Add(BI_ATELEPORT, iqty));
        } else if sval == v.sv_scroll_word_of_recall {
            write(Write::Add(BI_RECALL, iqty));
        } else if sval == v.sv_scroll_enchant_armor {
            write(Write::Add(BI_AENCH_ARM, iqty));
        } else if sval == v.sv_scroll_star_enchant_armor {
            write(Write::Add(BI_AENCH_SARM, iqty));
        } else if sval == v.sv_scroll_enchant_weapon_to_hit {
            write(Write::Add(BI_AENCH_TOH, iqty));
        } else if sval == v.sv_scroll_enchant_weapon_to_dam {
            write(Write::Add(BI_AENCH_TOD, iqty));
        } else if sval == v.sv_scroll_star_enchant_weapon {
            write(Write::Add(BI_AENCH_SWEP, iqty));
        } else if sval == v.sv_scroll_protection_from_evil {
            write(Write::Add(BI_APFE, iqty));
        } else if sval == v.sv_scroll_rune_of_protection {
            write(Write::Add(BI_AGLYPH, iqty));
        } else if sval == v.sv_scroll_teleport_level {
            write(Write::Add(BI_ATELEPORTLVL, iqty));
            write(Write::Add(BI_ATELEPORT, 1));
        } else if sval == v.sv_scroll_mass_banishment {
            write(Write::Add(BI_AMASSBAN, iqty));
        }
    }

    fn trace(sval: i32, quantity: i32, kinds: &ItemValState, original: bool) -> (i32, Vec<Write>) {
        let mut remove_hunger = 3;
        let mut writes = Vec::new();
        if original {
            donor(sval, quantity, kinds, &mut remove_hunger, |write| {
                writes.push(write)
            });
        } else {
            crate::track_r::inventory_scrolls(sval, quantity, kinds, &mut remove_hunger, |write| {
                writes.push(write)
            });
        }
        (remove_hunger, writes)
    }

    #[test]
    fn scroll_scan_counts_hunger_separately_and_teleport_once_per_stack() {
        let kinds = ItemValState {
            sv_scroll_identify: 1,
            sv_scroll_satisfy_hunger: 2,
            sv_scroll_teleport_level: 5,
            sv_scroll_mass_banishment: 5,
            ..ItemValState::default()
        };
        assert_eq!(trace(2, 7, &kinds, false), (10, vec![]));
        assert_eq!(
            trace(5, 7, &kinds, false),
            (
                3,
                vec![Write::Add(BI_ATELEPORTLVL, 7), Write::Add(BI_ATELEPORT, 1)]
            ),
        );
    }

    #[test]
    fn scroll_scan_matches_inline_donor_for_all_subtypes() {
        let kinds = ItemValState {
            sv_scroll_identify: 1,
            sv_scroll_satisfy_hunger: 2,
            sv_scroll_recharging: 3,
            sv_scroll_phase_door: 4,
            sv_scroll_teleport: 5,
            sv_scroll_word_of_recall: 6,
            sv_scroll_enchant_armor: 7,
            sv_scroll_star_enchant_armor: 8,
            sv_scroll_enchant_weapon_to_hit: 9,
            sv_scroll_enchant_weapon_to_dam: 10,
            sv_scroll_star_enchant_weapon: 11,
            sv_scroll_protection_from_evil: 12,
            sv_scroll_rune_of_protection: 13,
            sv_scroll_teleport_level: 14,
            sv_scroll_mass_banishment: 15,
            ..ItemValState::default()
        };
        let overlapping = ItemValState {
            sv_scroll_satisfy_hunger: kinds.sv_scroll_identify,
            sv_scroll_teleport_level: kinds.sv_scroll_teleport,
            sv_scroll_mass_banishment: kinds.sv_scroll_rune_of_protection,
            ..kinds
        };
        for kinds in [&kinds, &overlapping, &ItemValState::default()] {
            for sval in 0..=u8::MAX {
                for quantity in [0, 1, 7, 255] {
                    assert_eq!(
                        trace(i32::from(sval), quantity, kinds, false),
                        trace(i32::from(sval), quantity, kinds, true),
                        "sval={sval} quantity={quantity}",
                    );
                }
            }
        }
    }
}
