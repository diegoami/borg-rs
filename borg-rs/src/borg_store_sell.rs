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

use crate::borg_danger::Means;
use crate::borg_types::Slot;
use crate::borg_danger::Me;
use crate::borg_buy_strategy::{reserve410_unmet_as, retain_reserve410_item_as};
use crate::borg_home_power::borg_power_home_as;
use crate::borg_inventory::borg_item_worth_id_as;
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_goal::GoalChange;
use crate::borg_io::borg_note_bytes;
use crate::borg_item::inven_wield;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_id::borg_item_note_needs_id_as;
use crate::borg_store::BORG_HOME;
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
use crate::state::BorgState;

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
pub fn sold_item(store_sell: &crate::borg_store_sell::StoreSellState, p: usize) -> (i32, i32, i32) {
    let s = &store_sell;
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
    i32::from(crate::knowledge::z_info().store_inven_max)
}

/// `z_info->pack_size`
fn pack_size() -> i32 {
    i32::from(crate::knowledge::z_info().pack_size)
}

/// `INVEN_TOTAL`
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    pack_slots_as( &Me::of(st))
}

/// `pack_slots` reading the Borg's own records from `me` (Track O, O4).
fn pack_slots_as( me: &Me) -> i32 {
    pack_size() - me.borg.tr(BI_QUIVER_SLOTS)
}

/// `OPT(player, birth_randarts)`
fn randarts(game: &crate::game_view::GameView) -> bool {
    game.opt(OPT_birth_randarts)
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

/// `borg_shops[BORG_HOME].ware[n]` (a mutable reference).
fn home_ware(st: &mut BorgState, n: i32) -> &mut borg_item {
    &mut st.store.shops[BORG_HOME].ware[n as usize]
}

/// `is_swap` reading the Borg's own records from `me` (Track O, O4).
fn is_swap_as( me: &Me, i: i32) -> bool {
    let weapon_swap = me.trait_swap.weapon_swap;
    if weapon_swap != 0 && i == weapon_swap - 1 {
        return true;
    }
    let armour_swap = me.trait_swap.armour_swap;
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
    borg_object_similar_as(&st.store, &Me::of(st), o_ptr, j_ptr)
}

/// `borg_object_similar` reading the Borg's own records from `me` (Track O, O4).
pub(crate) fn borg_object_similar_as(store: &crate::borg_store::StoreState, me: &Me, o_ptr: &borg_item, j_ptr: &borg_item) -> bool {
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
        let a = crate::borg_item::item_note_as(&store, me, o_ptr);
        let b = crate::borg_item::item_note_as(&store, me, j_ptr);
        if !a.is_empty() && !b.is_empty() && a != b {
            return false;
        }

        // Normally require matching "inscriptions"
        if a != b {
            return false;
        }
    }

    // Maximal "stacking" limit
    if total >= crate::knowledge::kind_max_stack(crate::borg_types::KindIdx(o_ptr.kind as u16)) {
        return false;
    }

    // They match, so they must be similar
    true
}

/// Find the minimum amount of some item to buy/sell. For most
/// items this is 1, but for certain items (such as ammunition)
/// it may be higher.  -- RML
pub fn borg_min_item_quantity(m: &Means, item: &borg_item) -> i32 {
    borg_min_item_quantity_as( &m.me(), item)
}

/// `borg_min_item_quantity` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_min_item_quantity_as( me: &Me, item: &borg_item) -> i32 {
    // Only trade in bunches if sufficient cash
    if me.borg.tr(BI_GOLD) < 250 {
        return 1;
    }

    // Don't trade expensive items in bunches
    if item.value > 5 {
        return 1;
    }

    // Don't trade non-known items in bunches
    if !item.aware {
        return 1;
    }

    // Only allow some types
    match u32::from(item.tval) {
        TV_SHOT | TV_ARROW | TV_BOLT => {
            // Maximum number of items
            if item.iqty < 5 {
                return i32::from(item.iqty);
            }
            5
        }
        TV_FOOD => {
            if item.iqty < 3 {
                return i32::from(item.iqty);
            }
            3
        }
        _ => 1,
    }
}

