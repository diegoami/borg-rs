//! Recall initiation, depth changes, and buying time until it triggers.

use std::fmt::{Display, Formatter, Result};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Pending(i32),
    RestoreMana {
        confused: bool,
        blind: bool,
        maximum: i32,
        current: i32,
    },
    SmallWound(i32),
    LargeWound(i32),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Pending(turns) => turns != 0,
            Self::RestoreMana {
                confused,
                blind,
                maximum,
                current,
            } => {
                // Stock C compares against a quarter of current mana (0054).
                let threshold = if super::STOCK_CAUTION {
                    current
                } else {
                    maximum
                } / 4;
                !confused && !blind && maximum > 60 && current < threshold
            }
            Self::SmallWound(missing) => missing < 100,
            Self::LargeWound(missing) => missing > 150,
        }
    }
}

#[cfg(test)]
#[test]
fn recall_mana_uses_the_profile_threshold() {
    let restore = |current| Check::RestoreMana {
        confused: false,
        blind: false,
        maximum: 80,
        current,
    }.matches();
    let stock = cfg!(all(feature = "vanilla-angband", not(feature = "test-frozen-vanilla-caution")));
    assert_eq!(restore(19), !stock);
    assert!(!restore(20));
    assert!(restore(-1));
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Depth {
    pub current: i32,
    pub maximum: i32,
    pub unique: i32,
    pub king: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    NoPrompt,
    KeepDepth,
    KeepEndgameDepth,
    ResetDepth,
}

impl Display for Answer {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "\"{self:?}\"")
    }
}

impl Depth {
    pub(crate) fn answer(self) -> Answer {
        if self.current == 0 || self.current >= self.maximum {
            return Answer::NoPrompt;
        }
        let offset = self.current - self.unique;
        if self.maximum - self.unique <= 5 || !(-4..=5).contains(&offset) {
            return Answer::KeepDepth;
        }
        if self.current >= 100 && !self.king {
            return Answer::KeepEndgameDepth;
        }
        Answer::ResetDepth
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Initiate,
    Mana,
    Phase,
    MinorWound,
    MajorWound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    RecallRod,
    RecallActivation,
    RecallSpell,
    RecallScroll,
    ManaPotion,
    ManaActivation,
    PhaseScroll,
    PhaseSpell,
    Portal,
    PhaseActivation,
    Critical,
    Serious,
    Light,
    HealingRod,
    Healing,
    StarHealing,
    Life,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order(pub &'static [Method]);

impl Display for Order {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods(stage: Stage) -> Order {
    use Method::*;

    Order(match stage {
        Stage::Initiate => &[RecallRod, RecallActivation, RecallSpell, RecallScroll],
        Stage::Mana => &[ManaPotion, ManaActivation],
        Stage::Phase => &[PhaseScroll, PhaseSpell, Portal, PhaseActivation],
        Stage::MinorWound => &[Critical, Serious, Light],
        Stage::MajorWound => &[
            HealingRod,
            Healing,
            StarHealing,
            Life,
            Critical,
            Serious,
            Light,
        ],
    })
}
