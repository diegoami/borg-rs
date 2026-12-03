//! The opt-in route and reasons for a dungeon trip.

use std::fmt;

use crate::headers::list_tvals_h::{TV_FLASK, TV_FOOD, TV_MUSHROOM, TV_POTION, TV_SCROLL};

use crate::borg_trip::{
    Action, Decision, Reason, Route, TripInputs, TripParams, MAX_DEPTH, RECALL_MIN_DEPTH,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Enabled { option: i32 },
    SaleGate { depth: i32, level: i32, gold: i32 },
    Sellable { count: i32 },
    LearnFromSale(u8),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Enabled { option } => option == 1,
            Self::SaleGate { depth, level, gold } => depth != 0 && level < 25 && gold < 25000,
            Self::Sellable { count } => count >= 13,
            Self::LearnFromSale(tval) => {
                matches!(u32::from(tval), TV_POTION | TV_SCROLL | TV_FOOD | TV_MUSHROOM | TV_FLASK)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NewOpportunity {
    pub gold: i64,
    pub ids: i32,
    pub spell: bool,
    pub departure_gold: i64,
    pub departure_ids: i32,
    pub departure_spell: bool,
    pub id_price: Option<i64>,
}

impl NewOpportunity {
    pub(crate) fn available(self) -> bool {
        if self.spell {
            return !self.departure_spell;
        }
        (!self.departure_spell && self.ids > self.departure_ids)
            || (self.ids == 0 && crossed_quote(self.gold, self.departure_gold, self.id_price))
    }
}

pub(crate) fn crossed_quote(gold: i64, departure_gold: i64, price: Option<i64>) -> bool {
    price.is_some_and(|price| departure_gold < price && gold >= price)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LearningGate {
    RuneResource { has_runes: bool, ids: i32, spell: bool, stores: bool, gold: i64, quote: Option<i64> },
    AskToSell { stores: bool, aware: bool },
    WorthSelling { value: i32 },
    ChangedResources { has_runes: bool, rune_resource: bool, new_opportunity: bool, stores: bool,
        gold: i64, departure_gold: i64, quote: Option<i64> },
}

impl LearningGate {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::RuneResource { has_runes, ids, spell, stores, gold, quote } => {
                has_runes && (ids > 0 || spell || stores && quote.is_some_and(|price| price <= gold))
            }
            Self::AskToSell { stores, aware } => stores && !aware,
            Self::WorthSelling { value } => value > 0,
            Self::ChangedResources { has_runes: true, rune_resource, new_opportunity, .. } => {
                rune_resource && new_opportunity
            }
            Self::ChangedResources { stores, gold, departure_gold, quote, .. } => {
                stores && crossed_quote(gold, departure_gold, quote)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Learning {
    Actionable,
    Exploratory,
    Deferred,
}

impl fmt::Display for Learning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LearningOpportunity {
    pub already_tried: bool,
    pub new_opportunity: bool,
    pub rune_resource: bool,
    pub sale_learning: bool,
    pub stores: bool,
    pub gold: i64,
}

impl LearningOpportunity {
    pub(crate) fn classify(self) -> Learning {
        match self {
            Self { already_tried: true, new_opportunity: false, .. } => Learning::Deferred,
            Self { rune_resource: true, .. } | Self { sale_learning: true, .. } => Learning::Actionable,
            Self { stores: true, gold, .. } if gold > 0 => Learning::Exploratory,
            _ => Learning::Deferred,
        }
    }
}

pub(crate) fn decision(inputs: &TripInputs, params: &TripParams) -> Decision {
    let target = (inputs.prepared_depth - params.depth_margin).clamp(1, MAX_DEPTH);
    let mut reasons = Vec::new();
    let action = if inputs.depth == 0 {
        Action::Continue
    } else {
        if !inputs.prepared_here && !inputs.restock {
            reasons.push(Reason::Unprepared {
                depth: inputs.depth,
                prepared_depth: inputs.prepared_depth,
            });
        }
        let ascend = !reasons.is_empty();
        if inputs.restock {
            reasons.push(Reason::Restock);
        }
        let free = inputs.pack_free();
        if free <= params.pack_slack {
            reasons.push(Reason::PackFull {
                free,
                slack: params.pack_slack,
            });
        }
        if params.unknown_stacks > 0 {
            let stacks = inputs.knowledge_actionable + inputs.knowledge_exploratory;
            if stacks >= params.unknown_stacks {
                reasons.push(Reason::Unknown {
                    stacks,
                    threshold: params.unknown_stacks,
                });
            }
        }
        if params.return_gold > 0 {
            let worth = inputs.gold + inputs.sale_value;
            let threshold = i64::from(params.return_gold) * i64::from(inputs.clevel.max(1));
            if worth >= threshold {
                reasons.push(Reason::Purse { worth, threshold });
            }
        }
        if ascend {
            Action::Ascend
        } else if !reasons.is_empty() {
            Action::Return
        } else if inputs.depth < target {
            reasons.push(Reason::BelowPlan {
                depth: inputs.depth,
                target,
            });
            Action::Descend
        } else if inputs.depth > target {
            reasons.push(Reason::BeyondPlan {
                depth: inputs.depth,
                target,
            });
            Action::Ascend
        } else {
            reasons.push(Reason::AtPlan {
                depth: inputs.depth,
                target,
            });
            Action::Continue
        }
    };
    let route = match action {
        Action::Return if inputs.recall > 0 && inputs.depth >= RECALL_MIN_DEPTH => Route::Recall,
        Action::Return | Action::Ascend if inputs.up_stairs_known => Route::Stairs,
        Action::Descend if inputs.down_stairs_known => Route::Stairs,
        Action::Continue => Route::None,
        _ => Route::Search,
    };
    Decision {
        action,
        route,
        target,
        reasons,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Heading(pub i32, pub bool);

impl fmt::Display for Heading {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn apply(action: Action, heading: Heading) -> Heading {
    match action {
        Action::Return => Heading(heading.0.min(-1), true),
        _ => heading,
    }
}
