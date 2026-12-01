//! Stat gains and shared static and formula inventory adjustments.

use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};
use crate::headers::player_h::STAT_MAX;
use crate::track_r::equipment_details::ArmorWeight;

#[derive(Clone, Copy, Debug)]
pub(crate) struct StatPower {
    pub needed: [bool; STAT_MAX as usize],
    pub potions: [i16; STAT_MAX as usize],
    pub current: [i32; STAT_MAX as usize],
    pub casting_stat: Option<usize>,
}

impl StatPower {
    pub(crate) fn score(self) -> i32 {
        const WEIGHTS: [(usize, i32, i32); STAT_MAX as usize] = [
            (STAT_STR as usize, 50_000, 550_000),
            (STAT_INT as usize, 20_000, 520_000),
            (STAT_WIS as usize, 20_000, 520_000),
            (STAT_DEX as usize, 50_000, 550_000),
            (STAT_CON as usize, 50_000, 550_000),
        ];
        let base: i32 = WEIGHTS.into_iter().map(|(stat, capped, gain)| {
            self.award(stat, capped, gain)
        }).sum();
        base + self.casting_stat.map_or(0, |stat| self.award(stat, 50_000, 575_000))
    }

    fn award(self, stat: usize, capped: i32, gain: i32) -> i32 {
        i32::from(!self.needed[stat]) * capped
            + i32::from(self.potions[stat] != 0 && self.current[stat] < 118) * gain
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Enchantment {
    pub available: i32,
    pub needed: bool,
}

impl Enchantment {
    fn useful(self) -> bool {
        self.available < 1_000 && self.needed
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PackUtility {
    pub cursed_item: bool,
    pub strong_remove_curse: bool,
    pub remove_curse: bool,
    pub restore_experience: bool,
    pub enchant_armor: Enchantment,
    pub enchant_to_hit: Enchantment,
    pub enchant_damage: Enchantment,
    pub strong_enchant_weapon: bool,
    pub strong_enchant_armor: bool,
    pub empty_slots: i32,
}

impl PackUtility {
    pub(crate) fn score(self) -> i32 {
        i32::from(self.cursed_item)
            * (i32::from(self.strong_remove_curse) + i32::from(self.remove_curse)) * 90_000
            + i32::from(self.restore_experience) * 50_000
            + i32::from(self.enchant_armor.useful()) * 540
            + i32::from(self.enchant_to_hit.useful()) * 540
            + i32::from(self.enchant_damage.useful()) * 500
            + i32::from(self.strong_enchant_weapon) * 5_000
            + i32::from(self.strong_enchant_armor) * 5_000
            + i32::from(self.empty_slots != 0) * 4_000
            + (self.empty_slots.clamp(1, 6) - 1) * 40
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DiggerPower {
    pub max_depth: i32,
    pub gold: i32,
    pub wielding_digger: bool,
    pub diggers: i32,
}

impl DiggerPower {
    pub(crate) fn score(self) -> i32 {
        i32::from((25..=40).contains(&self.max_depth) && self.gold < 100_000
            && !self.wielding_digger && self.diggers == 1) * 5_000
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BookSpell {
    pub level: u8,
    pub mana: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BookPower<'a> {
    pub dungeon: bool,
    pub copies: i32,
    pub spells: &'a [BookSpell],
    pub max_level: i32,
    pub max_mana: i32,
    pub strength: i32,
}

impl BookPower<'_> {
    pub(crate) fn score(self) -> i32 {
        if self.dungeon {
            return self.spells.iter().filter(|spell| {
                i32::from(spell.level) <= self.max_level && i32::from(spell.mana) <= self.max_mana
            }).count() as i32 * 15_000;
        }
        let earliest = self.spells.iter().map(|spell| i32::from(spell.level)).min().unwrap_or(99).min(99);
        if earliest > 5 && earliest >= self.max_level + 2 {
            return 0;
        }
        i32::from(self.copies > 0) * 500_000
            + i32::from(self.copies > 1 && self.strength > 5) * 10_000
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ImmediateUse {
    pub aware: bool,
    pub stat_potion: bool,
    pub strong_enchantment: bool,
    pub enchant_armor: Option<Enchantment>,
    pub enchant_to_hit: Option<Enchantment>,
    pub enchant_damage: Option<Enchantment>,
}

impl ImmediateUse {
    fn applies(self) -> bool {
        self.aware && (self.stat_potion || self.strong_enchantment
            || self.enchant_armor.is_some_and(Enchantment::useful)
            || self.enchant_to_hit.is_some_and(Enchantment::useful)
            || self.enchant_damage.is_some_and(Enchantment::useful))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Encumbrance {
    pub weight: i32,
    pub capacity: i32,
    pub last_item: Option<ImmediateUse>,
}

impl Encumbrance {
    pub(crate) fn score(self) -> i32 {
        if self.weight <= self.capacity / 2 || self.last_item.is_some_and(ImmediateUse::applies) {
            return 0;
        }
        let increments = (self.weight - self.capacity / 2) / (self.capacity / 10);
        (-1_000 * i64::from(increments)) as i32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FormulaAdjustments {
    pub first_spell_chance: Option<i16>,
    pub zero_fail_chance: Option<i16>,
    pub unidentified_random_cloak: bool,
    pub armor_weight: ArmorWeight,
}

impl FormulaAdjustments {
    pub(crate) fn score(self) -> i32 {
        let failure = self.first_spell_chance.map_or(0, |chance| (100 - i32::from(chance)) * 100);
        let zero_fail = i32::from(self.zero_fail_chance.is_some_and(|chance| chance <= 0)) * 30_000;
        let cloak = i32::from(self.unidentified_random_cloak) * 999_999;
        (failure + zero_fail + cloak).wrapping_add(self.armor_weight.score())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn book_power_distinguishes_dungeon_spells_from_normal_copies() {
        let spells = [BookSpell { level: 7, mana: 10 }, BookSpell { level: 5, mana: 11 }];
        let input = BookPower {
            dungeon: true, copies: 3, spells: &spells, max_level: 7, max_mana: 10, strength: 6,
        };
        assert_eq!(input.score(), 15_000);
        assert_eq!(BookPower { max_mana: 11, ..input }.score(), 30_000);
        assert_eq!(BookPower { dungeon: false, ..input }.score(), 510_000);
        assert_eq!(BookPower { dungeon: false, strength: 5, ..input }.score(), 500_000);
        assert_eq!(BookPower {
            dungeon: false, spells: &spells[..1], max_level: 5, ..input
        }.score(), 0);
    }

    #[test]
    fn immediate_enchantment_must_be_recognized_needed_and_below_the_stock_cap() {
        let item = ImmediateUse {
            aware: true,
            stat_potion: false,
            strong_enchantment: false,
            enchant_armor: Some(Enchantment { available: 999, needed: true }),
            enchant_to_hit: None,
            enchant_damage: None,
        };
        let input = Encumbrance { weight: 65, capacity: 100, last_item: Some(item) };
        assert_eq!(input.score(), 0);
        let at_cap = ImmediateUse {
            enchant_armor: Some(Enchantment { available: 1_000, needed: true }),
            ..item
        };
        assert_eq!(Encumbrance { last_item: Some(at_cap), ..input }.score(), -1_000);
        let unknown = ImmediateUse { aware: false, ..item };
        assert_eq!(Encumbrance { last_item: Some(unknown), ..input }.score(), -1_000);
    }
}
