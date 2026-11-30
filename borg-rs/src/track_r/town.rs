//! Town decisions over donor prices, quantities and trial scores.

use std::fmt;

use crate::borg_io::{ESCAPE, KC_ENTER};
use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_FOOD, TV_SHOT};
use crate::headers::ui_event_h::keycode_t;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TradeQuantity {
    pub gold: i32,
    pub item_value: i32,
    pub aware: bool,
    pub tval: u8,
    pub quantity: u8,
}

impl TradeQuantity {
    pub(crate) fn amount(self) -> i32 {
        let bundle = match u32::from(self.tval) {
            TV_SHOT | TV_ARROW | TV_BOLT => 5,
            TV_FOOD => 3,
            _ => return 1,
        };
        if self.gold >= 250 && self.item_value <= 5 && self.aware {
            i32::from(self.quantity).min(bundle)
        } else {
            1
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Transaction {
    StorePays { no_selling: bool, purse_per_item: i32 },
    StoreCharges,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StorePrice {
    pub base: i32,
    pub quantity: i32,
    pub priced_as_stack: bool,
    pub black_market: bool,
    pub transaction: Transaction,
}

impl StorePrice {
    pub(crate) fn total(self) -> i32 {
        let (price, adjustment, cap) = match self.transaction {
            Transaction::StorePays { no_selling, purse_per_item } => {
                let pay = self.base * 2 / 3;
                let (price, adjustment) = if self.black_market { (pay / 2, 50) } else { (pay, 100) };
                if no_selling {
                    return 0;
                }
                (price, adjustment, Some(purse_per_item * self.quantity))
            }
            Transaction::StoreCharges if self.black_market => (self.base * 2, 150, None),
            Transaction::StoreCharges => (self.base, 100, None),
        };
        let rounded = ((i64::from(price * adjustment) + 50) / 100) as i32;
        let total = if self.priced_as_stack { rounded } else { rounded * self.quantity };
        let capped = cap.map_or(total, |purse| total.min(purse));
        if capped <= 0 { self.quantity } else { capped }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TradeTrial {
    Buy,
    Sell,
    TakeFromHome,
    DepositAtHome,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TradePreference {
    pub trial: TradeTrial,
    pub candidate_power: i32,
    pub best_power: i32,
    pub candidate_cost: i32,
    pub best_cost: i32,
}

impl TradePreference {
    pub(crate) fn preferred(self) -> bool {
        match self.trial {
            TradeTrial::Sell => (self.candidate_power, self.best_cost) > (self.best_power, self.candidate_cost),
            TradeTrial::Buy | TradeTrial::TakeFromHome | TradeTrial::DepositAtHome => {
                self.candidate_power > self.best_power
            }
        }
    }

}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TradeMenu {
    Purchase { target: keycode_t, prompt: bool },
    Sale { target: keycode_t, quantity: i32, stacked: bool, home: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct TradeKeys {
    keys: [keycode_t; 8],
    count: usize,
}

impl TradeKeys {
    pub(crate) fn new() -> Self {
        Self { keys: [0; 8], count: 0 }
    }

    pub(crate) fn append(&mut self, keys: &[keycode_t]) {
        self.keys[self.count..self.count + keys.len()].copy_from_slice(keys);
        self.count += keys.len();
    }

    pub(crate) fn as_slice(&self) -> &[keycode_t] {
        &self.keys[..self.count]
    }
}

impl fmt::Display for TradeKeys {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:?}", self.as_slice())
    }
}

impl TradeMenu {
    pub(crate) fn keys(self) -> TradeKeys {
        let mut keys = TradeKeys::new();
        match self {
            Self::Purchase { target, prompt } => {
                keys.append(&[target]);
                if prompt {
                    keys.append(&[u32::from(b'p'), KC_ENTER, KC_ENTER]);
                }
            }
            Self::Sale { target, quantity, stacked, home } => {
                keys.append(&[u32::from(b's'), target]);
                if stacked || quantity >= 2 {
                    if (2..=5).contains(&quantity) {
                        keys.append(&[u32::from(b'0') + quantity as u32]);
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
}
