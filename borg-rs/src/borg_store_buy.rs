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

use crate::borg_danger::Me;
use crate::borg_trait::Trials;
use crate::borg_buy_strategy::{
    buy_identify_enabled, is_learning_candidate, reserve410_unmet, RESERVE410_CURE,
    RESERVE410_PHASE,
};
use crate::borg_home_power::borg_power_home_as;
use crate::borg_inventory::{borg_first_empty_inventory_slot, borg_first_empty_inventory_slot_as, borg_slot_as, borg_wield_slot};
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_goal::GoalChange;
use crate::borg_io::{borg_note, borg_note_bytes};
use crate::borg_item::inven_wield;
use crate::borg_magic::{borg_get_book_num, borg_is_dungeon_book, borg_primarily_caster};
use crate::borg_store::{BORG_HOME, SHOP_MENU_ITEMS};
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
use crate::state::BorgState;

const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_PALADIN: i32 = 5;
const CLASS_ROGUE: i32 = 6;
const CLASS_RANGER: i32 = 7;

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
pub fn bought_item(buy: &crate::borg_store_buy::BuyState, i: usize) -> BoughtItem {
    let b = &buy;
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

/// `pack_slots` reading the Borg's own records from `me` (Track O, O4).
fn pack_slots_as( me: &Me) -> i32 {
    i32::from(crate::knowledge::z_info().pack_size) - me.borg.tr(BI_QUIVER_SLOTS)
}

/// `z_info->store_max`
fn store_max() -> i32 {
    i32::from(crate::knowledge::z_info().store_max)
}

/// `z_info->store_inven_max`
fn store_inven_max() -> i32 {
    i32::from(crate::knowledge::z_info().store_inven_max)
}

/// `&borg_shops[k].ware[n]`
fn ware(store: &crate::borg_store::StoreState, k: i32, n: i32) -> &borg_item {
    &store.shops[k as usize].ware[n as usize]
}

/// `&mut borg_shops[k].ware[n]`
fn ware_mut(st: &mut BorgState, k: i32, n: i32) -> &mut borg_item {
    &mut st.store.shops[k as usize].ware[n as usize]
}

/// `memcpy(&borg_shops[k].ware[n], &borg_safe_shops[k].ware[n], ...)`
fn restore_ware(st: &mut BorgState, k: i32, n: i32) {
    st.store.shops[k as usize].ware[n as usize] = st.store.safe_shops[k as usize].ware[n as usize];
}

/// `memcpy(&borg_items[to], &safe_items[from], ...)` on the trials'
/// inventory.
fn tr_from_safe(items: &crate::borg_item::ItemState, tr: &mut Trials, to: i32, from: i32) {
    tr.items[to as usize] = items.safe_items[from as usize];
}

/// `memcpy(&borg_items[to], &borg_safe_shops[k].ware[n], ...)` on the
/// trials' inventory.
fn tr_from_safe_ware(store: &crate::borg_store::StoreState, tr: &mut Trials, to: i32, k: i32, n: i32) {
    tr.items[to as usize] = store.safe_shops[k as usize].ware[n as usize];
}

/// `&borg_items[i]` on the trials' inventory.
fn tr_item(tr: &mut Trials, i: i32) -> &mut borg_item {
    &mut tr.items[i as usize]
}

/// `tval == TV_STAFF || tval == TV_WAND`
fn is_device(tval: u8) -> bool {
    let t = u32::from(tval);
    t == TV_STAFF || t == TV_WAND
}

/// `obj_kind_can_browse(&k_info[item->kind])`
fn can_browse(game: &crate::game_view::GameView, item: &borg_item) -> bool {
    game.can_browse(crate::borg_types::KindIdx(item.kind as u16))
}

/// `iqty -= qty` on an `uint8_t`.
fn sub_iqty(q: &mut u8, qty: i32) {
    *q = (i32::from(*q) - qty) as u8;
}

/// `borg_note(format(before "%s" after, item->desc))`
fn note_desc(log: &crate::borg_io::NoteLog, before: &str, item: &borg_item, after: &str) {
    let mut s = before.as_bytes().to_vec();
    s.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
    s.extend_from_slice(after.as_bytes());
    borg_note_bytes(&log, &s);
}

/// `min_quantity` reading the Borg's own records from `me` (Track O, O4).
fn min_quantity_as(store: &crate::borg_store::StoreState, me: &Me, k: i32, n: i32) -> i32 {
    let w = *ware(&store, k, n);
    crate::borg_store_sell::borg_min_item_quantity_as( me, &w)
}

/// Help decide if an item should be bought from a real store
/// (`borg_good_buy`).
///
/// We prevent the purchase of enchanted (or expensive) ammo,
/// so we do not spend all our money on temporary power.
///
/// if level 35, who needs cash?  buy the expensive ammo!
///
/// We prevent the purchase of low level discounted books,
/// so we will not waste slots on cheap books.
///
/// We prevent the purchase of items from the black market
/// which are often available at normal stores, currently,
/// this includes low level books, and all wands and staffs.
fn borg_good_buy(st: &mut BorgState, who: i32, ware_n: i32) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_good_buy_in(st, &mut tr, who, ware_n);
    tr.finish(st);
    r
}

