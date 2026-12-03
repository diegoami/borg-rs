//! Ranking and filters for the home equipment search.

pub(crate) const NO_SLOT: u16 = u16::MAX;

pub(crate) fn slot_at(index: i32, wield: i32) -> u16 {
    // Bow, weapon, body, cloak, shield, head, hands, feet, loose and tight
    // rings, light, amulet. The loose ring must be searched first.
    const OFFSETS: [i32; 12] = [1, 0, 6, 7, 8, 9, 10, 11, 3, 2, 5, 4];
    OFFSETS
        .get(index as usize)
        .map_or(NO_SLOT, |offset| (wield + offset) as u16)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    AtHome {
        shop: i32,
        home: i32,
    },
    Improves {
        score: i32,
        best: i32,
    },
    Item {
        present: bool,
        aware: bool,
        valued: bool,
        cursed: bool,
        removable: bool,
    },
    KnownArtifact {
        random: bool,
        artifact: bool,
        identified: bool,
    },
    Fits {
        tested: i32,
        default_slot: i32,
        right: i32,
        left: i32,
    },
    Available {
        duplicate_ring: bool,
        protected: bool,
    },
    Change {
        chosen: u16,
        current: u16,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::AtHome { shop, home } => shop == home,
            Self::Improves { score, best } => score > best,
            Self::Item {
                present,
                aware,
                valued,
                cursed,
                removable,
            } => present && aware && valued && (!cursed || removable),
            Self::KnownArtifact {
                random,
                artifact,
                identified,
            } => !random || !artifact || identified,
            Self::Fits {
                tested,
                default_slot,
                right,
                left,
            } => tested == default_slot || (tested == right && default_slot == left),
            Self::Available {
                duplicate_ring,
                protected,
            } => !duplicate_ring && !protected,
            Self::Change { chosen, current } => chosen != NO_SLOT && chosen != current,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Movement {
    StoreCurrent,
    FetchHome,
    RemoveCurrent,
    Wear,
}

impl std::fmt::Display for Movement {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn movement(home: bool, occupied: bool) -> Movement {
    match (home, occupied) {
        (true, true) => Movement::StoreCurrent,
        (true, false) => Movement::FetchHome,
        (false, true) => Movement::RemoveCurrent,
        (false, false) => Movement::Wear,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Step {
    Select {
        change: bool,
        remaining: i32,
    },
    RetainPending {
        skipped_last: bool,
    },
    Match {
        item: (i16, u8, u8),
        wanted: (i16, u8, u8),
    },
}

impl Step {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Select { change, remaining } => change && remaining == 0,
            Self::RetainPending { skipped_last } => skipped_last,
            Self::Match { item, wanted } => item == wanted,
        }
    }
}
