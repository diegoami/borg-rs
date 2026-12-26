//! Port of `borg-store-sell.c`: think about what you want to sell as well
//! as store at home.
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
//! The "what if" evaluations change `st.items.items` and the home wares in
//! place, call `borg_notice` / `borg_power` / `borg_notice_home` /
//! `borg_power_home`, and restore exactly what C restores, in C's order
//! (struct copies: a copied item's `note` keeps pointing into the
//! original's `desc`, as with `memcpy`).

use crate::borg_buy_strategy::{reserve410_unmet, retain_reserve410_item};
use crate::borg_home_notice::borg_notice_home;
use crate::borg_home_power::borg_power_home;
use crate::borg_inventory::borg_item_worth_id;
use crate::borg_io::{borg_keypress, borg_note_bytes, ESCAPE};
use crate::borg_item::inven_wield;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_power::borg_power;
use crate::borg_store::{observe_trade_command, queue_trade_keys, trade_preferred, BORG_HOME};
use crate::engine;
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_WORSHIPS_GOLD};
use crate::borg_headers::borg_item_h::{borg_item, BORG_CURSE_MAX};
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_AMMO_TVAL, BI_CLASS, BI_CLEVEL, BI_GOLD, BI_MAXCLEVEL, BI_MAXDEPTH,
    BI_MAXSP, BI_QUIVER_SLOTS,
};
use crate::headers::list_options_h::{OPT_birth_no_selling, OPT_birth_randarts};
use crate::headers::list_tvals_h::*;
use crate::headers::obj_properties_h::OBJ_MOD_MAX;
use crate::headers::object_h::{ELEM_MAX, EL_INFO_HATES, EL_INFO_IGNORE};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::effects::Effect;
use crate::track_r::sell_count::{SaleSupply, SellCountCheck, SellGreed};
use crate::track_r::town::{TradeMenu, TradePreference, TradeQuantity, TradeTrial};

/// `CLASS_WARRIOR` (borg-trait.h).
const CLASS_WARRIOR: i32 = 0;

/// `sizeof(z_info->store_inven_max * sizeof(uint8_t))`: the size of a
/// `size_t`, which is all the two `memset`s clear (C bug 33).
const MEMSET_SIZE: usize = 8;

/// borg-store-sell.c globals.
pub struct StoreSellState {
    /// `sold_item_tval`
    pub sold_item_tval: [i32; 10],
    /// `sold_item_sval`
    pub sold_item_sval: [i32; 10],
    /// `sold_item_pval`
    pub sold_item_pval: [i32; 10],
    /// `sold_item_store`
    pub sold_item_store: [i32; 10],
    /// `sold_item_num`: the number of entries in use, newest included
    /// (better-borg-c milestone9 patch 0094)
    pub sold_item_num: i32,
    /// `sold_item_nxt`
    pub sold_item_nxt: i32,
    /// `test_item`: `z_info->store_inven_max` entries (empty = NULL).
    pub test_item: Vec<u8>,
    /// `best_item`: `z_info->store_inven_max` entries (empty = NULL).
    pub best_item: Vec<u8>,
}

/// `(sold_item_tval[p], sold_item_sval[p], sold_item_store[p])`; panics
/// past the 10 entries.
pub fn sold_item(st: &BorgState, p: usize) -> (i32, i32, i32) {
    let s = &st.store_sell;
    (s.sold_item_tval[p], s.sold_item_sval[p], s.sold_item_store[p])
}

impl Default for StoreSellState {
    fn default() -> Self {
        StoreSellState {
            sold_item_tval: [0; 10],
            sold_item_sval: [0; 10],
            sold_item_pval: [0; 10],
            sold_item_store: [0; 10],
            sold_item_num: -1,
            sold_item_nxt: 0,
            test_item: Vec::new(),
            best_item: Vec::new(),
        }
    }
}

/// `z_info->store_inven_max`
fn store_inven_max() -> i32 {
    i32::from(engine::z_info().store_inven_max)
}

/// `z_info->pack_size`
fn pack_size() -> i32 {
    i32::from(engine::z_info().pack_size)
}

/// `INVEN_TOTAL`
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    pack_size() - st.borg.tr(BI_QUIVER_SLOTS)
}

/// `OPT(player, birth_randarts)`
fn randarts() -> bool {
    engine::player_opt(OPT_birth_randarts)
}

/// `item->tval == TV_STAFF || item->tval == TV_WAND`
fn is_charged(item: &borg_item) -> bool {
    let tval = u32::from(item.tval);
    tval == TV_STAFF || tval == TV_WAND
}

/// `MIN(item->value, 30000)` (as `long`, stored in an `int32_t`).
fn capped_value(item: &borg_item) -> i32 {
    if item.value < 30000 {
        item.value
    } else {
        30000
    }
}

/// `borg_items[i]` (a mutable reference into the pack).
fn pack_item(st: &mut BorgState, i: i32) -> &mut borg_item {
    &mut st.items.items[i as usize]
}

/// `borg_shops[BORG_HOME].ware[n]` (a mutable reference).
fn home_ware(st: &mut BorgState, n: i32) -> &mut borg_item {
    &mut st.store.shops[BORG_HOME].ware[n as usize]
}

/// `weapon_swap && i == weapon_swap - 1` or the same for `armour_swap`:
/// slot `i` holds a swap item.
fn is_swap(st: &mut BorgState, i: i32) -> bool {
    let weapon_swap = st.trait_swap.weapon_swap;
    if weapon_swap != 0 && i == weapon_swap - 1 {
        return true;
    }
    let armour_swap = st.trait_swap.armour_swap;
    armour_swap != 0 && i == armour_swap - 1
}

