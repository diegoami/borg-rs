//! Port of `borg-store-buy.c`: shopping and buying items or getting them
//! from the home.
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
//! The "what if" evaluations change `st.items.items` and the shop wares in
//! place, call `borg_notice` / `borg_power` / `borg_notice_home` /
//! `borg_power_home`, and restore the slots exactly as C does (struct
//! copies copy the `note` reference (`borg_item::NoteRef`), so a copied
//! item's note reads the live origin's current `desc`, as C's copied
//! pointer does). C's pointer `item` into a ware is read again
//! at each use (`ware`), never cached across a call.

use crate::borg_buy_strategy::{
    buy_identify_enabled, is_learning_candidate, reserve410_unmet, RESERVE410_CURE,
    RESERVE410_PHASE,
};
use crate::borg_home_notice::borg_notice_home;
use crate::borg_home_power::borg_power_home;
use crate::borg_inventory::{borg_first_empty_inventory_slot, borg_slot, borg_wield_slot};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, ESCAPE};
use crate::borg_item::inven_wield;
use crate::borg_magic::{borg_get_book_num, borg_is_dungeon_book, borg_primarily_caster};
use crate::borg_power::borg_power;
use crate::borg_store::{observe_trade_command, queue_trade_keys, trade_preferred, BORG_HOME, SHOP_MENU_ITEMS};
use crate::engine;
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_SELF_SCUM, BORG_VERBOSE};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_ACLW, BI_ACSW, BI_ALITE, BI_APHASE, BI_CCON, BI_CDEX, BI_CINT, BI_CLASS,
    BI_CLEVEL, BI_CSTR, BI_CWIS, BI_DEX_INDEX, BI_FIRST_CURSED, BI_FOOD, BI_GOLD,
    BI_GOOD_W_CHG, BI_ISCUT, BI_ISPOISONED, BI_LIGHT, BI_MAXCLEVEL, BI_QUIVER_SLOTS,
    BI_SAURON_DEAD,
};
use crate::headers::list_object_flags_h::{OF_BURNS_OUT, OF_TAKES_FUEL};
use crate::headers::list_tvals_h::*;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::buying_strategy::Check as BuyCheck;
use crate::track_r::buying_strategy_check as check_buy;
use crate::track_r::effects::Effect;
use crate::track_r::town::{TradeMenu, TradePreference, TradeTrial};

/// borg-store-buy.c globals: the money-scum target (file statics) and the
/// last items bought (to avoid buy/sell loops).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BuyState {
    /// `borg_money_scum_who` (static): the shop of the scum target.
    pub money_scum_who: i32,
    /// `borg_money_scum_ware` (static): the ware of the scum target.
    pub money_scum_ware: i32,
    /// `bought_item_tval`
    pub bought_item_tval: [i32; 10],
    /// `bought_item_sval`
    pub bought_item_sval: [i32; 10],
    /// `bought_item_pval`
    pub bought_item_pval: [i32; 10],
    /// `bought_item_store`
    pub bought_item_store: [i32; 10],
    /// `bought_item_num`: the number of entries in use, newest included
    /// (-1 at start; better-borg-c milestone9 patch 0094).
    pub bought_item_num: i32,
    /// `bought_item_nxt`: the next entry to write.
    pub bought_item_nxt: i32,
}

/// One entry of the "just bought" list: `bought_item_tval/sval/pval/store[i]`.
#[derive(Clone, Copy, Debug)]
pub struct BoughtItem {
    pub tval: i32,
    pub sval: i32,
    pub pval: i32,
    pub store: i32,
}

/// `bought_item_*[i]`; panics past the 10 entries.
pub fn bought_item(st: &BorgState, i: usize) -> BoughtItem {
    let b = &st.buy;
    BoughtItem {
        tval: b.bought_item_tval[i],
        sval: b.bought_item_sval[i],
        pval: b.bought_item_pval[i],
        store: b.bought_item_store[i],
    }
}

impl Default for BuyState {
    fn default() -> Self {
        BuyState {
            money_scum_who: 0,
            money_scum_ware: 0,
            bought_item_tval: [0; 10],
            bought_item_sval: [0; 10],
            bought_item_pval: [0; 10],
            bought_item_store: [0; 10],
            bought_item_num: -1,
            bought_item_nxt: 0,
        }
    }
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `INVEN_LIGHT`
fn inven_light() -> i32 {
    inven_wield() + 5
}

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS)
}

/// `z_info->store_max`
fn store_max() -> i32 {
    i32::from(engine::z_info().store_max)
}

/// `z_info->store_inven_max`
fn store_inven_max() -> i32 {
    i32::from(engine::z_info().store_inven_max)
}

/// `&borg_shops[k].ware[n]`
fn ware(st: &BorgState, k: i32, n: i32) -> &borg_item {
    &st.store.shops[k as usize].ware[n as usize]
}

/// `&mut borg_shops[k].ware[n]`
fn ware_mut(st: &mut BorgState, k: i32, n: i32) -> &mut borg_item {
    &mut st.store.shops[k as usize].ware[n as usize]
}

/// `memcpy(&borg_shops[k].ware[n], &borg_safe_shops[k].ware[n], ...)`
fn restore_ware(st: &mut BorgState, k: i32, n: i32) {
    st.store.shops[k as usize].ware[n as usize] = st.store.safe_shops[k as usize].ware[n as usize];
}

/// `memcpy(&borg_items[to], &borg_safe_shops[k].ware[n], ...)`
fn item_from_safe_ware(st: &mut BorgState, to: i32, k: i32, n: i32) {
    st.items.items[to as usize] = st.store.safe_shops[k as usize].ware[n as usize];
}

/// `memcpy(&borg_items[to], &safe_items[from], ...)`
fn item_from_safe(st: &mut BorgState, to: i32, from: i32) {
    st.items.items[to as usize] = st.items.safe_items[from as usize];
}

/// `borg_items[i]`
fn item_mut(st: &mut BorgState, i: i32) -> &mut borg_item {
    &mut st.items.items[i as usize]
}

/// `tval == TV_STAFF || tval == TV_WAND`
fn is_device(tval: u8) -> bool {
    let t = u32::from(tval);
    t == TV_STAFF || t == TV_WAND
}

/// `obj_kind_can_browse(&k_info[item->kind])`
fn can_browse(item: &borg_item) -> bool {
    engine::obj_kind_can_browse(item.kind as usize)
}

/// `iqty -= qty` on an `uint8_t`.
fn sub_iqty(q: &mut u8, qty: i32) {
    *q = (i32::from(*q) - qty) as u8;
}

/// `borg_note(format(before "%s" after, item->desc))`
fn note_desc(st: &mut BorgState, before: &str, item: &borg_item, after: &str) {
    let mut s = before.as_bytes().to_vec();
    s.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
    s.extend_from_slice(after.as_bytes());
    borg_note_bytes(st, &s);
}

/// `borg_min_item_quantity(&borg_shops[k].ware[n])` (borg-store-sell.c),
/// on the ware as it is now.
fn min_quantity(st: &mut BorgState, k: i32, n: i32) -> i32 {
    let w = *ware(st, k, n);
    crate::borg_store_sell::borg_min_item_quantity(st, &w)
}

