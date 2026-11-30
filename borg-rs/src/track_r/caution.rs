//! Typed approaches to a free staircase while fleeing.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum StairApproach {
    SurvivableAscent,
    CloseAscent,
    ScaryAscent,
    CloseDescent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StairPlan {
    OutOfReach,
    Attempt { up: bool, note: &'static str },
}

impl StairApproach {
    pub(crate) fn plan(self, distance: i32) -> StairPlan {
        let (limit, up, note) = match self {
            Self::SurvivableAscent => (2, true, "# Desperate for Stairs (one)"),
            Self::CloseAscent => (2, true, "# Desperate for Stairs (two)"),
            Self::ScaryAscent => (19, true, "# Desperate for Stairs (three)"),
            Self::CloseDescent => (2, false, "# Desperate for Stairs (four)"),
        };
        if distance == -1 || distance > limit {
            StairPlan::OutOfReach
        } else {
            StairPlan::Attempt { up, note }
        }
    }
}

impl fmt::Display for StairPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfReach => f.write_str("null"),
            Self::Attempt { up, note } => write!(f, "{{\"up\":{up},\"note\":{note:?}}}"),
        }
    }
}
