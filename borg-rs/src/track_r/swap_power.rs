//! Valuation of a prospective weapon or armor backup.

use crate::borg_trait_swap::SwapFlags;

#[derive(Clone, Copy, Debug)]
pub(crate) enum SwapRole<'a> {
    Weapon { digger: i16 },
    Armor { weapon: &'a SwapFlags },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SwapPower<'a> {
    pub role: SwapRole<'a>,
    pub item: &'a SwapFlags,
    pub worn: SwapFlags,
    pub worn_kills_dragon: bool,
    pub dice: u8,
    pub sides: u8,
    pub blows: i32,
    pub to_hit: i32,
    pub to_damage: i32,
    pub max_depth: i32,
    pub max_level: i32,
    pub gold: i32,
    pub tarrasque_alive: bool,
}

impl SwapPower<'_> {
    fn damage_and_base(self) -> (i32, i32) {
        let (dice_weight, damage_weight) = match self.role {
            SwapRole::Weapon { .. } => (25, 75),
            SwapRole::Armor { .. } => (35, 35),
        };
        let damage = i32::from(self.dice) * i32::from(self.sides) * dice_weight;
        let base = damage.wrapping_mul(self.blows.wrapping_add(1))
            .wrapping_add(self.to_hit.wrapping_mul(100))
            .wrapping_add(self.to_damage.wrapping_mul(damage_weight))
            .wrapping_sub(1);
        (damage, base)
    }

    fn slays_and_brands(self, damage: i32) -> i32 {
        let worn = self.worn;
        let item = self.item;
        let double = damage.wrapping_mul(2).wrapping_mul(self.blows);
        let triple = damage.wrapping_mul(3).wrapping_mul(self.blows);
        let mut score: i32 = 0;
        for (missing, weight) in [
            (worn.slay_animal == 0 && !worn.brands.weak[1], item.slay_animal),
            (worn.slay_evil == 0, item.slay_evil),
        ] {
            if missing {
                score = score.wrapping_add(double.wrapping_mul(i32::from(weight)) / 2);
            }
        }
        for (missing, weight) in [
            (worn.slay_orc == 0, item.slay_orc),
            (worn.slay_troll == 0, item.slay_troll),
            (worn.slay_undead == 0, item.slay_undead),
            (worn.slay_demon == 0, item.slay_demon),
            (worn.slay_giant == 0, item.slay_giant),
            (worn.slay_dragon == 0 && !self.worn_kills_dragon, item.slay_dragon),
            (!worn.brands.weak[0] && item.brands.weak[0], 4),
            (!worn.brands.weak[1] && item.brands.weak[1], 5),
            (!worn.brands.weak[2] && item.brands.weak[2], 3),
            (!worn.brands.weak[3] && item.brands.weak[3], 3),
            (!worn.brands.weak[4] && item.brands.weak[4], 3),
            (!worn.brands.strong[0] && item.brands.strong[0], 5),
            (!worn.brands.strong[1] && item.brands.strong[1], 6),
            (!worn.brands.strong[2] && item.brands.strong[2], 4),
            (!worn.brands.strong[3] && item.brands.strong[3], 4),
            (!worn.brands.strong[4] && item.brands.strong[4], 4),
            (worn.slay_orc == 0 && worn.slay_evil == 0, item.slay_orc),
            (worn.slay_troll == 0 && worn.slay_evil == 0, item.slay_troll),
        ] {
            if missing {
                score = score.wrapping_add(triple.wrapping_mul(i32::from(weight)) / 2);
            }
        }
        score
    }

    fn abilities(self) -> i32 {
        let item = self.item;
        let worn = self.worn;
        let new_cold_immunity = !worn.immune_cold && item.immune_cold;
        let new_fire_immunity = !worn.immune_fire && item.immune_fire;
        let tarrasque = self.max_depth >= 75 && self.tarrasque_alive;
        [
            (!worn.slow_digest && item.slow_digest, 10),
            (item.aggravate, -8_000),
            (item.bad_curse, -100_000),
            (item.decurse, -5_000),
            (!worn.regenerate && item.regenerate, 2_000),
            (!worn.telepathy && item.telepathy, 5_000),
            (!worn.light && item.light, 2_000),
            (!worn.see_invis && item.see_invis, 50_000),
            (!worn.ffall && item.ffall, 10),
            (!worn.free_act && item.free_act, 10_000),
            (!worn.hold_life && self.max_level < 50 && item.hold_life, 2_000),
            (new_fire_immunity, 70_000),
            (!worn.immune_acid && item.immune_acid, 30_000),
            (new_cold_immunity, 50_000),
            (!worn.immune_elec && item.immune_elec, 25_000),
            (!worn.resist_fire && item.resist_fire, 8_000),
            (!worn.resist_acid && item.resist_acid, 6_000),
            (!worn.resist_cold && item.resist_cold, 4_000),
            (!worn.resist_elec && item.resist_elec, 3_000),
            (item.resist_fire && item.resist_acid && item.resist_elec && item.resist_cold, 10_000),
            (!worn.resist_pois && item.resist_pois, 20_000),
            (!worn.resist_conf && item.resist_conf, 5_000),
            (!worn.resist_sound && item.resist_sound, 2_000),
            (!worn.resist_light && item.resist_light, 800),
            (!worn.resist_dark && item.resist_dark, 800),
            (!worn.resist_chaos && item.resist_chaos, 8_000),
            (!worn.resist_disen && item.resist_disen, 5_000),
            (!worn.resist_shard && item.resist_shard, 100),
            (!worn.resist_nexus && item.resist_nexus, 100),
            (!worn.resist_blind && item.resist_blind, 5_000),
            (!worn.resist_neth && item.resist_neth, 5_500),
            (matches!(self.role, SwapRole::Weapon { .. }) && !worn.resist_fear && item.resist_fear, 5_500),
            (tarrasque && new_cold_immunity, 90_000),
            (tarrasque && new_fire_immunity, 90_000),
        ].into_iter().filter(|(applies, _)| *applies).map(|(_, weight)| weight).sum()
    }

    fn depth_and_role(self) -> i32 {
        let empty = SwapFlags::default();
        let (weapon, nether, chaos, digging) = match self.role {
            SwapRole::Weapon { digger } => {
                let digging = if (25..=40).contains(&self.max_depth) && self.gold < 100_000 && digger != 0 {
                    i32::from(digger) * 3_500 + 1_000
                } else {
                    0
                };
                (&empty, 100_000, 100_000, digging)
            }
            SwapRole::Armor { weapon } => (weapon, 105_000, 104_000, 0),
        };
        let item = self.item;
        let worn = self.worn;
        let depth = self.max_depth.wrapping_add(1);
        digging
            + i32::from(depth >= 55 && !worn.resist_neth && !weapon.resist_neth && item.resist_neth) * nether
            + i32::from(depth >= 60 && !worn.resist_chaos && !weapon.resist_chaos && item.resist_chaos) * chaos
            + i32::from(depth >= 60 && !worn.resist_disen && !weapon.resist_disen && item.resist_disen) * 100_000
    }

    pub(crate) fn score(self) -> i32 {
        let (damage, base) = self.damage_and_base();
        base.wrapping_add(self.slays_and_brands(damage))
            .wrapping_add(self.abilities())
            .wrapping_add(self.depth_and_role())
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SwapPreference {
    pub candidate: i32,
    pub best: Option<i32>,
}

impl SwapPreference {
    pub(crate) fn preferred(self) -> bool {
        self.candidate >= 1_001 && self.best.is_none_or(|best| self.candidate >= best)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SwapCheck {
    WeaponDepth { max_depth: i32, digger: bool },
    StopWeaponScan { enabled: bool, digger: bool },
    UsefulDigger { value: i32, cursed: bool },
    ArmorCandidate { max_depth: i32, cursed: bool, can_uncurse: bool, one_ring: bool },
}

impl SwapCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::WeaponDepth { max_depth, digger } => digger || max_depth >= 50,
            Self::StopWeaponScan { enabled, digger } => !(enabled || digger),
            Self::UsefulDigger { value, cursed } => value > 0 && !cursed,
            Self::ArmorCandidate { max_depth, cursed, can_uncurse, one_ring } => {
                max_depth >= 50 && !one_ring && (!cursed || can_uncurse)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SwapEnchant {
    pub eligible: bool,
    pub can_enchant: bool,
    pub strong_enchantment_scrolls: i32,
}

impl SwapEnchant {
    pub(crate) fn target(self) -> i32 {
        match (self.eligible, self.can_enchant || self.strong_enchantment_scrolls > 0) {
            (false, _) => 0,
            (true, true) => 10,
            (true, false) => 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_brand_rewards_compare_the_same_strength() {
        let mut item = SwapFlags::default();
        item.brands.weak[2] = true;
        item.brands.strong[2] = true;
        let mut worn = SwapFlags::default();
        worn.brands.weak[2] = true;
        let input = SwapPower {
            role: SwapRole::Weapon { digger: 0 },
            item: &item, worn, worn_kills_dragon: false,
            dice: 2, sides: 4, blows: 2, to_hit: 0, to_damage: 0,
            max_depth: 50, max_level: 20, gold: 0, tarrasque_alive: false,
        };
        assert_eq!(input.slays_and_brands(200), 2_400);
        assert_eq!(input.score(), 2_999);
    }

    #[test]
    fn ranking_rejects_the_floor_and_prefers_the_later_equal_candidate() {
        assert!(!SwapPreference { candidate: 1_000, best: None }.preferred());
        assert!(SwapPreference { candidate: 1_001, best: None }.preferred());
        assert!(SwapPreference { candidate: 1_001, best: Some(1_001) }.preferred());
        assert!(!SwapPreference { candidate: 1_001, best: Some(1_002) }.preferred());
    }
}
