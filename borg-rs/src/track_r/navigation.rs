//! Flow decisions over the current observation, before mutating the workspace.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlowRisk {
    pub avoidance: i32,
    pub level: i32,
    pub max_level: i32,
    pub scary: bool,
    pub unique: bool,
    pub vault: bool,
    pub ignoring: bool,
    pub elapsed: i32,
    pub food: i32,
    pub direct: bool,
}

impl FlowRisk {
    pub(crate) fn limit(self) -> i32 {
        let avoidance = self.avoidance;
        match self {
            Self { level: 0, direct: true, .. } => avoidance / 10,
            Self { level: 0, .. } => avoidance * 3 / 10,
            Self { food: 0, .. } => avoidance * 100,
            Self { elapsed: 5001.., .. } => avoidance * 25,
            Self { ignoring: true, .. } => avoidance * 5,
            Self { scary: true, level: ..=5, .. } => avoidance * 3,
            Self { unique: true, vault: true, max_level: 50, .. } => avoidance * 3,
            Self { scary: true, .. } => avoidance * 2,
            Self { max_level: 50, .. } => avoidance * 5 / 10,
            _ => avoidance * 3 / 10,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DirectGrid {
    pub x: i32,
    pub y: i32,
}

impl fmt::Display for DirectGrid {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{{\"x\":{},\"y\":{}}}", self.x, self.y)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DirectPath {
    pub start: DirectGrid,
    pub end: DirectGrid,
}

impl DirectPath {
    pub(crate) fn grid(self, distance: i32) -> DirectGrid {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let (width, height) = (dx.abs(), dy.abs());
        if width == 0 && height == 0 {
            return self.start;
        }
        let (x, y) = if height > width {
            ((distance * width + (height - 1) / 2) / height, distance)
        } else {
            (distance, (distance * height + (width - 1) / 2) / width)
        };
        DirectGrid { x: self.start.x + dx.signum() * x, y: self.start.y + dy.signum() * y }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlowBudget {
    pub next_cost: i32,
    pub depth_limit: i32,
    pub origin_cost: Option<i32>,
}

impl FlowBudget {
    pub(crate) fn can_expand(self) -> bool {
        let limit = self.origin_cost.map_or(self.depth_limit, |origin| origin.min(self.depth_limit));
        self.next_cost <= limit
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlowTie {
    pub candidate_cost: i32,
    pub best_cost: i32,
    pub equal_count: u32,
    pub depth: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FlowTiePlan {
    pub equal_count: u32,
    pub draw_bound: u32,
    pub skip: bool,
}

impl fmt::Display for FlowTiePlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{{\"equal_count\":{},\"draw_bound\":{},\"skip\":{}}}",
               self.equal_count, self.draw_bound, self.skip)
    }
}

impl FlowTie {
    pub(crate) fn plan(self) -> FlowTiePlan {
        let previous_count = if self.candidate_cost < self.best_cost { 0 } else { self.equal_count };
        let equal_count = previous_count + u32::from(self.depth >= 0);
        let is_tie = equal_count >= 2;
        FlowTiePlan {
            equal_count,
            draw_bound: if self.depth == 0 && is_tie { equal_count } else { 0 },
            skip: self.depth > 0 && is_tie,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FlowCell {
    pub known: bool,
    pub blocked: bool,
    pub ignores_danger: bool,
    pub vanilla: bool,
    pub seed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlowCellPlan {
    Block,
    Use,
    MarkKnown,
    Assess,
}

impl fmt::Display for FlowCellPlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl FlowCell {
    pub(crate) fn plan(self) -> FlowCellPlan {
        if self.blocked {
            return FlowCellPlan::Block;
        }
        if self.known || (self.ignores_danger && !self.vanilla) {
            return FlowCellPlan::Use;
        }
        if self.ignores_danger && !self.seed {
            FlowCellPlan::MarkKnown
        } else {
            FlowCellPlan::Assess
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StairEligibility {
    Either {
        up: bool,
        down: bool,
        fleeing: bool,
        scary: bool,
        avoidance: i32,
        health: i32,
        low_food: bool,
        light: bool,
        depth: i32,
    },
    Up { available: bool, forced_descent: bool },
    DownFood { brave: bool, depth: i32, scary: bool, low_food: bool },
    DownFinish { up: bool, light: bool, recalling: bool },
}

impl StairEligibility {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Either { up, down, fleeing, scary, avoidance, health, low_food, light, depth } => {
                let has_route = up || (down && (fleeing || scary || avoidance > health * 15 / 10 || !low_food));
                has_route && (light || depth == 0)
            }
            Self::Up { available, forced_descent } => available && !forced_descent,
            Self::DownFood { brave, depth, scary, low_food } => brave || depth == 0 || scary || !low_food,
            Self::DownFinish { up, light, recalling } => (light || !up) && !recalling,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct UpStairSearch {
    pub level: i32,
    pub light: bool,
    pub desperate: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StairSpread {
    Optimize,
    AvoidUnknown,
    Explore,
}

impl fmt::Display for StairSpread {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl UpStairSearch {
    pub(crate) fn spread(self) -> StairSpread {
        match self {
            Self { level: 36.., .. } | Self { light: false, .. } => StairSpread::Optimize,
            Self { desperate: true, .. } => StairSpread::Explore,
            _ => StairSpread::AvoidUnknown,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StairLeash {
    pub distance: i32,
    pub limit: i32,
    pub returning: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeashDecision {
    Keep,
    Return,
    Clear,
}

impl fmt::Display for LeashDecision {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl StairLeash {
    pub(crate) fn decision(self) -> LeashDecision {
        match self.returning {
            false if self.distance > self.limit => LeashDecision::Return,
            true if self.distance < 3 => LeashDecision::Clear,
            _ => LeashDecision::Keep,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RecallWait {
    NoLight { pending: bool },
    SafeGrid { danger: i32 },
}

impl RecallWait {
    pub(crate) fn should_wait(self) -> bool {
        match self {
            Self::NoLight { pending } => pending,
            Self::SafeGrid { danger } => danger <= 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stair_leash_keeps_exact_return_and_clear_thresholds() {
        let start = StairLeash { distance: 23, limit: 23, returning: false };
        assert_eq!(start.decision(), LeashDecision::Keep);
        assert_eq!(StairLeash { distance: 24, ..start }.decision(), LeashDecision::Return);
        assert_eq!(StairLeash { distance: 3, returning: true, ..start }.decision(), LeashDecision::Keep);
        assert_eq!(StairLeash { distance: 2, returning: true, ..start }.decision(), LeashDecision::Clear);
    }

    #[test]
    fn recall_wait_depends_on_pending_recall_or_local_danger() {
        assert!(RecallWait::NoLight { pending: true }.should_wait());
        assert!(!RecallWait::NoLight { pending: false }.should_wait());
        assert!(RecallWait::SafeGrid { danger: 0 }.should_wait());
        assert!(!RecallWait::SafeGrid { danger: 1 }.should_wait());
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExplorationLeash {
    pub pickup: bool,
    pub level: i32,
    pub depth: i32,
    pub twitch: i32,
}

impl ExplorationLeash {
    pub(crate) fn distance(self) -> i32 {
        let limited = if self.pickup { self.level < 20 } else { self.depth >= self.level - 5 };
        let base = if limited { self.level * 3 + 9 } else { 250 };
        base + if self.twitch > 21 { self.twitch } else { 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RouteLeash {
    PickupProbe { nearness: i32, level: i32 },
    ExplorationProbe { depth: i32, level: i32 },
    InRange { cost: i32, limit: i32 },
}

impl RouteLeash {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::PickupProbe { nearness, level } => nearness > 5 && level < 20,
            Self::ExplorationProbe { depth, level } => level < 20 && depth >= level - 5,
            Self::InRange { cost, limit } => cost <= limit,
        }
    }
}