/// Determine if an item can "absorb" a second item
///
/// See "object_absorb()" for the actual "absorption" code.
///
/// If permitted, we allow wands/staffs (if they are known to have equal
/// charges) and rods (if fully charged) to combine.
///
/// Note that rods/staffs/wands are then unstacked when they are used.
///
/// If permitted, we allow weapons/armor to stack, if they both known.
///
/// Food, potions, scrolls, and "easy know" items always stack.
///
/// Chests never stack (for various reasons).
///
/// We do NOT allow activatable items (artifacts or dragon scale mail)
/// to stack, to keep the "activation" code clean.  Artifacts may stack,
/// but only with another identical artifact (which does not exist).
///
/// Ego items may stack as long as they have the same ego-item type.
/// This is primarily to allow ego-missiles to stack.
pub(crate) fn borg_object_similar(st: &BorgState, o_ptr: &borg_item, j_ptr: &borg_item) -> bool {
    // NOTE: This assumes the giving of one item at a time
    let total = i32::from(o_ptr.iqty) + 1;

    // Require identical object types
    if o_ptr.kind != j_ptr.kind {
        return false;
    }

    // Different flags don't stack (of_is_equal: the whole flag set)
    if o_ptr.flags != j_ptr.flags {
        return false;
    }

    // Different elements don't stack
    let mask = (EL_INFO_HATES | EL_INFO_IGNORE) as u8;
    for i in 0..ELEM_MAX as usize {
        if o_ptr.el_info[i].res_level != j_ptr.el_info[i].res_level {
            return false;
        }
        if (o_ptr.el_info[i].flags & mask) != (j_ptr.el_info[i].flags & mask) {
            return false;
        }
    }

    // Analyze the items: does the "identical bonuses" block apply?
    let aware = o_ptr.aware && j_ptr.aware;
    let bonuses = match u32::from(o_ptr.tval) {
        // Chests: never okay
        TV_CHEST => return false,

        // Food and Potions and Scrolls: assume okay
        TV_FOOD | TV_POTION | TV_SCROLL => false,

        // Staffs and Wands: require knowledge (then as rods)
        TV_STAFF | TV_WAND => {
            if !aware {
                return false;
            }
            false
        }

        // Staffs and Wands and Rods: probably okay
        TV_ROD => false,

        // Weapons and Armor (fall through), Rings, Amulets, Lites:
        // require full knowledge of both items (fall through)
        //
        // Not clippy's `aware` (needless_bool, clippy 1.100): the `return`
        // leaves the whole function ("not similar") for an unaware item,
        // while the arm's value only sets `bonuses`. The suggestion would
        // let an unaware weapon fall through with `bonuses = false` and
        // change what stacks, and so the key log.
        #[allow(clippy::needless_bool)]
        TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
        | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
        | TV_DRAG_ARMOR | TV_RING | TV_AMULET | TV_LIGHT => {
            if !aware {
                return false;
            }
            true
        }

        // Missiles
        TV_BOLT | TV_ARROW | TV_SHOT => true,

        // Various: require knowledge
        _ => {
            if !aware {
                return false;
            }
            false
        }
    };

    if bonuses {
        // Require identical "bonuses"
        if o_ptr.to_h != j_ptr.to_h {
            return false;
        }
        if o_ptr.to_d != j_ptr.to_d {
            return false;
        }
        if o_ptr.to_a != j_ptr.to_a {
            return false;
        }

        // Require identical modifiers
        for i in 0..OBJ_MOD_MAX as usize {
            if o_ptr.modifiers[i] != j_ptr.modifiers[i] {
                return false;
            }
        }

        // Require identical curses; note that curse powers are not
        // available so this is not the same as what object_similar() does
        if o_ptr.cursed != j_ptr.cursed || o_ptr.uncursable != j_ptr.uncursable {
            return false;
        }
        if o_ptr.cursed {
            for i in 0..BORG_CURSE_MAX as usize {
                if o_ptr.curses[i] != j_ptr.curses[i] {
                    return false;
                }
            }
        }

        // Require identical "artifact" names
        if o_ptr.art_idx != j_ptr.art_idx {
            return false;
        }

        // Require identical "ego-item" names
        if o_ptr.ego_idx != j_ptr.ego_idx {
            return false;
        }

        // HACK: Never stack "powerful" items (of_is_empty)
        if o_ptr.flags.iter().any(|&b| b != 0) || j_ptr.flags.iter().any(|&b| b != 0) {
            return false;
        }

        // Never stack recharging items
        if o_ptr.timeout != 0 || j_ptr.timeout != 0 {
            return false;
        }

        // Require identical "values"
        if o_ptr.ac != j_ptr.ac {
            return false;
        }
        if o_ptr.dd != j_ptr.dd {
            return false;
        }
        if o_ptr.ds != j_ptr.ds {
            return false;
        }
    }

    // Require identical "broken" status
    if o_ptr.ident != j_ptr.ident {
        return false;
    }

    // The stuff with 'note' is not right but it is close.  I think it
    // has him assuming that he can't stack sometimes when he can.  This
    // is alright, it just causes him to take a bit more time to do
    // some exchanges.
    // Require semi-matching "inscriptions"
    let o_note = o_ptr.note.is_some();
    let j_note = j_ptr.note.is_some();
    if (o_note && !j_note) || (!o_note && j_note) {
        return false;
    }

    if o_note && j_note {
        let a = crate::borg_item::item_note(st, o_ptr);
        let b = crate::borg_item::item_note(st, j_ptr);
        if !a.is_empty() && !b.is_empty() && a != b {
            return false;
        }

        // Normally require matching "inscriptions"
        if a != b {
            return false;
        }
    }

    // Maximal "stacking" limit
    if total >= engine::kind_max_stack(o_ptr.kind as usize) {
        return false;
    }

    // They match, so they must be similar
    true
}

