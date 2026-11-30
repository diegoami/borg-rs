//! Ordered treatments for the first recovery pass.

use crate::borg_headers::borg_magic_h::{
    borg_spells, BERSERK_STRENGTH, CURE_POISON, HEALING, HERBAL_CURING, HEROISM,
    HOLY_WORD, MINOR_HEALING, REMEMBRANCE, REMOVE_HUNGER, RESTORATION, REVITALIZE,
    UNHOLY_REPRIEVE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Activation {
    CureBody,
    CureCritical,
    CureFull,
    CureFull2,
    CureTemp,
    Heal3,
    CureLight,
    RemFearPois,
    Heal1,
    Heal2,
    RestoreExp,
    RestoreStLev,
    RestoreLife,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Treatment {
    Activate(Activation),
    FastRecoveryMushroom,
    CureMindMushroom,
    Cast(borg_spells),
    CastAtHp(borg_spells, i32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheapCure {
    Stun,
    HeavyStun,
    Cuts,
    Poison,
    Fear,
    Hunger,
    Hallucination,
    Damage,
    Experience,
    Stats,
    Reprieve,
}

const CURES: [CheapCure; 11] = [
    CheapCure::Stun,
    CheapCure::HeavyStun,
    CheapCure::Cuts,
    CheapCure::Poison,
    CheapCure::Fear,
    CheapCure::Hunger,
    CheapCure::Hallucination,
    CheapCure::Damage,
    CheapCure::Experience,
    CheapCure::Stats,
    CheapCure::Reprieve,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CheapPlan(pub(crate) [&'static [Treatment]; CURES.len()]);

impl CheapPlan {
    pub(crate) fn new() -> Self {
        Self(CURES.map(CheapCure::recipe))
    }

    pub(crate) fn treatments(&self, cure: CheapCure) -> &'static [Treatment] {
        self.0[cure as usize]
    }
}

impl std::fmt::Display for CheapPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

impl CheapCure {
    fn recipe(self) -> &'static [Treatment] {
        use Treatment::*;

        match self {
            Self::Stun => &[
                Activate(Activation::CureBody),
                Activate(Activation::CureCritical),
                Activate(Activation::CureFull),
                Activate(Activation::CureFull2),
                Activate(Activation::CureTemp),
                Activate(Activation::Heal3),
                Cast(MINOR_HEALING),
                Cast(HEALING),
                Cast(HERBAL_CURING),
                Cast(HOLY_WORD),
            ],
            Self::HeavyStun => &[
                FastRecoveryMushroom,
                Activate(Activation::CureBody),
                Activate(Activation::CureCritical),
                Activate(Activation::CureFull),
                Activate(Activation::CureFull2),
                Activate(Activation::CureTemp),
                Activate(Activation::Heal3),
                Cast(MINOR_HEALING),
                Cast(HEALING),
                Cast(HERBAL_CURING),
                Cast(HOLY_WORD),
            ],
            Self::Cuts => &[
                Activate(Activation::CureLight),
                Cast(MINOR_HEALING),
                Cast(HEALING),
                Cast(HERBAL_CURING),
                Cast(HOLY_WORD),
            ],
            Self::Poison => &[
                FastRecoveryMushroom,
                Activate(Activation::RemFearPois),
                Cast(HERBAL_CURING),
                Cast(CURE_POISON),
            ],
            Self::Fear => &[
                CureMindMushroom,
                Activate(Activation::RemFearPois),
                Cast(HEROISM),
                Cast(BERSERK_STRENGTH),
                Cast(HOLY_WORD),
            ],
            Self::Hunger => &[Cast(REMOVE_HUNGER), Cast(HERBAL_CURING)],
            Self::Hallucination => &[CureMindMushroom],
            Self::Damage => &[
                Activate(Activation::Heal1),
                Activate(Activation::Heal2),
                Activate(Activation::Heal3),
                Cast(HEALING),
                Cast(HOLY_WORD),
                Cast(MINOR_HEALING),
                Cast(HEROISM),
            ],
            Self::Experience => &[
                Activate(Activation::RestoreExp),
                Activate(Activation::RestoreStLev),
                Activate(Activation::RestoreLife),
                Cast(REVITALIZE),
                Cast(REMEMBRANCE),
                CastAtHp(UNHOLY_REPRIEVE, 90),
            ],
            Self::Stats => &[Cast(RESTORATION), Cast(REVITALIZE)],
            Self::Reprieve => &[Cast(UNHOLY_REPRIEVE)],
        }
    }
}