/// `borg_think_home_sell_bad` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_think_home_sell_bad_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, i: i32, borg_empty_home_power: i32) -> bool {
    let mut charge_each: i32 = 0;

    // Skip empty or unknown items
    {
        let item = tr.item_mut(i);
        if item.iqty == 0 || !item.aware {
            return true;
        }
    }

    // Skip swap items
    if is_swap_as( &tr.view(st), i) {
        return true;
    }

    // Do not dump stuff at home that is not fully id'd and should be
    // this is good with random artifacts.
    {
        let item = tr.item_mut(i);
        if randarts(&st.game) && item.art_idx != crate::borg_types::ArtIdx::NONE && !item.ident {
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
        let b = crate::borg_store_buy::bought_item(&st.buy, p as usize);
        let item = tr.item_mut(i);
        if b.tval == i32::from(item.tval)
            && b.sval == i32::from(item.sval)
            && b.pval == i32::from(item.pval)
            && b.store == BORG_HOME as i32
        {
            return true;
        }
    }

    let copy = *tr.item_mut(i);
    tr.notice_home(st, Some(&copy), false);
    if borg_power_home_as(&st.game, &tr.view(st), tr.home()) <= borg_empty_home_power {
        return true;
    }

    // for wands and staffs adjust charges
    {
        let item = tr.item_mut(i);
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
    tr.notice(st, true);

    // if this reduces the borgs power, it is a bad transaction
    if tr.power(st) < st.borg.power {
        let item = tr.item_mut(i);
        item.iqty = item.iqty.wrapping_add(1);

        // for wands and staffs adjust charges
        if is_charged(item) {
            item.pval = (i32::from(item.pval) + charge_each) as i16;
        }

        return true;
    }
    let item = tr.item_mut(i);
    item.iqty = item.iqty.wrapping_add(1);

    // for wands and staffs adjust charges
    if is_charged(item) {
        item.pval = (i32::from(item.pval) + charge_each) as i16;
    }

    false
}

/// `borg_think_home_sell_best` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_think_home_sell_best_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, best_home_power: &mut i32) {
    let sim = store_inven_max();
    let mut charge_each: i32 = 0;

    // get what an empty home would have for power
    tr.notice_home(st, None, true);
    let borg_empty_home_power = borg_power_home_as(&st.game, &tr.view(st), tr.home());

    // get the starting best (current)
    // Examine the home
    tr.notice_home(st, None, false);

    // Evaluate the home
    *best_home_power = borg_power_home_as(&st.game, &tr.view(st), tr.home());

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
            if borg_think_home_sell_bad_in(st, tr, i, borg_empty_home_power) {
                continue;
            }

            // for wands and staffs adjust charges
            {
                let item = tr.item_mut(i);
                if is_charged(item) {
                    charge_each = i32::from(item.pval) / i32::from(item.iqty);
                }
            }

            // stacking?
            let item = tr.items[i as usize];
            if borg_object_similar_as(&st.store, &tr.view(st), &st.store.shops[BORG_HOME].ware[n as usize], &item) {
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
                    if borg_object_similar_as(&st.store, &tr.view(st), &st.store.safe_shops[BORG_HOME].ware[k as usize], &item) {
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
                let item = tr.item_mut(i);
                item.iqty = item.iqty.wrapping_sub(1);

                if is_charged(item) {
                    item.pval = (i32::from(item.pval) - charge_each) as i16;
                }
            }

            // Note the attempt
            st.store_sell.test_item[n as usize] = (i + sim) as u8;

            // Test to see if this is a good substitution.
            // Examine the home
            tr.notice_home(st, None, false);

            // Evaluate the home
            let home_power = borg_power_home_as(&st.game, &tr.view(st), tr.home());

            // Track best
            if home_power > *best_home_power {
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
            let item = tr.item_mut(i);
            item.iqty = item.iqty.wrapping_add(1);

            // for wands and staffs put the charges back too; the stock Borg
            // does not (0116, #502)
            if !cfg!(feature = "vanilla-angband") && is_charged(item) {
                item.pval = (i32::from(item.pval) + charge_each) as i16;
            }

            // put the item back in the test array
            st.store_sell.test_item[n as usize] = n as u8;
        }
    }
}

/// Step 1 -- sell "useful" things to the home (for later)
pub fn borg_think_home_sell_useful(st: &mut BorgState, best_home_power: &mut i32) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_think_home_sell_useful_in(st, &mut tr, best_home_power);
    tr.finish(st);
    r
}

/// `borg_think_home_sell_useful` on a sequence of trials (Track O, O4; see `Trials`).
pub(crate) fn borg_think_home_sell_useful_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, best_home_power: &mut i32) -> bool {
    let sim = store_inven_max();

    // clear out our initial best/test objects
    st.store_sell.test_item[..MEMSET_SIZE].fill(0);
    st.store_sell.best_item[..MEMSET_SIZE].fill(0);

    // The home is full
    // and pack is full
    if home_ware(st, sim - 1).iqty != 0 && {
        let last = pack_slots_as( &tr.view(st)) - 1;
        tr.item_mut(last).iqty != 0
    } {
        return false;
    }

    // #410's reserve pass must not buy items that the home-best pass stores
    // immediately afterward (the rejected upstream v1 buy/store loop). Keep
    // carried reserve items in the pack until the deficit closes (#25).
    if reserve410_unmet_as(&st.core, &tr.view(st)) {
        for i in 0..pack_slots(st) {
            if retain_reserve410_item_as(&st.core, &st.item_val, &tr.view(st), &tr.items[i as usize]) {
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
    borg_think_home_sell_best_in(st, tr, best_home_power);

    // restore bonuses and such
    for i in 0..sim as usize {
        st.store.shops[BORG_HOME].ware[i] = st.store.safe_shops[BORG_HOME].ware[i];
    }

    for i in 0..inven_total() as usize {
        tr.items[i] = st.items.safe_items[i];
    }

    // The restoring notice (the live records were not changed)
    tr.end(st);

    // Drop stuff that will stack in the home
    for i in 0..sim {
        // if this is not the item that was there,
        // drop off the item that replaces it.
        let best = i32::from(st.store_sell.best_item[i as usize]);
        if best != i && best != 255 {
            let item = tr.items[(best - sim) as usize];
            let item2 = st.store.shops[BORG_HOME].ware[i as usize];

            // if this item is not the same as what was
            // there before take it.
            if !borg_object_similar_as(&st.store, &tr.view(st), &item2, &item) {
                continue;
            }

            // There are limted quantity per slot
            if item2.iqty > 90 {
                continue;
            }

            st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));
            st.borg.goal.choose_item(Some(Slot((best - sim) as i32)));

            return true;
        }
    }

    // Get rid of stuff in house but not in 'best' house if
    // pack is not full
    let last = pack_slots_as( &tr.view(st)) - 1;
    if tr.item_mut(last).iqty == 0 {
        for i in 0..sim {
            // if this is not the item that was there,
            // get rid of the item that was there
            let best = i32::from(st.store_sell.best_item[i as usize]);
            if best != i && home_ware(st, i).iqty != 0 {
                let item = tr.items[(best - sim) as usize];
                let item2 = st.store.shops[BORG_HOME].ware[i as usize];

                // if this item is not the same as what was
                // there before take it.
                if borg_object_similar_as(&st.store, &tr.view(st), &item, &item2) {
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

                st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));
                st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(i as u8)));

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
            if tr.item_mut(best - sim).iqty == 0 {
                return false;
            }

            st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));
            st.borg.goal.choose_item(Some(Slot((best - sim) as i32)));

            return true;
        }
    }

    // Return our num_ counts to normal
    tr.notice_home(st, None, false);

    // Assume not
    false
}