/// `borg_good_buy` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_good_buy_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, who: i32, ware_n: i32) -> bool {
    // the item does not change in here
    let item = *ware(&st.store, who, ware_n);
    let tval = u32::from(item.tval);
    let sval = i32::from(item.sval);

    /* Check the object */
    match tval {
        TV_SHOT | TV_ARROW | TV_BOLT => {
            if tr.view(st).borg.tr(BI_CLEVEL) < 35 {
                if item.to_h != 0 {
                    return false;
                }
                if item.to_d != 0 {
                    return false;
                }
            }
        }
        /* not our book */
        TV_PRAYER_BOOK | TV_MAGIC_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK
            if !can_browse(&st.game, &item) =>
        {
            return false;
        }
        _ => {}
    }

    /* Don't buy from the BM until we are rich */
    if who == 6 {
        let iv = &st.item_val;
        let b = tr.view(st).borg;

        /* buying Remove Curse scroll is acceptable */
        if tval == TV_SCROLL && sval == iv.sv_scroll_remove_curse && b.tr(BI_FIRST_CURSED) != 0 {
            return true;
        }

        /* Buying certain special items are acceptable */
        let class = b.tr(BI_CLASS);
        if (tval == TV_POTION
            && (sval == iv.sv_potion_star_healing
                || sval == iv.sv_potion_life
                || sval == iv.sv_potion_healing
                || (sval == iv.sv_potion_inc_str && b.tr(BI_CSTR) < (18 + 100))
                || (sval == iv.sv_potion_inc_int && b.tr(BI_CINT) < (18 + 100))
                || (sval == iv.sv_potion_inc_wis && b.tr(BI_CWIS) < (18 + 100))
                || (sval == iv.sv_potion_inc_dex && b.tr(BI_CDEX) < (18 + 100))
                || (sval == iv.sv_potion_inc_con && b.tr(BI_CCON) < (18 + 100))))
            || (tval == TV_ROD
                && (sval == iv.sv_rod_healing
                    /* priests and paladins can cast recall */
                    || (sval == iv.sv_rod_recall
                        && class != CLASS_PRIEST
                        && class != CLASS_PALADIN)
                    /* druid and ranger can cast haste*/
                    || (sval == iv.sv_rod_speed && class != CLASS_DRUID && class != CLASS_RANGER)
                    /* mage and rogue can cast teleport away */
                    /* (the stock Borg tests `== CLASS_ROGUE`, 0096, #502) */
                    || (sval == iv.sv_rod_teleport_other
                        && class != CLASS_MAGE
                        && (if cfg!(feature = "vanilla-angband") { class == CLASS_ROGUE } else { class != CLASS_ROGUE }))
                    || (sval == iv.sv_rod_illumination && b.tr(BI_ALITE) == 0)))
            || (can_browse(&st.game, &item)
                && b.amt_book[borg_get_book_num(&st.game, sval) as usize] == 0
                && borg_is_dungeon_book(&st.game, tval as i32, sval))
            || (tval == TV_SCROLL
                && (sval == iv.sv_scroll_teleport_level || sval == iv.sv_scroll_teleport))
        {
            /* Hack-- Allow the borg to scum for this Item */
            if st.core.cfg[BORG_SELF_SCUM as usize] != 0 /* borg is allowed to scum */
                && b.tr(BI_CLEVEL) >= 10 /* Be of sufficient level */
                && b.tr(BI_LIGHT) != 0 /* Have some Perma lite source */
                && b.tr(BI_FOOD) + i32::from(tr.home().num_food) >= 100 /* Have plenty of food */
                && item.cost <= 85000
            /* Its not too expensive */
            {
                /* Good chance to thwart mugging */
                if crate::knowledge::adj_dex_safe(b.tr(BI_DEX_INDEX) as usize) + b.tr(BI_CLEVEL) > 90 {
                    /* Record the amount that I need to make purchase */
                    st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = item.cost;
                    st.buy.money_scum_who = who;
                    st.buy.money_scum_ware = ware_n;
                }
            }

            /* Ok to buy this */
            return true;
        }

        if b.tr(BI_CLEVEL) < 15 && b.tr(BI_GOLD) < 20000 {
            return false;
        }
        if b.tr(BI_CLEVEL) < 35 && b.tr(BI_GOLD) < 15000 {
            return false;
        }
        if b.tr(BI_GOLD) < 10000 {
            return false;
        }
    }

    /* do not buy the item if I just sold it. */
    let mut p = 0;
    while p < st.store_sell.sold_item_num {
        let (s_tval, s_sval, s_store) = crate::borg_store_sell::sold_item(&st.store_sell, p as usize);
        if s_tval == tval as i32 && s_sval == sval && s_store == who {
            if st.core.cfg[BORG_VERBOSE as usize] != 0 {
                note_desc(&st.log, "# Choosing not to buy back ", &item, "");
            }
            return false;
        }
        p += 1;
    }

    /* Do not buy a second digger */
    if tval == TV_DIGGING {
        /* scan for an existing digger */
        for ii in 0..i32::from(crate::knowledge::z_info().pack_size) {
            /* skip non diggers */
            if u32::from(tr.items[ii as usize].tval) == TV_DIGGING {
                return false;
            }
        }
    }

    /* Low level borgs should not waste the money on certain things */
    if tr.view(st).borg.tr(BI_MAXCLEVEL) < 5 {
        /* next book, cant read it */
        if can_browse(&st.game, &item) && sval >= 1 {
            return false;
        }
    }

    /* Not direct spell casters and the extra books */
    /* classes that are direct spell casters get more than 3 books */
    if !borg_primarily_caster(&st.game) && tr.view(st).borg.tr(BI_MAXCLEVEL) <= 8 && can_browse(&st.game, &item) && sval >= 1 {
        return false;
    }

    /* Okay */
    true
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
            let item = *ware(&st.store, k, n);
            if item.iqty == 0 || !borg_good_buy(st, k, n) {
                continue;
            }

            let tval = u32::from(item.tval);
            let sval = i32::from(item.sval);
            let phase_ware = need_phase > 0
                && tval == TV_SCROLL
                && sval == st.item_val.sv_scroll_phase_door;
            let cure_ware = need_cure > 0
                && tval == TV_POTION
                && (sval == st.item_val.sv_potion_cure_light
                    || sval == st.item_val.sv_potion_cure_serious
                    || sval == st.item_val.sv_potion_cure_critical);
            if (!phase_ware && !cure_ware) || st.borg.tr(BI_GOLD) < item.cost {
                continue;
            }
            if b_kr >= 0 && item.cost >= b_cr {
                continue;
            }
            b_kr = k;
            b_nr = n;
            b_cr = item.cost;
        }
    }

    if b_kr >= 0 {
        st.borg.goal.buy_ware(crate::borg_types::ShopIdx(b_kr as u8), crate::borg_types::StockSlot(b_nr as u8));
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
            let item = *ware(&st.store, k, n);
            if item.iqty == 0 || !borg_good_buy(st, k, n) || !is_learning_candidate(&st.game, &st.item_val, &item) {
                continue;
            }
            if st.borg.tr(BI_GOLD) < item.cost || (b_k >= 0 && item.cost >= b_cost) {
                continue;
            }
            b_k = k;
            b_n = n;
            b_cost = item.cost;
        }
    }

    if b_k >= 0 {
        let item = *ware(&st.store, b_k, b_n);
        note_desc(&st.log, "# Learning '", &item, "'");
        st.borg.goal.buy_ware(crate::borg_types::ShopIdx(b_k as u8), crate::borg_types::StockSlot(b_n as u8));
        return true;
    }
    false
}

