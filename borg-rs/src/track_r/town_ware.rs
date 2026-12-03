//! Ware classification and reduction values for the town planner.

use crate::borg_town_usefulness::Need;
use std::fmt;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Needs {
    pub hunger_scroll: bool,
    pub usable_light: bool,
    pub harmful_food: bool,
    pub nourishes: bool,
    pub food_cures_poison: bool,
    pub healing_potion: bool,
    pub potion_cures_poison: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NeedList(pub Vec<Need>);

impl fmt::Display for NeedList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

impl Needs {
    pub(crate) fn ordered(self) -> NeedList {
        let uses = [
            (Need::Food, self.hunger_scroll),
            (Need::Light, self.usable_light),
            (Need::Food, !self.harmful_food && self.nourishes),
            (Need::Poison, !self.harmful_food && self.food_cures_poison),
            (Need::Healing, self.healing_potion),
            (Need::Poison, self.potion_cures_poison),
        ];
        NeedList(uses.into_iter().filter_map(|(need, present)| present.then_some(need)).collect())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HealingPotion {
    Light,
    Serious,
    Critical,
    Healing,
    StarHealing,
    Life,
}

impl HealingPotion {
    pub(crate) fn restores(self, maximum_hp: i64) -> i64 {
        match self {
            Self::Light => 20,
            Self::Serious => 40,
            Self::Critical => 60,
            Self::Healing => 300,
            Self::StarHealing => 1200,
            Self::Life => maximum_hp,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Role {
    Healing { potion: HealingPotion, maximum_hp: i64 },
    Standard(Need),
    Snack(Need),
    Unpriced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reduction(pub Option<Need>, pub i64);

impl fmt::Display for Reduction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}, {}\"", self.0, self.1)
    }
}

impl Role {
    pub(crate) fn reduction(self, unit: i64) -> Reduction {
        match self {
            Self::Healing { potion, maximum_hp } => {
                Reduction(Some(Need::Healing), potion.restores(maximum_hp).min(maximum_hp) * unit)
            }
            Self::Standard(need) => Reduction(Some(need), unit),
            Self::Snack(need) => Reduction(Some(need), if need == Need::Food { unit / 3 } else { unit }),
            Self::Unpriced => Reduction(None, 0),
        }
    }
}

#[cfg(test)]
#[test]
fn town_ware_preserves_healing_cap_and_food_before_a_poison_cure() {
    let food = Needs { nourishes: true, food_cures_poison: true, ..Needs::default() };
    assert_eq!(food.ordered().0, [Need::Food, Need::Poison]);
    assert!(Needs { harmful_food: true, ..food }.ordered().0.is_empty());
    assert_eq!(
        Role::Healing { potion: HealingPotion::StarHealing, maximum_hp: 79 }.reduction(3),
        Reduction(Some(Need::Healing), 237),
    );
    assert_eq!(Role::Snack(Need::Food).reduction(9), Reduction(Some(Need::Food), 3));
}
