//! Equipment decisions from scores calculated by the native trial executor.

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
