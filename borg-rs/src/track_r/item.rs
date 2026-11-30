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

#[derive(Clone, Copy, Debug)]
pub(crate) struct ActivationItem {
    pub quantity: u8,
    pub aware: bool,
    pub identified: bool,
    pub tval: u8,
    pub sval: u8,
    pub activation: i32,
    pub timeout: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ActivationRule {
    CheckRing(i32),
    UseRing(i32),
    DragonArmour(i32),
    CheckItem(i32),
    UseItem(i32),
}

impl ActivationRule {
    pub(crate) fn matches(self, item: ActivationItem) -> bool {
        use crate::headers::list_tvals_h::{TV_DRAG_ARMOR, TV_RING};

        match self {
            Self::CheckRing(sval) | Self::UseRing(sval) => {
                (item.quantity != 0 || matches!(self, Self::UseRing(_)))
                    && item.aware && item.identified && item.timeout == 0
                    && u32::from(item.tval) == TV_RING && i32::from(item.sval) == sval
            }
            Self::DragonArmour(sval) => {
                item.quantity != 0 && item.aware && item.identified && item.timeout == 0
                    && u32::from(item.tval) == TV_DRAG_ARMOR && i32::from(item.sval) == sval
            }
            Self::CheckItem(index) => item.quantity != 0 && item.activation == index && item.timeout < 1,
            Self::UseItem(index) => item.quantity != 0 && item.activation == index && item.timeout == 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackRequest {
    pub tval: i32,
    pub sval: i32,
}

#[derive(Clone, Copy)]
pub(crate) struct PackItem {
    pub slot: i32,
    pub quantity: u8,
    pub aware: bool,
    pub tval: u8,
    pub sval: u8,
    pub pval: i16,
}

impl PackRequest {
    /// Keep the smallest eligible stack. The later slot wins an equal-size tie.
    pub(crate) fn select(self, items: impl Iterator<Item = PackItem>) -> i32 {
        items
            .filter(|item| item.quantity != 0 && item.aware
                && i32::from(item.tval) == self.tval && i32::from(item.sval) == self.sval)
            .min_by_key(|item| (item.quantity, std::cmp::Reverse(item.slot)))
            .map_or(-1, |item| item.slot)
    }
}