/// Find the minimum amount of some item to buy/sell. For most
/// items this is 1, but for certain items (such as ammunition)
/// it may be higher.  -- RML
pub fn borg_min_item_quantity(st: &mut BorgState, item: &borg_item) -> i32 {
    let input = TradeQuantity {
        gold: st.borg.tr(BI_GOLD),
        item_value: item.value,
        aware: item.aware,
        tval: item.tval,
        quantity: item.iqty,
    };
    crate::track_r::trade_quantity(input)
}

fn borg_think_home_sell_bad(st: &mut BorgState, i: i32, borg_empty_home_power: i32) -> bool {
    let mut charge_each: i32 = 0;

    // Skip empty or unknown items
    {
        let item = pack_item(st, i);
        if item.iqty == 0 || !item.aware {
            return true;
        }
    }

    // Skip swap items
    if is_swap(st, i) {
        return true;
    }

    // Do not dump stuff at home that is not fully id'd and should be
    // this is good with random artifacts.
    {
        let item = pack_item(st, i);
        if randarts() && item.art_idx != 0 && !item.ident {
            return true;
        }

        // Ignore "worthless" items
        if item.value == 0 {
            return true;
        }
    }

    // If this item was just bought a the house, don't tell it back to
    // the house
    let bought_num = st.buy.bought_item_num;
    for p in 0..bought_num {
        let b = crate::borg_store_buy::bought_item(st, p as usize);
        let item = pack_item(st, i);
        if b.tval == i32::from(item.tval)
            && b.sval == i32::from(item.sval)
            && b.pval == i32::from(item.pval)
            && b.store == BORG_HOME as i32
        {
            return true;
        }
    }

    let copy = *pack_item(st, i);
    borg_notice_home(st, Some(&copy), false);
    if borg_power_home(st) <= borg_empty_home_power {
        return true;
    }

    // for wands and staffs adjust charges
    {
        let item = pack_item(st, i);
        if is_charged(item) {
            charge_each = i32::from(item.pval) / i32::from(item.iqty);
        }

        // assume one item sold.
        item.iqty = item.iqty.wrapping_sub(1);

        // for wands and staffs adjust charges
        if is_charged(item) {
            item.pval = (i32::from(item.pval) - charge_each) as i16;
        }
    }

    // Examine borg
    crate::borg_trait::borg_notice(st, true);

    // if this reduces the borgs power, it is a bad transaction
    if borg_power(st) < st.borg.power {
        let item = pack_item(st, i);
        item.iqty = item.iqty.wrapping_add(1);

        // for wands and staffs adjust charges
        if is_charged(item) {
            item.pval = (i32::from(item.pval) + charge_each) as i16;
        }

        return true;
    }
    let item = pack_item(st, i);
    item.iqty = item.iqty.wrapping_add(1);

    // for wands and staffs adjust charges
    if is_charged(item) {
        item.pval = (i32::from(item.pval) + charge_each) as i16;
    }

    false
}

/// this will see what single addition/substitution is best for the home.
fn borg_think_home_sell_best(st: &mut BorgState, best_home_power: &mut i32) {
    let sim = store_inven_max();
    let mut charge_each: i32 = 0;

    // get what an empty home would have for power
    borg_notice_home(st, None, true);
    let borg_empty_home_power = borg_power_home(st);

    // get the starting best (current)
    // Examine the home
    borg_notice_home(st, None, false);

    // Evaluate the home
    *best_home_power = borg_power_home(st);

    let mut first_empty = 0;
    while first_empty < sim {
        if home_ware(st, first_empty).iqty == 0 {
            break;
        }
        first_empty += 1;
    }
    if first_empty < sim {
        first_empty += 1;
    }

    // try individual substitutions/additions.
    for n in 0..first_empty {
        for i in 0..pack_size() {
            if borg_think_home_sell_bad(st, i, borg_empty_home_power) {
                continue;
            }

            // for wands and staffs adjust charges
            {
                let item = pack_item(st, i);
                if is_charged(item) {
                    charge_each = i32::from(item.pval) / i32::from(item.iqty);
                }
            }

            // stacking?
            let item = st.items.items[i as usize];
            if borg_object_similar(st, &st.store.shops[BORG_HOME].ware[n as usize], &item) {
                // if this stacks with what was previously here
                let item2 = home_ware(st, n);
                item2.iqty = item2.iqty.wrapping_add(1);
                if is_charged(&item) {
                    item2.pval = (i32::from(item2.pval) + charge_each) as i16;
                }
            } else {
                // eliminate items that would stack else where in the list.
                let mut found_match = false;
                for k in 0..sim {
                    if borg_object_similar(st, &st.store.safe_shops[BORG_HOME].ware[k as usize], &item) {
                        found_match = true;
                        break;
                    }
                }
                if found_match {
                    continue;
                }

                // replace current item with this item
                let item2 = home_ware(st, n);
                *item2 = item;

                // only move one into a non-stack slot
                item2.iqty = 1;
                if is_charged(&item) {
                    item2.pval = charge_each as i16;
                }
            }

            // remove item from pack
            {
                let item = pack_item(st, i);
                item.iqty = item.iqty.wrapping_sub(1);

                if is_charged(item) {
                    item.pval = (i32::from(item.pval) - charge_each) as i16;
                }
            }

            // Note the attempt
            st.store_sell.test_item[n as usize] = (i + sim) as u8;

            // Test to see if this is a good substitution.
            // Examine the home
            borg_notice_home(st, None, false);

            // Evaluate the home
            let home_power = borg_power_home(st);

            // Track best
            if trade_preferred(TradePreference {
                trial: TradeTrial::DepositAtHome,
                candidate_power: home_power,
                best_power: *best_home_power,
                candidate_cost: 0,
                best_cost: 0,
            }) {
                // Save the results
                for k in 0..sim as usize {
                    st.store_sell.best_item[k] = st.store_sell.test_item[k];
                }

                // Use it
                *best_home_power = home_power;
            }

            // restore stuff
            st.store.shops[BORG_HOME].ware[n as usize] =
                st.store.safe_shops[BORG_HOME].ware[n as usize];

            // put item back into pack
            let restored_item = pack_item(st, i);
            restored_item.iqty = restored_item.iqty.wrapping_add(1);

            // for wands and staffs put the charges back too
            if is_charged(restored_item) {
                restored_item.pval = (i32::from(restored_item.pval) + charge_each) as i16;
            }

            if track_r::observing() {
                track_r::observe(Effect::TradeTrial {
                    trial: TradeTrial::DepositAtHome,
                    inventory_restored: *restored_item == item,
                    ware_restored: st.store.shops[BORG_HOME].ware[n as usize]
                        == st.store.safe_shops[BORG_HOME].ware[n as usize],
                });
            }

            // put the item back in the test array
            st.store_sell.test_item[n as usize] = n as u8;
        }
    }
}