/// Step 5 -- buy "interesting" things from a shop (to be used later)
/// (`borg_think_shop_grab_interesting`).
pub fn borg_think_shop_grab_interesting(st: &mut BorgState) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_think_shop_grab_interesting_in(st, &mut tr);
    tr.finish(st);
    r
}

/// `borg_think_shop_grab_interesting` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_think_shop_grab_interesting_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials) -> bool {
    let mut b_k: i32 = -1;
    let mut b_n: i32 = -1;
    // keeps its value from one ware to the next, as in C
    let mut charge_each: i32 = 0;

    let mut s: i32 = 0;
    let mut b_c: i32 = 0;

    /* Don't do this if Sauron is dead */
    if tr.view(st).borg.tr(BI_SAURON_DEAD) != 0 {
        return false;
    }

    /* not until later-- use that money for better equipment */
    if tr.view(st).borg.tr(BI_CLEVEL) < 15 {
        return false;
    }

    /* get what an empty home would have for power */
    tr.notice_home(st, None, true);
    let borg_empty_home_power = borg_power_home_as(&st.game, &tr.view(st), tr.home());

    let hole = borg_first_empty_inventory_slot_as( &tr.view(st));

    /* Require two empty slots */
    let Some(crate::borg_types::Slot(hole)) = hole else {
        return false;
    };
    if hole + 1 >= pack_slots_as( &tr.view(st)) {
        return false;
    }

    /* Examine the home */
    tr.notice_home(st, None, false);

    /* Evaluate the home */
    let mut b_s: i32 = borg_power_home_as(&st.game, &tr.view(st), tr.home());

    /* Check the shops (max -1 to skip home) */
    for k in 0..(store_max() - 1) {
        /* Scan the wares */
        for n in 0..store_inven_max() {
            /* Skip empty items */
            if ware(&st.store, k, n).iqty == 0 {
                continue;
            }

            /* Skip "bad" buys */
            if !borg_good_buy_in(st, tr, k, n) {
                continue;
            }

            /* Don't buy easy spell books late in the game */
            /* Require some "extra" cash */
            // `1000L + cost * 5`: the product is an int32_t, the sum a long
            if i64::from(tr.view(st).borg.tr(BI_GOLD))
                < 1000 + i64::from(ware(&st.store, k, n).cost.wrapping_mul(5))
            {
                continue;
            }

            /* for wands and staffs adjust charges */
            if is_device(ware(&st.store, k, n).tval) {
                let w = ware(&st.store, k, n);
                charge_each = i32::from(w.pval) / i32::from(w.iqty);
            }

            /* make this the next to last item that the player has */
            /* (can't make it the last or it thinks that both player and */
            /*  home are full) */
            tr.items[hole as usize] = *ware(&st.store, k, n);

            /* Save the number */
            let qty = min_quantity_as(&st.store, &tr.view(st), k, n);

            /* Give a single item */
            tr_item(tr, hole).iqty = qty as u8;

            /* for wands and staffs adjust charges */
            if is_device(ware(&st.store, k, n).tval) {
                tr_item(tr, hole).pval = (charge_each * qty) as i16;
            }

            /* make sure this item would help an empty home */
            let w = *ware(&st.store, k, n);
            tr.notice_home(st, Some(&w), false);
            if borg_empty_home_power >= borg_power_home_as(&st.game, &tr.view(st), tr.home()) {
                continue;
            }

            /* optimize the home inventory */
            if !crate::borg_store_sell::borg_think_home_sell_useful_in(st, tr, &mut s) {
                continue;
            }

            /* Obtain the "cost" of the item */
            let c = ware(&st.store, k, n).cost.wrapping_mul(qty);

            /* Penalize expensive items */
            if c > tr.view(st).borg.tr(BI_GOLD) / 10 {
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
    tr_item(tr, hole).iqty = 0;

    /* Examine the real home */
    tr.notice_home(st, None, false);

    /* Evaluate the home */
    borg_power_home_as(&st.game, &tr.view(st), tr.home());

    /* remove the target that optimizing the home gave */
    st.borg.goal.choose_item(None);
    st.borg.goal.choose_ware(None);
    st.borg.goal.visit_shop(None);

    /* Buy something */
    if (b_k >= 0) && (b_n >= 0) {
        /* Visit that shop */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(b_k as u8)));

        /* Buy that item */
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(b_n as u8)));

        /* Success */
        return true;
    }

    /* Nope */
    false
}