/// Decide whether to buy a store ware and apply any money-scumming target.
fn borg_good_buy(st: &mut BorgState, who: i32, ware_n: i32) -> bool {
    good_buy_with(st, who, ware_n, &BuyQueries {
        can_browse,
        dungeon_book: borg_is_dungeon_book,
        book_number: borg_get_book_num,
        pack_size: || usize::from(engine::z_info().pack_size),
        primarily_caster: borg_primarily_caster,
        dex_safe: engine::adj_dex_safe,
        note: note_desc,
    })
}

struct BuyQueries {
    can_browse: fn(&borg_item) -> bool,
    dungeon_book: fn(i32, i32) -> bool,
    book_number: fn(i32) -> i32,
    pack_size: fn() -> usize,
    primarily_caster: fn() -> bool,
    dex_safe: fn(usize) -> i32,
    note: fn(&mut BorgState, &str, &borg_item, &str),
}

fn good_buy_with(st: &mut BorgState, who: i32, ware_n: i32, queries: &BuyQueries) -> bool {
    use crate::track_r::store_buy_eligibility::{Buyer, Decision, Probe};

    let item = *ware(st, who, ware_n);
    let b = &st.borg;
    let sval = i32::from(item.sval);
    let buyer = Buyer {
        level: b.tr(BI_CLEVEL),
        max_level: b.tr(BI_MAXCLEVEL),
        class: b.tr(BI_CLASS),
        gold: b.tr(BI_GOLD),
        cursed_item: b.tr(BI_FIRST_CURSED) != 0,
        stats: [BI_CSTR, BI_CINT, BI_CWIS, BI_CDEX, BI_CCON].map(|index| b.tr(index)),
        light_sources: b.tr(BI_ALITE),
        light: b.tr(BI_LIGHT),
        food: b.tr(BI_FOOD) + i32::from(st.home.num_food),
        self_scum: st.cfg(BORG_SELF_SCUM) != 0,
    };
    let decision = track_r::store_buy_eligibility(
        &buyer, &item, who, &st.item_val,
        |probe| match probe {
            Probe::CanBrowse => (queries.can_browse)(&item),
            Probe::DungeonBook => (queries.dungeon_book)(i32::from(item.tval), sval),
            Probe::HasDigger => (0..(queries.pack_size)())
                .any(|slot| u32::from(st.items.items[slot].tval) == TV_DIGGING),
            Probe::PrimarilyCaster => (queries.primarily_caster)(),
        },
        || i32::from(b.amt_book[(queries.book_number)(sval) as usize]),
        || (queries.dex_safe)(b.tr(BI_DEX_INDEX) as usize),
        (0..st.store_sell.sold_item_num).map(|p| crate::borg_store_sell::sold_item(st, p as usize)),
    );
    match decision {
        Decision::Reject => false,
        Decision::RecentlySold => {
            if st.cfg(BORG_VERBOSE) != 0 {
                (queries.note)(st, "# Choosing not to buy back ", &item, "");
            }
            false
        }
        Decision::Buy => true,
        Decision::BuyAndSetScumTarget => {
            st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = item.cost;
            st.buy.money_scum_who = who;
            st.buy.money_scum_ware = ware_n;
            true
        }
    }
}

/// Point the Borg at one shop ware for purchase. A pending pack-sale goal
/// (`goal.item`) is cleared first: `borg_think_shop_sell` would otherwise sell
/// it on entering the chosen shop instead of buying the ware.
fn set_buy_goal(st: &mut BorgState, k: i32, n: i32) {
    st.borg.goal.item = -1;
    st.borg.goal.shop = k as i16;
    st.borg.goal.ware = n as i16;
}

/// Buy the cheapest affordable deficit toward the experimental #410 reserve.
/// While that reserve is unmet, every other purchase in this function is
/// suppressed. This is deliberately opt-in: upstream rejected the strict
/// policy after its declared survival/progress margins failed (borg-rs#25).
fn borg_buy_reserve410(st: &mut BorgState) -> bool {
    let need_phase = RESERVE410_PHASE - st.borg.tr(BI_APHASE);
    let held_cure = st.borg.tr(BI_ACLW) + st.borg.tr(BI_ACSW) + st.borg.tr(BI_ACCW);
    let need_cure = RESERVE410_CURE - held_cure;
    let mut b_kr = -1;
    let mut b_nr = -1;
    let mut b_cr = 0;

    for k in 0..(store_max() - 1) {
        for n in 0..store_inven_max() {
            let item = *ware(st, k, n);
            if item.iqty == 0 || !borg_good_buy(st, k, n) {
                continue;
            }

            let tval = u32::from(item.tval);
            let sval = i32::from(item.sval);
            let phase_item = need_phase > 0 && tval == TV_SCROLL && sval == st.item_val.sv_scroll_phase_door;
            let healing_item = need_cure > 0
                && tval == TV_POTION
                && (sval == st.item_val.sv_potion_cure_light
                    || sval == st.item_val.sv_potion_cure_serious
                    || sval == st.item_val.sv_potion_cure_critical);
            if !check_buy(
                BuyCheck::MissingStock { phase_item, healing_item, phase_needed: need_phase, cures_needed: need_cure },
            ) {
                continue;
            }
            let gold = st.borg.tr(BI_GOLD);
            let price = item.cost;
            let best = (b_kr >= 0).then_some(b_cr);
            if !check_buy(BuyCheck::Preferred { gold, price, best }) {
                continue;
            }
            b_kr = k;
            b_nr = n;
            b_cr = item.cost;
        }
    }

    if b_kr >= 0 {
        set_buy_goal(st, b_kr, b_nr);
        track_r::observe(Effect::ConfiguredPurchase { learning: false });
        return true;
    }

    // Unaffordable or out of stock: retain the gold rather than spending it
    // on the old valuation's gear. This strictness is part of the experiment,
    // including the trade-off recorded by the rejected upstream cohorts.
    false
}

/// Buy one affordable still-unaware kind from the small #27 learning list.
/// Failure is deliberately non-blocking: the old valuation runs next.
fn borg_buy_identify(st: &mut BorgState) -> bool {
    let mut b_k = -1;
    let mut b_n = -1;
    let mut b_cost = 0;

    for k in 0..(store_max() - 1) {
        for n in 0..store_inven_max() {
            let item = *ware(st, k, n);
            if item.iqty == 0 || !borg_good_buy(st, k, n) || !is_learning_candidate(st, &item) {
                continue;
            }
            let gold = st.borg.tr(BI_GOLD);
            let price = item.cost;
            let best = (b_k >= 0).then_some(b_cost);
            if !check_buy(BuyCheck::Preferred { gold, price, best }) {
                continue;
            }
            b_k = k;
            b_n = n;
            b_cost = item.cost;
        }
    }

    if b_k >= 0 {
        let item = *ware(st, b_k, b_n);
        note_desc(st, "# Learning '", &item, "'");
        set_buy_goal(st, b_k, b_n);
        track_r::observe(Effect::ConfiguredPurchase { learning: true });
        return true;
    }
    false
}