/// Step 1 -- sell "useful" things to the home (for later)
pub fn borg_think_home_sell_useful(st: &mut BorgState, best_home_power: &mut i32) -> bool {
    let sim = store_inven_max();

    // clear out our initial best/test objects
    st.store_sell.test_item[..MEMSET_SIZE].fill(0);
    st.store_sell.best_item[..MEMSET_SIZE].fill(0);

    // The home is full
    // and pack is full
    if home_ware(st, sim - 1).iqty != 0 && {
        let last = pack_slots(st) - 1;
        pack_item(st, last).iqty != 0
    } {
        return false;
    }

    // #410's reserve pass must not buy items that the home-best pass stores
    // immediately afterward (the rejected upstream v1 buy/store loop). Keep
    // carried reserve items in the pack until the deficit closes (#25).
    if reserve410_unmet(st) {
        for i in 0..pack_slots(st) {
            if retain_reserve410_item(st, &st.items.items[i as usize]) {
                return false;
            }
        }
    }

    // clear test arrays (test[i] == i is no change)
    for i in 0..sim as usize {
        st.store_sell.test_item[i] = i as u8;
        st.store_sell.best_item[i] = st.store_sell.test_item[i];
    }

    *best_home_power = -1;

    // find best combo for home.
    borg_think_home_sell_best(st, best_home_power);

    // restore bonuses and such
    for i in 0..sim as usize {
        st.store.shops[BORG_HOME].ware[i] = st.store.safe_shops[BORG_HOME].ware[i];
    }

    for i in 0..inven_total() as usize {
        st.items.items[i] = st.items.safe_items[i];
    }

    crate::borg_trait::borg_notice(st, true);

    // Drop stuff that will stack in the home
    for i in 0..sim {
        // if this is not the item that was there,
        // drop off the item that replaces it.
        let best = i32::from(st.store_sell.best_item[i as usize]);
        if best != i && best != 255 {
            let item = st.items.items[(best - sim) as usize];
            let item2 = st.store.shops[BORG_HOME].ware[i as usize];

            // if this item is not the same as what was
            // there before take it.
            if !borg_object_similar(st, &item2, &item) {
                continue;
            }

            // There are limted quantity per slot
            if item2.iqty > 90 {
                continue;
            }

            st.borg.goal.shop = BORG_HOME as i16;
            st.borg.goal.item = (best - sim) as i16;

            return true;
        }
    }

    // Get rid of stuff in house but not in 'best' house if
    // pack is not full
    let last = pack_slots(st) - 1;
    if pack_item(st, last).iqty == 0 {
        for i in 0..sim {
            // if this is not the item that was there,
            // get rid of the item that was there
            let best = i32::from(st.store_sell.best_item[i as usize]);
            if best != i && home_ware(st, i).iqty != 0 {
                let item = st.items.items[(best - sim) as usize];
                let item2 = st.store.shops[BORG_HOME].ware[i as usize];

                // if this item is not the same as what was
                // there before take it.
                if borg_object_similar(st, &item, &item2) {
                    continue;
                }

                // skip stuff if we sold bought it
                // skip stuff if we sold/bought it
                let s = &st.store_sell;
                for p in 0..s.sold_item_num {
                    let p = p as usize;
                    if s.sold_item_tval[p] == i32::from(item2.tval)
                        && s.sold_item_sval[p] == i32::from(item2.sval)
                        && s.sold_item_store[p] == BORG_HOME as i32
                    {
                        return false;
                    }
                }

                st.borg.goal.shop = BORG_HOME as i16;
                st.borg.goal.ware = i as i16;

                return true;
            }
        }
    }

    // Drop stuff that is in best house but currently in inventory
    for i in 0..sim {
        // if this is not the item that was there,
        // drop off the item that replaces it.
        let best = i32::from(st.store_sell.best_item[i as usize]);
        if best != i && best != 255 {
            // hack don't sell
            if pack_item(st, best - sim).iqty == 0 {
                return false;
            }

            st.borg.goal.shop = BORG_HOME as i16;
            st.borg.goal.item = (best - sim) as i16;

            return true;
        }
    }

    // Return our num_ counts to normal
    borg_notice_home(st, None, false);

    // Assume not
    false
}