/// `borg_has_mutiple` reading the Borg's own records from `me` (Track O, O4).
fn borg_has_mutiple_as( me: &Me, slot: crate::borg_types::Slot) -> bool {
    let in_item = me.items[slot.ix()];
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

    // check the pack
    for i in 0..pack_size() {
        if i == slot.0 {
            continue;
        }
        let item = &me.items[i as usize];
        if item.tval == in_item.tval && item.sval == in_item.sval && item.iqty != 0 {
            return true;
        }
    }

    // check equipment
    for i in inven_wield()..inven_total() {
        let item = &me.items[i as usize];
        if item.tval == in_item.tval && item.sval == in_item.sval && item.iqty != 0 {
            return true;
        }
    }
    false
}

pub(crate) fn borg_store_buys(game: &crate::game_view::GameView, item: &borg_item, who: i32) -> bool {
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
            if game.opt(OPT_birth_no_selling) {
                return true;
            }

            matches!(tval, TV_LIGHT | TV_CLOAK | TV_FOOD)
        }
        _ => false,
    }
}

/// `borg_good_sell` reading the Borg's own records from `me` (Track O, O4).
fn borg_good_sell_as(st: &BorgState, me: &Me, i: i32, who: i32) -> bool {
    let item = me.items[i as usize];
    // the worn cloak's ego (`borg_items[INVEN_OUTER].ego_idx`, `INVEN_WIELD + 7`)
    let outer_ego = me.items[(crate::borg_item::inven_wield() + 7) as usize].ego_idx;
    // do I have more than one, even if not stacked
    // only used for non-IDd items
    let mut multiple = false;
    let tval = u32::from(item.tval);

    // Never attempt to sell worthless items, shops won't buy them
    if item.value <= 0 {
        // except unidentified potions and scrolls.  Since these can't be IDd,
        // best to sell them
        if !((tval == TV_POTION || tval == TV_SCROLL) && !item.ident) {
            return false;
        }
    }

    if !cfg!(feature = "vanilla-angband") && item.value > 0
        && st.game.objects.get(crate::game_view::ObjectAt::Pack(i as usize), crate::game_view::ObjectQuery::WorthlessSale)
            .is_some_and(|answer| answer.number() != 0)
    {
        return false;
    }

    // make sure we are in the shop that buys this
    if !borg_store_buys(&st.game, &item, who) {
        return false;
    }

    // Never sell valuable non-id'd items
    // unless you have a stack, in which case, sell one to ID them
    if borg_item_note_needs_id_as(&st.store, me, &item) {
        // note if we have more than one
        multiple = borg_has_mutiple_as( me, crate::borg_types::Slot(i));
        if !multiple {
            return false;
        }
    }

    // Worshipping gold or scumming will allow the sale
    let scum = st.cfg(BORG_MONEY_SCUM_AMOUNT);
    if item.value > 0
        && ((st.cfg(BORG_WORSHIPS_GOLD) != 0 || me.borg.tr(BI_MAXCLEVEL) < 10)
            || (scum < me.borg.tr(BI_GOLD) && scum != 0))
    {
        // Borg is allowed to continue in this routine to sell
    } else {
        // Some items must be ID, or at least 'known'
        // Analyze the type
        match tval {
            TV_POTION | TV_SCROLL => {
                // Always sell potions and scrolls, it is the only way to ID other
                // than using
                if !item.ident {
                    return true;
                }

                // Spell casters should not sell ResMana to shop unless
                // they have tons in the house
                if tval == TV_POTION
                    && i32::from(item.sval) == st.item_val.sv_potion_restore_mana
                    && me.borg.tr(BI_MAXSP) > 100
                    && me.borg.has[st.item_val.kv_potion_restore_mana as usize]
                        + i32::from(me.home.num_mana)
                        > 99
                {
                    return false;
                }
            }

            // Never sell if not "known"
            // unless we have more than one or are deep
            TV_FOOD | TV_ROD | TV_WAND | TV_STAFF | TV_RING | TV_AMULET | TV_LIGHT
                if borg_item_worth_id_as(&st.store, me, &item) && me.borg.tr(BI_MAXDEPTH) < 35 && !multiple =>
            {
                return false;
            }

            // Only sell "known" items (unless we have more than one)
            TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
            | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
            | TV_DRAG_ARMOR
                if borg_item_worth_id_as(&st.store, me, &item) && !multiple =>
            {
                return false;
            }
            _ => {}
        }
    }

    // Do not sell stuff that is not fully id'd and should be
    if randarts(&st.game) && item.art_idx != crate::borg_types::ArtIdx::NONE && !item.ident {
        // CHECK THE ARTIFACTS
        // For now check all artifacts
        return false;
    }

    // Do not sell stuff that is not fully id'd and should be
    if !item.ident
        && item.ego_idx != crate::borg_types::EgoIdx::NONE
        && item.iqty < 2
        // the stock Borg tests the worn cloak's ego (0117, #502)
        && borg_ego_has_random_power(if cfg!(feature = "vanilla-angband") { outer_ego } else { item.ego_idx })
    {
        return false;
    }

    // Do not sell it if I just bought one
    // do not buy the item if I just sold it.
    let bought_num = st.buy.bought_item_num;
    for p in 0..bought_num {
        let b = crate::borg_store_buy::bought_item(&st.buy, p as usize);
        if b.tval == i32::from(item.tval)
            && b.sval == i32::from(item.sval)
            && (b.store == who || who != BORG_HOME as i32)
        {
            return false;
        }
    }

    true
}