/// Step 3 -- buy "useful" things from a shop (to be used)
/// (`borg_think_shop_buy_useful`).
pub fn borg_think_shop_buy_useful(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);

    let mut b_k: i32 = -1;
    let mut b_n: i32 = -1;
    let mut b_c: i32 = 0;

    let mut fix = false;

    /* Require one empty slot */
    if hole == -1 {
        return false;
    }

    /* Already have a target 9-4-05*/
    if st.borg.goal.ware != -1 {
        return false;
    }

    // Post-M10 family variant: only an explicitly selected reserve410 changes
    // this decision. `current` goes straight to the v10 valuation below.
    if reserve410_unmet(st) {
        return borg_buy_reserve410(st);
    }
    if buy_identify_enabled(st) && borg_buy_identify(st) {
        return true;
    }

    /* Extract the "power" */
    let mut b_p: i32 = st.borg.power;

    /* Check the shops */
    for k in 0..(store_max() - 1) {
        /* If I am bad shape up, only see certain stores */
        if (st.borg.tr(BI_LIGHT) == 0 || st.borg.tr(BI_FOOD) == 0)
            && k != 0
            && k != BORG_HOME as i32
            && !(st.borg.tr(BI_FOOD) == 0 && k == 4)
        {
            continue;
        }
        /* Cures for poison and cuts are sold in the Alchemy shop */
        if (st.borg.tr(BI_ISCUT) != 0 || st.borg.tr(BI_ISPOISONED) != 0) && k != 4 {
            continue;
        }

        /* Scan the wares */
        for n in 0..store_inven_max() {
            /* Skip empty items */
            if ware(st, k, n).iqty == 0 {
                continue;
            }

            /* Skip "bad" buys */
            if !borg_good_buy(st, k, n) {
                continue;
            }

            /* Attempting to scum money, don't buy other stuff unless it is our
             * home or food-store */
            if st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] != 0
                && (k != st.buy.money_scum_who || n != st.buy.money_scum_ware)
            {
                continue;
            }

            /* Require "sufficient" cash */
            if st.borg.tr(BI_GOLD) < ware(st, k, n).cost {
                continue;
            }

            let tval = u32::from(ware(st, k, n).tval);
            let sval = i32::from(ware(st, k, n).sval);

            /* Special check for 'immediate shopping' */
            if st.borg.tr(BI_FOOD) == 0
                && tval != TV_FOOD
                && !(tval == TV_SCROLL && sval == st.item_val.sv_scroll_satisfy_hunger)
            {
                continue;
            }

            /* Don't fill up on attack wands, its ok to buy a few */
            if tval == TV_WAND
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud)
                && st.borg.tr(BI_GOOD_W_CHG) > 40
            {
                continue;
            }

            /* These wands are not useful later on, we need beefier attacks */
            if tval == TV_WAND
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud)
                && st.borg.tr(BI_MAXCLEVEL) > 30
            {
                continue;
            }

            /* Save the number to trade */
            let qty = min_quantity(st, k, n);

            /* Remove one item from shop (sometimes) */
            sub_iqty(&mut ware_mut(st, k, n).iqty, qty);

            let mut slot: i32 = -1;

            /* require two empty slots to buy things to wield */
            if (hole + 1) < pack_slots(st) {
                /* Obtain "slot" */
                slot = borg_wield_slot(ware(st, k, n));

                /* XXX what if the item is a ring?  we have 2 ring slots --- copy it
                 * from the Home code */

                /* special cases for buying torches */
                if tval == TV_LIGHT && sval == st.item_val.sv_light_torch {
                    let light = &st.items.items[inven_light() as usize];

                    /* the borg will not replace his Brightness Torch with a plain one,
                     * so it ends up not buying any torches.  Force plain torches for
                     * purchase to be seen as fuel only
                     */
                    if engine::flag_has(&light.flags, OF_BURNS_OUT as i32) {
                        slot = -1;
                    }

                    /* the borg will buy torches to replace a lantern when he should
                     *  just refuel the lantern.  Again, make the torches just go to
                     *  inventory rather than equipment.
                     */
                    if i32::from(light.sval) == st.item_val.sv_light_lantern
                        && engine::flag_has(&light.flags, OF_TAKES_FUEL as i32)
                    {
                        slot = -1;
                    }
                }

                /* Hack, we keep diggers as a back-up, not to
                 * replace our current weapon
                 */
                if tval == TV_DIGGING {
                    slot = -1;
                }
            }

            let p: i32;

            /* Consider new equipment */
            if slot >= 0 {
                /* Move equipment into inventory */
                item_from_safe(st, hole, slot);

                /* Move new item into equipment */
                item_from_safe_ware(st, slot, k, n);

                /* Only a single item */
                item_mut(st, slot).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                crate::borg_trait::borg_notice(st, true);

                /* Evaluate the inventory */
                p = borg_power(st);

                /* Restore old item */
                item_from_safe(st, slot, slot);

                /* restore the hole */
                item_mut(st, hole).iqty = 0;
            }
            /* Consider new inventory */
            else {
                /* Move new item into inventory */
                item_from_safe_ware(st, hole, k, n);

                /* Only a single item */
                item_mut(st, hole).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                crate::borg_trait::borg_notice(st, true);

                /* Evaluate the equipment */
                p = borg_power(st);
            }

            /* Restore hole */
            item_mut(st, hole).iqty = 0;

            /* Restore shop item */
            restore_ware(st, k, n);

            /* Obtain the "cost" of the item */
            let c = ware(st, k, n).cost.wrapping_mul(qty);

            if track_r::observing() {
                track_r::observe(Effect::TradeTrial {
                    trial: TradeTrial::Buy,
                    inventory_restored: st.items.items[hole as usize].iqty == 0
                        && (slot < 0 || st.items.items[slot as usize] == st.items.safe_items[slot as usize]),
                    ware_restored: *ware(st, k, n) == st.store.safe_shops[k as usize].ware[n as usize],
                });
            }
            if !trade_preferred(TradePreference {
                trial: TradeTrial::Buy,
                candidate_power: p,
                best_power: b_p,
                candidate_cost: c,
                best_cost: b_c,
            }) {
                continue;
            }

            /* Save the item and cost */
            b_k = k;
            b_n = n;
            b_p = p;
            b_c = c;
        }
    }

    /* Examine the inventory */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* Buy something */
    if (b_k >= 0) && (b_n >= 0) {
        /* Visit that shop */
        st.borg.goal.shop = b_k as i16;

        /* Buy that item */
        st.borg.goal.ware = b_n as i16;

        /* Success */
        return true;
    }

    /* Nope */
    false
}

