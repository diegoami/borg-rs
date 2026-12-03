//! Path interruption and how much of an interrupted projectile still counts.

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unmapped {
    pub detected: bool,
    pub fear: i32,
    pub avoidance: i32,
}

impl Unmapped {
    pub(crate) fn blocks_unknown(self) -> bool {
        !self.detected && self.fear < self.avoidance / 20
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Miss {
    Continue,
    Skip,
    SkipAndForget,
}

impl std::fmt::Display for Miss {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

pub(crate) fn miss(previous: i32) -> Miss {
    match previous {
        value if value <= -12 => Miss::SkipAndForget,
        value if value < 0 => Miss::Skip,
        _ => Miss::Continue,
    }
}

pub(crate) fn stopped_score(radius: i32, partial: i32) -> i32 {
    match radius {
        -1 | 10 => partial,
        _ => 0,
    }
}