/// Step 6 -- take "useless" things from the home (to be sold)
/// (`borg_think_home_grab_useless`).
pub fn borg_think_home_grab_useless(st: &mut BorgState) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_think_home_grab_useless_in(st, &mut tr);
    tr.finish(st);
    r
}

/// `borg_think_home_grab_useless` on a sequence of trials (Track O, O4; see `Trials`).
fn borg_think_home_grab_useless_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials) -> bool {
    let home = BORG_HOME as i32;
    let mut b_n: i32 = -1;
    // this keeps its value from one ware to the next, as in C
    let mut charge_each: i32 = 0;
    let hole = borg_first_empty_inventory_slot_as( &tr.view(st));

    /* Require two empty slots */
    let Some(crate::borg_types::Slot(hole)) = hole else {
        return false;
    };
    if hole + 1 >= pack_slots_as( &tr.view(st)) {
        return false;
    }

    /* Examine the home */
    tr.notice_home(st, None, false);

    /* Evaluate the home */
    let mut b_s: i32 = borg_power_home_as(&st.game, &tr.view(st), tr.home());

    /* The stock Borg declares `skip_it` once: after one ware matches a sold
     * item, every later ware is skipped (0115, #502) */
    let mut skip_held = false;

    /* Scan the home */
    for n in 0..store_inven_max() {
        /* Skip empty items */
        if ware(&st.store, home, n).iqty == 0 {
            continue;
        }

        /* skip stuff if we sold bought it */
        let mut skip_it = cfg!(feature = "vanilla-angband") && skip_held;
        let mut p = 0;
        while p < st.store_sell.sold_item_num {
            let (s_tval, s_sval, s_store) = crate::borg_store_sell::sold_item(&st.store_sell, p as usize);
            let w = ware(&st.store, home, n);
            if s_tval == i32::from(w.tval) && s_sval == i32::from(w.sval) && s_store == home {
                skip_it = true;
            }
            p += 1;
        }
        skip_held = skip_it;
        if skip_it {
            continue;
        }

        /* for wands and staffs adjust charges */
        if is_device(ware(&st.store, home, n).tval) {
            let w = ware(&st.store, home, n);
            charge_each = i32::from(w.pval) / i32::from(w.iqty);
        }

        /* Save the number */
        let qty = min_quantity_as(&st.store, &tr.view(st), home, n);

        /* Remove one item from shop */
        sub_iqty(&mut ware_mut(st, home, n).iqty, qty);

        /* for wands and staffs adjust charges */
        if is_device(ware(&st.store, home, n).tval) {
            let w = ware_mut(st, home, n);
            w.pval = (i32::from(w.pval) - charge_each * qty) as i16;
        }

        /* Examine the home */
        tr.notice_home(st, None, false);

        /* Evaluate the home */
        let s = borg_power_home_as(&st.game, &tr.view(st), tr.home());

        /* Restore shop item */
        restore_ware(st, home, n);

        /* Ignore "bad" sales */
        if s < b_s {
            continue;
        }

        /* Maintain the "best" */
        b_n = n;
        b_s = s;
    }

    /* Examine the home */
    tr.notice_home(st, None, false);

    /* Evaluate the home */
    borg_power_home_as(&st.game, &tr.view(st), tr.home());

    /* Stockpile */
    if b_n >= 0 {
        /* Visit the home */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));

        /* Grab that item */
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(b_n as u8)));

        /* Success */
        return true;
    }

    /* Assume not */
    false
}

