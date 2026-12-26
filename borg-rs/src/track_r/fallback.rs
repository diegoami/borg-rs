//! Policies for stair scumming and the action fallbacks when the Borg is stuck.

use std::fmt;

use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};

#[derive(Clone, Copy, Debug)]
pub(crate) enum ScumCheck {
    Stop { depth: i32, weak: bool },
    ReadStair { actual: u32, known: u32 },
    SearchDown { depth: i32, feature: u32 },
    ContinueDown { depth: i32, distance: i32, feature: u32 },
    SearchUp { depth: i32, feature: u32 },
    ContinueUp { distance: i32, feature: u32 },
    UseAnyStair { depth: i32 },
}

impl ScumCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Stop { depth, weak } => weak || depth == 0,
            Self::ReadStair { actual, known } => actual != known,
            Self::SearchDown { depth, feature } => depth < 30 || matches!(feature, FEAT_LESS | FEAT_MORE),
            Self::ContinueDown { depth, distance, feature } => {
                depth < 30 || distance < 8 || feature == FEAT_MORE
            }
            Self::SearchUp { depth, feature } => depth != 1 && matches!(feature, FEAT_LESS | FEAT_MORE),
            Self::ContinueUp { distance, feature } => distance < 8 || feature == FEAT_LESS,
            Self::UseAnyStair { depth } => depth >= 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BraveryCheck {
    RefreshLevel { depth: i32, elapsed: i32 },
    Boost { avoidance: i32, target: i32 },
    TryEscape { stage: EscapeStage, count: i16 },
}

impl BraveryCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::RefreshLevel { depth, elapsed } => elapsed > if depth == 0 { 800 } else { 28000 },
            Self::Boost { avoidance, target } => avoidance < target,
            Self::TryEscape { stage: EscapeStage::Phase, count } => count < 3,
            Self::TryEscape { stage: EscapeStage::Teleport, count } => count < 5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EscapeStage {
    Phase,
    Teleport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EscapeAttempt {
    PhaseDoor,
    ActivatePhase,
    PhaseScroll,
    DimensionDoor,
    TeleportSelf,
    Portal,
    ShadowShift,
    TeleportStaff,
    TeleportScroll,
    TeleportLevelScroll,
    ActivateTeleportLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EscapePlan(pub &'static [EscapeAttempt]);

impl fmt::Display for EscapePlan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

impl EscapeStage {
    pub(crate) fn plan(self) -> EscapePlan {
        use EscapeAttempt::*;
        EscapePlan(match self {
            Self::Phase if super::PATCHED_V19 => &[
                PhaseDoor, ActivatePhase, DimensionDoor, TeleportSelf, Portal, ShadowShift,
                PhaseScroll,
            ],
            Self::Phase => &[
                PhaseDoor, ActivatePhase, PhaseScroll, DimensionDoor, TeleportSelf, Portal,
                ShadowShift,
            ],
            Self::Teleport => &[
                DimensionDoor, TeleportSelf, Portal, ShadowShift, TeleportStaff, TeleportScroll,
                TeleportLevelScroll, ActivateTeleportLevel,
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scumming_preserves_shallow_dive_and_stair_distance_limits() {
        let dive = |depth, distance, feature| {
            ScumCheck::ContinueDown { depth, distance, feature }.applies()
        };
        assert!(dive(29, 8, 0));
        assert!(!dive(30, 8, 0));
        assert!(dive(30, 7, 0));
        assert!(dive(30, 8, FEAT_MORE));
        assert!(!ScumCheck::SearchUp { depth: 1, feature: FEAT_LESS }.applies());
        assert!(ScumCheck::SearchUp { depth: 2, feature: FEAT_LESS }.applies());
    }

    #[test]
    fn bravery_uses_distinct_refresh_and_escape_limits() {
        let refresh = |depth, elapsed| BraveryCheck::RefreshLevel { depth, elapsed }.applies();
        assert!(!refresh(0, 800));
        assert!(refresh(0, 801));
        assert!(!refresh(1, 28000));
        assert!(refresh(1, 28001));

        let try_escape = |stage, count| BraveryCheck::TryEscape { stage, count }.applies();
        assert!(try_escape(EscapeStage::Phase, 2));
        assert!(!try_escape(EscapeStage::Phase, 3));
        assert!(try_escape(EscapeStage::Teleport, 4));
        assert!(!try_escape(EscapeStage::Teleport, 5));
    }
}