/// scan inventory and equipment to see if we have
/// more than one of this (`borg_has_mutiple(&borg_items[idx])`)
fn borg_has_mutiple(st: &BorgState, idx: i32) -> bool {
    has_multiple_with(st, idx, pack_size)
}

fn has_multiple_with(st: &BorgState, idx: i32, pack_size: impl FnOnce() -> i32) -> bool {
    let in_item = st.items.items[idx as usize];
    if in_item.iqty > 1 {
        return true;
    }

    // Some types of items we only want to count as a dupe in a stack
    // for example two unIDd swords may look the same (both rapiers)
    // but have different powers
    if !in_item.ident {
        match u32::from(in_item.tval) {
            TV_BOOTS | TV_GLOVES | TV_HELM | TV_CROWN | TV_SHIELD | TV_SOFT_ARMOR
            | TV_HARD_ARMOR | TV_SHOT | TV_BOLT | TV_ARROW | TV_BOW | TV_DIGGING | TV_HAFTED
            | TV_POLEARM | TV_SWORD => return false,
            _ => {}
        }
    }

    let pack_size = pack_size();
    // check the pack
    for i in 0..pack_size {
        if i == idx {
            continue;
        }
        let item = &st.items.items[i as usize];
        if item.tval == in_item.tval && item.sval == in_item.sval && item.iqty != 0 {
            return true;
        }
    }

    // check equipment
    for i in pack_size..pack_size + 12 {
        let item = &st.items.items[i as usize];
        if item.tval == in_item.tval && item.sval == in_item.sval && item.iqty != 0 {
            return true;
        }
    }
    false
}

pub(crate) fn borg_store_buys(item: &borg_item, who: i32) -> bool {
    store_buys_with(item, who, no_selling)
}

fn no_selling() -> bool {
    engine::player_opt(OPT_birth_no_selling)
}

fn store_buys_with(item: &borg_item, who: i32, no_selling: impl FnOnce() -> bool) -> bool {
    let tval = u32::from(item.tval);
    match who + 1 {
        // General Store
        1 => matches!(
            tval,
            TV_FOOD | TV_MUSHROOM | TV_FLASK | TV_SHOT | TV_BOLT | TV_ARROW | TV_DIGGING
        ),

        // Armory
        2 => matches!(
            tval,
            TV_BOOTS
                | TV_GLOVES
                | TV_HELM
                | TV_CROWN
                | TV_SHIELD
                | TV_SOFT_ARMOR
                | TV_HARD_ARMOR
                | TV_DRAG_ARMOR
        ),

        // Weapon Shop
        3 => matches!(
            tval,
            TV_SHOT | TV_BOLT | TV_ARROW | TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD
        ),

        // Bookstore
        4 => matches!(
            tval,
            TV_PRAYER_BOOK | TV_MAGIC_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK
        ),

        // book store --Alchemist
        5 => matches!(tval, TV_SCROLL | TV_POTION),

        // Magic Shop
        6 => matches!(
            tval,
            TV_AMULET | TV_RING | TV_STAFF | TV_WAND | TV_ROD | TV_MAGIC_BOOK
        ),

        // Black Market
        7 => {
            // if we don't get money on sales, allow anything to be
            // sold to the black market
            if no_selling() {
                return true;
            }

            matches!(tval, TV_LIGHT | TV_CLOAK | TV_FOOD)
        }
        _ => false,
    }
}

/// Determine whether the pack item should be sold to this shop.
fn borg_good_sell(st: &mut BorgState, i: i32, who: i32) -> bool {
    good_sell_with(st, i, who, &SellQueries {
        pack_size,
        worth_id: borg_item_worth_id,
        randarts,
        no_selling,
        refused_as_worthless: |st, slot| engine::inven_object(&st.access, slot as usize)
            .is_some_and(|obj| obj.shops_refuse_as_worthless()),
        ego_has_random_power: borg_ego_has_random_power,
    })
}

struct SellQueries {
    pack_size: fn() -> i32,
    worth_id: fn(&mut BorgState, &borg_item) -> bool,
    randarts: fn() -> bool,
    no_selling: fn() -> bool,
    refused_as_worthless: fn(&BorgState, i32) -> bool,
    ego_has_random_power: fn(usize) -> bool,
}

fn good_sell_with(st: &mut BorgState, i: i32, who: i32, queries: &SellQueries) -> bool {
    use crate::track_r::store_sell_eligibility::{matches_recent_purchase, Probe, Seller};

    let item = st.items.items[i as usize];
    let seller = Seller {
        max_level: st.borg.tr(BI_MAXCLEVEL),
        max_depth: st.borg.tr(BI_MAXDEPTH),
        max_sp: st.borg.tr(BI_MAXSP),
        gold: st.borg.tr(BI_GOLD),
        worships_gold: st.cfg(BORG_WORSHIPS_GOLD) != 0,
        scum_amount: st.cfg(BORG_MONEY_SCUM_AMOUNT),
        restore_mana_sval: st.item_val.sv_potion_restore_mana,
    };
    track_r::store_sell_eligibility(
        &seller, st, &item,
        |st, probe| match probe {
            Probe::RefusedAsWorthless => crate::track_r::PATCHED_V19 && (queries.refused_as_worthless)(st, i),
            Probe::ShopBuys => store_buys_with(&item, who, queries.no_selling),
            Probe::NeedsId => borg_item_note_needs_id(st, &item),
            Probe::HasMultiple => has_multiple_with(st, i, queries.pack_size),
            Probe::WorthId => (queries.worth_id)(st, &item),
            Probe::Randarts => (queries.randarts)(),
            Probe::EgoHasRandomPower => (queries.ego_has_random_power)(usize::from(item.ego_idx)),
            Probe::RecentlyBought => (0..st.buy.bought_item_num).any(|p| {
                let b = crate::borg_store_buy::bought_item(st, p as usize);
                matches_recent_purchase(&item, b.tval, b.sval, b.store == who, who == BORG_HOME as i32)
            }),
        },
        |st| st.borg.has[st.item_val.kv_potion_restore_mana as usize] + i32::from(st.home.num_mana),
    )
}

