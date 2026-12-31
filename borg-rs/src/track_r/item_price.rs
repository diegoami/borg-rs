//! Known and guessed store prices for Borg items.
//!
//! Patched donor: `angband/src/borg/borg-item-analyze.c`, lines 43 and 262.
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

use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_object_modifiers_h::*;
use crate::headers::list_stats_h::{OBJ_MOD_CON, OBJ_MOD_DEX, OBJ_MOD_INT, OBJ_MOD_STR, OBJ_MOD_WIS};
use crate::headers::list_tvals_h::*;
use crate::headers::obj_properties_h::OBJ_MOD_MAX;

/// `MAX_BLOWS` (angband/src/obj-power.h:68)
const MAX_BLOWS: i32 = 5;

pub(crate) struct KindPrice {
    pub(crate) cost: i32,
    pub(crate) dd: i32,
    pub(crate) ds: i32,
}

/// Determine the "base price" of a known item (`borg_object_value_known`,
/// adapted from `object_value_known()`): a guess at the value of an item
/// if it was sold to a store, with perfect "charisma" modifiers.
///
/// The `long` sums are done in `i64` and truncated to `int32_t` as in C;
/// the stat bonus test reads the positive `OBJ_MOD_*` modifiers
/// (better-borg-c milestone8 patch 0082).
pub(crate) fn known_value(
    item: &borg_item,
    kind: KindPrice,
    dog_ring: i32,
    artifact_cost: impl FnOnce(usize) -> i32,
    ego_cost: impl FnOnce(usize) -> i32,
) -> i32 {
    /* Worthless items */
    if kind.cost == 0 {
        return 0;
    }

    /* Extract the base value */
    let mut value: i32 = kind.cost;

    /* Use artifact base costs Cheat */
    if item.art_idx != 0 {
        let cost = artifact_cost(usize::from(item.art_idx));

        /* Worthless artifacts */
        if cost == 0 {
            return 0;
        }

        /* Use the artifact cost Cheat */
        value = cost;
    }

    /* Add in ego-item bonus cost Cheat */
    if item.ego_idx != 0 {
        let cost = ego_cost(usize::from(item.ego_idx));

        /* Worthless ego-items */
        if cost == 0 {
            return 0;
        }

        /* Reward the ego-item cost Cheat */
        value = value.wrapping_add(cost);
    }

    /* `value += x * nL` (computed as long, stored as int32_t) */
    let add_long = |value: i32, x: i64| (i64::from(value) + x) as i32;
    let m = |i: u32| i64::from(item.modifiers[i as usize]);

    /* Analyze pval bonus */
    match u32::from(item.tval) {
        /* Wands/Staffs */
        TV_WAND | TV_STAFF => {
            /* Pay extra for charges */
            value = value.wrapping_add((value / 20).wrapping_mul(i32::from(item.pval)));
        }

        /* Wearable items */
        TV_SHOT | TV_ARROW | TV_BOLT | TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM
        | TV_SWORD | TV_BOOTS | TV_GLOVES | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK
        | TV_SOFT_ARMOR | TV_HARD_ARMOR | TV_DRAG_ARMOR | TV_LIGHT | TV_AMULET | TV_RING => {
            /* Negative "pval" is always bad */
            if item.pval < 0 {
                return 0;
            }

            /* Give credit for stat bonuses (the stat modifiers themselves:
             * better-borg-c milestone8 patch 0082) */
            for stat in [OBJ_MOD_STR, OBJ_MOD_INT, OBJ_MOD_WIS, OBJ_MOD_DEX, OBJ_MOD_CON] {
                if m(stat) > 0 {
                    value = add_long(value, m(stat) * 200);
                }
            }

            /* Give credit for stealth and searching */
            value = add_long(value, m(OBJ_MOD_STEALTH) * 100);
            value = add_long(value, m(OBJ_MOD_SEARCH) * 100);

            /* Give credit for infra-vision and tunneling */
            value = add_long(value, m(OBJ_MOD_INFRA) * 50);
            value = add_long(value, m(OBJ_MOD_TUNNEL) * 50);

            /* Give credit for extra attacks */
            if m(OBJ_MOD_BLOWS) != 0 {
                if m(OBJ_MOD_BLOWS) > i64::from(MAX_BLOWS) {
                    value = add_long(value, i64::from(MAX_BLOWS) * 2000);
                } else {
                    value = add_long(value, m(OBJ_MOD_BLOWS) * 2000);
                }
            }
            value = add_long(value, m(OBJ_MOD_SHOTS) * 2000);

            /* Give credit for speed bonus */
            value = add_long(value, m(OBJ_MOD_SPEED) * 30000);

            /* Give credit for glowing bonus */
            value = add_long(value, m(OBJ_MOD_LIGHT) * 100);

            /* Give credit for might */
            value = add_long(value, m(OBJ_MOD_MIGHT) * 100);

            /* Give credit for moves */
            value = add_long(value, m(OBJ_MOD_MOVES) * 100);

            /* Give credit for damage reduction */
            value = add_long(value, m(OBJ_MOD_DAM_RED) * 200);
        }
        _ => {}
    }

    let (to_h, to_d, to_a) = (i32::from(item.to_h), i32::from(item.to_d), i32::from(item.to_a));
    let (dd, ds) = (i32::from(item.dd), i32::from(item.ds));

    /* Analyze the item */
    match u32::from(item.tval) {
        /* Rings/Amulets */
        TV_RING | TV_AMULET => {
            /* HACK special case (rings only, then fall through) */
            if u32::from(item.tval) == TV_RING && i32::from(item.sval) == dog_ring {
                return 0;
            }

            /* Negative bonuses are bad */
            if to_a < 0 {
                return 0;
            }
            if to_h < 0 {
                return 0;
            }
            if to_d < 0 {
                return 0;
            }

            /* Give credit for bonuses */
            value = add_long(value, i64::from(to_h + to_d + to_a) * 100);
        }

        /* Armor */
        TV_BOOTS | TV_GLOVES | TV_CLOAK | TV_CROWN | TV_HELM | TV_SHIELD | TV_SOFT_ARMOR
        | TV_HARD_ARMOR | TV_DRAG_ARMOR => {
            /* Negative armor bonus */
            if to_a < 0 {
                return 0;
            }

            /* Give credit for bonuses */
            /* ignore low to_hit on armor for now since the base armor is marked */
            /* and that should be built into the value */
            if to_h < 0 && to_h > -5 {
                value = add_long(value, i64::from(to_d + to_a) * 100);
            } else {
                value = add_long(value, i64::from(to_h + to_d + to_a) * 100);
            }
        }

        /* Bows/Weapons */
        TV_BOW | TV_DIGGING | TV_HAFTED | TV_SWORD | TV_POLEARM => {
            /* Negative hit/damage bonuses */
            if to_h + to_d < 0 {
                return 0;
            }

            /* Factor in the bonuses */
            value = add_long(value, i64::from(to_h + to_d + to_a) * 100);

            /* Factor in extra damage dice */
            if dd > kind.dd && ds == kind.ds {
                value = add_long(value, i64::from((dd - kind.dd).wrapping_mul(ds)) * 200);
            }
        }

        /* Ammo */
        TV_SHOT | TV_ARROW | TV_BOLT => {
            /* Negative hit/damage bonuses */
            if to_h + to_d < 0 {
                return 0;
            }

            /* Factor in the bonuses */
            value = add_long(value, i64::from(to_h + to_d) * 5);

            /* Factor in extra damage dice */
            if dd > kind.dd && ds == kind.ds {
                value = add_long(value, i64::from((dd - kind.dd).wrapping_mul(ds)) * 5);
            }
        }
        _ => {}
    }

    /* Return the value */
    value
}

