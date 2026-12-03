//! Port of `borg-store.c`: definitions of stores (shops) and store items.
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

use crate::engine::{self, StoreObject};
use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_options_h::OPT_birth_no_selling;
use crate::headers::list_terrain_h::{FEAT_HOME, FEAT_STORE_BLACK};
use crate::headers::obj_desc_h::{ODESC_FULL, ODESC_STORE};
use crate::state::BorgState;
use crate::borg_io::{borg_keypress, ESCAPE, KC_ENTER};
use crate::track_r;
use crate::track_r::effects::Effect;
use crate::track_r::town::{StorePrice, TradeKeys, TradeMenu, TradePreference, TradeTrial, Transaction};
use crate::borg_item::blank_item;

/// `BORG_HOME` (borg-store.h): the home's index in the shops.
pub const BORG_HOME: usize = 7;

/// `SHOP_MENU_ITEMS`: the menu letter of each store slot (with C's
/// terminating NUL).
pub const SHOP_MENU_ITEMS: &[u8] = b"acfhjmnoqruvyzABDFGHJKLMNOPQRSTUVWXYZ\0";

/// One store as the Borg sees it (`borg_shop`).
///
/// The `Vec` is only (re)allocated by `borg_init_store` / `borg_free_store`.
#[derive(Default)]
pub struct BorgShop {
    /// `z_info->store_inven_max` wares.
    pub ware: Vec<borg_item>,
}

/// The stores (`borg_shops`) and the copy taken after each read
/// (`borg_safe_shops`). Empty = NULL (not allocated).
#[derive(Default)]
pub struct StoreState {
    pub shops: Vec<BorgShop>,
    pub safe_shops: Vec<BorgShop>,
}

/// check for the a full home
pub fn borg_home_full(st: &mut BorgState) -> bool {
    // must have a free inventory slot and a free home slot
    let last = usize::from(engine::z_info().store_inven_max) - 1;
    st.store.shops[BORG_HOME].ware[last].iqty != 0
}

/// check for the a full inventory
pub fn borg_inventory_full(st: &mut BorgState) -> bool {
    crate::borg_inventory::borg_first_empty_inventory_slot(st) == -1
}

/// `f_info[feat].shopnum - 1`: the store index of a shop feature.
fn feat_store(feat: u32) -> i32 {
    i32::from(engine::feat_shopnum(feat as usize)) - 1
}

/// `MIN(object_value_real(obj, qty), object_value(obj, qty))`, evaluated
/// as the C macro does (`(a > b) ? b : a`: both, then the smaller again).
fn min_value(obj: StoreObject, qty: i32) -> i32 {
    if obj.value_real(qty) > obj.value(qty) {
        obj.value(qty)
    } else {
        obj.value_real(qty)
    }
}

fn borg_price_item(obj: StoreObject, store_buying: bool, qty: i32, this_store: i32) -> i32 {
    if this_store == feat_store(FEAT_HOME) {
        return 0;
    }

    let priced_as_stack = obj.can_have_charges();
    let value_quantity = if priced_as_stack { qty } else { 1 };
    let minimum = min_value(obj, value_quantity);
    if minimum <= 0 {
        return 0;
    }

    let (base, transaction) = if store_buying {
        let no_selling = engine::player_opt(OPT_birth_no_selling);
        let purse_per_item = if no_selling { 0 } else { engine::store_owner_max_cost(this_store as usize) };
        (minimum, Transaction::StorePays { no_selling, purse_per_item })
    } else {
        (obj.value_real(value_quantity), Transaction::StoreCharges)
    };
    let input = StorePrice {
        base,
        quantity: qty,
        priced_as_stack,
        black_market: this_store == feat_store(FEAT_STORE_BLACK),
        transaction,
    };
    crate::track_r::store_price(input, native_store_price)
}