/// Step 4 -- buy "useful" things from the home (to be used)
/// (`borg_think_home_buy_useful`).
pub fn borg_think_home_buy_useful(st: &mut BorgState) -> bool {
    let home = BORG_HOME as i32;
    let mut b_n: i32 = -1;
    // these keep their values from one ware to the next, as in C
    let mut charge_each: i32 = 0;
    let mut p_left: i32 = 0;
    let mut p_right: i32 = 0;

    let mut fix = false;

    /* Extract the "power" */
    let mut b_p: i32 = st.borg.power;

    /* Scan the home */
    for n in 0..store_inven_max() {
        /* Skip empty items */
        if ware(st, home, n).iqty == 0 {
            continue;
        }

        let tval = ware(st, home, n).tval;
        let sval = ware(st, home, n).sval;

        /* Skip it if I just sold it */
        let mut skip_it = false;
        let mut i = 0;
        while i < st.store_sell.sold_item_num {
            let (s_tval, s_sval, _) = crate::borg_store_sell::sold_item(st, i as usize);
            if s_tval == i32::from(tval) && s_sval == i32::from(sval) {
                if st.core.cfg[BORG_VERBOSE as usize] != 0 {
                    let w = *ware(st, home, n);
                    note_desc(st, "# Choosing not to buy back '", &w, "' from home.");
                }
                skip_it = true;
            }
            i += 1;
        }
        if skip_it {
            continue;
        }

        /* Reset the 'hole' in case it was changed by the last stacked item.*/
        let mut hole = borg_first_empty_inventory_slot(st);
        if hole == -1 {
            continue;
        }

        /* for wands and staffs adjust charges */
        if is_device(tval) {
            let w = ware(st, home, n);
            charge_each = i32::from(w.pval) / i32::from(w.iqty);
        }

        /* Save the number */
        let qty = min_quantity(st, home, n);

        /* Remove one item from shop (sometimes) */
        sub_iqty(&mut ware_mut(st, home, n).iqty, qty);

        /* for wands and staffs adjust charges */
        if is_device(tval) {
            let w = ware_mut(st, home, n);
            w.pval = (i32::from(w.pval) - qty * charge_each) as i16;
        }

        /* Obtain "slot" */
        let slot = borg_wield_slot(ware(st, home, n));
        let stack = borg_slot(st, i32::from(tval), i32::from(sval));

        /* Consider new equipment-- Must check both ring slots */
        let mut p: i32 = 0;
        if slot >= 0 {
            /* Require two empty slots */
            if hole == -1 || (hole + 1) >= pack_slots(st) {
                /* Restore shop item */
                restore_ware(st, home, n);
                continue;
            }

            /* Check Rings */
            if slot == inven_left() {
                /* First Check Left Hand */

                /* special curse check for left ring */
                if !st.items.items[inven_left() as usize].one_ring {
                    /* Move equipment into inventory */
                    item_from_safe(st, hole, slot);

                    /* Move new item into equipment */
                    item_from_safe_ware(st, slot, home, n);

                    /* Only a single item */
                    item_mut(st, slot).iqty = 1;

                    /* Fix later */
                    fix = true;

                    /* Examine the inventory */
                    crate::borg_trait::borg_notice(st, true);

                    /* Evaluate the inventory */
                    p_left = borg_power(st);

                    /* Restore old item */
                    item_from_safe(st, slot, slot);
                }

                /* Second Check Right Hand */
                /* special curse check for right ring */
                if !st.items.items[inven_right() as usize].one_ring {
                    /* Move equipment into inventory */
                    item_from_safe(st, hole, inven_right());

                    /* Move new item into equipment */
                    item_from_safe_ware(st, inven_right(), home, n);

                    /* Only a single item */
                    item_mut(st, inven_right()).iqty = qty as u8;

                    /* Fix later */
                    fix = true;

                    /* Examine the inventory */
                    crate::borg_trait::borg_notice(st, true);

                    /* Evaluate the inventory */
                    p_right = borg_power(st);

                    /* Restore old item */
                    item_from_safe(st, inven_right(), inven_right());
                }

                /* Is this ring better than one of mine? */
                p = if p_right < p_left { p_left } else { p_right };

                /* Restore hole */
                item_from_safe(st, hole, hole);
            } else {
                /* non rings */

                /* Move equipment into inventory */
                item_from_safe(st, hole, slot);

                /* Move new item into equipment */
                item_from_safe_ware(st, slot, home, n);

                /* Only a single item */
                item_mut(st, slot).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                crate::borg_trait::borg_notice(st, true);

                /* Evaluate the inventory */
                p = borg_power(st);

                /* Restore old item */
                item_from_safe(st, slot, slot);
            }
        }

        /* Consider new inventory.*/
        /* note, we may grab an equip able if, for example, we want to ID it */
        if p <= b_p {
            /* Restore hole if we are trying an item in inventory that didn't
             * work equipped */
            if slot >= 0 {
                item_mut(st, hole).iqty = 0;
            }

            if stack != -1 {
                hole = stack;
            }

            /* Require two empty slots */
            if stack == -1 && (hole == -1 || (hole + 1) >= pack_slots(st)) {
                /* Restore shop item */
                restore_ware(st, home, n);
                continue;
            }

            /* Move new item into inventory */
            item_from_safe_ware(st, hole, home, n);

            /* Is this new item merging into an existing stack? */
            if stack != -1 {
                /* Add a quantity to the stack */
                let safe_qty = i32::from(st.items.safe_items[hole as usize].iqty);
                item_mut(st, hole).iqty = (safe_qty + qty) as u8;

                /* for wands and staffs adjust charges */
                if is_device(ware(st, home, n).tval) {
                    let it = item_mut(st, hole);
                    it.pval = (i32::from(it.pval) + qty * charge_each) as i16;
                }
            } else {
                /* Only a single item */
                item_mut(st, hole).iqty = qty as u8;

                /* for wands and staffs adjust charges */
                if is_device(ware(st, home, n).tval) {
                    item_mut(st, hole).pval = (qty * charge_each) as i16;
                }
            }

            /* Fix later */
            fix = true;

            /* Examine the inventory */
            crate::borg_trait::borg_notice(st, true);

            /* Evaluate the equipment */
            p = borg_power(st);
        }

        /* Restore hole */
        item_from_safe(st, hole, hole);

        /* Restore shop item */
        restore_ware(st, home, n);

        if track_r::observing() {
            track_r::observe(Effect::TradeTrial {
                trial: TradeTrial::TakeFromHome,
                inventory_restored: st.items.items[hole as usize] == st.items.safe_items[hole as usize],
                ware_restored: *ware(st, home, n) == st.store.safe_shops[home as usize].ware[n as usize],
            });
        }
        if !trade_preferred(TradePreference {
            trial: TradeTrial::TakeFromHome,
            candidate_power: p,
            best_power: b_p,
            candidate_cost: 0,
            best_cost: 0,
        }) {
            continue;
        }

        /* Save the item and cost */
        b_n = n;
        b_p = p;
    }

    /* Examine the inventory */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* Buy something */
    if (b_n >= 0) && (b_p > st.borg.power) {
        /* Go to the home */
        st.borg.goal.shop = BORG_HOME as i16;

        /* Buy that item */
        st.borg.goal.ware = b_n as i16;

        /* Success */
        return true;
    }

    /* Nope */
    false
}

