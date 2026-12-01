//! Static power for resources carried in the Borg's pack and quiver.

use std::fmt;

use crate::track_r::equipment_details::ScoringClass;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SupplyPlayer {
    pub strength: i32,
    pub level: i32,
    pub max_level: i32,
    pub depth: i32,
    pub max_depth: i32,
    pub max_mana: i32,
    pub class: ScoringClass,
    pub hungry: bool,
    pub weak: bool,
    pub regenerates: bool,
    pub cut: bool,
    pub poisoned: bool,
    pub immune_poison: bool,
    pub immune_fire: bool,
    pub immune_cold: bool,
    pub preparing_for_final_fight: bool,
    pub sauron_dead: bool,
    pub resists_confusion: bool,
    pub resists_blindness: bool,
    pub resists_poison: bool,
    pub telepathy: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SupplyCounts {
    pub fuel: i32,
    pub food: i32,
    pub high_calorie_food: i32,
    pub low_calorie_food: i32,
    pub cure_critical: i32,
    pub cure_light: i32,
    pub cure_serious: i32,
    pub healing: i32,
    pub cure_poison: i32,
    pub resist_poison: i32,
    pub resist_heat: i32,
    pub resist_cold: i32,
    pub identify: i32,
    pub items_needing_id: i32,
    pub protection_from_evil: i32,
    pub glyphs: i32,
    pub mass_banishment: i32,
    pub recall: i32,
    pub phase_door: i32,
    pub escape: i32,
    pub teleport: i32,
    pub teleport_level: i32,
    pub star_healing: i32,
    pub speed: i32,
    pub life: i32,
    pub staff_magi_charges: i32,
    pub food_cure_confusion: i32,
    pub food_cure_blindness: i32,
    pub detect_traps: i32,
    pub detect_doors: i32,
    pub detect_evil: i32,
    pub magic_mapping: i32,
    pub light: i32,
    pub recharge: i32,
    pub missiles: i32,
    pub quiver_slots: i32,
    pub cursed_missiles: i32,
    pub special_missiles: i32,
    pub destruction_staff_charges: i32,
    pub teleport_other: i32,
    pub attack_wand_charges: i32,
    pub attack_staff_charges: i32,
    pub attack_rods: i32,
    pub strong_attack_rods: i32,
    pub recall_rods: i32,
    pub healing_rods: i32,
    pub healing_potions: i32,
    pub restore_mana_potions: i32,
    pub stoneskin_mushrooms: i32,
    pub mass_banishment_scrolls: i32,
    pub magic_missile_wands: i32,
    pub annihilation_wands: i32,
    pub stinking_cloud_wands: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct InventorySupplies {
    pub player: SupplyPlayer,
    pub stock: SupplyCounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SupplyScore {
    pub basics: i32,
    pub escape: i32,
    pub healing: i32,
    pub detection: i32,
    pub missiles: i32,
    pub devices: i32,
}

impl SupplyScore {
    pub(crate) fn total(self) -> i32 {
        self.basics
            .wrapping_add(self.escape)
            .wrapping_add(self.healing)
            .wrapping_add(self.detection)
            .wrapping_add(self.missiles)
            .wrapping_add(self.devices)
    }
}

impl fmt::Display for SupplyScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            concat!(
                "{{\"basics\":{},\"escape\":{},\"healing\":{},",
                "\"detection\":{},\"missiles\":{},\"devices\":{},\"total\":{}}}",
            ),
            self.basics, self.escape, self.healing, self.detection,
            self.missiles, self.devices, self.total()
        )
    }
}

fn award_if(applies: bool, points: i64) -> i64 {
    if applies { points } else { 0 }
}

fn copies(quantity: i32, cap: i32, points: i64) -> i64 {
    copy_band(quantity, 0, cap, points)
}

fn copy_band(quantity: i32, from: i32, to: i32, points: i64) -> i64 {
    i64::from((quantity.min(to).max(from)) - from) * points
}

impl InventorySupplies {
    pub(crate) fn score(self) -> SupplyScore {
        SupplyScore {
            basics: self.basics(),
            escape: self.escape(),
            healing: self.healing(),
            detection: self.detection(),
            missiles: self.missiles(),
            devices: self.devices(),
        }
    }