/// Step 2 -- sell "useless" items to a shop (for cash)
pub fn borg_think_shop_sell_useless(st: &mut BorgState) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_think_shop_sell_useless_in(st, &mut tr);
    tr.finish(st);
    r
}

/// `borg_think_shop_sell_useless` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_think_shop_sell_useless_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials) -> bool {
    let icky = (store_inven_max() - 1) as usize;

    let mut b_k: i32 = -1;
    let mut b_i: i32 = -1;

    let mut fix = false;

    // Evaluate
    let mut b_p: i32 = st.borg.power;
    let mut b_c: i32 = 30001;

    // Check each shop
    for k in 0..(i32::from(crate::knowledge::z_info().store_max) - 1) {
        // Skip "full" shops
        if st.store.shops[k as usize].ware[icky].iqty != 0 {
            continue;
        }

        // Sell stuff
        for i in 0..pack_size() {
            let item = *tr.item_mut(i);
            let tval = u32::from(item.tval);
            let sval = i32::from(item.sval);

            // Skip empty items
            if item.iqty == 0 {
                continue;
            }

            // Skip some important type items
            if i32::from(item.tval) == tr.view(st).borg.tr(BI_AMMO_TVAL) && tr.view(st).borg.tr(BI_AMISSILES) < 45 {
                continue;
            }
            if tval == TV_ROD
                && sval == st.item_val.sv_rod_healing
                && tr.view(st).borg.has[st.item_val.kv_rod_healing as usize] <= 3
            {
                continue;
            }

            if tr.view(st).borg.tr(BI_CLASS) == CLASS_WARRIOR
                && tval == TV_ROD
                && sval == st.item_val.sv_rod_mapping
                && item.iqty <= 2
            {
                continue;
            }

            // Do not sell our attack wands if they still have charges
            if tval == TV_WAND
                && tr.view(st).borg.tr(BI_CLEVEL) < 35
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud
                    || sval == st.item_val.sv_wand_annihilation)
                && item.pval != 0
            {
                continue;
            }

            // don't sell our swap items
            if is_swap_as( &tr.view(st), i) {
                continue;
            }

            // Skip "bad" sales
            if !borg_good_sell_as(st, &tr.view(st), i, k) {
                continue;
            }

            let (ku, iu) = (k as usize, i as usize);

            // Give the item to the shop
            st.store.shops[ku].ware[icky] = st.items.safe_items[iu];

            // get the quantity
            let copy = tr.items[iu];
            let qty = borg_min_item_quantity_as( &tr.view(st), &copy);

            // Give "qty" items
            st.store.shops[ku].ware[icky].iqty = qty as u8;

            // Lose a single item
            {
                let it = &mut tr.items[iu];
                it.iqty = (i32::from(it.iqty) - qty) as u8;
            }

            // for wands and staffs adjust charges
            if is_charged(&tr.items[iu]) {
                let safe = &st.items.safe_items[iu];
                let charge_loss = i32::from(safe.pval) / i32::from(safe.iqty);
                st.store.shops[ku].ware[icky].pval = (qty * charge_loss) as i16;
                let it = &mut tr.items[iu];
                it.pval = (i32::from(it.pval) - qty * charge_loss) as i16;
            }

            // Fix later
            fix = true;

            // Examine the inventory
            tr.notice(st, true);

            // Evaluate the inventory
            let p = tr.power(st);

            // Restore the item
            tr.items[iu] = st.items.safe_items[iu];

            // Restore the store item
            st.store.shops[ku].ware[icky] = st.store.safe_shops[ku].ware[icky];

            // Ignore "bad" sales
            if p < b_p {
                continue;
            }

            // Extract the "price"
            let c = capped_value(&tr.items[iu]);

            // sell cheap items first.  This is done because we may have to
            // buy the item back in some very strange circumstances.
            if p == b_p && c >= b_c {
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
        tr.end(st);
    }

    // Sell something (if useless)
    if b_k >= 0 && b_i >= 0 {
        // Visit that shop
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(b_k as u8)));

        // Sell that item
        st.borg.goal.choose_item(Some(Slot(b_i as i32)));

        // Success
        return true;
    }

    // Assume not
    false
}