/// Step 5 -- buy "interesting" things from a shop (to be used later)
/// (`borg_think_shop_grab_interesting`).
pub fn borg_think_shop_grab_interesting(st: &mut BorgState) -> bool {
    let mut b_k: i32 = -1;
    let mut b_n: i32 = -1;
    // keeps its value from one ware to the next, as in C
    let mut charge_each: i32 = 0;

    let mut s: i32 = 0;
    let mut b_c: i32 = 0;

    /* Don't do this if Sauron is dead */
    if st.borg.tr(BI_SAURON_DEAD) != 0 {
        return false;
    }

    /* not until later-- use that money for better equipment */
    if st.borg.tr(BI_CLEVEL) < 15 {
        return false;
    }

    /* get what an empty home would have for power */
    borg_notice_home(st, None, true);
    let borg_empty_home_power = borg_power_home(st);

    let hole = borg_first_empty_inventory_slot(st);

    /* Require two empty slots */
    if hole == -1 {
        return false;
    }
    if hole + 1 >= pack_slots(st) {
        return false;
    }

    /* Examine the home */
    borg_notice_home(st, None, false);

    /* Evaluate the home */
    let mut b_s: i32 = borg_power_home(st);

    /* Check the shops (max -1 to skip home) */
    for k in 0..(store_max() - 1) {
        /* Scan the wares */
        for n in 0..store_inven_max() {
            /* Skip empty items */
            if ware(st, k, n).iqty == 0 {
                continue;
            }

            /* Skip "bad" buys */
            if !borg_good_buy(st, k, n) {
                continue;
            }

            /* Don't buy easy spell books late in the game */
            /* Require some "extra" cash */
            // `1000L + cost * 5`: the product is an int32_t, the sum a long
            if i64::from(st.borg.tr(BI_GOLD))
                < 1000 + i64::from(ware(st, k, n).cost.wrapping_mul(5))
            {
                continue;
            }

            /* for wands and staffs adjust charges */
            if is_device(ware(st, k, n).tval) {
                let w = ware(st, k, n);
                charge_each = i32::from(w.pval) / i32::from(w.iqty);
            }

            /* make this the next to last item that the player has */
            /* (can't make it the last or it thinks that both player and */
            /*  home are full) */
            st.items.items[hole as usize] = *ware(st, k, n);

            /* Save the number */
            let qty = min_quantity(st, k, n);

            /* Give a single item */
            item_mut(st, hole).iqty = qty as u8;

            /* for wands and staffs adjust charges */
            if is_device(ware(st, k, n).tval) {
                item_mut(st, hole).pval = (charge_each * qty) as i16;
            }

            /* make sure this item would help an empty home */
            let w = *ware(st, k, n);
            borg_notice_home(st, Some(&w), false);
            if borg_empty_home_power >= borg_power_home(st) {
                continue;
            }

            /* optimize the home inventory */
            if !crate::borg_store_sell::borg_think_home_sell_useful(st, &mut s) {
                continue;
            }

            /* Obtain the "cost" of the item */
            let c = ware(st, k, n).cost.wrapping_mul(qty);

            /* Penalize expensive items */
            if c > st.borg.tr(BI_GOLD) / 10 {
                s = s.wrapping_sub(c);
            }

            /* Ignore "bad" sales */
            if s < b_s {
                continue;
            }

            /* Ignore "expensive" purchases */
            if (s == b_s) && (c >= b_c) {
                continue;
            }

            /* Save the item and cost */
            b_k = k;
            b_n = n;
            b_s = s;
            b_c = c;
        }
    }

    /* restore inventory hole (just make sure the last slot goes back to */
    /* empty) */
    item_mut(st, hole).iqty = 0;

    /* Examine the real home */
    borg_notice_home(st, None, false);

    /* Evaluate the home */
    borg_power_home(st);

    /* remove the target that optimizing the home gave */
    st.borg.goal.item = -1;
    st.borg.goal.ware = -1;
    st.borg.goal.shop = -1;

    /* Buy something */
    if (b_k >= 0) && (b_n >= 0) {
        /* Visit that shop */
        st.borg.goal.shop = b_k as i16;

        /* Buy that item */
        st.borg.goal.ware = b_n as i16;

        /* Success */
        return true;
    }

    /* Nope */
    false
}

/// Step 6 -- take "useless" things from the home (to be sold)
/// (`borg_think_home_grab_useless`).
pub fn borg_think_home_grab_useless(st: &mut BorgState) -> bool {
    grab_home_with(st, &HomeGrabQueries {
        first_empty: borg_first_empty_inventory_slot,
        pack_slots,
        store_slots: store_inven_max,
        min_quantity,
        notice: |st| borg_notice_home(st, None, false),
        home_power: borg_power_home,
    })
}

struct HomeGrabQueries {
    first_empty: fn(&mut BorgState) -> i32,
    pack_slots: fn(&BorgState) -> i32,
    store_slots: fn() -> i32,
    min_quantity: fn(&mut BorgState, i32, i32) -> i32,
    notice: fn(&mut BorgState),
    home_power: fn(&BorgState) -> i32,
}

fn grab_home_with(st: &mut BorgState, queries: &HomeGrabQueries) -> bool {
    use crate::track_r::home_trade::{grab_candidate, BestWare};

    let home = BORG_HOME as i32;
    // this keeps its value from one ware to the next, as in C
    let mut charge_each: i32 = 0;
    let hole = (queries.first_empty)(st);

    /* Require two empty slots */
    if !track_r::home_grab_room(hole, || (queries.pack_slots)(st)) {
        return false;
    }

    /* Examine the home */
    (queries.notice)(st);

    /* Evaluate the home */
    let mut best = BestWare::new((queries.home_power)(st));

    /* Scan the home */
    for n in 0..(queries.store_slots)() {
        let sales = (0..st.store_sell.sold_item_num)
            .map(|p| crate::borg_store_sell::sold_item(st, p as usize));
        if !grab_candidate(ware(st, home, n), sales) {
            continue;
        }

        /* for wands and staffs adjust charges */
        if is_device(ware(st, home, n).tval) {
            let w = ware(st, home, n);
            charge_each = i32::from(w.pval) / i32::from(w.iqty);
        }

        /* Save the number */
        let qty = (queries.min_quantity)(st, home, n);

        /* Remove one item from shop */
        sub_iqty(&mut ware_mut(st, home, n).iqty, qty);

        /* for wands and staffs adjust charges */
        if is_device(ware(st, home, n).tval) {
            let w = ware_mut(st, home, n);
            w.pval = (i32::from(w.pval) - charge_each * qty) as i16;
        }

        /* Examine the home */
        (queries.notice)(st);

        /* Evaluate the home */
        let s = (queries.home_power)(st);

        /* Restore shop item */
        restore_ware(st, home, n);

        best.consider_grab(n, s);
    }

    /* Examine the home */
    (queries.notice)(st);

    /* Evaluate the home */
    (queries.home_power)(st);

    /* Stockpile */
    if let Some(ware) = best.grab_ware() {
        /* Visit the home */
        st.borg.goal.shop = BORG_HOME as i16;

        /* Grab that item */
        st.borg.goal.ware = ware as i16;

        /* Success */
        return true;
    }

    /* Assume not */
    false
}

/// The four swap globals of borg-trait-swap.c:
/// `weapon_swap`, `weapon_swap_value`, `armour_swap`, `armour_swap_value`.
type Swaps = (i32, i32, i32, i32);

/// Read the four `Swaps` globals.
fn swaps(st: &BorgState) -> Swaps {
    let t = &st.trait_swap;
    (t.weapon_swap, t.weapon_swap_value, t.armour_swap, t.armour_swap_value)
}

