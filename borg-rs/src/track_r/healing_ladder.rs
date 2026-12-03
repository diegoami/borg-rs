//! Health bands and ordered treatments during the combat healing ladder.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Band {
    Light,
    Serious,
    Critical,
    ImmediateCritical,
    DeepCritical,
    FirstMajor,
    SecondMajor,
    ThirdMajor,
    UniqueReserve,
    LastResort,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Wound {
    pub percent: i32,
    pub level: i32,
    pub depth: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub danger: i32,
    pub healing: i32,
    pub escapes: i32,
}

impl Wound {
    pub(crate) fn accepts(self, band: Band) -> bool {
        let survivable = self.danger < self.hp + self.healing;
        let worthwhile = survivable && self.healing > self.danger / 3;
        match band {
            Band::Light => {
                self.percent >= 30 && (self.percent <= 40 || self.level < 10) && worthwhile
            }
            Band::Serious => {
                self.percent >= 40 && (self.percent <= 50 || self.level < 20) && worthwhile
            }
            Band::Critical => (50..=55).contains(&self.percent) && worthwhile,
            Band::ImmediateCritical => {
                self.danger >= self.hp
                    && self.danger < self.max_hp
                    && self.hp < 50
                    && self.danger < self.healing
            }
            Band::DeepCritical => self.depth >= 80 && self.danger < 50 && self.percent >= 20,
            Band::FirstMajor => self.percent >= 55 && survivable,
            Band::SecondMajor => self.percent > 50 && survivable,
            Band::ThirdMajor => self.percent > 60 && survivable,
            Band::UniqueReserve => self.percent > 65 && survivable,
            Band::LastResort => self.percent > 75 && self.danger > self.hp && self.escapes <= 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    MinorHealing,
    LightPotion,
    LightActivation,
    SeriousPotion,
    SeriousActivation,
    CriticalPotion,
    CriticalActivation,
    EmergencyCriticalPotion,
    StandardCriticalPotion,
    ReliableRod,
    Rod,
    FullCure,
    FullCureTwo,
    CureLargeWounds,
    HealOne,
    HealTwo,
    HealThree,
    Staff,
    HealingSpell,
    HolyWord,
    HealingPotion,
    StarHealing,
    Life,
    UniquePotions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub &'static [Method]);

impl std::fmt::Display for Methods {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods(band: Band) -> Methods {
    use Method::*;

    Methods(match band {
        Band::Light => &[MinorHealing, LightPotion, LightActivation],
        Band::Serious => &[SeriousPotion, SeriousActivation],
        Band::Critical => &[CriticalActivation, CriticalPotion],
        Band::ImmediateCritical => &[EmergencyCriticalPotion],
        Band::DeepCritical => &[StandardCriticalPotion],
        Band::FirstMajor => &[
            ReliableRod,
            FullCure,
            FullCureTwo,
            CureLargeWounds,
            HealOne,
            HealTwo,
            HealThree,
            Staff,
            HealingSpell,
        ],
        Band::SecondMajor => &[
            Staff,
            HolyWord,
            HealingSpell,
            ReliableRod,
            Rod,
            HealingPotion,
        ],
        Band::ThirdMajor => &[
            HolyWord,
            ReliableRod,
            HealingSpell,
            Staff,
            HealingPotion,
            FullCure,
            FullCureTwo,
            CureLargeWounds,
            HealOne,
            HealTwo,
            HealThree,
        ],
        Band::UniqueReserve => &[
            HolyWord,
            HealingSpell,
            Staff,
            ReliableRod,
            HealingPotion,
            FullCure,
            FullCureTwo,
            CureLargeWounds,
            HealOne,
            HealTwo,
            HealThree,
            UniquePotions,
        ],
        Band::LastResort => &[HealingPotion, StarHealing, Life],
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Guard {
    RodFailure(i32),
    MissingHp(i32),
    NeedsTreatment { danger: i32, poison: bool, cuts: bool },
    CanDefer { deferred: bool, urgent: bool },
    ReserveForQuestor { max_depth: i32, won: bool, unique: bool, priest: bool },
}

impl Guard {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::RodFailure(per_mille) => per_mille < 500,
            Self::MissingHp(missing) => missing != 0,
            Self::NeedsTreatment { danger, poison, cuts } => danger != 0 || poison || cuts,
            Self::CanDefer { deferred, urgent } => deferred && !urgent,
            Self::ReserveForQuestor { max_depth, won, unique, priest } => {
                max_depth >= 98 && !won && !unique && !priest
            }
        }
    }
}

#[cfg(test)]
#[test]
fn healing_guards_keep_rod_failure_and_questor_reserve_boundaries() {
    assert!(Guard::RodFailure(499).matches());
    assert!(!Guard::RodFailure(500).matches());
    assert!(!Guard::ReserveForQuestor { max_depth: 97, won: false, unique: false, priest: false }.matches());
    assert!(Guard::ReserveForQuestor { max_depth: 98, won: false, unique: false, priest: false }.matches());
    assert!(!Guard::ReserveForQuestor { max_depth: 98, won: false, unique: true, priest: false }.matches());
}