/// Sell items to the current shop, if desired
pub fn borg_think_shop_sell(st: &BorgState) -> bool {
    sell_selected(st, false)
}

pub fn sell_one_selected(st: &BorgState) -> bool {
    sell_selected(st, true)
}

fn sell_selected(st: &BorgState, one: bool) -> bool {
    // Sell something if requested
    if let (true, Some(slot)) = (st.borg.goal.shop_raw() == st.think.shop_num, st.borg.goal.item.0) {
        let idx = slot.0 as usize;
        let item = st.items.items[idx];

        let qty = if one { 1 } else { borg_min_item_quantity(&Means::of(st), &item) };

        // Log
        let mut note = b"# Selling ".to_vec();
        note.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
        borg_note_bytes(&st.log, &note);

        // Sell an item
        borg_execute(&st.cmds, Command::Sell);

        // Sell the desired item
        borg_execute(&st.cmds, Command::ChoosePack(slot));

        // Sell a single item
        if st.items.items[idx].iqty > 1 || qty >= 2 {
            // C types a count of two to five; otherwise it accepts the default.
            if (2..=5).contains(&qty) {
                borg_execute(&st.cmds, Command::Quantity(qty));
            } else {
                borg_execute(&st.cmds, Command::Accept);
            }
        }

        // Mega-Hack -- Accept the price
        if st.borg.goal.shop != Some(crate::borg_types::ShopIdx::HOME) {
            borg_execute(&st.cmds, Command::Accept);
            borg_execute(&st.cmds, Command::Escape);
            borg_execute(&st.cmds, Command::Escape);
            borg_execute(&st.cmds, Command::Escape);
        }

        // Mark our last item sold
        let item = st.items.items[idx];
        let shop = i32::from(st.borg.goal.shop_raw());
        borg_record(&st.cmds, Record::Sold(crate::borg_store_buy::Deal::of(&item, shop)));

        // The purchase is complete
        borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

        // Increment our anti-bounce count to avoid loops
        borg_record(&st.cmds, Record::Bounce);

        // I'm not in a store
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        borg_record(&st.cmds, Record::InShop(false));
        // Success
        return true;
    }

    // Nope
    false
}

/// Write a sale into `sold_item_*` (the executor, O20).
pub(crate) fn remember_sold(s: &mut StoreSellState, deal: crate::borg_store_buy::Deal) {
    if s.sold_item_nxt >= 9 {
        s.sold_item_nxt = 0;
    }
    let nxt = s.sold_item_nxt as usize;
    s.sold_item_pval[nxt] = deal.pval;
    s.sold_item_tval[nxt] = deal.tval;
    s.sold_item_sval[nxt] = deal.sval;
    s.sold_item_store[nxt] = deal.store;
    if cfg!(feature = "vanilla-angband") {
        s.sold_item_num = s.sold_item_nxt;
    }
    s.sold_item_nxt += 1;
    if !cfg!(feature = "vanilla-angband") && s.sold_item_num < s.sold_item_nxt {
        s.sold_item_num = s.sold_item_nxt;
    }
}

/// Minimum stack value for the sell count. Low character levels override
/// the usual clamp and the deep-dungeon floor, in donor order.
fn sell_count_greed(gold: i32, clevel: i32, max_depth: i32) -> i32 {
    let gold_share = (i64::from(gold) / 100) as i32;
    match clevel {
        ..=4 => gold_share,
        5..=9 => gold_share + 5,
        10..=12 => gold_share + 10,
        13..=14 => gold_share + 20,
        15..=19 => gold_share + 35,
        20..=24 => gold_share + 50,
        _ if max_depth >= 50 => 75_000,
        _ => (gold_share + 100).clamp(1000, 25_000),
    }
}

/// Count the number of items worth "selling"
///
/// This determines the choice of stairs.
pub fn borg_count_sell(st: &mut BorgState) -> i32 {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_count_sell_in(st, &mut tr);
    tr.finish(st);
    r
}

/// `borg_count_sell` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_count_sell_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials) -> i32 {
    let mut k: i32 = 0;

    let initial_view = tr.view(st);
    let greed = sell_count_greed(
        initial_view.borg.tr(BI_GOLD),
        initial_view.borg.tr(BI_CLEVEL),
        initial_view.borg.tr(BI_MAXDEPTH),
    );

    // Count "sellable" items
    for i in 0..pack_size() {
        let sv_qty = match sell_count_candidate(&tr.view(st), &st.game, &st.store, &st.item_val, Slot(i), greed) {
            SellCountCandidate::Skip => continue,
            SellCountCandidate::ReturnZero => return 0,
            SellCountCandidate::Trial(quantity) => quantity,
        };

        // Only mark things as sellable if getting rid of them doesn't reduce
        // our power much.
        tr.item_mut(i).iqty = 0;
        tr.notice(st, true);
        let p = tr.power(st);
        tr.item_mut(i).iqty = sv_qty;

        if p.wrapping_add(50) < st.borg.power {
            continue;
        }

        // Count remaining items
        k += 1;
    }
    // reset the results
    tr.end(st);

    // Result
    k
}

