//! Selection of equipment to wear or rest for while it recharges.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Candidate {
    pub rod: bool,
    pub recall: bool,
    pub town: bool,
    pub plain_light: bool,
}

impl Candidate {
    pub(crate) fn wanted(self) -> bool {
        !self.plain_light && (self.recall || !self.rod || !self.town)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Ignore,
    Rest,
    WearAndRest,
}

impl fmt::Display for Action {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn action(equipped: bool, rod: bool, wearable: bool) -> Action {
    match (equipped || rod, wearable) {
        (true, _) => Action::Rest,
        (false, true) => Action::WearAndRest,
        (false, false) => Action::Ignore,
    }
}

pub(crate) const REST_TURNS: u8 = 75;
