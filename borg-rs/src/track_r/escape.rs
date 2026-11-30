//! Escape decisions over values sampled by the native caller.

#[derive(Clone, Copy)]
pub(crate) struct CastingRisk {
    pub(crate) hp_percent: i32,
    pub(crate) heavy_stun: bool,
}

impl CastingRisk {
    pub(crate) fn allowed_failure(self) -> i32 {
        match (self.heavy_stun, self.hp_percent > 70) {
            (true, _) => 35,
            (false, true) => 10,
            (false, false) => 25,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct EscapeThreshold {
    pub(crate) avoidance: i32,
    pub(crate) tenths: i32,
    pub(crate) risky_boost: i32,
}

impl EscapeThreshold {
    pub(crate) fn danger(self) -> i32 {
        let weight = self.tenths + self.risky_boost;
        self.avoidance * weight / 10
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LandingRisk {
    pub(crate) scary_squares: i32,
    pub(crate) tolerance: i32,
}

impl LandingRisk {
    pub(crate) fn allowed(self) -> bool {
        self.scary_squares <= self.tolerance
    }
}
