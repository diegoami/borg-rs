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
    FoodWaybread,
    CureConfusion,
    Satisfy,
    CureSerious,
    CureLarge,
    PurgingMushroom,
    RestoreMana,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Potion {
    CurePoison,
    CureLight,
    CureSerious,
    Healing,
    StarHealing,
    Life,
    Boldness,
    Heroism,
    Berserk,
    CureCritical,
    RestoreMana,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rod {
    Curing,
    Healing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Treatment {
    Activate(Activation),
    FastRecoveryMushroom,
    CureMindMushroom,
    PurgingMushroom,
    QuaffUnknown,
    EatUnknown,
    UseUnknown,
    Cast(borg_spells),
    CastAtHp(borg_spells, i32),
    CastWithFailure(borg_spells, i32),
    Waybread,
    StaffCuring,
    StaffCuringUnchecked,
    StaffHealing,
    HungerScroll,
    Quaff(Potion),
    ZapRod(Rod),
    CureCritical { force: bool },
    CureCriticalBelow(i32),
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

pub(crate) const CHEAP_CURES: [CheapCure; 11] = [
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
pub(crate) struct CheapPlan(pub(crate) [&'static [Treatment]; CHEAP_CURES.len()]);

impl CheapPlan {
    pub(crate) fn new() -> Self {
        Self(CHEAP_CURES.map(CheapCure::recipe))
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

#[derive(Clone, Copy)]
pub(crate) enum Cure {
    First(CheapCure),
    Later(LaterCure),
    Combat(CombatCure),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LaterCure {
    Stun,
    HeavyStun,
    Cuts,
    Poison,
    Blindness,
    Confusion,
    Fear,
    Hunger,
    Damage,
}

pub(crate) const LATER_CURES: [LaterCure; 9] = [
    LaterCure::Stun,
    LaterCure::HeavyStun,
    LaterCure::Cuts,
    LaterCure::Poison,
    LaterCure::Blindness,
    LaterCure::Confusion,
    LaterCure::Fear,
    LaterCure::Hunger,
    LaterCure::Damage,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LaterPlan(pub(crate) [&'static [Treatment]; LATER_CURES.len()]);

impl LaterPlan {
    pub(crate) fn new() -> Self {
        Self(LATER_CURES.map(LaterCure::recipe))
    }

    pub(crate) fn treatments(&self, cure: LaterCure) -> &'static [Treatment] {
        self.0[cure as usize]
    }
}

impl std::fmt::Display for LaterPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

impl LaterCure {
    fn recipe(self) -> &'static [Treatment] {
        use Treatment::*;

        match self {
            Self::Stun => &[
                StaffCuring,
                ZapRod(Rod::Curing),
                ZapRod(Rod::Healing),
                CureCritical { force: false },
            ],
            Self::HeavyStun => &[
                CureCritical { force: true },
                StaffCuring,
                ZapRod(Rod::Curing),
                ZapRod(Rod::Healing),
            ],
            Self::Cuts => &[
                StaffCuring,
                ZapRod(Rod::Curing),
                ZapRod(Rod::Healing),
                Activate(Activation::Heal1),
                Activate(Activation::Heal2),
                CureCriticalBelow(10),
            ],
            Self::Poison => &[
                FastRecoveryMushroom,
                Quaff(Potion::CurePoison),
                Waybread,
                FastRecoveryMushroom,
                CureCriticalBelow(10),
                StaffCuring,
                ZapRod(Rod::Curing),
                Activate(Activation::RemFearPois),
                Activate(Activation::FoodWaybread),
            ],
            Self::Blindness => &[
                FastRecoveryMushroom,
                Quaff(Potion::CureLight),
                Quaff(Potion::CureSerious),
                CureCritical { force: false },
                StaffCuring,
                ZapRod(Rod::Curing),
            ],
            Self::Confusion => &[
                CureMindMushroom,
                Quaff(Potion::CureSerious),
                CureCritical { force: false },
                StaffCuring,
                Activate(Activation::CureConfusion),
                ZapRod(Rod::Curing),
            ],
            Self::Fear => &[
                CureMindMushroom,
                Quaff(Potion::Boldness),
                Quaff(Potion::Heroism),
                Quaff(Potion::Berserk),
                Activate(Activation::RemFearPois),
            ],
            Self::Hunger => &[HungerScroll, Activate(Activation::Satisfy)],
            Self::Damage => &[
                ZapRod(Rod::Healing),
                Quaff(Potion::CureSerious),
                CureCritical { force: false },
                Activate(Activation::CureSerious),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CombatCure {
    SevereConfusion,
    ManageableConfusion,
    ConfusionWithStaff,
    ConfusionWithoutStaff,
    Blindness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CombatCurePlan(pub(crate) &'static [Treatment]);

impl CombatCure {
    pub(crate) fn plan(self) -> CombatCurePlan {
        use Treatment::*;

        CombatCurePlan(match self {
            Self::SevereConfusion => &[
                Quaff(Potion::StarHealing),
                Quaff(Potion::Life),
            ],
            Self::ManageableConfusion => &[
                CureMindMushroom,
                Quaff(Potion::CureSerious),
                CureCritical { force: false },
                Quaff(Potion::Healing),
                StaffHealing,
                Activate(Activation::CureConfusion),
                StaffCuring,
            ],
            Self::ConfusionWithStaff => &[
                CureCritical { force: true },
                Quaff(Potion::Healing),
            ],
            Self::ConfusionWithoutStaff => &[
                CureCritical { force: true },
                Quaff(Potion::CureSerious),
                Quaff(Potion::Healing),
            ],
            Self::Blindness => &[
                FastRecoveryMushroom,
                Quaff(Potion::CureLight),
                Quaff(Potion::CureSerious),
                CureCritical { force: true },
                StaffHealing,
                StaffCuring,
                Quaff(Potion::Healing),
            ],
        })
    }
}

impl std::fmt::Display for CombatCurePlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Gate {
    Cheap { cure: CheapCure, active: bool, roll: i32 },
    Later { cure: LaterCure, active: bool, roll: i32 },
    CurableFear { afraid: bool, cursed: bool },
    BelowHalfHp { hp: i32, maximum: i32 },
    CanHealCheaply { danger: i32, mana: i32, max_mana: i32 },
    ReprieveHp(i32),
}

impl Gate {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Cheap { cure, active, roll } => active && match cure {
                CheapCure::HeavyStun | CheapCure::Experience | CheapCure::Stats | CheapCure::Reprieve => true,
                _ => roll < 75,
            },
            Self::Later { cure, active, roll } => active && match cure {
                LaterCure::HeavyStun => roll < 95,
                _ => roll < 25,
            },
            Self::CurableFear { afraid, cursed } => afraid && !cursed,
            Self::BelowHalfHp { hp, maximum } => hp < maximum / 2,
            Self::CanHealCheaply { danger, mana, max_mana } => danger == 0 && mana > max_mana / 4,
            Self::ReprieveHp(hp) => hp > 90,
        }
    }
}

#[cfg(test)]
#[test]
fn recovery_gates_keep_distinct_cheap_and_later_roll_thresholds() {
    use CheapCure::{HeavyStun, Poison};

    assert!(Gate::Cheap { cure: HeavyStun, active: true, roll: 99 }.allowed());
    assert!(Gate::Cheap { cure: Poison, active: true, roll: 74 }.allowed());
    assert!(!Gate::Cheap { cure: Poison, active: true, roll: 75 }.allowed());
    assert!(Gate::Later { cure: LaterCure::HeavyStun, active: true, roll: 94 }.allowed());
    assert!(!Gate::Later { cure: LaterCure::HeavyStun, active: true, roll: 95 }.allowed());
    assert!(Gate::Later { cure: LaterCure::Poison, active: true, roll: 24 }.allowed());
    assert!(!Gate::Later { cure: LaterCure::Poison, active: true, roll: 25 }.allowed());
}
