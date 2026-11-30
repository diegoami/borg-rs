//! Flow decisions over the current observation, before mutating the workspace.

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
}

impl FlowRisk {
    pub(crate) fn limit(self) -> i32 {
        let avoidance = self.avoidance;
        match self {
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
