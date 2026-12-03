//! Elemental defence source order and projected danger adjustments.

use super::combat::{Resistance, ResistanceProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Spell,
    UncheckedSpell,
    AllActivation,
    RageActivation,
    ElementActivation,
    Ring,
    RingActivation,
    Potion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub &'static [Source]);

impl std::fmt::Display for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn sources(profile: ResistanceProfile, execution: bool) -> Sources {
    use Resistance::*;
    use ResistanceProfile::*;
    use Source::*;

    Sources(match (profile, execution) {
        (All, _) => &[AllActivation, RageActivation],
        (Single(Fire), false) => &[
            Spell,
            AllActivation,
            ElementActivation,
            RageActivation,
            Ring,
            RingActivation,
            Potion,
        ],
        (Single(Cold), false) => &[
            Spell,
            AllActivation,
            RageActivation,
            ElementActivation,
            Ring,
            RingActivation,
            Potion,
        ],
        (Single(Acid), false) => &[
            Spell,
            ElementActivation,
            AllActivation,
            RageActivation,
            Ring,
        ],
        (Single(Electricity), false) => &[
            Spell,
            ElementActivation,
            AllActivation,
            RageActivation,
            Ring,
            RingActivation,
        ],
        (Single(Poison), false) => &[
            Spell,
            ElementActivation,
            AllActivation,
            RageActivation,
            Potion,
        ],
        (Single(Fire), true) => &[
            Ring,
            RingActivation,
            AllActivation,
            ElementActivation,
            RageActivation,
            Spell,
            Potion,
        ],
        (Single(Cold), true) => &[
            Ring,
            RingActivation,
            AllActivation,
            RageActivation,
            ElementActivation,
            Spell,
            Potion,
        ],
        (Single(Acid | Electricity), true) => &[
            UncheckedSpell,
            Ring,
            RingActivation,
            ElementActivation,
            AllActivation,
            RageActivation,
        ],
        (Single(Poison), true) => &[
            Spell,
            ElementActivation,
            AllActivation,
            RageActivation,
            Potion,
        ],
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Projection {
    pub profile: ResistanceProfile,
    pub danger: i32,
    pub tarrasque: bool,
    pub level: i32,
}

impl Projection {
    pub(crate) fn adjusted(self) -> i32 {
        let mut danger = self.danger;
        if self.tarrasque
            && matches!(
                self.profile,
                ResistanceProfile::All
                    | ResistanceProfile::Single(Resistance::Fire | Resistance::Cold)
            )
        {
            danger = danger * 8 / 10;
        }
        if matches!(self.profile, ResistanceProfile::All) && self.level >= 45 {
            danger = danger * 8 / 10;
        }
        danger
    }
}