/// The four swap globals of borg-trait-swap.c:
/// `weapon_swap`, `weapon_swap_value`, `armour_swap`, `armour_swap_value`.
type Swaps = (i32, i32, i32, i32);

/// Which swap `home_buy_swap` looks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Swap {
    Weapon,
    Armour,
}

/// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1` and
/// `borg.antibounce_count++` (an `int16_t`).
fn purchase_done(cmds: &crate::borg_execute::CommandLog) {
    /* The purchase is complete (item, ware and shop all -1: the record
     * clears them) */
    borg_record(cmds, Record::Goal(GoalChange::ClearShop));

    /* Increment our anti-bounce count to avoid loops */
    borg_record(cmds, Record::Bounce);
}

/// Buy items from the current shop, if desired (`borg_think_shop_buy`).
pub fn borg_think_shop_buy(st: &BorgState) -> bool {
    buy_selected(st, true)
}

/// A Home withdrawal intended for sale is not a newly purchased keeper.
pub fn take_selected_for_sale(st: &BorgState) -> bool {
    buy_selected(st, false)
}

/// A purchase or sale the Borg remembers: the item's `pval`, `tval` and
/// `sval` and the shop (`bought_item_*`, `sold_item_*`; O20).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deal {
    pub pval: i32,
    pub tval: i32,
    pub sval: i32,
    pub store: i32,
}