fn native_store_price(input: StorePrice) -> i32 {
    let mut adjust = if input.black_market { 150 } else { 100 };
    let mut price = input.base;

    if let Transaction::StorePays { no_selling, .. } = input.transaction {
        adjust = 100 + (100 - adjust);
        if adjust > 100 {
            adjust = 100;
        }
        price = price * 2 / 3;
        if input.black_market {
            price /= 2;
        }
        if no_selling {
            return 0;
        }
    } else if input.black_market {
        price *= 2;
    }

    price = ((i64::from(price * adjust) + 50) / 100) as i32;
    if !input.priced_as_stack {
        price *= input.quantity;
    }
    if let Transaction::StorePays { purse_per_item, .. } = input.transaction {
        if price > purse_per_item * input.quantity {
            price = purse_per_item * input.quantity;
        }
    }
    if price <= 0 {
        return input.quantity;
    }
    price
}

pub(crate) fn trade_preferred(input: TradePreference) -> bool {
    crate::track_r::trade_preferred(input, native_trade_preference)
}

fn native_trade_preference(input: TradePreference) -> bool {
    match input.trial {
        TradeTrial::Buy => {
            if input.candidate_power <= input.best_power {
                return false;
            }
            if input.candidate_power == input.best_power && input.candidate_cost >= input.best_cost {
                return false;
            }
            true
        }
        TradeTrial::Sell => {
            if input.candidate_power < input.best_power {
                return false;
            }
            if input.candidate_power == input.best_power && input.candidate_cost >= input.best_cost {
                return false;
            }
            true
        }
        TradeTrial::TakeFromHome | TradeTrial::DepositAtHome => input.candidate_power > input.best_power,
    }
}

fn native_trade_keys(menu: TradeMenu) -> TradeKeys {
    let mut keys = TradeKeys::new();
    match menu {
        TradeMenu::Purchase { target, prompt } => {
            keys.append(&[target]);
            if prompt {
                keys.append(&[u32::from(b'p'), KC_ENTER, KC_ENTER]);
            }
        }
        TradeMenu::Sale { target, quantity, stacked, home } => {
            keys.append(&[u32::from(b's'), target]);
            if stacked || quantity >= 2 {
                let digit = match quantity {
                    5 => Some(b'5'),
                    4 => Some(b'4'),
                    3 => Some(b'3'),
                    2 => Some(b'2'),
                    _ => None,
                };
                if let Some(digit) = digit {
                    keys.append(&[u32::from(digit)]);
                }
                keys.append(&[KC_ENTER]);
            }
            if !home {
                keys.append(&[KC_ENTER, ESCAPE, ESCAPE, ESCAPE]);
            }
        }
    }
    keys
}

pub(crate) fn queue_trade_keys(st: &mut BorgState, menu: TradeMenu) -> TradeKeys {
    let keys = track_r::trade_keys(menu, native_trade_keys);
    for &key in keys.as_slice() {
        borg_keypress(st, key);
    }
    keys
}

pub(crate) fn observe_trade_command(
    st: &BorgState,
    start: Option<usize>,
    trial: TradeTrial,
    keys: TradeKeys,
) {
    if let Some(start) = start {
        let expected = keys.as_slice().iter().copied().chain([ESCAPE; 3]);
        let goals = &st.borg.goal;
        track_r::observe(Effect::TradeCommand {
            trial,
            queue_matches: st.io.queued_since(start).eq(expected),
            goals_cleared: goals.shop == -1 && goals.ware == -1 && goals.item == -1 && !st.borg.in_shop,
        });
    }
}

/// Cheat the "Store" screen
pub fn borg_notice_store(st: &mut BorgState) {
    use crate::track_r::observations::WareRead;
    let live = crate::borg_town_live::active(st);
    // Scan each store
    for store_num in 0..usize::from(engine::z_info().store_max) {
        let read = WareRead::observe(store_num == BORG_HOME, live);
        // The store's wares and the two tables the analyzer reads are
        // borrowed as separate fields of the state, next to the access
        // token the store objects borrow (docs/SELF-REVIEW.md L4).
        let BorgState { access, store, act, item_val, .. } = &mut *st;

        // Clear the Inventory from memory
        store.shops[store_num].ware.fill(blank_item());

        let list = engine::store_stock(access, store_num);

        // Check each existing object in this store
        for (slot, o_ptr) in list.into_iter().enumerate() {
            // Describe the item
            let buf = o_ptr.desc120(ODESC_FULL | ODESC_STORE);
            if buf == b"(nothing)" {
                break;
            }

            // Analyze the item
            // (`borg_item_analyze(&borg_shops[shop].ware[slot], obj, desc, in_store)`)
            crate::borg_item_analyze::borg_item_analyze(
                &mut store.shops[store_num].ware[slot],
                crate::borg_item::NoteOrigin::Ware { shop: store_num as u8, slot: slot as u8 },
                o_ptr.into(),
                &buf,
                read.in_store(),
                act,
                item_val,
            );

            // Save the declared cost
            store.shops[store_num].ware[slot].cost = match read {
                WareRead::PublicQuote => o_ptr.purchase_quote(store_num),
                WareRead::Home | WareRead::LegacyStore => borg_price_item(o_ptr, false, 1, store_num as i32),
            };
        }

        // save a backup copy of the store.  This list should never change
        let StoreState { shops, safe_shops } = &mut st.store;
        safe_shops[store_num].ware.copy_from_slice(&shops[store_num].ware);
    }
}