/// Guess the value of un-id'd items (`borg_object_value_guess`).
pub(crate) fn guessed_value(item: &borg_item) -> i32 {
    let mut value: i32;

    /* Guess at value */
    match u32::from(item.tval) {
        TV_FOOD => value = 5,
        TV_POTION => value = 20,
        TV_SCROLL => value = 20,
        TV_STAFF => value = 70,
        TV_WAND => value = 50,
        TV_ROD => value = 90,
        TV_RING | TV_AMULET => {
            value = 45;

            /* Negative bonuses are bad */
            if item.to_a < 0 {
                value = 0;
            }
            if item.to_h < 0 {
                value = 0;
            }
            if item.to_d < 0 {
                value = 0;
            }

            let mut i = 0;
            while i < OBJ_MOD_MAX as usize && value != 0 {
                if item.modifiers[i] < 0 {
                    value = 0;
                }
                i += 1;
            }
        }
        _ => {
            value = 20;

            /* Negative bonuses are bad */
            if item.to_a < 0 {
                value = 0;
            }
            if item.to_h < 0 {
                value = 0;
            }
            if item.to_d < 0 {
                value = 0;
            }
        }
    }

    value
}

/// Select the donor price source before applying the curse exception.
pub(crate) fn analyzed_value(
    item: &borg_item,
    known: impl FnOnce() -> i32,
    aware_kind_cost: impl FnOnce() -> i32,
) -> i32 {
    let price = if item.ident {
        known()
    } else if item.aware {
        aware_kind_cost()
    } else {
        guessed_value(item)
    };

    if item.cursed && !item.one_ring { 0 } else { price }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn price(item: &borg_item, cost: i32) -> i32 {
        known_value(
            item, KindPrice { cost, dd: 1, ds: 6 }, 7,
            |_| panic!("no artifact"), |_| panic!("no ego item"),
        )
    }

    #[test]
    fn known_price_reads_artifact_and_ego_costs_in_donor_order() {
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_FOOD as u8;
        item.art_idx = 3;
        item.ego_idx = 5;
        let reads = RefCell::new(Vec::new());
        let known = |kind_cost, artifact_cost, ego_cost| {
            reads.borrow_mut().clear();
            known_value(
                &item, KindPrice { cost: kind_cost, dd: 1, ds: 6 }, 7,
                |id| { reads.borrow_mut().push(("artifact", id)); artifact_cost },
                |id| { reads.borrow_mut().push(("ego", id)); ego_cost },
            )
        };
        assert_eq!(known(0, 40, 50), 0);
        assert!(reads.borrow().is_empty());
        assert_eq!(known(10, 0, 50), 0);
        assert_eq!(*reads.borrow(), [("artifact", 3)]);
        assert_eq!(known(10, 40, 0), 0);
        assert_eq!(*reads.borrow(), [("artifact", 3), ("ego", 5)]);
        assert_eq!(known(10, 40, 50), 90);
        assert_eq!(known(10, i32::MAX, 1), i32::MIN);
    }

    #[test]
    fn known_price_preserves_dice_charge_and_modifier_arithmetic() {
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_WAND as u8;
        item.pval = 3;
        assert_eq!(price(&item, 99), 111);

        item.tval = TV_SWORD as u8;
        item.dd = 2;
        item.ds = 6;
        item.to_h = -1;
        item.to_d = 2;
        item.modifiers[OBJ_MOD_STR as usize] = 2;
        item.modifiers[OBJ_MOD_DEX as usize] = -1;
        item.modifiers[OBJ_MOD_BLOWS as usize] = 6;
        assert_eq!(price(&item, 100), 11_800);
        item.ds = 7;
        assert_eq!(price(&item, 100), 10_600);
        item.to_d = 0;
        assert_eq!(price(&item, 100), 0);

        item = crate::borg_item::blank_item();
        item.tval = TV_ARROW as u8;
        item.dd = 2;
        item.ds = 6;
        item.to_d = 2;
        assert_eq!(price(&item, 100), 140);
    }

    #[test]
    fn known_price_keeps_jewellery_and_armour_exceptions() {
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_RING as u8;
        item.sval = 7;
        assert_eq!(price(&item, 100), 0);
        item.tval = TV_AMULET as u8;
        assert_eq!(price(&item, 100), 100);
        item.pval = -1;
        assert_eq!(price(&item, 100), 0);

        item = crate::borg_item::blank_item();
        item.tval = TV_HARD_ARMOR as u8;
        item.to_d = 6;
        item.to_h = -4;
        assert_eq!(price(&item, 100), 700);
        item.to_h = -5;
        assert_eq!(price(&item, 100), 200);
        item.to_a = -1;
        assert_eq!(price(&item, 100), 0);
    }

    #[test]
    fn analyzed_price_uses_identification_before_awareness_and_reads_before_cursing() {
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_FOOD as u8;
        let unused = || panic!("unexpected price lookup");
        assert_eq!(analyzed_value(&item, unused, unused), 5);
        item.aware = true;
        assert_eq!(analyzed_value(&item, unused, || 60), 60);
        item.ident = true;
        assert_eq!(analyzed_value(&item, || 70, unused), 70);

        item.cursed = true;
        let known_called = std::cell::Cell::new(false);
        assert_eq!(analyzed_value(&item, || { known_called.set(true); 70 }, unused), 0);
        assert!(known_called.get());
        item.one_ring = true;
        assert_eq!(analyzed_value(&item, || 70, unused), 70);
    }

    #[test]
    fn guessed_prices_cover_the_donor_table() {
        let mut item = crate::borg_item::blank_item();
        for (tval, value) in [
            (TV_FOOD, 5), (TV_POTION, 20), (TV_SCROLL, 20), (TV_STAFF, 70),
            (TV_WAND, 50), (TV_ROD, 90), (TV_RING, 45), (TV_AMULET, 45), (TV_SWORD, 20),
        ] {
            item.tval = tval as u8;
            assert_eq!(guessed_value(&item), value, "tval {tval}");
        }

        // Only jewellery checks modifiers, and the final slot is included.
        item.modifiers[OBJ_MOD_MAX as usize - 1] = -1;
        assert_eq!(guessed_value(&item), 20);
        for tval in [TV_RING, TV_AMULET] {
            item.tval = tval as u8;
            assert_eq!(guessed_value(&item), 0);
        }

        item.tval = TV_SWORD as u8;
        item.to_d = -1;
        assert_eq!(guessed_value(&item), 0);
    }
}