#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
enum SellCountCandidate {
    Skip,
    ReturnZero,
    Trial(u8),
}

/// Check this slot against the current trial view before changing its quantity.
fn sell_count_candidate(
    me: &Me,
    game: &crate::game_view::LiveGame,
    store: &crate::borg_store::StoreState,
    iv: &crate::borg_item_val::ItemValState,
    slot: Slot,
    greed: i32,
) -> SellCountCandidate {
    let item = &me.items[slot.ix()];
    let tval = u32::from(item.tval);
    let sval = i32::from(item.sval);

    // Skip empty items
    if item.iqty == 0 {
        return SellCountCandidate::Skip;
    }

    // Skip "crappy" items
    if item.value <= 0 {
        return SellCountCandidate::Skip;
    }

    // skip our swap weapon
    if is_swap_as(me, slot.0) {
        return SellCountCandidate::Skip;
    }

    // Don't sell my ammo
    if i32::from(item.tval) == me.borg.tr(BI_AMMO_TVAL) {
        return SellCountCandidate::Skip;
    }

    // Don't sell my books
    if game.can_browse(crate::borg_types::KindIdx(item.kind as u16)) {
        return SellCountCandidate::Skip;
    }

    // Never sell valuable non-id'd items
    // unless you have a stack, in which case, sell one to ID them
    if borg_item_note_needs_id_as(store, me, item) {
        // note if we have more than one
        if !borg_has_mutiple_as(me, slot) {
            // the stock Borg returns a count of 0 here (0060, #502)
            if cfg!(feature = "vanilla-angband") {
                return SellCountCandidate::ReturnZero;
            }
            return SellCountCandidate::Skip;
        }
    }

    // Don't sell my needed potion/wands/staff/scroll collection
    if (tval == TV_POTION && sval == iv.sv_potion_cure_serious)
        || (tval == TV_POTION && sval == iv.sv_potion_cure_critical)
        || (tval == TV_POTION && sval == iv.sv_potion_healing)
        || (tval == TV_POTION && sval == iv.sv_potion_star_healing)
        || (tval == TV_POTION && sval == iv.sv_potion_life)
        || (tval == TV_POTION && sval == iv.sv_potion_speed)
        || (tval == TV_STAFF && sval == iv.sv_staff_teleportation)
        || (tval == TV_WAND && sval == iv.sv_wand_drain_life)
        || (tval == TV_WAND && sval == iv.sv_wand_annihilation)
        || (tval == TV_SCROLL && sval == iv.sv_scroll_teleport)
    {
        return SellCountCandidate::Skip;
    }
    // Obtain the base price
    let price = capped_value(item);

    // Skip cheap "known" (or "average") items
    if price * i32::from(item.iqty) < greed && !borg_item_note_needs_id_as(store, me, item) {
        return SellCountCandidate::Skip;
    }

    SellCountCandidate::Trial(item.iqty)
}

/// Allocate `test_item` / `best_item` (`borg_init_store_sell`).
pub fn borg_init_store_sell(st: &mut BorgState) {
    borg_free_store_sell(st);

    let sim = usize::from(crate::knowledge::z_info().store_inven_max);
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

    fn blank() -> borg_item {
        crate::borg_item::blank_item()
    }

    #[test]
    fn store_buys_tables() {
        // the store tables do not read the options for these kinds
        let game = crate::game_view::GameView::default();
        let mut it = blank();
        it.tval = TV_FLASK as u8;
        assert!(borg_store_buys(&game, &it, 0));
        assert!(!borg_store_buys(&game, &it, 1));
        it.tval = TV_MAGIC_BOOK as u8;
        assert!(borg_store_buys(&game, &it, 3));
        assert!(borg_store_buys(&game, &it, 5));
        assert!(!borg_store_buys(&game, &it, 7));
        assert!(!borg_store_buys(&game, &it, -1));
        it.tval = TV_DRAG_ARMOR as u8;
        assert!(borg_store_buys(&game, &it, 1));
        assert!(!borg_store_buys(&game, &it, 2));
    }

    #[test]
    fn default_state_matches_c_initialisers() {
        let s = StoreSellState::default();
        assert_eq!(s.sold_item_num, -1);
        assert_eq!(s.sold_item_nxt, 0);
        assert!(s.test_item.is_empty() && s.best_item.is_empty());
    }
}

#[cfg(test)]
mod engine_free_tests {
    //! Selling on the test state (Track O2, O15): which item the Borg
    //! chooses to sell and to which shop, from a pack the tests fill, the
    //! trials leaving the Borg's records as they found them.
    use super::{sell_count_candidate, SellCountCandidate};
    use crate::borg_danger::Me;
    use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
    use crate::borg_headers::borg_trait_h::{BI_ACLW, BI_APHASE, BI_GOLD};
    use crate::game_view::{ObjectAnswer, ObjectAt, ObjectQuery, Objects};
    use crate::state::BorgState;
    use crate::test_state::{carry, snapshot, think_before_dungeon, warrior_in_a_room};
    use crate::test_tables::{KIND_CLW, KIND_CSW, KIND_PHASE, SV_POTION_CLW, SV_SCROLL_PHASE, STORE_INVEN_MAX};