/// Step 2 -- sell "useless" items to a shop (for cash)
pub fn borg_think_shop_sell_useless(st: &mut BorgState) -> bool {
    let icky = (store_inven_max() - 1) as usize;

    let mut b_k: i32 = -1;
    let mut b_i: i32 = -1;

    let mut fix = false;

    // Evaluate
    let mut b_p: i32 = st.borg.power;
    let mut b_c: i32 = 30001;

    // Check each shop
    for k in 0..(i32::from(engine::z_info().store_max) - 1) {
        // Skip "full" shops
        if st.store.shops[k as usize].ware[icky].iqty != 0 {
            continue;
        }

        // Sell stuff
        for i in 0..pack_size() {
            let item = *pack_item(st, i);
            let tval = u32::from(item.tval);
            let sval = i32::from(item.sval);

            // Skip empty items
            if item.iqty == 0 {
                continue;
            }

            // Skip some important type items
            if i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL) && st.borg.tr(BI_AMISSILES) < 45 {
                continue;
            }
            if tval == TV_ROD
                && sval == st.item_val.sv_rod_healing
                && st.borg.has[st.item_val.kv_rod_healing as usize] <= 3
            {
                continue;
            }

            if st.borg.tr(BI_CLASS) == CLASS_WARRIOR
                && tval == TV_ROD
                && sval == st.item_val.sv_rod_mapping
                && item.iqty <= 2
            {
                continue;
            }

            // Do not sell our attack wands if they still have charges
            if tval == TV_WAND
                && st.borg.tr(BI_CLEVEL) < 35
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud
                    || sval == st.item_val.sv_wand_annihilation)
                && item.pval != 0
            {
                continue;
            }

            // don't sell our swap items
            if is_swap(st, i) {
                continue;
            }

            // Skip "bad" sales
            if !borg_good_sell(st, i, k) {
                continue;
            }

            let (ku, iu) = (k as usize, i as usize);

            // Give the item to the shop
            st.store.shops[ku].ware[icky] = st.items.safe_items[iu];

            // get the quantity
            let copy = st.items.items[iu];
            let qty = borg_min_item_quantity(st, &copy);

            // Give "qty" items
            st.store.shops[ku].ware[icky].iqty = qty as u8;

            // Lose a single item
            {
                let it = &mut st.items.items[iu];
                it.iqty = (i32::from(it.iqty) - qty) as u8;
            }

            // for wands and staffs adjust charges
            if is_charged(&st.items.items[iu]) {
                let safe = &st.items.safe_items[iu];
                let charge_loss = i32::from(safe.pval) / i32::from(safe.iqty);
                st.store.shops[ku].ware[icky].pval = (qty * charge_loss) as i16;
                let it = &mut st.items.items[iu];
                it.pval = (i32::from(it.pval) - qty * charge_loss) as i16;
            }

            // Fix later
            fix = true;

            // Examine the inventory
            crate::borg_trait::borg_notice(st, true);

            // Evaluate the inventory
            let p = borg_power(st);

            // Restore the item
            st.items.items[iu] = st.items.safe_items[iu];

            // Restore the store item
            st.store.shops[ku].ware[icky] = st.store.safe_shops[ku].ware[icky];

            if track_r::observing() {
                track_r::observe(Effect::TradeTrial {
                    trial: TradeTrial::Sell,
                    inventory_restored: st.items.items[iu] == st.items.safe_items[iu],
                    ware_restored: st.store.shops[ku].ware[icky] == st.store.safe_shops[ku].ware[icky],
                });
            }

            // Prefer a cheap item on a power tie in case we later need it back.
            let c = capped_value(&st.items.items[iu]);
            if !trade_preferred(TradePreference {
                trial: TradeTrial::Sell,
                candidate_power: p,
                best_power: b_p,
                candidate_cost: c,
                best_cost: b_c,
            }) {
                continue;
            }

            // Maintain the "best"
            b_k = k;
            b_i = i;
            b_p = p;
            b_c = c;
        }
    }

    // Examine the inventory
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    // Sell something (if useless)
    if b_k >= 0 && b_i >= 0 {
        // Visit that shop
        st.borg.goal.shop = b_k as i16;

        // Sell that item
        st.borg.goal.item = b_i as i16;

        // Success
        return true;
    }

    // Assume not
    false
}

/// Sell items to the current shop, if desired
pub fn borg_think_shop_sell(st: &mut BorgState) -> bool {
    sell_selected(st, false)
}

pub fn sell_one_selected(st: &mut BorgState) -> bool {
    sell_selected(st, true)
}