/// Set the four `Swaps` globals (in C's order).
fn set_swaps(st: &mut BorgState, v: Swaps) {
    let t = &mut st.trait_swap;
    t.weapon_swap = v.0;
    t.weapon_swap_value = v.1;
    t.armour_swap = v.2;
    t.armour_swap_value = v.3;
}

/// Which swap `home_buy_swap` looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Swap {
    Weapon,
    Armour,
}

/// `weapon_swap_value` or `armour_swap_value`, read now.
fn swap_value(st: &mut BorgState, which: Swap) -> i32 {
    match which {
        Swap::Weapon => st.trait_swap.weapon_swap_value,
        Swap::Armour => st.trait_swap.armour_swap_value,
    }
}

/// Steps 7A and 7B: `borg_think_home_buy_swap_weapon` and
/// `borg_think_home_buy_swap_armour`, two C copies that differ only in
/// the swap they read and in the weapon test (same order of steps).
fn home_buy_swap(st: &mut BorgState, which: Swap) -> bool {
    home_buy_swap_with(st, which, &HomeSwapQueries {
        first_empty: borg_first_empty_inventory_slot,
        store_slots: store_inven_max,
        wield_slot: borg_wield_slot,
        weapon_slot: inven_wield,
        notice: |st| crate::borg_trait::borg_notice(st, true),
    })
}

struct HomeSwapQueries {
    first_empty: fn(&mut BorgState) -> i32,
    store_slots: fn() -> i32,
    wield_slot: fn(&borg_item) -> i32,
    weapon_slot: fn() -> i32,
    notice: fn(&mut BorgState),
}

fn home_buy_swap_with(st: &mut BorgState, which: Swap, queries: &HomeSwapQueries) -> bool {
    use crate::track_r::home_trade::{swap_candidate, BestWare};

    let home = BORG_HOME as i32;
    let mut fix = false;

    /* save the current values */
    let old: Swaps = swaps(st);
    let (swap, value) = match which {
        Swap::Weapon => (old.0, old.1),
        Swap::Armour => (old.2, old.3),
    };

    let hole = if let Some(slot) = track_r::home_existing_swap_slot(swap, value) {
        slot
    } else {
        let h = (queries.first_empty)(st);
        match which {
            Swap::Weapon => st.trait_swap.weapon_swap_value = -1,
            Swap::Armour => st.trait_swap.armour_swap_value = -1,
        }
        h
    };
    if hole == -1 {
        // C returns without restoring the value (docs/c-bugs.md)
        return false;
    }

    /* Extract the "power" */
    let mut best = BestWare::new(swap_value(st, which));

    /* Scan the home */
    for n in 0..(queries.store_slots)() {
        let item = ware(st, home, n);
        if !swap_candidate(item.iqty, || {
            which != Swap::Weapon || (queries.wield_slot)(item) == (queries.weapon_slot)()
        }) {
            continue;
        }

        let power = measure_home_swap_trial(st, hole, n, |st| {
            (queries.notice)(st);
            swap_value(st, which)
        });
        fix = true;
        best.consider_swap(n, power);
    }

    /* Examine the inventory */
    if fix {
        (queries.notice)(st);
    }

    /* Buy something */
    if let Some(ware) = best.swap_ware(|| swap_value(st, which)) {
        /* Go to the home */
        st.borg.goal.shop = BORG_HOME as i16;

        /* Buy that item */
        st.borg.goal.ware = ware as i16;

        /* Restore the values */
        set_swaps(st, old);

        /* Success */
        return true;
    }

    /* Restore the values */
    set_swaps(st, old);

    /* Nope */
    false
}

/// Temporarily put one home ware in the pack and restore both slots in donor order.
fn measure_home_swap_trial(
    st: &mut BorgState,
    hole: i32,
    ware_index: i32,
    measure: impl FnOnce(&mut BorgState) -> i32,
) -> i32 {
    let home = BORG_HOME as i32;
    let ware = ware_mut(st, home, ware_index);
    ware.iqty = ware.iqty.wrapping_sub(1);
    item_from_safe_ware(st, hole, home, ware_index);
    item_mut(st, hole).iqty = 1;

    let power = measure(st);

    restore_home_swap_trial(st, hole, ware_index, item_from_safe, restore_ware);
    power
}

fn restore_home_swap_trial(
    st: &mut BorgState,
    hole: i32,
    ware: i32,
    restore_pack: impl FnOnce(&mut BorgState, i32, i32),
    restore_home: impl FnOnce(&mut BorgState, i32, i32),
) {
    restore_pack(st, hole, hole);
    restore_home(st, BORG_HOME as i32, ware);
}

/// Step 7A -- buy "useful" weapons from the home (to be used as a swap)
/// (`borg_think_home_buy_swap_weapon`).
pub fn borg_think_home_buy_swap_weapon(st: &mut BorgState) -> bool {
    home_buy_swap(st, Swap::Weapon)
}

/// Step 7B -- buy "useful" armour from the home (to be used as a swap)
/// (`borg_think_home_buy_swap_armour`).
pub fn borg_think_home_buy_swap_armour(st: &mut BorgState) -> bool {
    home_buy_swap(st, Swap::Armour)
}

/// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1` and
/// `borg.antibounce_count++` (an `int16_t`).
fn purchase_done(st: &mut BorgState) {
    /* The purchase is complete */
    st.borg.goal.item = -1;
    st.borg.goal.ware = -1;
    st.borg.goal.shop = -1;

    /* Increment our anti-bounce count to avoid loops */
    st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1);
}

/// Buy items from the current shop, if desired (`borg_think_shop_buy`).
pub fn borg_think_shop_buy(st: &mut BorgState) -> bool {
    buy_selected(st, true)
}

/// A Home withdrawal intended for sale is not a newly purchased keeper.
pub fn take_selected_for_sale(st: &mut BorgState) -> bool {
    buy_selected(st, false)
}

fn remember_purchase(st: &mut BorgState, item: &borg_item, shop: i32) {
    let b = &mut st.buy;
    if b.bought_item_nxt >= 9 {
        b.bought_item_nxt = 0;
    }
    let i = b.bought_item_nxt as usize;
    b.bought_item_pval[i] = i32::from(item.pval);
    b.bought_item_tval[i] = i32::from(item.tval);
    b.bought_item_sval[i] = i32::from(item.sval);
    b.bought_item_store[i] = shop;
    if cfg!(feature = "vanilla-angband") {
        b.bought_item_num = b.bought_item_nxt;
    }
    b.bought_item_nxt += 1;
    if !cfg!(feature = "vanilla-angband") && b.bought_item_num < b.bought_item_nxt {
        b.bought_item_num = b.bought_item_nxt;
    }
}

/// Live mode calls this only after observing the native transaction.
pub fn confirm_purchase(st: &mut BorgState, item: &borg_item, shop: i32, keep: bool) {
    note_desc(st, "# Buying ", item, ".");
    let shop_name = String::from_utf8_lossy(&crate::engine::store_feat_name(shop as usize)).to_string();
    crate::borg_object_log::log_buy(st, item, &shop_name, item.cost, shop == BORG_HOME as i32);
    crate::borg_town_dump::dump_purchase(st, shop, item);
    if keep { remember_purchase(st, item, shop); }
    if crate::borg_town_live::active(st) { reset_money_scum(st, item); }
}

