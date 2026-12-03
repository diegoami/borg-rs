//! Eligibility and ring handling for ordinary equipment replacement.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Hungry {
        hungry: bool,
        weak: bool,
    },
    Timing {
        level_age: i32,
        bounce: i32,
    },
    Item {
        quantity: u8,
        aware: bool,
        value: i32,
    },
    UnidentifiedArtifact {
        random: bool,
        artifact: bool,
        identified: bool,
    },
    Worn {
        same_artifact: bool,
        age: i32,
    },
    LosesStrength {
        current: i16,
        candidate: i16,
    },
    OpenSlot {
        ring: bool,
        loose_empty: bool,
        tight_empty: bool,
    },
    RingRoll {
        draw: i32,
        one_ring: bool,
    },
    FullHands {
        ring: bool,
        loose_empty: bool,
        tight_empty: bool,
    },
    LooseOneRing {
        one_ring: bool,
        loose_slot: bool,
    },
    Improved {
        item: i32,
        best: i32,
        current: i32,
    },
    RemoveRing {
        chosen: i32,
        tight_slot: i32,
        ring: bool,
    },
    Remember {
        artifact: bool,
        space: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Hungry { hungry, weak } => hungry || weak,
            Self::Timing { level_age, bounce } => level_age <= 2000 && bounce <= 1300,
            Self::Item {
                quantity,
                aware,
                value,
            } => quantity != 0 && aware && value != 0,
            Self::UnidentifiedArtifact {
                random,
                artifact,
                identified,
            } => random && artifact && !identified,
            Self::Worn { same_artifact, age } => same_artifact && age > 10,
            Self::LosesStrength { current, candidate } => current > candidate,
            Self::OpenSlot {
                ring,
                loose_empty,
                tight_empty,
            } => !ring || loose_empty || tight_empty,
            Self::RingRoll { draw, one_ring } => draw == 10 || one_ring,
            Self::FullHands {
                ring,
                loose_empty,
                tight_empty,
            } => ring && !loose_empty && !tight_empty,
            Self::LooseOneRing {
                one_ring,
                loose_slot,
            } => one_ring && loose_slot,
            Self::Improved {
                item,
                best,
                current,
            } => item >= 0 && best > current,
            Self::RemoveRing {
                chosen,
                tight_slot,
                ring,
            } => chosen >= tight_slot && ring,
            Self::Remember { artifact, space } => artifact && space,
        }
    }
}