fn sell_selected(st: &mut BorgState, one: bool) -> bool {
    // Sell something if requested
    if st.borg.goal.shop == st.think.shop_num && st.borg.goal.item >= 0 {
        let idx = st.borg.goal.item as usize;
        let item = st.items.items[idx];

        let qty = if one { 1 } else { borg_min_item_quantity(st, &item) };

        // Log
        let mut note = b"# Selling ".to_vec();
        note.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
        borg_note_bytes(st, &note);

        let start = track_r::observing().then(|| st.io.queued_position());
        let home = st.borg.goal.shop == BORG_HOME as i16;
        let keys = queue_trade_keys(st, TradeMenu::Sale {
            target: engine::all_letters_nohjkl(i32::from(st.borg.goal.item)) as i8 as keycode_t,
            quantity: qty,
            stacked: st.items.items[idx].iqty > 1,
            home,
        });

        // Mark our last item sold
        let item = st.items.items[idx];
        let shop = i32::from(st.borg.goal.shop);
        let s = &mut st.store_sell;
        if s.sold_item_nxt >= 9 {
            s.sold_item_nxt = 0;
        }
        let nxt = s.sold_item_nxt as usize;
        s.sold_item_pval[nxt] = i32::from(item.pval);
        s.sold_item_tval[nxt] = i32::from(item.tval);
        s.sold_item_sval[nxt] = i32::from(item.sval);
        s.sold_item_store[nxt] = shop;
        if cfg!(feature = "vanilla-angband") {
            s.sold_item_num = s.sold_item_nxt;
        }
        s.sold_item_nxt += 1;
        if !cfg!(feature = "vanilla-angband") && s.sold_item_num < s.sold_item_nxt {
            s.sold_item_num = s.sold_item_nxt;
        }

        // The purchase is complete
        st.borg.goal.item = -1;
        st.borg.goal.ware = st.borg.goal.item;
        st.borg.goal.shop = st.borg.goal.ware;

        // Increment our anti-bounce count to avoid loops
        st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1);

        // I'm not in a store
        borg_keypress(st, ESCAPE);
        borg_keypress(st, ESCAPE);
        borg_keypress(st, ESCAPE);
        st.borg.in_shop = false;
        let trial = if home { TradeTrial::DepositAtHome } else { TradeTrial::Sell };
        observe_trade_command(st, start, trial, keys);
        // Success
        return true;
    }

    // Nope
    false
}

fn sale_supply(st: &BorgState, item: &borg_item) -> SaleSupply {
    let iv = &st.item_val;
    let sval = i32::from(item.sval);
    match u32::from(item.tval) {
        TV_POTION if [
            iv.sv_potion_cure_serious, iv.sv_potion_cure_critical, iv.sv_potion_healing,
            iv.sv_potion_star_healing, iv.sv_potion_life,
        ].contains(&sval) => SaleSupply::Healing,
        TV_POTION if sval == iv.sv_potion_speed => SaleSupply::Speed,
        TV_STAFF if sval == iv.sv_staff_teleportation => SaleSupply::Escape,
        TV_SCROLL if sval == iv.sv_scroll_teleport => SaleSupply::Escape,
        TV_WAND if [iv.sv_wand_drain_life, iv.sv_wand_annihilation].contains(&sval) => SaleSupply::AttackWand,
        _ => SaleSupply::Other,
    }
}

/// Count pack items that can be sold without weakening the Borg.
pub fn borg_count_sell(st: &mut BorgState) -> i32 {
    let input = SellGreed {
        gold: st.borg.tr(BI_GOLD),
        level: st.borg.tr(BI_CLEVEL),
        max_depth: st.borg.tr(BI_MAXDEPTH),
    };
    let greed = track_r::sell_greed(input);
    let check = |input| track_r::sell_count_check(input);
    let mut count = 0;
    for slot in 0..pack_size() {
        let item = *pack_item(st, slot);
        if !check(SellCountCheck::HasValue { quantity: item.iqty, value: item.value }) {
            continue;
        }
        let gear = SellCountCheck::KeepGear {
            swap: is_swap(st, slot),
            ammo: i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL),
        };
        if check(gear) || engine::obj_kind_can_browse(item.kind as usize) {
            continue;
        }

        // Sell an unidentified item only if there is another copy.
        if borg_item_note_needs_id(st, &item) && !borg_has_mutiple(st, slot) {
            continue;
        }
        if check(SellCountCheck::KeepSupply(sale_supply(st, &item))) {
            continue;
        }
        let price = SellCountCheck::Cheap {
            unit_price: capped_value(&item),
            quantity: item.iqty,
            threshold: greed,
        };
        if check(price) && !borg_item_note_needs_id(st, &item) {
            continue;
        }

        pack_item(st, slot).iqty = 0;
        crate::borg_trait::borg_notice(st, true);
        let after = borg_power(st);
        pack_item(st, slot).iqty = item.iqty;

        if check(SellCountCheck::KeepPower { before: st.borg.power, after }) {
            count += 1;
        }
    }
    crate::borg_trait::borg_notice(st, true);
    count
}

/// Allocate `test_item` / `best_item` (`borg_init_store_sell`).
pub fn borg_init_store_sell(st: &mut BorgState) {
    borg_free_store_sell(st);

    let sim = usize::from(engine::z_info().store_inven_max);
    st.store_sell.test_item = vec![0; sim];
    st.store_sell.best_item = vec![0; sim];
}

