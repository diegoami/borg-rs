//! Item decisions over a snapshot of the donor's inputs.

#[derive(Clone, Copy, Debug)]
pub(crate) struct DeviceFailure {
    pub skill: i32,
    pub confused: bool,
    pub item_level: i32,
    pub dragon_armour: bool,
}

impl DeviceFailure {
    /// The donor represents failure in tenths of a percent.
    pub(crate) fn chance(self) -> i32 {
        let skill = if self.confused { self.skill * 75 / 100 } else { self.skill };
        let difficulty = self.item_level - skill;
        let numerator = skill - self.item_level - 140;
        let divisor = match difficulty - 90 {
            0 if self.dragon_armour => numerator.signum(),
            divisor => divisor,
        };
        100 * numerator / divisor
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DeviceUse {
    Ordinary,
    ZapRod { recall: bool },
    UseStaff { teleport: bool, cannot_read: bool },
    CheckStaff { destruction: bool, teleport: bool, confused: bool },
}

impl DeviceUse {
    pub(crate) fn ready(self, failure: i32) -> bool {
        match self {
            Self::Ordinary => failure <= 500,
            Self::ZapRod { recall } => recall || failure <= 500,
            Self::UseStaff { teleport, cannot_read } => failure <= 500 || (teleport && cannot_read),
            Self::CheckStaff { destruction, teleport, confused } => {
                destruction || failure <= 500 || (teleport && (confused || failure >= 650))
            }
        }
    }
}
