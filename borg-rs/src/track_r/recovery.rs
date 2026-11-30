//! Pure recovery decisions over danger and a roll captured by the native caller.

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRisk {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
}

impl RecoveryRisk {
    pub(crate) fn allows_recovery(self) -> bool {
        self.danger <= self.avoidance / 4
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRoll {
    pub(crate) roll: i32,
    pub(crate) below_half_hp: bool,
    pub(crate) below_quarter_hp: bool,
}

impl RecoveryRoll {
    pub(crate) fn adjusted(self) -> i32 {
        let penalties = i32::from(self.below_half_hp) + i32::from(self.below_quarter_hp);
        self.roll - 10 * penalties
    }
}
