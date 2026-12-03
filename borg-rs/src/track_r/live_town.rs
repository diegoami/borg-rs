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
