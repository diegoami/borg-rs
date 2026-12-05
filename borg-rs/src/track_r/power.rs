//! Equipment power from the traits of the current or trial equipment.

use std::fmt;

use crate::headers::player_h::STAT_MAX;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WeaponModifiers {
    pub slay_animal: bool,
    pub slay_evil: bool,
    pub slay_undead: bool,
    pub slay_demon: bool,
    pub slay_dragon: bool,
    pub slay_giant: bool,
    pub slay_orc: bool,
    pub slay_troll: bool,
    pub brands: super::weapon_brands::WeaponBrands,
    pub kill_undead: bool,
    pub kill_demon: bool,
    pub kill_dragon: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WeaponPower {
    pub current_depth: i32,
    pub max_depth: i32,
    pub level: i32,
    pub max_level: i32,
    pub unidentified: bool,
    pub dice: u8,
    pub sides: u8,
    pub blows: i32,
    pub player_hit: i32,
    pub weapon_hit: i32,
    pub player_damage: i32,
    pub weapon_damage: i32,
    pub worships_damage: bool,
    pub modifiers: WeaponModifiers,
    pub impact: bool,
    pub heavy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WeaponScore {
    pub base: i32,
    pub double_damage: i32,
    pub triple_damage: i32,
    pub quintuple_damage: i32,
    pub handling: i32,
}

impl WeaponScore {
    pub(crate) fn total(self) -> i32 {
        self.base
            .wrapping_add(self.double_damage)
            .wrapping_add(self.triple_damage)
            .wrapping_add(self.quintuple_damage)
            .wrapping_add(self.handling)
    }
}

impl fmt::Display for WeaponScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{{\"base\":{},\"double_damage\":{},\"triple_damage\":{},\"quintuple_damage\":{},\"handling\":{},\"total\":{}}}",
            self.base, self.double_damage, self.triple_damage, self.quintuple_damage,
            self.handling, self.total()
        )
    }
}

impl WeaponPower {
    pub(crate) fn score(self) -> WeaponScore {
        let dice_damage = i32::from(self.dice) * i32::from(self.sides);
        let damage = dice_damage * 20;
        let hit = i64::from(self.player_hit + self.weapon_hit);
        let bonus_damage = i64::from(self.player_damage + self.weapon_damage);
        let identification: i32 = if self.current_depth < 10 && self.max_level < 15 && self.unidentified {
            1_000_000
        } else {
            0
        };
        let mut base = identification
            .wrapping_add(damage.wrapping_mul(self.blows + 1))
            .wrapping_add((hit * 100) as i32)
            .wrapping_add((bonus_damage * 30) as i32);
        if self.worships_damage {
            base = base.wrapping_add((hit * 15) as i32);
        }
        if self.max_depth >= 75 {
            base = base
                .wrapping_add((hit * 15) as i32)
                .wrapping_add((i64::from(dice_damage) * 40 * i64::from(self.blows)) as i32);
        }

        let modifiers = self.modifiers;
        let double_damage = self.weighted_damage(damage, 2, &[
            (modifiers.slay_animal, 2),
            (modifiers.slay_evil, 7),
        ]);
        let triple_damage = self.weighted_damage(damage, 3, &[
            (modifiers.slay_undead && !modifiers.kill_undead, 5),
            (modifiers.slay_demon && !modifiers.kill_demon, 3),
            (modifiers.slay_dragon && !modifiers.kill_dragon, 6),
            (modifiers.slay_giant, 4),
            (modifiers.brands.weak[0], 4),
            (modifiers.brands.weak[1], 5),
            (modifiers.brands.weak[2], if super::PATCHED_V17 { 4 } else { 3 }),
            (modifiers.brands.weak[3], if super::PATCHED_V17 { 4 } else { 3 }),
            (super::PATCHED_V17 && modifiers.brands.weak[4], 6),
            (modifiers.brands.strong[0], 5),
            (modifiers.brands.strong[1], 6),
            (modifiers.brands.strong[2], 5),
            (modifiers.brands.strong[3], 5),
            (modifiers.brands.strong[4], 7),
            (modifiers.slay_orc, 1),
            (modifiers.slay_troll, 2),
            (modifiers.slay_orc && !modifiers.slay_evil, 1),
            (modifiers.slay_troll && !modifiers.slay_evil, 1),
        ]);
        let quintuple_damage = self.weighted_damage(damage, 5, &[
            (modifiers.kill_undead, 5),
            (modifiers.kill_demon, 5),
            (modifiers.kill_dragon, 5),
        ]);

        let early_blows = if self.level <= 10 {
            (i64::from(self.blows) * 45_000) as i32
        } else {
            0
        };
        let impact: i32 = if self.impact { 50 } else { 0 };
        let handling = impact
            .wrapping_sub(if self.heavy { 500_000 } else { 0 })
            .wrapping_add(early_blows);
        WeaponScore { base, double_damage, triple_damage, quintuple_damage, handling }
    }

    fn weighted_damage(self, damage: i32, multiplier: i32, weights: &[(bool, i32)]) -> i32 {
        let damage = damage.wrapping_mul(multiplier).wrapping_mul(self.blows);
        // Wrap each product before dividing it, as in the donor.
        let score = weights.iter()
            .filter(|(applies, _)| *applies)
            .fold(0_i32, |score, (_, weight)| {
                score.wrapping_add(damage.wrapping_mul(*weight) / 2)
            });
        score.wrapping_add(if self.worships_damage { damage } else { 0 })
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LauncherPower {
    pub current_depth: i32,
    pub level: i32,
    pub max_level: i32,
    pub unidentified: bool,
    pub launcher_damage: i32,
    pub ammo_sides: i32,
    pub ammo_power: i32,
    pub shots: i32,
    pub worships_damage: bool,
    pub sling: bool,
    pub artifact: bool,
    pub strength: i32,
    pub player_hit: i32,
    pub launcher_hit: i32,
    pub fast_arrow_shots: bool,
    pub hold: i32,
    pub weight: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LauncherScore {
    pub damage: i32,
    pub sling: i32,
    pub accuracy: i32,
    pub handling: i32,
}

impl LauncherScore {
    pub(crate) fn total(self) -> i32 {
        self.damage.wrapping_add(self.sling).wrapping_add(self.accuracy).wrapping_add(self.handling)
    }
}

impl fmt::Display for LauncherScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{{\"damage\":{},\"sling\":{},\"accuracy\":{},\"handling\":{},\"total\":{}}}",
            self.damage, self.sling, self.accuracy, self.handling, self.total()
        )
    }
}

impl LauncherPower {
    pub(crate) fn score(self) -> LauncherScore {
        let enchantment = if self.level < 25 {
            self.launcher_damage
        } else {
            self.launcher_damage.max(8)
        };
        let shot = (self.ammo_sides + enchantment).wrapping_mul(self.ammo_power);
        let shots = i64::from(self.shots.wrapping_mul(shot));
        let identification: i32 = if self.current_depth < 10 && self.max_level < 15 && self.unidentified {
            6_000_000
        } else {
            0
        };
        let mut damage = identification.wrapping_add((shots * if self.worships_damage { 11 } else { 9 }) as i32);
        if self.level < 15 {
            damage = damage.wrapping_add((shots * 200) as i32);
        }

        let sling = if self.sling && !self.artifact && self.strength < 9 {
            -5_000
        } else if self.sling && self.level == 1 && self.strength >= 9 {
            8_000
        } else {
            0
        };
        let hit = i64::from(self.player_hit + self.launcher_hit);
        let accuracy = (hit * if self.worships_damage { 125 } else { 100 }) as i32;
        let handling = if self.fast_arrow_shots { 30_000 } else { 0 }
            - if self.hold < self.weight / 10 { 500_000 } else { 0 };

        LauncherScore { damage, sling, accuracy, handling }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MobilityPower {
    pub necromancer: bool,
    pub light: i32,
    pub moves: i32,
    pub damage_reduction: i32,
    pub speed: i32,
    pub worships_speed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MobilityScore {
    pub light: i32,
    pub movement: i32,
    pub damage_reduction: i32,
    pub speed: i32,
}

impl MobilityScore {
    pub(crate) fn total(self) -> i32 {
        self.light.wrapping_add(self.movement)
            .wrapping_add(self.damage_reduction)
            .wrapping_add(self.speed)
    }
}

impl fmt::Display for MobilityScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{{\"light\":{},\"movement\":{},\"damage_reduction\":{},\"speed\":{},\"total\":{}}}",
            self.light, self.movement, self.damage_reduction, self.speed, self.total()
        )
    }
}

impl MobilityPower {
    pub(crate) fn score(self) -> MobilityScore {
        let light = if self.necromancer {
            -i64::from(self.light - 1) * 10_000
        } else if self.light <= 3 {
            i64::from(self.light) * 10_000
        } else {
            30_000 + i64::from(self.light.wrapping_mul(1_000))
        };
        MobilityScore {
            light: light as i32,
            movement: (i64::from(self.moves) * 3_000) as i32,
            damage_reduction: (i64::from(self.damage_reduction) * 10_000) as i32,
            speed: self.speed_score(),
        }
    }

    fn speed_score(self) -> i32 {
        let (base, rate, bonus) = match (self.worships_speed, self.speed) {
            (_, ..=109) => (110, 2500, 0),
            (true, 150..) => (120, 1500, 185_000),
            (true, 145..=149) => (120, 1500, 180_000),
            (true, 135..=144) => (120, 1500, 175_000),
            (true, 130..=134) => (120, 1500, 160_000),
            (true, 125..=129) => (110, 1500, 135_000),
            (true, 120..=124) => (110, 1500, 110_000),
            (true, 115..=119) => (110, 1500, 85_000),
            (true, 110..=114) => (110, 1500, 65_000),
            (false, 140..) => (120, 1000, 175_000),
            (false, 135..=139) => (120, 1000, 165_000),
            (false, 130..=134) => (120, 1000, 150_000),
            (false, 125..=129) => (110, 1000, 125_000),
            (false, 120..=124) => (110, 1000, 100_000),
            (false, 115..=119) => (110, 1000, 75_000),
            (false, 110..=114) => (110, 1000, 55_000),
        };
        (i64::from(self.speed - base) * rate + bonus) as i32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CastingPower {
    pub stat_index: i32,
    pub mana_adjustment: i32,
    pub worships_mana: bool,
    pub first_spell_chance: i16,
    pub zero_fail_chance: Option<i16>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SkillPower {
    pub physical_disarm: i32,
    pub magical_disarm: i32,
    pub device: i32,
    pub saving_throw: i32,
    pub stealth: i32,
    pub search: i32,
    pub melee: i32,
    pub shooting: i32,
    pub throwing: i32,
    pub digging: i32,
}

impl SkillPower {
    fn score(self) -> i32 {
        let weighted = i64::from(self.physical_disarm) * 2
            + i64::from(self.magical_disarm) * 2
            + i64::from(self.device) * 25
            + i64::from(self.saving_throw) * 25
            + i64::from(self.stealth) * 2
            + i64::from(self.search)
            + i64::from(self.melee) * 5
            + i64::from(self.shooting) * 35
            + i64::from(self.throwing) * 2
            + i64::from(self.digging) * 2;
        (weighted + if self.saving_throw >= 100 { 10_000 } else { 0 }) as i32
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AttributePower {
    pub strength_index: i32,
    pub casting: Option<CastingPower>,
    pub dexterity_index: i32,
    pub constitution_index: i32,
    pub hp_adjustment: i32,
    pub worships_hp: bool,
    pub stat_modifiers: [i32; STAT_MAX as usize],
    pub skills: SkillPower,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AttributeScore {
    pub strength: i32,
    pub casting_stat: i32,
    pub mana: i32,
    pub spell_failure: i32,
    pub dexterity: i32,
    pub constitution: i32,
    pub hp: i32,
    pub stat_modifiers: i32,
    pub skills: i32,
}

impl AttributeScore {
    pub(crate) fn total(self) -> i32 {
        self.strength
            .wrapping_add(self.casting_stat)
            .wrapping_add(self.mana)
            .wrapping_add(self.spell_failure)
            .wrapping_add(self.dexterity)
            .wrapping_add(self.constitution)
            .wrapping_add(self.hp)
            .wrapping_add(self.stat_modifiers)
            .wrapping_add(self.skills)
    }
}

impl fmt::Display for AttributeScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            concat!(
                "{{\"strength\":{},\"casting_stat\":{},\"mana\":{},\"spell_failure\":{},",
                "\"dexterity\":{},\"constitution\":{},\"hp\":{},\"stat_modifiers\":{},",
                "\"skills\":{},\"total\":{}}}",
            ),
            self.strength, self.casting_stat, self.mana, self.spell_failure,
            self.dexterity, self.constitution, self.hp, self.stat_modifiers,
            self.skills, self.total()
        )
    }
}

impl AttributePower {
    pub(crate) fn score(self) -> AttributeScore {
        let mut score = AttributeScore {
            strength: self.strength_index.wrapping_mul(100),
            stat_modifiers: self.stat_modifiers.into_iter().fold(0, i32::wrapping_add),
            skills: self.skills.score(),
            ..AttributeScore::default()
        };
        if let Some(casting) = self.casting {
            score.casting_stat = casting.stat_index.wrapping_mul(500);
            let mana_weight = if casting.worships_mana { 255 } else { 155 };
            score.mana = (casting.mana_adjustment / 2).wrapping_mul(mana_weight);
            score.spell_failure = (100 - i32::from(casting.first_spell_chance)) * 100;
            if casting.zero_fail_chance.is_some_and(|chance| chance <= 0) {
                score.spell_failure += 30_000;
            }
        }
        if self.dexterity_index <= 37 {
            score.dexterity = self.dexterity_index.wrapping_mul(120);
        }
        if self.constitution_index <= 37 {
            let (constitution_weight, hp_threshold, hp_weight) = if self.worships_hp {
                (250, 800, 450)
            } else {
                (150, 500, 350)
            };
            score.constitution = self.constitution_index.wrapping_mul(constitution_weight);
            // The higher HP threshold still uses the donor's 175,000-point base.
            score.hp = if self.hp_adjustment < hp_threshold {
                self.hp_adjustment.wrapping_mul(hp_weight)
            } else {
                (self.hp_adjustment - hp_threshold).wrapping_mul(100).wrapping_add(175_000)
            };
        }
        score
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ElementalProtection {
    pub cold: bool,
    pub electricity: bool,
    pub acid: bool,
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Resistances {
    pub elemental: ElementalProtection,
    pub poison: bool,
    pub sound: bool,
    pub light: bool,
    pub dark: bool,
    pub chaos: bool,
    pub confusion: bool,
    pub disenchantment: bool,
    pub shards: bool,
    pub nexus: bool,
    pub blindness: bool,
    pub nether: bool,
    pub fear: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EquipmentFlags {
    pub max_depth: i32,
    pub max_level: i32,
    pub speed: i32,
    pub warrior: bool,
    pub mage: bool,
    pub slow_digestion: bool,
    pub hungry: bool,
    pub weak: bool,
    pub feather_fall: bool,
    pub light: bool,
    pub telepathy: bool,
    pub see_invisible: bool,
    pub detects_invisible: bool,
    pub free_action: bool,
    pub hold_life: bool,
    pub regeneration: bool,
    pub immunities: ElementalProtection,
    pub resistances: Resistances,
    pub sustains: [bool; STAT_MAX as usize],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EquipmentFlagScore {
    pub utility: i32,
    pub immunity: i32,
    pub resistance: i32,
    pub sustain: i32,
    pub depth: i32,
}

impl EquipmentFlagScore {
    pub(crate) fn total(self) -> i32 {
        self.utility + self.immunity + self.resistance + self.sustain + self.depth
    }
}

impl fmt::Display for EquipmentFlagScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            concat!(
                "{{\"utility\":{},\"immunity\":{},\"resistance\":{},",
                "\"sustain\":{},\"depth\":{},\"total\":{}}}",
            ),
            self.utility, self.immunity, self.resistance, self.sustain, self.depth, self.total()
        )
    }
}

fn flag_score(flags: &[(bool, i32)]) -> i32 {
    flags.iter().map(|(present, weight)| i32::from(*present) * weight).sum()
}

impl EquipmentFlags {
    pub(crate) fn score(self) -> EquipmentFlagScore {
        let hold_life_before_max_level = self.hold_life && self.max_level < 50;
        let utility = flag_score(&[
            (self.slow_digestion, 750),
            (self.slow_digestion && self.hungry, 7_500),
            (self.slow_digestion && self.weak, 7_500),
            (self.feather_fall, if self.max_depth < 20 { 500 } else { 50 }),
            (self.light, 2_000),
            (self.telepathy && self.see_invisible, 500),
            (!self.detects_invisible && self.see_invisible, 5_000),
            (self.free_action, 10_000),
            (self.hold_life, if hold_life_before_max_level { 2_000 } else { 200 }),
            (self.regeneration, 2_000),
            (self.telepathy, 80_000),
        ]);
        let immunities = self.immunities;
        let immunity = flag_score(&[
            (immunities.cold, 65_000),
            (immunities.electricity, 40_000),
            (immunities.acid, 50_000),
            (immunities.fire, 80_000),
        ]);
        let resistances = self.resistances;
        let elemental = resistances.elemental;
        let resistance = flag_score(&[
            (elemental.cold, 3_000),
            (elemental.electricity, 4_000),
            (elemental.acid, 6_000),
            (elemental.fire, 8_000),
            (elemental.cold && elemental.electricity && elemental.acid && elemental.fire, 10_000),
            (resistances.poison, 20_000),
            (resistances.sound, 3_500),
            (resistances.light, 800),
            (resistances.dark, 800),
            (resistances.chaos, 5_000),
            (resistances.confusion, 80_000),
            (self.mage && resistances.confusion, 2_000),
            (resistances.disenchantment, 5_000),
            (resistances.shards, 100),
            (resistances.nexus, 100),
            (resistances.blindness, 5_000),
            (resistances.nether, 5_500),
            (resistances.fear, 2_000),
        ]);
        let sustain_count = self.sustains.iter().filter(|present| **present).count();
        let sustain = sustain_count as i32 * 50
            + if sustain_count == self.sustains.len() { 1_000 } else { 0 };

        // Thresholds apply one floor before the corresponding dungeon depth.
        let depth = [
            (10, self.see_invisible || self.telepathy, 100_000),
            (20, self.free_action, 100_000),
            (25, elemental.fire, 100_000),
            (40, resistances.poison, 100_000),
            (40, elemental.electricity, 100_000),
            (40, elemental.acid, 100_000),
            (40, elemental.cold, 100_000),
            (46, hold_life_before_max_level, 100_000),
            (46, self.speed >= 115, 100_000),
            (46, resistances.confusion, 100_000),
            (50, resistances.nether, 55_000),
            (50, resistances.sound, 100_000),
            (55, resistances.blindness, 100_000),
            (55, self.telepathy, 100_000),
            (60, resistances.nether, 55_000),
            (60, resistances.chaos, 104_000),
            (60, resistances.disenchantment, 90_000),
            (60, self.speed >= 120, 100_000),
            (80, self.speed >= 130, 100_000),
            (80, resistances.nether, 15_000),
            (80, resistances.dark, 25_000),
            (80, self.speed >= 140 && self.warrior, 100_000),
        ].into_iter()
            .filter(|(threshold, present, _)| *present && self.max_depth + 1 >= *threshold)
            .map(|(_, _, weight)| weight)
            .sum();
        EquipmentFlagScore { utility, immunity, resistance, sustain, depth }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_flags_stack_depth_bonuses_and_respect_class_edges() {
        let input = EquipmentFlags {
            max_depth: 79,
            max_level: 49,
            speed: 140,
            warrior: true,
            hold_life: true,
            resistances: Resistances { nether: true, dark: true, ..Resistances::default() },
            ..EquipmentFlags::default()
        };
        let score = input.score();
        assert_eq!(score.utility, 2_000);
        assert_eq!(score.resistance, 6_300);
        assert_eq!(score.depth, 650_000);
        assert_eq!(EquipmentFlags { max_depth: 78, ..input }.score().depth, 410_000);
        assert_eq!(EquipmentFlags { max_level: 50, ..input }.score().depth, 550_000);
        assert_eq!(EquipmentFlags { warrior: false, ..input }.score().depth, 550_000);
    }

    #[test]
    fn attribute_power_preserves_hp_thresholds_and_stat_caps() {
        let input = AttributePower {
            dexterity_index: 37,
            constitution_index: 37,
            hp_adjustment: 799,
            worships_hp: true,
            ..AttributePower::default()
        };
        let score = input.score();
        assert_eq!((score.dexterity, score.constitution, score.hp), (4_440, 9_250, 359_550));
        assert_eq!(AttributePower { hp_adjustment: 800, ..input }.score().hp, 175_000);
        let score = AttributePower { constitution_index: 38, ..input }.score();
        assert_eq!((score.constitution, score.hp), (0, 0));
        assert_eq!(AttributePower {
            hp_adjustment: 501,
            worships_hp: false,
            ..input
        }.score().hp, 175_100);
    }

    #[test]
    fn attribute_power_uses_the_second_chance_only_for_zero_fail() {
        let casting = CastingPower {
            stat_index: 10,
            mana_adjustment: -3,
            worships_mana: true,
            first_spell_chance: 20,
            zero_fail_chance: Some(0),
        };
        let input = AttributePower {
            casting: Some(casting),
            skills: SkillPower { saving_throw: 100, ..SkillPower::default() },
            ..AttributePower::default()
        };
        let score = input.score();
        assert_eq!((score.casting_stat, score.mana, score.spell_failure), (5_000, -255, 38_000));
        assert_eq!(score.skills, 12_500);
        let without_zero_fail = CastingPower { zero_fail_chance: None, ..casting };
        assert_eq!(AttributePower { casting: Some(without_zero_fail), ..input }.score().spell_failure, 8_000);
    }

    #[test]
    fn weapon_shares_keep_the_slays_that_the_stronger_flags_do_not_replace() {
        let input = WeaponPower {
            level: 10,
            dice: 2,
            sides: 4,
            blows: 2,
            impact: true,
            heavy: true,
            modifiers: WeaponModifiers {
                slay_evil: true, slay_undead: true, slay_dragon: true, slay_orc: true,
                slay_troll: true, kill_undead: true, ..WeaponModifiers::default()
            },
            ..WeaponPower::default()
        };
        assert_eq!(input.score(), WeaponScore {
            base: 480,
            double_damage: 2240,
            triple_damage: 4320,
            quintuple_damage: 4000,
            handling: -409950,
        });
    }

    #[test]
    fn patched_v17_weapon_brand_shares_match_donor_weights() {
        let tr = |id| {
            use crate::borg_headers::borg_trait_h::*;
            i32::from(matches!(id, BI_WB_FIRE | BI_WB_POIS | BI_WB_FIRE3 | BI_WB_ELEC3))
        };
        let input = WeaponPower {
            dice: 2,
            sides: 4,
            blows: 2,
            modifiers: WeaponModifiers {
                brands: super::super::weapon_brands::WeaponBrands::from_traits(tr),
                ..WeaponModifiers::default()
            },
            ..WeaponPower::default()
        };
        let expected_weight = if super::super::PATCHED_V17 { 4 + 6 + 5 + 6 } else { 3 };
        assert_eq!(input.score().triple_damage, 480 * expected_weight);
    }

    #[test]
    fn launcher_checks_enchantment_at_level_25_and_hold_after_weight_conversion() {
        let input = LauncherPower {
            level: 25, launcher_damage: 7, ammo_sides: 3, ammo_power: 2, shots: 1,
            sling: true, strength: 8, fast_arrow_shots: true, hold: 10, weight: 108,
            ..LauncherPower::default()
        };
        assert_eq!(input.score(), LauncherScore { damage: 198, sling: -5000, accuracy: 0, handling: 30000 });
        assert_eq!(LauncherPower { level: 24, ..input }.score().damage, 180);
        assert_eq!(LauncherPower { hold: 9, ..input }.score().handling, -470000);
        assert_eq!(LauncherPower { artifact: true, ..input }.score().sling, 0);
        assert_eq!(LauncherPower { level: 1, strength: 9, ..input }.score().sling, 8000);
    }

    #[test]
    fn mobility_preserves_darkness_and_speed_band_edges() {
        let input = MobilityPower { necromancer: true, moves: -1, damage_reduction: 2, speed: 109,
            ..MobilityPower::default() };
        assert_eq!(input.score(), MobilityScore { light: 10000, movement: -3000,
            damage_reduction: 20000, speed: -2500 });
        assert_eq!(MobilityPower { speed: 110, ..input }.score().speed, 55000);
        assert_eq!(MobilityPower { speed: 140, ..input }.score().speed, 195000);
        let speed_worshipper = MobilityPower { worships_speed: true, ..input };
        assert_eq!(MobilityPower { speed: 135, ..speed_worshipper }.score().speed, 197500);
        assert_eq!(MobilityPower { speed: 145, ..speed_worshipper }.score().speed, 217500);
        assert_eq!(MobilityPower { necromancer: false, light: 4, ..input }.score().light, 34000);
    }
}
