//! Entry and destination policy for the opt-in live town planner.

use std::fmt;

use crate::borg_town_record::action;
use crate::borg_town_shadow::TownAction;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Active {
        config: i32,
    },
    StoresDisabled {
        config: i32,
    },
    Overdue {
        dwell: i32,
        bounces: i16,
    },
    KeepDestination {
        inside: bool,
        shop: i16,
        has_action: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Active { config } => config == 1,
            Self::StoresDisabled { config } => config != 0,
            Self::Overdue { dwell, bounces } => dwell > 2000 || bounces > 1350,
            Self::KeepDestination {
                inside,
                shop,
                has_action,
            } => !inside && shop >= 0 && has_action,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Visit {
    Away,
    Disabled,
    Manual(i16),
    Plan,
}

impl fmt::Display for Visit {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn visit(depth: i32, disabled: bool, manual: Option<i16>) -> Visit {
    if depth != 0 {
        Visit::Away
    } else if disabled {
        Visit::Disabled
    } else {
        manual.map_or(Visit::Plan, Visit::Manual)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Destination(pub Option<(i16, i16, i16)>);

impl fmt::Display for Destination {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn destination(plan: TownAction) -> Destination {
    let [shop, slot, quantity, _] = plan.at;
    let Ok(slot) = i16::try_from(slot) else {
        return Destination(None);
    };
    if slot < 0 || quantity <= 0 {
        return Destination(None);
    }
    let destination = match (plan.code, shop) {
        (action::BUY, 0..=6) => (shop as i16, slot, -1),
        (action::SELL, 0..=6) => (shop as i16, -1, slot),
        (action::STORE, _) => (7, -1, slot),
        (action::TAKE_HOME | action::SELL_HOME, _) => (7, slot, -1),
        (action::DROP, _) => (-1, -1, slot),
        _ => return Destination(None),
    };
    Destination(Some(destination))
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Settlement {
    Home,
    Purchase,
    Sale,
}

impl Settlement {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Purchase => "purchase",
            Self::Sale => "sale",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TransactionCheck {
    NewVisit {
        recorded: Option<i32>,
        level: i32,
    },
    Purchase {
        before_qty: u32,
        after_qty: u32,
        before_gold: i32,
        after_gold: i32,
    },
    HomeMove {
        stored: bool,
        before: u32,
        after: u32,
    },
    SaleRejected {
        unchanged_offer: bool,
    },
    MatchingStore {
        planned: i16,
        current: i16,
    },
    DropStack {
        present: bool,
        in_pack: bool,
    },
}

impl TransactionCheck {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::NewVisit { recorded, level } => recorded != Some(level),
            Self::Purchase {
                before_qty,
                after_qty,
                before_gold,
                after_gold,
            } => after_qty > before_qty || after_gold < before_gold,
            Self::HomeMove {
                stored,
                before,
                after,
            } => {
                if stored {
                    after < before
                } else {
                    after > before
                }
            }
            Self::SaleRejected { unchanged_offer } => unchanged_offer,
            Self::MatchingStore { planned, current } => current >= 0 && planned == current,
            Self::DropStack { present, in_pack } => present && in_pack,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dispatch {
    Buy,
    TakeHome,
    SellHome,
    Sell,
    Store,
    Drop,
    None,
}

impl fmt::Display for Dispatch {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn dispatch(code: i64) -> Dispatch {
    match code {
        action::BUY => Dispatch::Buy,
        action::TAKE_HOME => Dispatch::TakeHome,
        action::SELL_HOME => Dispatch::SellHome,
        action::SELL => Dispatch::Sell,
        action::STORE => Dispatch::Store,
        action::DROP => Dispatch::Drop,
        _ => Dispatch::None,
    }
}

impl Dispatch {
    pub(crate) fn needs_carry_check(self) -> bool {
        matches!(self, Self::Buy | Self::TakeHome | Self::SellHome)
    }
}
