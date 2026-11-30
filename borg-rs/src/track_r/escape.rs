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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmergencyCast {
    DimensionDoor(i32),
    TeleportSelf,
    Portal,
    ActivatePhase,
    ReadPhase,
    PhaseDoor(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EmergencyPlan {
    pub(crate) teleport: [EmergencyCast; 3],
    pub(crate) phase_item: [EmergencyCast; 2],
    pub(crate) phase_spell: [EmergencyCast; 2],
}

impl EmergencyPlan {
    pub(crate) fn new() -> Self {
        use EmergencyCast::*;
        Self {
            teleport: [DimensionDoor(90), TeleportSelf, Portal],
            phase_item: [ActivatePhase, ReadPhase],
            phase_spell: [PhaseDoor(15), Portal],
        }
    }
}

impl std::fmt::Display for EmergencyPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}