/// Free `test_item` / `best_item` (`borg_free_store_sell`).
pub fn borg_free_store_sell(st: &mut BorgState) {
    st.store_sell.test_item = Vec::new();
    st.store_sell.best_item = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sale_fixture() -> (BorgState, SellQueries) {
        use crate::borg_headers::{borg_h::BORG_MAX_SETTINGS, borg_trait_h::BI_MAX};
        let mut st = BorgState::default();
        st.core.cfg.resize(BORG_MAX_SETTINGS as usize, 0);
        st.borg.trait_.resize(BI_MAX as usize, 0);
        st.borg.trait_[BI_MAXCLEVEL as usize] = 20;
        st.borg.trait_[BI_MAXDEPTH as usize] = 34;
        st.borg.trait_[BI_MAXSP as usize] = 101;
        st.borg.trait_[BI_GOLD as usize] = 1000;
        st.items.items = vec![blank(); 14];
        st.borg.has.resize(5, 0);
        st.item_val.sv_potion_restore_mana = 7;
        st.item_val.kv_potion_restore_mana = 4;
        let queries = SellQueries {
            pack_size: || 2,
            worth_id: |_, item| item.needs_ident,
            randarts: || true,
            no_selling: || false,
            refused_as_worthless: |_, _| false,
            ego_has_random_power: |id| id == 2,
        };
        (st, queries)
    }

    #[test]
    fn sale_adapter_preserves_profile_specific_worthless_check() {
        let (mut st, mut queries) = sale_fixture();
        st.items.items[1] = borg_item {
            tval: TV_POTION as u8, value: 250, ident: true, ..blank()
        };
        queries.refused_as_worthless = |_, slot| {
            assert_eq!(slot, 1);
            true
        };
        assert_eq!(good_sell_with(&mut st, 1, 4, &queries), !crate::track_r::PATCHED_V19);
        st.items.items[1].value = 0;
        st.items.items[1].ident = false;
        queries.refused_as_worthless = |_, _| panic!("the estimate is already zero");
        assert!(good_sell_with(&mut st, 1, 4, &queries));
    }

    #[test]
    fn sale_adapter_reads_mana_gold_and_store() {
        let (mut st, queries) = sale_fixture();
        st.items.items[0] = borg_item {
            tval: TV_POTION as u8, sval: 7, ident: true, value: 250, ..blank()
        };
        st.borg.has[4] = 99;
        st.home.num_mana = 1;
        assert!(!good_sell_with(&mut st, 0, 4, &queries));
        st.borg.trait_[BI_MAXSP as usize] = 100;
        assert!(good_sell_with(&mut st, 0, 4, &queries));
        assert!(!good_sell_with(&mut st, 0, 1, &queries));
        st.borg.trait_[BI_MAXSP as usize] = 101;
        st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = 1000;
        assert!(!good_sell_with(&mut st, 0, 4, &queries));
        st.borg.trait_[BI_GOLD as usize] = 1001;
        assert!(good_sell_with(&mut st, 0, 4, &queries));
        st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = 0;
        st.core.cfg[BORG_WORSHIPS_GOLD as usize] = 1;
        assert!(good_sell_with(&mut st, 0, 4, &queries));
        st.core.cfg[BORG_WORSHIPS_GOLD as usize] = 0;
        st.items.items[0].sval = 8;
        assert!(good_sell_with(&mut st, 0, 4, &queries));
    }

    #[test]
    fn sale_adapter_reads_identification_equipment_and_purchase_history() {
        let (mut st, queries) = sale_fixture();
        st.items.items[0] = borg_item {
            tval: TV_RING as u8, sval: 4, value: 100, iqty: 1, needs_ident: true, ..blank()
        };
        assert!(!good_sell_with(&mut st, 0, 5, &queries));
        st.items.items[13] = st.items.items[0];
        assert!(good_sell_with(&mut st, 0, 5, &queries));
        st.items.items[13] = blank();
        st.items.items[0].needs_ident = false;
        assert!(good_sell_with(&mut st, 0, 5, &queries));
        st.items.items[0].ego_idx = 1;
        assert!(good_sell_with(&mut st, 0, 5, &queries));
        st.items.items[0].ego_idx = 2;
        assert!(!good_sell_with(&mut st, 0, 5, &queries));
        st.items.items[0].ego_idx = 0;
        st.buy.bought_item_num = 1;
        st.buy.bought_item_tval[0] = TV_RING as i32;
        st.buy.bought_item_sval[0] = 4;
        st.buy.bought_item_store[0] = 0;
        assert!(!good_sell_with(&mut st, 0, 5, &queries));
    }

    #[test]
    fn track_r_trade_quantity_keeps_donor_bundle_boundaries() {
        let ammo = TradeQuantity { gold: 250, item_value: 5, aware: true, tval: TV_ARROW as u8, quantity: 10 };
        let cases = [
            (ammo, 5),
            (TradeQuantity { gold: 249, ..ammo }, 1),
            (TradeQuantity { item_value: 6, ..ammo }, 1),
            (TradeQuantity { aware: false, ..ammo }, 1),
            (TradeQuantity { quantity: 2, ..ammo }, 2),
            (TradeQuantity { tval: TV_FOOD as u8, ..ammo }, 3),
        ];
        for (input, amount) in cases {
            assert_eq!(input.amount(), amount);
        }
    }

    fn blank() -> borg_item {
        crate::borg_item::blank_item()
    }

    #[test]
    fn store_buys_tables() {
        let mut it = blank();
        it.tval = TV_FLASK as u8;
        assert!(borg_store_buys(&it, 0));
        assert!(!borg_store_buys(&it, 1));
        it.tval = TV_MAGIC_BOOK as u8;
        assert!(borg_store_buys(&it, 3));
        assert!(borg_store_buys(&it, 5));
        assert!(!borg_store_buys(&it, 7));
        assert!(!borg_store_buys(&it, -1));
        it.tval = TV_DRAG_ARMOR as u8;
        assert!(borg_store_buys(&it, 1));
        assert!(!borg_store_buys(&it, 2));
    }

    #[test]
    fn default_state_matches_c_initialisers() {
        let s = StoreSellState::default();
        assert_eq!(s.sold_item_num, -1);
        assert_eq!(s.sold_item_nxt, 0);
        assert!(s.test_item.is_empty() && s.best_item.is_empty());
    }
}
