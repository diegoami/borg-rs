//! Curse-removal policy. The adapter observes and executes individual methods.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Scroll,
    Staff,
    Spell,
    StarScroll,
    Activation,
    SecondActivation,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Availability,
    Execute,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Methods(pub &'static [Method]);

impl fmt::Display for Methods {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods() -> Methods {
    use Method::*;
    Methods(&[Scroll, Staff, Spell, StarScroll, Activation, SecondActivation])
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Eligibility {
    Swap { enabled: bool, cursed: bool },
    FirstCursed(i32),
}

impl Eligibility {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Swap { enabled, cursed } => enabled && cursed,
            Self::FirstCursed(slot) => slot != 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Request {
    Swap { one_based: i32 },
    First {
        one_based: i32,
        equipment_start: i32,
        quiver_start: i32,
        pack_shown: bool,
        equipment_shown: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Pack(i32),
    Equipment { offset: i32, prefix: bool },
    Quiver { offset: i32, prefix: bool },
}

impl fmt::Display for Target {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Request {
    pub(crate) fn target(self) -> Target {
        match self {
            Self::Swap { one_based } => Target::Pack(one_based - 1),
            Self::First { one_based, equipment_start, quiver_start, pack_shown, equipment_shown } => {
                let slot = one_based - 1;
                if slot < equipment_start {
                    Target::Pack(slot)
                } else if slot < quiver_start {
                    Target::Equipment { offset: slot - equipment_start, prefix: pack_shown }
                } else {
                    Target::Quiver { offset: slot - quiver_start, prefix: pack_shown || equipment_shown }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_based_targets_keep_the_donor_menu_boundaries() {
        let target = |one_based| Request::First {
            one_based, equipment_start: 23, quiver_start: 35, pack_shown: true,
            equipment_shown: false,
        }.target();
        assert_eq!(target(23), Target::Pack(22));
        assert_eq!(target(24), Target::Equipment { offset: 0, prefix: true });
        assert_eq!(target(35), Target::Equipment { offset: 11, prefix: true });
        assert_eq!(target(36), Target::Quiver { offset: 0, prefix: true });
        assert_eq!(Request::Swap { one_based: 0 }.target(), Target::Pack(-1));
    }
}