/// Allocate the shops (`borg_init_store`).
pub fn borg_init_store(st: &mut BorgState) {
    borg_free_store(st);

    let home = feat_store(FEAT_HOME);
    if home != BORG_HOME as i32 {
        let text = format!(
            "borg thinks home is {}, game thinks home is {}.  aborting. ",
            home, BORG_HOME
        );
        engine::msg(st, text.as_bytes());
        st.init.init_failure = true;
    }

    let z = engine::z_info();
    let shops = || -> Vec<BorgShop> {
        (0..z.store_max)
            .map(|_| BorgShop {
                ware: vec![blank_item(); usize::from(z.store_inven_max)],
            })
            .collect()
    };

    // Make the stores in the town
    st.store.shops = shops();

    // Make the "safe" stores in the town
    st.store.safe_shops = shops();

    crate::borg_store_sell::borg_init_store_sell(st);
}

/// Free the shops (`borg_free_store`).
pub fn borg_free_store(st: &mut BorgState) {
    crate::borg_store_sell::borg_free_store_sell(st);

    st.store.safe_shops = Vec::new();
    st.store.shops = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_town_commands_preserve_prompt_order() {
        let target = u32::from(b'a');
        let cases: [(TradeMenu, &[u32]); 4] = [
            (TradeMenu::Purchase { target, prompt: true }, &[target, u32::from(b'p'), KC_ENTER, KC_ENTER]),
            (TradeMenu::Purchase { target, prompt: false }, &[target]),
            (TradeMenu::Sale { target, quantity: 1, stacked: true, home: true },
             &[u32::from(b's'), target, KC_ENTER]),
            (TradeMenu::Sale { target, quantity: 5, stacked: true, home: false },
             &[u32::from(b's'), target, u32::from(b'5'), KC_ENTER, KC_ENTER, ESCAPE, ESCAPE, ESCAPE]),
        ];
        for (menu, expected) in cases {
            assert_eq!(native_trade_keys(menu).as_slice(), expected);
            assert_eq!(menu.keys().as_slice(), expected);
        }
    }

    #[test]
    fn track_r_store_price_keeps_stack_units_and_black_market_rounding() {
        let price = StorePrice {
            base: 7, quantity: 3, priced_as_stack: false, black_market: true,
            transaction: Transaction::StoreCharges,
        };
        let cases = [
            (price, 63),
            (StorePrice { priced_as_stack: true, ..price }, 21),
            (StorePrice { transaction: Transaction::StorePays { no_selling: false, purse_per_item: 10 }, ..price }, 3),
            (StorePrice { transaction: Transaction::StorePays { no_selling: true, purse_per_item: 0 }, ..price }, 0),
            (StorePrice { transaction: Transaction::StorePays { no_selling: false, purse_per_item: 2 },
                          base: 100, ..price }, 6),
        ];
        for (input, total) in cases {
            assert_eq!(native_store_price(input), total);
            assert_eq!(input.total(), total);
        }
    }

    #[test]
    fn shop_menu_items_match_c() {
        assert_eq!(SHOP_MENU_ITEMS.len(), 38);
        assert_eq!(SHOP_MENU_ITEMS[37], 0);
        assert_eq!(&SHOP_MENU_ITEMS[..5], b"acfhj");
    }
}