    fn basics(self) -> i32 {
        let Self { player, stock } = self;
        let mut score = copies(stock.fuel, 6, 60_000);
        if player.strength >= 15 {
            score += (6..10.min(stock.fuel)).map(|copy| 6_000 - copy * 100).map(i64::from).sum::<i64>();
        }

        score += award_if((player.hungry || player.weak) && stock.food != 0, 100_000);
        score += copies(stock.food, 7, 50_000);
        if player.strength >= 15 {
            score += copy_band(stock.food, 7, 10, 200);
        }
        if player.regenerates && player.level <= 15 {
            score += copies(stock.food, 15, 700);
        }
        score += copies(stock.high_calorie_food, 7, 52) + copies(stock.low_calorie_food, 15, -2);

        if player.cut || player.poisoned {
            score += award_if(stock.cure_critical != 0, 100_000)
                + award_if(stock.healing != 0, 50_000)
                + copies(stock.cure_serious, 5, 25_000);
        }
        score += award_if(player.poisoned && stock.cure_poison != 0, 15_000);
        if !player.immune_poison && stock.cure_poison <= 20 {
            score += copies(stock.resist_poison, 4, 300);
        }
        if player.class == ScoringClass::Warrior && player.max_depth > 20 {
            score += award_if(!player.immune_fire, copies(stock.resist_heat, 4, 500))
                + award_if(!player.immune_cold, copies(stock.resist_cold, 4, 500))
                + award_if(!player.immune_poison, copies(stock.resist_poison, 4, 500));
        }

        if player.level >= 10 {
            score += copies(stock.identify, 5, 6_000);
            if player.strength >= 15 {
                score += copy_band(stock.identify, 5, 15, 600);
            }
        }
        score += copies(stock.identify, stock.items_needing_id, 6_000);

        score += copies(stock.protection_from_evil, 10, 10_000)
            + copy_band(stock.protection_from_evil, 10, 25, 2_000)
            + copies(stock.glyphs, 10, 10_000)
            + copy_band(stock.glyphs, 10, 25, 2_000);
        if player.max_depth >= 100 {
            score += copies(stock.glyphs, 75, 2_500) + copies(stock.mass_banishment, 99, 2_500);
        }
        score as i32
    }

    fn escape(self) -> i32 {
        let Self { player, stock } = self;
        let mut score = 0;
        if player.level > 7 {
            score += copies(stock.recall, 3, 50_000);
            if player.strength >= 15 {
                score += copy_band(stock.recall, 3, 7, 5_000);
            }
            score += award_if(player.max_depth >= 50 && stock.recall_rods != 0, 12_000);
        }

        score += award_if(stock.phase_door != 0, 50_000);
        let phase_cap = if player.strength >= 15 { 15 } else { 8 };
        score += copy_band(stock.phase_door, 1, phase_cap, 500);

        score += copies(stock.escape, 2, 10_000);
        if player.max_depth > 70 {
            score += copies(stock.escape, 3, 10_000);
        }

        score += award_if(player.level >= 3 && stock.teleport != 0, 10_000);
        let teleport_cap = match player.level {
            30.. => 10,
            7..=29 => 3,
            _ => 0,
        };
        score += copies(stock.teleport, teleport_cap, 10_000);
        if player.level >= 15 {
            score += copies(stock.teleport_level, 5, 5_000);
        }
        score as i32
    }

