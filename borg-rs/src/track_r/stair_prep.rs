//! Buffs to attempt before taking a stair.

use super::permanent_buffs::Rest;
use crate::borg_headers::borg_magic_h::{
    borg_spells, BERSERK_STRENGTH, BLESS, DEMON_BANE, HASTE_SELF, HEROISM, MANA_CHANNEL,
    PROTECTION_FROM_EVIL, RAPID_REGENERATION, RESISTANCE, SMITE_EVIL, VENOM,
};
use std::fmt;

pub(crate) const FAILURE: i32 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prep {
    Speed,
    Resistance,
    FastCast,
    Berserk,
    Heroism,
    Regeneration,
    SmiteEvil,
    Venom,
    ProtectionFromEvil,
    Bless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PrepOrder(pub &'static [Prep]);

impl fmt::Display for PrepOrder {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn order() -> PrepOrder {
    use Prep::*;
    PrepOrder(&[
        Speed,
        Resistance,
        FastCast,
        Berserk,
        Heroism,
        Regeneration,
        SmiteEvil,
        Venom,
        ProtectionFromEvil,
        Bless,
    ])
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ready {
        fleeing: bool,
        mana: i32,
        maximum: i32,
    },
    NewEffect {
        active: bool,
    },
    Resistance {
        fire: bool,
        acid: bool,
        electricity: bool,
        cold: bool,
    },
    Heroism {
        post_cast_level: i32,
        threshold: i32,
    },
}

impl Check {
    pub(crate) fn eligible(self) -> bool {
        match self {
            Self::Ready {
                fleeing,
                mana,
                maximum,
            } => !fleeing && mana >= maximum * 6 / 10,
            Self::NewEffect { active } => !active,
            Self::Resistance {
                fire,
                acid,
                electricity,
                cold,
            } => {
                [fire, acid, electricity, cold]
                    .into_iter()
                    .filter(|&active| active)
                    .count()
                    < 3
            }
            Self::Heroism {
                post_cast_level,
                threshold,
            } => post_cast_level > threshold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Spells(pub borg_spells, pub Option<borg_spells>);

impl fmt::Display for Spells {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Prep {
    pub(crate) fn spells(self) -> Spells {
        let first = match self {
            Self::Speed => HASTE_SELF,
            Self::Resistance => RESISTANCE,
            Self::FastCast => MANA_CHANNEL,
            Self::Berserk => BERSERK_STRENGTH,
            Self::Heroism => HEROISM,
            Self::Regeneration => RAPID_REGENERATION,
            Self::SmiteEvil => SMITE_EVIL,
            Self::Venom => VENOM,
            Self::ProtectionFromEvil => PROTECTION_FROM_EVIL,
            Self::Bless => BLESS,
        };
        Spells(first, (self == Self::Bless).then_some(DEMON_BANE))
    }

    pub(crate) fn rest(self) -> Rest {
        use Prep::*;
        let timeout = match self {
            Speed => 5_000,
            Resistance | SmiteEvil => 21_000,
            FastCast | Regeneration => 6_000,
            Berserk => 10_000,
            Heroism => 3_000,
            Venom => 18_000,
            ProtectionFromEvil => return Rest::PerLevel,
            Bless => 11_000,
        };
        Rest::Fixed(timeout)
    }
}
