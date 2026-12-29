//! Equipment decisions from scores calculated by the native trial executor.

use super::{decide, Entry};
use crate::borg_headers::borg_trait_h::{
    BI_FRACT, BI_RBLIND, BI_RCONF, BI_RDARK, BI_RLITE, BI_SAV,
};

#[derive(Clone, Copy)]
pub(crate) struct CriticalProtection {
    pub confusion: i32,
    pub blindness: i32,
    pub free_action: i32,
}

impl CriticalProtection {
    pub(crate) fn lost(self, mut read: impl FnMut(u32) -> i32) -> [bool; 3] {
        decide(Entry::BackupSwapProtection, || {
            [
                self.confusion != 0 && read(BI_RCONF) == 0,
                self.blindness != 0
                    && read(BI_RBLIND) == 0
                    && read(BI_RLITE) == 0
                    && read(BI_RDARK) == 0
                    && read(BI_SAV) < 100,
                self.free_action != 0 && read(BI_FRACT) == 0 && read(BI_SAV) < 100,
            ]
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WearTarget {
    OpenSlot,
    OccupiedRing,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WearPreference {
    pub target: WearTarget,
    pub candidate_power: i32,
    pub best_power: i32,
    pub candidate_danger: i32,
    pub current_danger: i32,
}

impl WearPreference {
    pub(crate) fn preferred(self) -> bool {
        match self.target {
            WearTarget::OpenSlot => {
                self.candidate_danger <= self.current_danger && self.candidate_power > self.best_power + 50
            }
            WearTarget::OccupiedRing => {
                self.candidate_power >= self.best_power
                    && (self.current_danger == 0 || self.candidate_danger < self.current_danger)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BackupSwap {
    pub armour_danger: i32,
    pub weapon_danger: i32,
    pub current_danger: i32,
    pub avoidance: i32,
    pub near_unique: bool,
}

impl BackupSwap {
    /// -1 declines the swap, 0 selects armour, and 1 selects the weapon.
    pub(crate) fn choice(self) -> i32 {
        let limit = if self.near_unique { self.avoidance * 2 / 3 } else { self.avoidance / 2 };
        let danger = self.armour_danger.min(self.weapon_danger);
        if danger >= self.current_danger || danger > limit {
            -1
        } else {
            i32::from(self.weapon_danger == danger)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_protection_checks_accessible_traits_in_donor_order() {
        let saved = CriticalProtection {
            confusion: 1,
            blindness: 1,
            free_action: 1,
        };
        let mut queries = Vec::new();
        assert_eq!(
            saved.lost(|trait_id| {
                queries.push(trait_id);
                0
            }),
            [true; 3]
        );
        assert_eq!(
            queries,
            [BI_RCONF, BI_RBLIND, BI_RLITE, BI_RDARK, BI_SAV, BI_FRACT, BI_SAV]
        );

        let none = CriticalProtection {
            confusion: 0,
            blindness: 0,
            free_action: 0,
        };
        assert_eq!(
            none.lost(|_| panic!("no protection to preserve")),
            [false; 3]
        );
    }

    #[test]
    fn alternative_protections_and_perfect_saves_preserve_the_donor_boundaries() {
        let saved = CriticalProtection {
            confusion: 1,
            blindness: 1,
            free_action: 1,
        };
        for protection in [BI_RBLIND, BI_RLITE, BI_RDARK] {
            assert_eq!(
                saved.lost(|trait_id| i32::from(trait_id == protection)),
                [true, false, true]
            );
        }
        assert_eq!(
            saved.lost(|trait_id| i32::from(trait_id == BI_FRACT)),
            [true, true, false]
        );
        assert_eq!(
            saved.lost(|trait_id| i32::from(trait_id == BI_RCONF)),
            [false, true, true]
        );
        for (saving, expected) in [(99, [true; 3]), (100, [true, false, false])] {
            assert_eq!(
                saved.lost(|trait_id| if trait_id == BI_SAV { saving } else { 0 }),
                expected
            );
        }
    }
}