impl Deal {
    pub(crate) fn of(item: &borg_item, store: i32) -> Self {
        Deal { pval: i32::from(item.pval), tval: i32::from(item.tval), sval: i32::from(item.sval), store }
    }
}

/// Write a purchase into `bought_item_*` (the executor, O20).
pub(crate) fn remember_bought(b: &mut BuyState, deal: Deal) {
    if b.bought_item_nxt >= 9 {
        b.bought_item_nxt = 0;
    }
    let i = b.bought_item_nxt as usize;
    b.bought_item_pval[i] = deal.pval;
    b.bought_item_tval[i] = deal.tval;
    b.bought_item_sval[i] = deal.sval;
    b.bought_item_store[i] = deal.store;
    if cfg!(feature = "vanilla-angband") {
        b.bought_item_num = b.bought_item_nxt;
    }
    b.bought_item_nxt += 1;
    if !cfg!(feature = "vanilla-angband") && b.bought_item_num < b.bought_item_nxt {
        b.bought_item_num = b.bought_item_nxt;
    }
}

fn remember_purchase(cmds: &crate::borg_execute::CommandLog, item: &borg_item, shop: crate::borg_types::ShopIdx) {
    borg_record(cmds, Record::Bought(Deal::of(item, i32::from(shop.0))));
}

/// Live mode calls this only after observing the native transaction.
///
/// It runs between checks (the live town's settling), so it writes the
/// records itself rather than through the executor.
pub fn confirm_purchase(st: &mut BorgState, item: &borg_item, shop: crate::borg_types::ShopIdx, keep: bool) {
    log_purchase(&st.log, &st.borg, &st.store, item, shop);
    if keep { remember_bought(&mut st.buy, Deal::of(item, i32::from(shop.0))); }
    if crate::borg_town_live::active(&st.core) && money_scum_ends(&st.core.cfg, item) {
        st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] = 0;
        borg_note(&st.log, "# Setting Money Scum to 0.");
    }
}

