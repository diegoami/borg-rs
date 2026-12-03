//! Combat preparation that improves melee attacks or healing.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ready { active: bool, impaired: bool },
    HeroTier { level: i32, minimum: i32 },
    RegenHp(i32),
    Seen { age: i32, on_screen: bool },
    Close(i32),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Ready { active, impaired } => !active && !impaired,
            Self::HeroTier { level, minimum } => level >= minimum,
            Self::RegenHp(hp) => hp >= 100,
            Self::Seen { age, on_screen } => age <= 2 && on_screen,
            Self::Close(distance) => distance <= 3,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Buff {
    Hero,
    Regen,
    Berserk,
    SmiteEvil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Result {
    pub score: i32,
    pub rest_delay: Option<i32>,
}

impl std::fmt::Display for Result {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

pub(crate) fn result(buff: Buff) -> Result {
    match buff {
        Buff::Hero | Buff::Regen => Result {
            score: 1,
            rest_delay: Some(10000),
        },
        Buff::Berserk | Buff::SmiteEvil => Result {
            score: 5,
            rest_delay: None,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BerserkSource {
    Spell,
    Potion,
    Berserker,
    RageBlessResist,
    Shero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BerserkOrder(pub [BerserkSource; 5]);

impl std::fmt::Display for BerserkOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn berserk_order(simulation: bool) -> BerserkOrder {
    use BerserkSource::*;
    if simulation {
        BerserkOrder([Spell, Potion, Berserker, RageBlessResist, Shero])
    } else {
        BerserkOrder([Spell, Berserker, RageBlessResist, Shero, Potion])
    }
}