    /// The Alchemist: the fifth shop of store.txt, index 4, the one that
    /// buys potions and scrolls (borg_store_buys).
    const ALCHEMIST: i16 = 4;

    /// The warrior carrying, in slot 0, two potions it has never tried (not
    /// aware, so not identified, and worth nothing as far as it knows) when
    /// `unknown`, and in slot 1 three Potions of Cure Light Wounds worth 20
    /// gold each.
    fn warrior(unknown: bool) -> BorgState {
        let mut st = warrior_in_a_room();
        st.item_val.sv_potion_cure_light = i32::from(SV_POTION_CLW);
        if unknown {
            carry(&mut st, 0, KIND_CSW, 2, "2 Grey Potions");
            st.items.items[0].aware = false;
            st.items.items[0].ident = false;
            st.items.items[0].value = 0;
        }
        carry(&mut st, 1, KIND_CLW, 3, "3 Potions of Cure Light Wounds");
        snapshot(&mut st);
        think_before_dungeon(&mut st);
        st
    }

    /// Run the sell check; return whether it chose a sale, and check the
    /// trials left the records as they were.
    fn sell_useless(st: &mut BorgState) -> bool {
        let pack_size = usize::from(crate::knowledge::z_info().pack_size);
        st.game.objects = Objects::known(st.items.items[..pack_size].iter().enumerate()
            .filter(|(_, item)| item.iqty > 0 && item.value > 0)
            .map(|(slot, _)| ((ObjectAt::Pack(slot), ObjectQuery::WorthlessSale), Some(ObjectAnswer::Number(0)))));
        let (items, power, clw) = (st.items.items.clone(), st.borg.power, st.borg.tr(BI_ACLW));
        let chose = super::borg_think_shop_sell_useless(st);
        assert!(st.items.items.iter().zip(items.iter()).all(|(a, b)| a.iqty == b.iqty && a.sval == b.sval));
        assert_eq!((st.borg.power, st.borg.tr(BI_ACLW)), (power, clw));
        chose
    }

    #[test]
    fn an_untried_potion_is_sold_to_the_alchemist() {
        // Selling is the only way to learn what an untried potion is
        // (borg_good_sell); without it the Borg's power is the same, so it
        // is a sale that loses nothing. So is a Cure Light Wounds potion at
        // level 10 (below), but of two sales that lose nothing the cheaper
        // comes first, and the untried potion is worth nothing as far as
        // the Borg knows.
        let mut st = warrior(true);
        assert!(sell_useless(&mut st));
        assert_eq!((st.borg.goal.shop_raw(), st.borg.goal.item.raw()), (ALCHEMIST, 0));
    }

    #[test]
    fn a_level_10_warrior_sells_its_cure_light_wounds() {
        // borg_power rewards Cure Light Wounds potions only below level 8
        // and Cure Critical only above level 10: at level 10 neither counts,
        // and the light potions are a sale that loses nothing.
        let mut st = warrior(false);
        assert_eq!(st.borg.tr(BI_ACLW), 3);
        assert!(sell_useless(&mut st));
        assert_eq!((st.borg.goal.shop_raw(), st.borg.goal.item.raw()), (ALCHEMIST, 1));
    }

    #[test]
    fn phase_door_is_kept() {
        // borg_power rewards up to eight Phase Door scrolls at any level:
        // selling one would lower the power, so no sale.
        let mut st = warrior_in_a_room();
        st.item_val.sv_scroll_phase_door = i32::from(SV_SCROLL_PHASE);
        carry(&mut st, 0, KIND_PHASE, 4, "4 Scrolls of Phase Door");
        snapshot(&mut st);
        think_before_dungeon(&mut st);
        assert_eq!(st.borg.tr(BI_APHASE), 4);
        assert!(!sell_useless(&mut st));
    }

    #[test]
    fn nothing_is_sold_to_a_full_shop() {
        // A shop whose last ware slot is taken is full; only the Alchemist
        // buys potions, so there is no sale.
        let mut st = warrior(true);
        let last = usize::from(STORE_INVEN_MAX) - 1;
        st.store.shops[ALCHEMIST as usize].ware[last].iqty = 1;
        snapshot(&mut st);
        assert!(!sell_useless(&mut st));
    }

    #[test]
    fn sale_hold_refreshes_the_restored_pack_only_when_the_gold_gate_allows_it() {
        for (stacks, gold, held) in [(12, 24_999, false), (13, 24_999, true), (13, 25_000, false)] {
            let mut st = warrior(false);
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
            for slot in 0..stacks {
                carry(&mut st, slot, KIND_CLW, 10, "Cure Light Wounds");
                st.items.items[slot].value = 1000;
            }
            snapshot(&mut st);
            think_before_dungeon(&mut st);
            let expected_clw = st.borg.tr(BI_ACLW);
            assert_eq!(expected_clw, stacks as i32 * 10);
            st.borg.trait_[BI_ACLW as usize] = 1;
            st.borg.trait_[BI_GOLD as usize] = gold;
            let power = st.borg.power;

            assert_eq!(crate::borg_trip::legacy_sale_hold(&mut st), held, "stacks={stacks}, gold={gold}");
            assert_eq!(st.borg.tr(BI_ACLW), if gold == 25_000 { 1 } else { expected_clw });
            assert!(st.items.items[..stacks].iter().all(|item| item.iqty == 10));
            assert_eq!(st.borg.power, power);
        }
    }

