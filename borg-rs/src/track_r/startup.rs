//! Policy for the opening checks in the dungeon driver.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClockAction {
    Continue,
    RefreshLevel,
    ResetClock,
}

impl fmt::Display for ClockAction {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn clock_action(now: i32) -> ClockAction {
    match now {
        12000..=12025 | 25000..=25025 => ClockAction::RefreshLevel,
        n if n >= i32::MAX - 3000 => ClockAction::ResetClock,
        _ => ClockAction::Continue,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StartupCheck {
    DwellLimit { turns: i32 },
    FullMonsterScan { max_level: i32 },
    FinishShopping { depth: i32, fled_town: bool },
    ResetAvoidance { avoidance: i32, hp: i32 },
    StairLeash { upstairs: i16, max_hp: i32, level: i32, depth: i32 },
    RecheckDepth { upstairs: i16, level: i32, returning: bool },
}

impl StartupCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::DwellLimit { turns } => turns >= 10000,
            Self::FullMonsterScan { max_level } => max_level < 15,
            Self::FinishShopping { depth, fled_town } => fled_town && depth == 1,
            Self::ResetAvoidance { avoidance, hp } => avoidance != hp,
            Self::StairLeash { upstairs, max_hp, level, depth } => {
                upstairs != 0 && (max_hp < 30 || level < 15) && depth >= level - 5
            }
            Self::RecheckDepth { upstairs, level, returning } => {
                upstairs != 0 && !returning && level < 10
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_actions_preserve_inclusive_windows_and_overflow_cutoff() {
        for now in [11999, 12026, 24999, 25026, i32::MAX - 3001] {
            assert_eq!(clock_action(now), ClockAction::Continue, "clock {now}");
        }
        for now in [12000, 12025, 25000, 25025] {
            assert_eq!(clock_action(now), ClockAction::RefreshLevel, "clock {now}");
        }
        assert_eq!(clock_action(i32::MAX - 3000), ClockAction::ResetClock);
        assert_eq!(clock_action(i32::MAX), ClockAction::ResetClock);
    }

    #[test]
    fn stair_leash_and_preparation_check_keep_separate_eligibility() {
        let leash = |upstairs, max_hp, level, depth| {
            StartupCheck::StairLeash { upstairs, max_hp, level, depth }.applies()
        };
        assert!(leash(1, 29, 15, 10));
        assert!(leash(1, 30, 14, 9));
        assert!(!leash(1, 30, 15, 10));
        assert!(!leash(1, 29, 15, 9));
        assert!(!leash(0, 29, 15, 10));

        assert!(StartupCheck::RecheckDepth { upstairs: 1, level: 9, returning: false }.applies());
        assert!(!StartupCheck::RecheckDepth { upstairs: 1, level: 10, returning: false }.applies());
        assert!(!StartupCheck::RecheckDepth { upstairs: 1, level: 9, returning: true }.applies());
    }
}