fn reset_money_scum(st: &mut BorgState, item: &borg_item) {
    /* if the borg is scumming and bought it.,
     * reset the scum amount.
     */
    let scum = st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize];
    if scum != 0 && item.cost >= scum.wrapping_mul(9) / 10 {
        st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = 0;

        /* Log */
        let msg = format!(
            "# Setting Money Scum to {}.",
            st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize]
        );
        borg_note(st, &msg);
    }

}

fn buy_selected(st: &mut BorgState, keep_purchase: bool) -> bool {
    /* Buy something if requested */
    if i32::from(st.borg.goal.shop) == i32::from(st.think.shop_num) && st.borg.goal.ware >= 0 {
        let shop = st.borg.goal.shop as i32;
        let w = st.borg.goal.ware as i32;
        // the ware does not change in here
        let item = *ware(st, shop, w);

        // a C `char` widened to `keycode_t`
        let purchase_target = SHOP_MENU_ITEMS[w as usize] as i8 as keycode_t;

        /* Paranoid */
        if item.tval == 0 {
            purchase_done(st);
            return false;
        }

        if !crate::borg_town_live::active(st) { confirm_purchase(st, &item, shop, false); }

        let start = track_r::observing().then(|| st.io.queued_position());
        let keys = queue_trade_keys(st, TradeMenu::Purchase {
            target: purchase_target,
            prompt: cfg!(feature = "vanilla-angband")
                || !crate::engine::player_opt(crate::headers::list_options_h::OPT_store_buy_direct),
        });

        if !crate::borg_town_live::active(st) { reset_money_scum(st, &item); }

        if keep_purchase && !crate::borg_town_live::active(st) { remember_purchase(st, &item, shop); }

        purchase_done(st);

        /* leave the store */
        borg_keypress(st, ESCAPE);
        borg_keypress(st, ESCAPE);
        borg_keypress(st, ESCAPE);

        /* I'm not in a store */
        st.borg.in_shop = false;
        let trial = if shop == BORG_HOME as i32 { TradeTrial::TakeFromHome } else { TradeTrial::Buy };
        observe_trade_command(st, start, trial, keys);

        /* Success */
        return true;
    }

    /* Nothing to buy */
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn purchase_fixture() -> (BorgState, BuyQueries) {
        use crate::borg_headers::{borg_h::BORG_MAX_SETTINGS, borg_trait_h::BI_MAX};
        use crate::borg_item::blank_item;
        let mut st = BorgState::default();
        st.core.cfg.resize(BORG_MAX_SETTINGS as usize, 0);
        st.borg.trait_.resize(BI_MAX as usize, 0);
        for (index, value) in [(BI_CLEVEL, 20), (BI_MAXCLEVEL, 20), (BI_CINT, 117),
            (BI_CWIS, 118), (BI_LIGHT, 1), (BI_FOOD, 99), (BI_DEX_INDEX, 25)] {
            st.borg.trait_[index as usize] = value;
        }
        st.core.cfg[BORG_SELF_SCUM as usize] = 1;
        st.home.num_food = 1;
        st.item_val.sv_potion_inc_int = 9;
        st.item_val.sv_potion_inc_wis = 10;
        st.item_val.sv_rod_illumination = 11;
        st.item_val.sv_scroll_remove_curse = 12;
        st.store.shops.resize_with(8, || crate::borg_store::BorgShop { ware: vec![blank_item(); 4] });
        st.items.items = vec![blank_item(); 2];
        let queries = BuyQueries {
            can_browse: |item| item.kind == 42,
            dungeon_book: |tval, sval| tval == TV_MAGIC_BOOK as i32 && sval == 3,
            book_number: |sval| { assert!(matches!(sval, 2 | 3)); 4 },
            pack_size: || 2,
            primarily_caster: || false,
            dex_safe: |index| { assert_eq!(index, 25); 71 },
            note: |st, before, item, after| {
                assert_eq!((before, item.sval, after), ("# Choosing not to buy back ", 2, ""));
                st.borg.goal.ware += 1;
            },
        };
        (st, queries)
    }

    #[test]
    fn purchase_adapter_reads_stats_and_writes_scum_target() {
        let (mut st, queries) = purchase_fixture();
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_POTION as u8;
        item.sval = 9;
        item.cost = 5000;
        *ware_mut(&mut st, 6, 3) = item;
        assert!(good_buy_with(&mut st, 6, 3, &queries));
        assert_eq!((st.cfg(BORG_MONEY_SCUM_AMOUNT), st.buy.money_scum_who, st.buy.money_scum_ware), (5000, 6, 3));

        st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = 0;
        st.core.cfg[BORG_SELF_SCUM as usize] = 0;
        assert!(good_buy_with(&mut st, 6, 3, &queries));
        assert_eq!(st.cfg(BORG_MONEY_SCUM_AMOUNT), 0);
        ware_mut(&mut st, 6, 3).sval = 10;
        assert!(!good_buy_with(&mut st, 6, 3, &queries));

        item.tval = TV_ROD as u8;
        item.sval = 11;
        *ware_mut(&mut st, 6, 3) = item;
        assert!(good_buy_with(&mut st, 6, 3, &queries));
        st.borg.trait_[BI_ALITE as usize] = 1;
        assert!(!good_buy_with(&mut st, 6, 3, &queries));

        item.tval = TV_SCROLL as u8;
        item.sval = 12;
        *ware_mut(&mut st, 6, 3) = item;
        assert!(!good_buy_with(&mut st, 6, 3, &queries));
        st.borg.trait_[BI_FIRST_CURSED as usize] = 1;
        assert!(good_buy_with(&mut st, 6, 3, &queries));
    }

    #[test]
    fn purchase_adapter_reads_books_pack_and_sale_history() {
        let (mut st, queries) = purchase_fixture();
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_MAGIC_BOOK as u8;
        item.kind = 42;
        item.sval = 3;
        *ware_mut(&mut st, 6, 3) = item;
        assert!(good_buy_with(&mut st, 6, 3, &queries));
        st.borg.amt_book[4] = 1;
        assert!(!good_buy_with(&mut st, 6, 3, &queries));
        st.borg.amt_book[4] = 0;
        ware_mut(&mut st, 6, 3).sval = 2;
        assert!(!good_buy_with(&mut st, 6, 3, &queries));

        st.borg.trait_[BI_MAXCLEVEL as usize] = 8;
        item.sval = 2;
        *ware_mut(&mut st, 3, 1) = item;
        assert!(!good_buy_with(&mut st, 3, 1, &queries));
        st.borg.trait_[BI_MAXCLEVEL as usize] = 9;
        assert!(good_buy_with(&mut st, 3, 1, &queries));

        item.tval = TV_DIGGING as u8;
        *ware_mut(&mut st, 0, 3) = item;
        st.items.items[1] = item;
        assert!(!good_buy_with(&mut st, 0, 3, &queries));
        assert_eq!(st.store_sell.sold_item_num, -1);

        item.tval = TV_ARROW as u8;
        item.kind = 0;
        *ware_mut(&mut st, 0, 3) = item;
        st.store_sell.sold_item_num = 1;
        st.store_sell.sold_item_tval[0] = TV_ARROW as i32;
        st.store_sell.sold_item_sval[0] = 2;
        st.store_sell.sold_item_store[0] = 0;
        st.core.cfg[BORG_VERBOSE as usize] = 1;
        st.borg.goal.ware = 0;
        assert!(!good_buy_with(&mut st, 0, 3, &queries));
        assert_eq!(st.borg.goal.ware, 1);
    }

    fn review_home_fixture() -> BorgState {
        use crate::{borg_item::blank_item, borg_store::BorgShop};

        let mut st = BorgState::default();
        let original = borg_item { kind: 7, iqty: 1, ..blank_item() };
        st.items.items = vec![original; 4];
        st.items.safe_items = st.items.items.clone();
        st.store.shops.resize_with(BORG_HOME + 1, BorgShop::default);
        st.store.safe_shops.resize_with(BORG_HOME + 1, BorgShop::default);
        let stock: Vec<_> = (0..4).map(|sval| borg_item {
            kind: 10 + u32::from(sval), tval: TV_FOOD as u8, sval, iqty: 1, ..blank_item()
        }).collect();
        st.store.shops[BORG_HOME].ware = stock.clone();
        st.store.safe_shops[BORG_HOME].ware = stock;
        st
    }

    #[test]
    fn home_grab_adapter_checks_room_history_and_last_equal_ware() {
        let mut st = review_home_fixture();
        let mut queries = HomeGrabQueries {
            first_empty: |_| 2,
            pack_slots: |_| 3,
            store_slots: || 4,
            min_quantity: |_, home, _| { assert_eq!(home, BORG_HOME as i32); 1 },
            notice: |_| panic!("a single open slot is insufficient"),
            home_power: |st| i32::from(st.home.num_food),
        };
        assert!(!grab_home_with(&mut st, &queries));
        queries.pack_slots = |_| 4;
        queries.notice = |st| {
            st.home.num_food = match st.store.shops[BORG_HOME].ware.iter().position(|w| w.iqty == 0) {
                Some(0) => 120,
                Some(3) => 99,
                _ => 100,
            };
        };
        st.store_sell.sold_item_num = 1;
        st.store_sell.sold_item_tval[0] = TV_FOOD as i32;
        st.store_sell.sold_item_sval[0] = 0;
        st.store_sell.sold_item_store[0] = BORG_HOME as i32;
        assert!(grab_home_with(&mut st, &queries));
        assert_eq!((st.borg.goal.shop, st.borg.goal.ware), (BORG_HOME as i16, 2));
        assert_eq!(st.home.num_food, 100);
        assert!(st.store.shops[BORG_HOME].ware == st.store.safe_shops[BORG_HOME].ware);
    }

    #[test]
    fn home_swap_adapter_uses_pack_slot_filters_weapons_and_rechecks_after_restore() {
        let mut st = review_home_fixture();
        st.trait_swap.weapon_swap = 3;
        st.trait_swap.weapon_swap_value = 100;
        st.trait_swap.armour_swap = 2;
        st.trait_swap.armour_swap_value = 500;
        st.home.num_food = 109;
        let queries = HomeSwapQueries {
            first_empty: |_| panic!("use the existing swap's pack slot"),
            store_slots: || 4,
            wield_slot: |item| if item.kind == 10 { 9 } else { 8 },
            weapon_slot: || 8,
            notice: |st| {
                assert_eq!(st.items.items[1].kind, 7);
                st.trait_swap.weapon_swap_value = match st.items.items[2].kind {
                    7 => i32::from(st.home.num_food),
                    10 => panic!("a non-weapon reached the weapon trial"),
                    11 | 12 => 110,
                    13 => 105,
                    kind => panic!("unexpected pack item {kind}"),
                };
            },
        };
        assert!(home_buy_swap_with(&mut st, Swap::Weapon, &queries));
        assert_eq!((st.borg.goal.shop, st.borg.goal.ware), (BORG_HOME as i16, 1));
        assert_eq!(swaps(&st), (3, 100, 2, 500));
        assert_eq!(st.items.items[2].kind, 7);
        st.home.num_food = 110;
        st.borg.goal.ware = -1;
        assert!(!home_buy_swap_with(&mut st, Swap::Weapon, &queries));
        assert_eq!(st.borg.goal.ware, -1);
        assert_eq!(swaps(&st), (3, 100, 2, 500));
    }

    #[test]
    fn home_swap_restores_pack_before_ware() {
        let mut st = review_home_fixture();
        item_from_safe_ware(&mut st, 2, BORG_HOME as i32, 1);
        ware_mut(&mut st, BORG_HOME as i32, 1).iqty = 0;
        restore_home_swap_trial(&mut st, 2, 1, |st, to, from| {
            assert_eq!(ware(st, BORG_HOME as i32, 1).iqty, 0);
            item_from_safe(st, to, from);
        }, |st, home, item| {
            assert_eq!(st.items.items[2].kind, 7);
            restore_ware(st, home, item);
        });
    }

    #[test]
    fn home_swap_trial_restores_pack_and_ware_after_notice() {
        use crate::borg_item::blank_item;
        use crate::borg_store::BorgShop;

        let mut st = BorgState::default();
        let home = BORG_HOME as i32;
        let old = borg_item { kind: 7, iqty: 1, ..blank_item() };
        let weapon = borg_item { kind: 8, iqty: 3, ..blank_item() };
        st.items.items = vec![old; 4];
        st.items.safe_items = st.items.items.clone();
        st.store.shops.resize_with(BORG_HOME + 1, BorgShop::default);
        st.store.safe_shops.resize_with(BORG_HOME + 1, BorgShop::default);
        st.store.shops[BORG_HOME].ware = vec![old, weapon];
        st.store.safe_shops[BORG_HOME].ware = vec![old, weapon];

        let power = measure_home_swap_trial(&mut st, 2, 1, |trial| {
            assert_eq!(trial.items.items[2].kind, 8);
            assert_eq!(trial.items.items[2].iqty, 1);
            assert_eq!(trial.items.items[1].kind, 7);
            assert_eq!(ware(trial, home, 1).iqty, 2);
            42
        });
        assert_eq!(power, 42);
        assert!(st.items.items[2] == old);
        assert!(*ware(&st, home, 1) == weapon);
    }

    #[test]
    fn buy_state_starts_like_c() {
        let b = BuyState::default();
        assert_eq!(b.bought_item_num, -1);
        assert_eq!(b.bought_item_nxt, 0);
    }

    #[test]
    fn buy_goal_clears_a_pending_pack_sale() {
        let mut st = BorgState::default();
        st.borg.goal.item = 5;
        set_buy_goal(&mut st, 4, 2);
        assert_eq!(st.borg.goal.item, -1);
        assert_eq!(st.borg.goal.shop, 4);
        assert_eq!(st.borg.goal.ware, 2);
    }

    #[test]
    fn iqty_subtraction_wraps_like_uint8() {
        let mut q: u8 = 1;
        sub_iqty(&mut q, 5);
        assert_eq!(q, 252);
    }
}