    #[test]
    fn sell_count_greed_preserves_the_level_depth_and_gold_boundaries() {
        for (level, expected) in [
            (4, 321), (5, 326), (9, 326), (10, 331), (12, 331),
            (13, 341), (14, 341), (15, 356), (19, 356), (20, 371), (24, 371),
        ] {
            for depth in [49, 50] {
                assert_eq!(super::sell_count_greed(32_199, level, depth), expected);
            }
        }
        assert_eq!(super::sell_count_greed(0, 25, 49), 1000);
        assert_eq!(super::sell_count_greed(90_100, 25, 49), 1001);
        assert_eq!(super::sell_count_greed(2_489_999, 25, 49), 24_999);
        assert_eq!(super::sell_count_greed(2_490_100, 25, 49), 25_000);
        assert_eq!(super::sell_count_greed(0, 25, 50), 75_000);
        assert_eq!(super::sell_count_greed(-199, 4, 49), -1);
    }

    #[test]
    fn sell_count_candidate_preserves_filter_precedence_and_price_boundaries() {
        use SellCountCandidate::{ReturnZero, Skip, Trial};

        let mut st = warrior(false);
        carry(&mut st, 0, KIND_CSW, 1, "Cure Serious Wounds");
        let potion_sval = i32::from(st.items.items[0].sval);
        let singleton = if cfg!(feature = "vanilla-angband") { ReturnZero } else { Skip };
        // Each case uses the same slot and a price floor of 20 gold per stack.
        for (case, quantity, value, needs_id, needed, expected) in [
            ("empty", 0, 100, true, true, Skip),
            ("zero value", 1, 0, true, true, Skip),
            ("negative value", 1, -1, true, true, Skip),
            ("unidentified needed singleton", 1, 100, true, true, singleton),
            ("unidentified needed stack", 2, 100, true, true, Skip),
            ("identified needed singleton", 1, 100, false, true, Skip),
            ("below price floor", 2, 9, false, false, Skip),
            ("at price floor", 2, 10, false, false, Trial(2)),
            ("above price floor", 2, 11, false, false, Trial(2)),
            ("unidentified stack below floor", 2, 1, true, false, Trial(2)),
        ] {
            st.item_val.sv_potion_cure_serious = if needed { potion_sval } else { -1 };
            let item = &mut st.items.items[0];
            item.iqty = quantity;
            item.value = value;
            item.ident = !needs_id;
            item.needs_ident = needs_id;
            let result = sell_count_candidate(
                &Me::of(&st), &st.game, &st.store, &st.item_val, super::Slot(0), 20,
            );
            assert_eq!(result, expected, "{case}");
        }
    }

    #[test]
    fn sell_count_accepts_exactly_fifty_power_loss_and_rejects_more() {
        for (loss, expected_count) in [(49, 1), (50, 1), (51, 0)] {
            let mut st = warrior(false);
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
            let mut formulas = crate::borg_formulas::tests::TestEnv::new(true);
            assert!(!formulas.load(&format!(
                "Power\n[\nreward(value(trait, amt potion clw) * {loss});\n]\n[END FORMULA SECTION]\n"
            )));
            st.formulas = formulas.st.formulas;
            st.formulas_calc = formulas.st.formulas_calc;

            st.items.items[1].iqty = 0;
            snapshot(&mut st);
            think_before_dungeon(&mut st);
            let power_without_potion = st.borg.power;

            st.items.items[1].iqty = 1;
            st.items.items[1].value = 1000;
            snapshot(&mut st);
            think_before_dungeon(&mut st);
            assert_eq!(st.borg.power - power_without_potion, loss);
            let original_power = st.borg.power;

            assert_eq!(super::borg_count_sell(&mut st), expected_count, "power loss {loss}");
            assert_eq!(st.items.items[1].iqty, 1);
            assert_eq!(st.borg.tr(BI_ACLW), 1);
            assert_eq!(st.borg.power, original_power);
        }
    }

    #[test]
    fn sell_count_preserves_the_vanilla_return_with_the_last_trials_traits() {
        let mut st = warrior(false);
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        // The known stack runs a trial first. Stock Angband then returns
        // zero at the unidentified singleton without a restoring notice.
        carry(&mut st, 0, KIND_CLW, 3, "Cure Light Wounds");
        st.items.items[0].value = 1000;
        carry(&mut st, 1, KIND_PHASE, 1, "an unidentified scroll");
        st.items.items[1].value = 1000;
        st.items.items[1].ident = false;
        st.items.items[1].needs_ident = true;
        snapshot(&mut st);
        think_before_dungeon(&mut st);
        assert_eq!(st.borg.tr(BI_ACLW), 3);

        let vanilla = cfg!(feature = "vanilla-angband");
        assert_eq!(super::borg_count_sell(&mut st), if vanilla { 0 } else { 1 });
        assert_eq!(st.items.items[0].iqty, 3);
        assert_eq!(st.items.items[1].iqty, 1);
        assert_eq!(st.borg.tr(BI_ACLW), if vanilla { 0 } else { 3 });
    }
}
