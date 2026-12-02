//! Policy for keeping combat buffs active while exploring.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub(crate) enum Buff {
    Speed = 0,
    ProtectionFromEvil = 1,
    Bless = 2,
    Resistance = 3,
    ResistanceActivation = 4,
    PoisonResistance = 5,
    FastCast = 6,
    Heroism = 7,
    Berserk = 8,
    BerserkPotion = 9,
    SmiteEvil = 10,
    Venom = 11,
    Regeneration = 12,
    Glyph = 13,
    SeeInvisible = 14,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuffOrder(pub &'static [Buff]);

impl fmt::Display for BuffOrder {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn order() -> BuffOrder {
    use Buff::*;
    BuffOrder(&[
        Speed,
        ProtectionFromEvil,
        Bless,
        Resistance,
        ResistanceActivation,
        PoisonResistance,
        FastCast,
        Heroism,
        Berserk,
        BerserkPotion,
        SmiteEvil,
        Venom,
        Regeneration,
        Glyph,
        SeeInvisible,
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResistanceSource {
    ResistAll,
    RageBlessResist,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ResistanceOrder(pub [ResistanceSource; 2]);

impl fmt::Display for ResistanceOrder {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn resistance_order() -> ResistanceOrder {
    ResistanceOrder([
        ResistanceSource::ResistAll,
        ResistanceSource::RageBlessResist,
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub buff: Buff,
    pub score: i32,
}

impl fmt::Display for Choice {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{{\"buff\":{},\"score\":{}}}",
            self.buff as i32, self.score
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Gate {
    Depth {
        depth: i32,
        level: i32,
    },
    Mana {
        current: i32,
        maximum: i32,
    },
    NewEffect {
        active: bool,
    },
    ClearHead {
        impaired: bool,
    },
    Resistance {
        buff: Buff,
        fire: bool,
        acid: bool,
        electricity: bool,
        cold: bool,
        poison: bool,
    },
    Unique {
        present: bool,
    },
    Heroism {
        level: i32,
        threshold: i32,
    },
    Regeneration {
        max_hp: i32,
    },
    CheckBlessCost {
        level: i32,
    },
    SeeInvisible {
        impaired: bool,
        permanent: bool,
        timeout: i16,
    },
    Light {
        glow: bool,
        radius: i32,
    },
    Affordable {
        cost: i32,
        mana: i32,
        unique: bool,
        poison_only: bool,
    },
}

impl Gate {
    pub(crate) fn eligible(self) -> bool {
        match self {
            Self::Depth { depth, level } => level > 10 && depth >= 7.max(level / 3),
            Self::Mana { current, maximum } => current >= maximum * 75 / 100,
            Self::NewEffect { active } => !active,
            Self::ClearHead { impaired } => !impaired,
            Self::Resistance {
                buff,
                fire,
                acid,
                electricity,
                cold,
                poison,
            } => {
                let poison = poison && buff == Buff::ResistanceActivation;
                [fire, acid, electricity, cold, poison]
                    .into_iter()
                    .filter(|&active| active)
                    .count()
                    < 3
            }
            Self::Unique { present } => present,
            Self::Heroism { level, threshold } => level > threshold,
            Self::Regeneration { max_hp } => max_hp >= 100,
            Self::CheckBlessCost { level } => level > 10,
            Self::SeeInvisible {
                impaired,
                permanent,
                timeout,
            } => !impaired && !permanent && timeout == 0,
            Self::Light { glow, radius } => glow || radius != 0,
            Self::Affordable {
                cost,
                mana,
                unique,
                poison_only,
            } => {
                let fraction = if poison_only {
                    20
                } else if unique {
                    7
                } else {
                    10
                };
                cost < mana / fraction
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Threat {
    pub buff: Buff,
    pub on_level: bool,
    pub nearby: bool,
}

impl Threat {
    pub(crate) fn allowed_failure(self) -> i32 {
        let (normal, unique, close) = match self.buff {
            Buff::Bless => (15, 20, 25),
            Buff::Speed => (7, 10, 15),
            Buff::SeeInvisible => (25, 25, 25),
            _ => (5, 10, 15),
        };
        match (self.on_level, self.nearby) {
            (_, true) => close,
            (true, false) => unique,
            (false, false) => normal,
        }
    }
}

pub(crate) fn preferred(best: i32, candidate: Choice) -> bool {
    candidate.score > best
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Phase {
    Simulate,
    Execute { succeeds: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rest {
    NoChange,
    Fixed(i32),
    PerLevel,
}

impl fmt::Display for Rest {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Result {
    pub score: i32,
    pub rest: Rest,
    pub see_invisible: Option<i16>,
}

impl fmt::Display for Result {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Outcome {
    pub simulated: i32,
    pub executed: i32,
    pub rest: Rest,
    pub score_on_failure: bool,
    pub write_on_failure: bool,
    pub see_invisible: Option<i16>,
}

impl Outcome {
    pub(crate) fn result(self, phase: Phase) -> Result {
        match phase {
            Phase::Simulate => Result {
                score: self.simulated,
                rest: Rest::NoChange,
                see_invisible: None,
            },
            Phase::Execute { succeeds } => Result {
                score: if succeeds || self.score_on_failure {
                    self.executed
                } else {
                    0
                },
                rest: if succeeds || self.write_on_failure {
                    self.rest
                } else {
                    Rest::NoChange
                },
                see_invisible: if succeeds { self.see_invisible } else { None },
            },
        }
    }
}

impl Buff {
    pub(crate) fn result(self, phase: Phase) -> Result {
        use Rest::*;
        let (simulated, executed, rest) = match self {
            Self::Speed => (5, 5, PerLevel),
            Self::ProtectionFromEvil => (3, 3, PerLevel),
            Self::Bless => (1, 1, Fixed(10_000)),
            Self::Resistance | Self::ResistanceActivation => (2, 2, Fixed(21_000)),
            Self::PoisonResistance => (1, 1, Fixed(21_000)),
            Self::FastCast => (5, 1, Fixed(6_000)),
            Self::Heroism => (1, 1, Fixed(3_000)),
            Self::Berserk => (2, 2, Fixed(11_000)),
            Self::BerserkPotion => (2, 2, NoChange),
            Self::SmiteEvil => (3, 3, Fixed(21_000)),
            Self::Venom => (3, 3, Fixed(19_000)),
            Self::Regeneration => (1, 1, Fixed(6_000)),
            Self::Glyph => (0, 0, NoChange),
            Self::SeeInvisible => (10, 10, Fixed(16_000)),
        };
        Outcome {
            simulated,
            executed,
            rest,
            score_on_failure: matches!(
                self,
                Self::Bless | Self::Resistance | Self::ResistanceActivation
            ),
            write_on_failure: matches!(self, Self::Bless | Self::Resistance),
            see_invisible: (self == Self::SeeInvisible).then_some(32_000),
        }
        .result(phase)
    }
}
