//! Activation identification for observed Borg items.
//!
//! Patched-v16 donor: `angband/src/borg/borg-item-analyze.c`, lines 513–555.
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

use crate::borg_item::BorgItem;
use crate::borg_item_activation::ActivationIds;
use crate::borg_item_val::ItemValState;
use crate::headers::list_tvals_h::{TV_DRAG_ARMOR, TV_RING};

/// Record an observed activation or recover an effect's activation index
/// from the kind of ring or dragon armour.
pub(crate) fn record_activation(
    item: &mut BorgItem,
    observed: Option<i32>,
    activations: &ActivationIds,
    subtypes: &ItemValState,
) {
    if let Some(index) = observed {
        // The donor assumes The One Ring is the only artifact with BIZARRE.
        item.one_ring |= index == activations.bizarre;
        item.activ_idx = index;
        return;
    }

    let rings = [
        (subtypes.sv_ring_flames, activations.ring_flames),
        (subtypes.sv_ring_acid, activations.ring_acid),
        (subtypes.sv_ring_ice, activations.ring_ice),
        (subtypes.sv_ring_lightning, activations.ring_lightning),
    ];
    // The donor has no activation indices for white or black dragon armour.
    let dragon_armour = [
        (subtypes.sv_dragon_blue, activations.dragon_blue),
        (subtypes.sv_dragon_red, activations.dragon_red),
        (subtypes.sv_dragon_green, activations.dragon_green),
        (subtypes.sv_dragon_multihued, activations.dragon_multihued),
        (subtypes.sv_dragon_shining, activations.dragon_shining),
        (subtypes.sv_dragon_law, activations.dragon_law),
        (subtypes.sv_dragon_gold, activations.dragon_gold),
        (subtypes.sv_dragon_chaos, activations.dragon_chaos),
        (subtypes.sv_dragon_balance, activations.dragon_balance),
        (subtypes.sv_dragon_power, activations.dragon_power),
    ];
    let candidates: &[(i32, i32)] = match u32::from(item.tval) {
        TV_RING => &rings,
        TV_DRAG_ARMOR => &dragon_armour,
        _ => return,
    };
    // Each donor condition runs in order, so the last matching subtype wins.
    if let Some(&(_, index)) = candidates
        .iter()
        .rfind(|&&(sval, _)| sval == i32::from(item.sval))
    {
        item.activ_idx = index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn explicit_activation_precedes_kind_fallback_and_identifies_the_one_ring() {
        let act = ActivationIds {
            bizarre: 77,
            ring_flames: 91,
            ..Default::default()
        };
        let iv = ItemValState {
            sv_ring_flames: 8,
            ..Default::default()
        };
        let mut item = blank_item();
        item.tval = TV_RING as u8;
        item.sval = 8;
        record_activation(&mut item, Some(99), &act, &iv);
        assert_eq!(item.activ_idx, 99);
        assert!(!item.one_ring);
        record_activation(&mut item, Some(77), &act, &iv);
        assert_eq!(item.activ_idx, 77);
        assert!(item.one_ring);
    }

    #[test]
    fn fallback_maps_each_ring_and_dragon_armour_subtype() {
        let act = ActivationIds {
            ring_flames: 14,
            ring_acid: 13,
            ring_ice: 12,
            ring_lightning: 11,
            dragon_blue: 25,
            dragon_red: 26,
            dragon_green: 27,
            dragon_multihued: 28,
            dragon_shining: 29,
            dragon_law: 30,
            dragon_gold: 31,
            dragon_chaos: 32,
            dragon_balance: 33,
            dragon_power: 34,
            ..Default::default()
        };
        let iv = ItemValState {
            sv_ring_flames: 1,
            sv_ring_acid: 2,
            sv_ring_ice: 3,
            sv_ring_lightning: 4,
            sv_dragon_blue: 5,
            sv_dragon_red: 6,
            sv_dragon_green: 7,
            sv_dragon_multihued: 8,
            sv_dragon_shining: 9,
            sv_dragon_law: 10,
            sv_dragon_gold: 11,
            sv_dragon_chaos: 12,
            sv_dragon_balance: 13,
            sv_dragon_power: 14,
            ..Default::default()
        };
        for (tval, first_sval, expected) in [
            (TV_RING, 1, &[14, 13, 12, 11][..]),
            (
                TV_DRAG_ARMOR,
                5,
                &[25, 26, 27, 28, 29, 30, 31, 32, 33, 34][..],
            ),
        ] {
            for (offset, &index) in expected.iter().enumerate() {
                let mut item = blank_item();
                item.tval = tval as u8;
                item.sval = first_sval + offset as u8;
                record_activation(&mut item, None, &act, &iv);
                assert_eq!(item.activ_idx, index);
                assert!(!item.one_ring);
            }
        }
    }

    #[test]
    fn fallback_keeps_existing_activation_unless_a_matching_subtype_is_found() {
        let act = ActivationIds {
            ring_flames: 91,
            ring_lightning: 92,
            ..Default::default()
        };
        let iv = ItemValState {
            sv_ring_flames: 8,
            sv_ring_lightning: 8,
            ..Default::default()
        };
        let mut item = blank_item();
        item.tval = TV_RING as u8;
        item.sval = 7;
        item.activ_idx = 55;
        record_activation(&mut item, None, &act, &iv);
        assert_eq!(item.activ_idx, 55);

        item.sval = 8;
        record_activation(&mut item, None, &act, &iv);
        assert_eq!(item.activ_idx, 92);
        item.tval = crate::headers::list_tvals_h::TV_AMULET as u8;
        item.activ_idx = 55;
        record_activation(&mut item, None, &act, &iv);
        assert_eq!(item.activ_idx, 55);
    }
}
