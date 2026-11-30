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

#[derive(Clone, Copy, Debug)]
pub(crate) enum RetreatPosition {
    Open { current_danger: i32 },
    SurroundedNearby,
    SurroundedFar,
    SurroundedBelowLevelTwenty,
}

#[derive(Clone, Copy)]
pub(crate) struct RetreatStep {
    pub(crate) position: RetreatPosition,
    pub(crate) hit_points: i32,
    pub(crate) danger: i32,
}

impl RetreatStep {
    pub(crate) fn allowed(self) -> bool {
        let hp = self.hit_points;
        match self.position {
            RetreatPosition::Open { current_danger } => {
                self.danger < hp * 4 / 10 && self.danger <= current_danger * 5 / 10
            }
            RetreatPosition::SurroundedNearby => self.danger < hp * 15 / 10,
            RetreatPosition::SurroundedFar => self.danger < hp,
            RetreatPosition::SurroundedBelowLevelTwenty => self.danger < hp * 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CautionStep {
    Direction(i32),
    Neighbor(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveEffect {
    SetGoal(CautionStep),
    Note,
    QueueStep(CautionStep),
    ClearFlow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MovePlan(pub(crate) [MoveEffect; 4]);

impl CautionStep {
    pub(crate) fn plan(self) -> MovePlan {
        MovePlan([
            MoveEffect::SetGoal(self),
            MoveEffect::Note,
            MoveEffect::QueueStep(self),
            MoveEffect::ClearFlow,
        ])
    }
}

impl fmt::Display for MovePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}