    fn healing(self) -> i32 {
        use ScoringClass::*;

        let Self { player, stock } = self;
        let star_healing = if player.max_depth >= 46 {
            let cap = if player.preparing_for_final_fight { 1 } else { 2 };
            copies(stock.star_healing, cap, 10_000)
        } else {
            0
        };

        let mut score = match player.class {
            Warrior | Rogue | Blackguard => {
                copies(stock.healing, 15, 8_000) + star_healing + copies(stock.healing_rods, 6, 20_000)
            }
            Ranger | Paladin | Necromancer | Mage => {
                let paladin_bonus = award_if(player.class == Paladin, copies(stock.healing_potions, 3, 5_000));
                copies(stock.healing, 10, 4_000)
                    + star_healing
                    + paladin_bonus
                    + copies(stock.healing_rods, 4, 20_000)
            }
            Priest | Druid => {
                // At level one, selling the starting potion can be advantageous.
                award_if(player.level == 1, copies(stock.healing_potions, 10, -2_000))
                    + copies(stock.healing_potions, 5, 2_000)
                    + star_healing
            }
            Other => 0,
        };

        if player.max_depth >= 99 && !player.preparing_for_final_fight {
            score += copies(stock.healing_potions, 99, 8_000)
                + copies(stock.star_healing, 99, 10_000)
                + copies(stock.speed, 99, 8_000)
                + copies(stock.life, 99, 10_000)
                + award_if(player.class != Warrior, copies(stock.restore_mana_potions, 99, 5_000))
                + copies(stock.stoneskin_mushrooms, 40, 5_000)
                + award_if(player.sauron_dead, copies(stock.mass_banishment, 99, 2_500));
        }
        if player.max_mana > 100 {
            score += copies(stock.restore_mana_potions, 10, 4_000)
                + copies(stock.staff_magi_charges, 100, 4_000);
        }

        if player.level > 10 {
            score += copies(stock.cure_critical, 10, 5_000);
        }
        if player.level >= 35 && player.strength > 15 {
            score += copy_band(stock.cure_critical, 10, 15, 500);
        }
        if stock.cure_critical < 5
            && player.max_level > 10
            && (player.level < 35 || !player.resists_confusion)
        {
            score += copies(stock.cure_serious, 7, 50);
            if player.strength > 15 {
                score += copy_band(stock.cure_serious, 7, 10, 5);
            }
        }
        if stock.cure_critical + stock.cure_serious < 5 && player.level < 8 {
            score += copies(stock.cure_light, 5, 550);
        }
        score += award_if(!player.resists_confusion, copies(stock.food_cure_confusion, 10, 400))
            + award_if(!player.resists_blindness, copies(stock.food_cure_blindness, 5, 300))
            + award_if(!player.resists_poison, copies(stock.cure_poison, 5, 250));
        score as i32
    }

    fn detection(self) -> i32 {
        let Self { player, stock } = self;
        let mut score = copies(stock.detect_traps, 1, 4_000)
            + copies(stock.detect_doors, 1, 2_000)
            + copies(stock.magic_mapping, 1, 4_000)
            + copies(stock.speed, 20, 5_000);
        score += award_if(!player.telepathy, copies(stock.detect_evil, 1, 1_000))
            + award_if(player.class != ScoringClass::Necromancer, copies(stock.light, 1, 1_000))
            + award_if(player.max_depth < 99 && stock.recharge != 0, 5_000);
        if player.max_depth >= 100 {
            score += copies(stock.mass_banishment_scrolls, 10, 10_000)
                + copy_band(stock.mass_banishment_scrolls, 10, 25, 2_000);
        }
        score as i32
    }

    fn missiles(self) -> i32 {
        let Self { player, stock } = self;
        let mut score;
        let quiver_allowance;
        if matches!(player.class, ScoringClass::Ranger | ScoringClass::Warrior) {
            score = copies(stock.missiles, 40, 100);
            if player.strength > 18 {
                score += copy_band(stock.missiles, 40, 180, 8);
            } else if player.strength > 15 {
                score += copy_band(stock.missiles, 40, 80, 10);
            }
            quiver_allowance = 4;
        } else {
            score = copies(stock.missiles, 20, 100);
            if player.strength > 15 {
                score += copy_band(stock.missiles, 20, 50, 10);
            } else if stock.missiles > 20 {
                score -= 1_000;
            }
            quiver_allowance = 2;
        }
        score -= (i64::from(stock.quiver_slots) - quiver_allowance).max(0) * 10_000;
        score -= i64::from(stock.cursed_missiles) * 1_000;
        score += i64::from(stock.special_missiles) * 100;
        score as i32
    }

    fn devices(self) -> i32 {
        let Self { player, stock } = self;
        let mut score = award_if(stock.destruction_staff_charges != 0, 5_000)
            + copies(stock.destruction_staff_charges, 9, 200)
            + award_if(stock.teleport_other != 0, 5_000)
            + award_if(player.class == ScoringClass::Warrior && stock.teleport_other != 0, 50_000)
            + copies(stock.teleport_other, 15, 5_000);

        let early_attack_wand = stock.magic_missile_wands != 0 || stock.stinking_cloud_wands != 0;
        let annihilation = stock.annihilation_wands != 0;
        score += award_if(early_attack_wand && player.max_depth < 30, 5_000)
            + award_if(annihilation && player.depth < 30, 5_000)
            + award_if(
                (early_attack_wand || annihilation)
                    && (player.class == ScoringClass::Warrior || player.level <= 20),
                10_000,
            );
        score += i64::from(stock.attack_wand_charges) * 50
            + award_if(stock.attack_staff_charges != 0, 2_500)
            + copies(stock.attack_staff_charges, 3, 500)
            + copies(stock.attack_rods, 6, 8_000)
            + copies(stock.strong_attack_rods, 6, 12_000);
        score as i32
    }
}
