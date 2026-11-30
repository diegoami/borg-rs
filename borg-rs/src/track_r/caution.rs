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

#[derive(Clone, Copy, Debug)]
pub(crate) enum StairRule {
    Readiness { ready_morgoth: i32, king: bool, force_descend: bool },
    ScaryAscent { force_descend: Option<bool> },
    Fleeing(bool),
    Prepared(bool),
    Supplies { short: Option<bool> },
    Selling { count: Option<i32> },
    ScaryDescent(bool),
    Town { depth: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StairChange {
    Keep,
    AllowUp,
    AllowDown,
    BlockDown,
}

impl fmt::Display for StairChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "\"{self:?}\"")
    }
}

impl StairRule {
    pub(crate) fn change(self) -> StairChange {
        match self {
            Self::Readiness { ready_morgoth: 0, king: false, force_descend: false }
            | Self::ScaryAscent { force_descend: Some(false) } => StairChange::AllowUp,
            Self::Fleeing(true) | Self::Prepared(true) | Self::ScaryDescent(true)
            | Self::Town { depth: 0 } => StairChange::AllowDown,
            Self::Supplies { short: Some(true) } | Self::Selling { count: Some(13..) } => {
                StairChange::BlockDown
            }
            _ => StairChange::Keep,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BackAwayDanger {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
    pub(crate) best_danger: i32,
    pub(crate) max_level: Option<i32>,
}

impl BackAwayDanger {
    pub(crate) fn accept(self) -> bool {
        let Some(max_level) = self.max_level else {
            return false;
        };
        let limit = if max_level >= 35 { 6 } else { 8 };
        self.danger <= self.avoidance
            && self.danger <= self.best_danger * limit / 10
            && self.danger <= self.best_danger
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BackAwayTie {
    pub(crate) recovering: bool,
    pub(crate) best_freedom: i32,
    pub(crate) freedom: i32,
    pub(crate) depth: Option<i32>,
}

impl BackAwayTie {
    pub(crate) fn accept(self) -> bool {
        self.recovering || (self.freedom >= self.best_freedom && self.depth.is_some_and(|depth| depth < 85))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RetreatRouteRule {
    Bounds { x_distance: i32, y_distance: i32, best_distance: i32 },
    StepLimit(i32),
    Safer { next: i32, current: i32 },
}

impl RetreatRouteRule {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Bounds { x_distance, y_distance, best_distance } => {
                x_distance.max(y_distance) <= best_distance
            }
            Self::StepLimit(steps) => steps < 10,
            Self::Safer { next, current } => next < current,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CautionGoal {
    Leaving,
    Fleeing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GoalEffect {
    Note,
    Set,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GoalPlan(pub(crate) &'static [GoalEffect]);

impl GoalPlan {
    pub(crate) fn start(active: bool) -> Self {
        if active { Self(&[]) } else { Self(&[GoalEffect::Note, GoalEffect::Set]) }
    }
}

impl std::fmt::Display for GoalPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CautionResponse {
    DefendFirst,
    HealFirst,
    HealWhileFleeing,
    KeepFleeing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CautionAction {
    Heal,
    Defend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ResponsePlan(pub(crate) &'static [CautionAction]);

impl CautionResponse {
    pub(crate) fn plan(self) -> ResponsePlan {
        use CautionAction::*;

        ResponsePlan(match self {
            Self::DefendFirst => &[Defend, Heal],
            Self::HealFirst => &[Heal, Defend],
            Self::HealWhileFleeing => &[Heal],
            Self::KeepFleeing => &[],
        })
    }
}

impl std::fmt::Display for ResponsePlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}
