//! The opt-in route and reasons for a dungeon trip.

use std::fmt;

use crate::borg_trip::{
    Action, Decision, Reason, Route, TripInputs, TripParams, MAX_DEPTH, RECALL_MIN_DEPTH,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Enabled { option: i32 },
    SaleGate { depth: i32, level: i32, gold: i32 },
    Sellable { count: i32 },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Enabled { option } => option == 1,
            Self::SaleGate { depth, level, gold } => depth != 0 && level < 25 && gold < 25000,
            Self::Sellable { count } => count >= 13,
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