/// The notes and logs of a purchase.
fn log_purchase(
    log: &crate::borg_io::NoteLog,
    borg: &crate::borg::Borg,
    store: &crate::borg_store::StoreState,
    item: &borg_item,
    shop: crate::borg_types::ShopIdx,
) {
    note_desc(log, "# Buying ", item, ".");
    let shop_name = String::from_utf8_lossy(&crate::knowledge::store_feat_name(shop.ix())).to_string();
    crate::borg_object_log::log_buy(borg, item, &shop_name, item.cost, shop == crate::borg_types::ShopIdx::HOME);
    crate::borg_town_dump::dump_purchase(borg, store, shop, item);
}

/// If the Borg is scumming and bought an item this dear, the scumming ends.
fn money_scum_ends(cfg: &[i32], item: &borg_item) -> bool {
    let scum = cfg[BORG_MONEY_SCUM_AMOUNT as usize];
    scum != 0 && item.cost >= scum.wrapping_mul(9) / 10
}

fn reset_money_scum(cmds: &crate::borg_execute::CommandLog, log: &crate::borg_io::NoteLog, cfg: &[i32], item: &borg_item) {
    /* if the borg is scumming and bought it.,
     * reset the scum amount.
     */
    if money_scum_ends(cfg, item) {
        borg_record(cmds, Record::MoneyScumOff);

        /* Log (the donor printed the amount it had just set) */
        borg_note(log, "# Setting Money Scum to 0.");
    }
}

fn buy_selected(st: &BorgState, keep_purchase: bool) -> bool {
    /* Buy something if requested */
    if i32::from(st.borg.goal.shop_raw()) == i32::from(st.think.shop_num) && st.borg.goal.ware.is_some() {
        let shop = i32::from(st.borg.goal.shop_raw());
        let w = i32::from(st.borg.goal.ware_raw());
        // the ware does not change in here
        let item = *ware(&st.store, shop, w);

        let purchase_target = SHOP_MENU_ITEMS[w as usize];

        /* Paranoid */
        if item.tval == 0 {
            purchase_done(&st.cmds);
            return false;
        }

        if !crate::borg_town_live::active(&st.core) { log_purchase(&st.log, &st.borg, &st.store, &item, crate::borg_types::ShopIdx(shop as u8)); }

        /* Buy the desired item */
        borg_execute(&st.cmds, Command::ChooseWare(purchase_target));
        if cfg!(feature = "vanilla-angband")
            || !st.game.opt(crate::headers::list_options_h::OPT_store_buy_direct)
        {
            borg_execute(&st.cmds, Command::Purchase);

            /* Mega-Hack -- Accept the purchase */
            borg_execute(&st.cmds, Command::Accept);
            borg_execute(&st.cmds, Command::Accept);
        }

        if !crate::borg_town_live::active(&st.core) { reset_money_scum(&st.cmds, &st.log, &st.core.cfg, &item); }

        if keep_purchase && !crate::borg_town_live::active(&st.core) { remember_purchase(&st.cmds, &item, crate::borg_types::ShopIdx(shop as u8)); }

        purchase_done(&st.cmds);

        /* leave the store */
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);

        /* I'm not in a store */
        borg_record(&st.cmds, Record::InShop(false));

        /* Success */
        return true;
    }

    /* Nothing to buy */
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buy_state_starts_like_c() {
        let b = BuyState::default();
        assert_eq!(b.bought_item_num, -1);
        assert_eq!(b.bought_item_nxt, 0);
    }

    #[test]
    fn buy_goal_clears_a_pending_pack_sale() {
        let mut st = BorgState::default();
        st.borg.goal.choose_item(Some(crate::borg_types::Slot(5)));
        st.borg.goal.buy_ware(crate::borg_types::ShopIdx(4), crate::borg_types::StockSlot(2));
        assert_eq!(st.borg.goal.item.0, None);
        assert_eq!(st.borg.goal.shop_raw(), 4);
        assert_eq!(st.borg.goal.ware_raw(), 2);
    }

    #[test]
    fn iqty_subtraction_wraps_like_uint8() {
        let mut q: u8 = 1;
        sub_iqty(&mut q, 5);
        assert_eq!(q, 252);
    }
}

