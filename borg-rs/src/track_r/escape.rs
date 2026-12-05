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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DirectEscape {
    DimensionDoor(i32),
    TeleportSelf(i32),
    Portal(i32),
    ShadowShift(i32),
    ReadTeleport,
    StaffTeleportChecked,
    ActivateTeleport,
    LeaveLevel,
    StaffTeleport,
    TeleportLevel(i32),
    ReadPhase,
    ActivatePhase,
    PhaseDoor(i32),
    PhaseDoorUnchecked,
    PortalUnchecked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CriticalEscapePlan {
    pub(crate) teleport: [DirectEscape; 14],
    pub(crate) phase: [DirectEscape; 4],
}

impl CriticalEscapePlan {
    pub(crate) fn new() -> Self {
        use DirectEscape::*;
        let strict = 5;
        let relaxed = 24;
        let phase = 15;
        Self {
            teleport: [
                DimensionDoor(strict), TeleportSelf(strict), Portal(strict), ShadowShift(strict),
                ReadTeleport, StaffTeleportChecked, ActivateTeleport, LeaveLevel,
                DimensionDoor(relaxed), TeleportSelf(relaxed), Portal(relaxed), ShadowShift(relaxed),
                StaffTeleport, TeleportLevel(relaxed),
            ],
            phase: [ReadPhase, ActivatePhase, PhaseDoor(phase), Portal(phase)],
        }
    }
}

impl std::fmt::Display for CriticalEscapePlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StandardEscapeStage {
    TierTwoTeleport,
    TierTwoPhase,
    TierThreePhase,
    TierThreeTeleport,
    TierThreeFallbackPhase,
    TierFourPhase,
    TierFourTeleport,
    TierFourFallbackPhase,
    TierFivePhase,
    TierFiveTeleport,
    TierFiveFallbackPhase,
    TierSixPhase,
    TierSixTeleport,
    ShootAndScoot,
    TierEightPhase,
    TierEightTeleport,
}

const MAX_STANDARD_ATTEMPTS: usize = 12;

impl StandardEscapeStage {
    pub(crate) fn attempts(self, allow_fail: i32) -> impl Iterator<Item = DirectEscape> {
        use StandardEscapeStage::*;

        let attempts = match self {
            TierTwoTeleport => tier_two_teleport(allow_fail).into_slots(),
            TierTwoPhase => tier_two_phase(allow_fail).into_slots(),
            TierThreePhase | TierSixPhase | TierEightPhase => tier_three_phase(allow_fail).into_slots(),
            TierThreeTeleport => tier_three_teleport(allow_fail).into_slots(),
            TierThreeFallbackPhase => tier_three_fallback_phase(allow_fail).into_slots(),
            TierFourPhase | TierFivePhase => phase_then_shadow(allow_fail).into_slots(),
            TierFourTeleport => tier_four_teleport(allow_fail).into_slots(),
            TierFourFallbackPhase => tier_four_fallback_phase(allow_fail).into_slots(),
            TierFiveTeleport => tier_five_teleport(allow_fail).into_slots(),
            TierFiveFallbackPhase => tier_five_fallback_phase(allow_fail).into_slots(),
            TierSixTeleport => tier_six_teleport(allow_fail).into_slots(),
            ShootAndScoot => shoot_and_scoot(allow_fail).into_slots(),
            TierEightTeleport => tier_eight_teleport(allow_fail).into_slots(),
        };
        attempts.into_iter().flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StandardEscapePlan<const N: usize>(pub(crate) [DirectEscape; N]);

impl<const N: usize> StandardEscapePlan<N> {
    fn into_slots(self) -> [Option<DirectEscape>; MAX_STANDARD_ATTEMPTS] {
        const { assert!(N <= MAX_STANDARD_ATTEMPTS) };
        std::array::from_fn(|index| self.0.get(index).copied())
    }
}

impl<const N: usize> std::fmt::Display for StandardEscapePlan<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn tier_two_teleport(allow_fail: i32) -> StandardEscapePlan<12> {
    use DirectEscape::*;
    let strict = allow_fail - 10;
    StandardEscapePlan([
        DimensionDoor(strict),
        TeleportSelf(strict),
        Portal(strict),
        ShadowShift(strict),
        StaffTeleportChecked,
        ActivateTeleport,
        ReadTeleport,
        DimensionDoor(allow_fail),
        TeleportSelf(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        StaffTeleport,
    ])
}

pub(crate) fn tier_two_phase(_allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoorUnchecked,
        PortalUnchecked,
        ReadPhase,
        ActivatePhase,
    ])
}

pub(crate) fn tier_three_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail),
        Portal(allow_fail),
        ActivatePhase,
        ReadPhase,
    ])
}

pub(crate) fn tier_three_teleport(allow_fail: i32) -> StandardEscapePlan<8> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail),
        TeleportSelf(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        ActivateTeleport,
        StaffTeleportChecked,
        ReadTeleport,
        ActivatePhase,
    ])
}

pub(crate) fn tier_three_fallback_phase(allow_fail: i32) -> StandardEscapePlan<5> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        ActivatePhase,
        ReadPhase,
    ])
}

pub(crate) fn phase_then_shadow(allow_fail: i32) -> StandardEscapePlan<5> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), Portal(allow_fail),
        ActivatePhase, ShadowShift(allow_fail),
        ReadPhase,
    ])
}

pub(crate) fn tier_four_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ShadowShift(allow_fail), ReadTeleport,
        StaffTeleportChecked,
    ])
}

pub(crate) fn tier_four_fallback_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), ActivatePhase,
        ActivateTeleport, ReadPhase,
    ])
}

pub(crate) fn tier_five_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ShadowShift(allow_fail),
        ActivateTeleport, ReadTeleport,
        StaffTeleportChecked,
    ])
}

pub(crate) fn tier_five_fallback_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), ActivatePhase,
        ReadPhase, ActivateTeleport,
    ])
}

pub(crate) fn tier_six_teleport(allow_fail: i32) -> StandardEscapePlan<6> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ReadTeleport, StaffTeleportChecked,
    ])
}

pub(crate) fn shoot_and_scoot(allow_fail: i32) -> StandardEscapePlan<2> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), Portal(allow_fail),
    ])
}

pub(crate) fn tier_eight_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ReadTeleport, StaffTeleportChecked,
        LeaveLevel,
    ])
}