// The parts of this module (Track O2, O14).
mod borg_store_buy_useful;
#[allow(unused_imports)]
pub use borg_store_buy_useful::*;
mod borg_store_buy_swaps;
#[allow(unused_imports)]
pub use borg_store_buy_swaps::*;
#[cfg(test)]
mod engine_free_tests {
    //! Buying on the test state (Track O2, O15): which ware the Borg
    //! chooses to buy, from stores the tests stock, as the power values it.
    use crate::borg_headers::borg_trait_h::{BI_FOOD, BI_GOLD, BI_STR};
    use crate::state::BorgState;
    use crate::test_state::{carry, snapshot, stock, think_before_dungeon, warrior_in_a_room};
    use crate::test_tables::{KIND_PHASE, KIND_RATION, SV_FOOD_RATION, SV_SCROLL_PHASE};

    const GENERAL_STORE: i16 = 0;
    const ALCHEMIST: i16 = 4;

    /// The warrior (200 gold) carrying `rations` Rations of Food, with
    /// Rations of Food at 3 gold in the General Store (ware 2) and Scrolls
    /// of Phase Door at 15 in the Alchemist's (ware 0); the shop goals
    /// cleared, as the store think clears them before it shops.
    fn shopping(rations: u8) -> BorgState {
        let mut st = warrior_in_a_room();
        st.item_val.sv_scroll_phase_door = i32::from(SV_SCROLL_PHASE);
        st.item_val.sv_food_ration = i32::from(SV_FOOD_RATION);
        if rations > 0 {
            carry(&mut st, 0, KIND_RATION, rations, "Rations of Food");
        }
        stock(&mut st, GENERAL_STORE as usize, 2, KIND_RATION, 10, 3, "Rations of Food");
        stock(&mut st, ALCHEMIST as usize, 0, KIND_PHASE, 10, 15, "Scrolls of Phase Door");
        snapshot(&mut st);
        think_before_dungeon(&mut st);
        st.borg.goal.clear_shop();
        assert_eq!(st.borg.tr(BI_GOLD), 200);
        assert_eq!(st.borg.tr(BI_FOOD), i32::from(rations));
        st
    }

    fn buy(st: &mut BorgState) -> Option<(i16, i16)> {
        let power = st.borg.power;
        let chose = super::borg_think_shop_buy_useful(st);
        assert_eq!(st.borg.power, power, "the trials leave the power as they found it");
        chose.then_some((st.borg.goal.shop_raw(), st.borg.goal.ware_raw()))
    }

    #[test]
    fn without_food_only_food_is_bought() {
        // With no food the Borg shops only for food (the 'immediate
        // shopping' check), whatever else would raise its power more.
        let mut st = shopping(0);
        // (The stock Borg finds no empty slot in an empty pack, so it
        // buys nothing, #502.)
        let want = if cfg!(feature = "vanilla-angband") { None } else { Some((GENERAL_STORE, 2)) };
        assert_eq!(buy(&mut st), want);
    }

    #[test]
    fn a_ration_and_a_first_phase_door_tie_and_the_first_shop_wins() {
        // borg_power: each ration up to seven is worth 50000, and so is a
        // first Phase Door. With five rations the sixth and the first
        // scroll add the same; the shops are scanned in order and a later
        // ware must do better, so the General Store's ration is bought.
        let mut st = shopping(5);
        assert_eq!(buy(&mut st), Some((GENERAL_STORE, 2)));
    }

    #[test]
    fn with_seven_rations_a_phase_door_is_bought() {
        // An eighth ration adds only 200 (rations eight to ten, Strength 15
        // or more), a first Phase Door 50000.
        let mut st = shopping(7);
        assert!(st.borg.tr(BI_STR) >= 15);
        assert_eq!(buy(&mut st), Some((ALCHEMIST, 0)));
    }
}
