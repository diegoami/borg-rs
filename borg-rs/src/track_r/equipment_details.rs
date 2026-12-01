//! Armor, curses, identification, and activation power for worn equipment.

use std::fmt;

use crate::borg_item_activation::ActivationIds;
use crate::track_r::power::ElementalProtection;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ScoringClass {
    Warrior,
    Mage,
    Druid,
    Priest,
    Necromancer,
    Paladin,
    Rogue,
    Ranger,
    Blackguard,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EquipmentCurses {
    pub aggravation: bool,
    pub impaired_hp: bool,
    pub impaired_mana: bool,
    pub fear: bool,
    pub drain_experience: bool,
    pub vulnerabilities: ElementalProtection,
    pub teleport: bool,
    pub enveloping: bool,
    pub irritation: bool,
    pub poison: bool,
    pub siren: bool,
    pub hallucination: bool,
    pub paralysis: bool,
    pub summon_demons: bool,
    pub summon_dragons: bool,
    pub summon_undead: bool,
    pub stone: bool,
    pub steel_skin: bool,
    pub prevent_teleport: bool,
    pub treacherous_weapon: bool,
    pub air_swing: bool,
    pub unknown: bool,
}

impl EquipmentCurses {
    fn score(self, class: ScoringClass, speed: i32) -> i32 {
        use ScoringClass::*;
        let pure_caster = matches!(class, Mage | Priest | Druid | Necromancer);
        let vulnerabilities = self.vulnerabilities;
        let penalties = [
            (self.aggravation, 800_000),
            (self.impaired_hp, 35_000),
            (self.impaired_mana && class != Warrior, 15_000),
            (self.impaired_mana && pure_caster, 15_000),
            (self.fear, 400_000),
            (self.fear && class != Mage, 200_000),
            (self.drain_experience, 400_000),
            (vulnerabilities.fire, 30_000),
            (vulnerabilities.electricity, 30_000),
            (vulnerabilities.cold, 30_000),
            (vulnerabilities.acid, 30_000),
            (self.teleport, 100_000),
            (self.enveloping, 50_000),
            (self.irritation, 20_000),
            (self.poison, 10_000),
            (self.siren, 800_000),
            (self.hallucination, 100_000),
            (self.paralysis, 800_000),
            (self.summon_demons, 100_000),
            (self.summon_dragons, 100_000),
            (self.summon_undead, 100_000),
            (self.stone && speed < 140, 10_000),
            (self.steel_skin && speed < 140, 10_000),
            (self.prevent_teleport, 700_000),
            (self.treacherous_weapon, 100_000),
            (self.air_swing, 10_000),
            (self.unknown, 9_999_999),
        ];
        -penalties.into_iter().filter(|(applies, _)| *applies).map(|(_, score)| score).sum::<i32>()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LowStrengthArmorWeights {
    pub body: i32,
    pub head: i32,
    pub shield: i32,
    pub feet: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ArmorWeight {
    pub low_strength: Option<LowStrengthArmorWeights>,
    pub total: i32,
    pub class_allowance: i32,
    pub casts_spells: bool,
    pub mana_adjustment: i32,
}

impl ArmorWeight {
    pub(crate) fn score(self) -> i32 {
        let burden = self.low_strength.map_or(0, |weights| {
            (weights.body - 200).max(0) * 15
                + i32::from(weights.head > 30) * 250
                + i32::from(weights.shield > 10) * 250
                + i32::from(weights.feet > 50) * 250
        });
        if !self.casts_spells {
            return -burden;
        }
        let over = (self.total - self.class_allowance) / 10;
        if over <= 0 {
            return -burden;
        }
        let mana = self.mana_adjustment / 100 + 1 - over;
        let mana_penalty = match mana {
            ..=99 => 3_200,
            100..=199 => 1_600,
            200..=299 => 800,
            300..=350 => 400,
            351.. => 0,
        };
        (-i64::from(burden) - i64::from(over) * mana_penalty) as i32
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EquipmentProtection {
    pub class: ScoringClass,
    pub speed: i32,
    pub armor: i32,
    pub worships_armor: bool,
    pub curses: EquipmentCurses,
    pub multiple_bonuses: i32,
    pub worn_needing_id: i32,
    pub unidentified_random_cloak: bool,
    pub armor_weight: ArmorWeight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EquipmentProtectionScore {
    pub armor: i32,
    pub curses: i32,
    pub bonuses: i32,
    pub identification: i32,
    pub weight: i32,
}

impl EquipmentProtectionScore {
    pub(crate) fn total(self) -> i32 {
        self.armor
            .wrapping_add(self.curses)
            .wrapping_add(self.bonuses)
            .wrapping_add(self.identification)
            .wrapping_add(self.weight)
    }
}

impl fmt::Display for EquipmentProtectionScore {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            concat!(
                "{{\"armor\":{},\"curses\":{},\"bonuses\":{},",
                "\"identification\":{},\"weight\":{},\"total\":{}}}",
            ),
            self.armor, self.curses, self.bonuses, self.identification, self.weight, self.total()
        )
    }
}

impl EquipmentProtection {
    pub(crate) fn score(self) -> EquipmentProtectionScore {
        let (rate, base) = match (self.worships_armor, self.armor) {
            (true, ..=14) => (2_500, 0),
            (true, 15..=74) => (2_000, 28_250),
            (true, 75..) => (1_500, 73_750),
            (false, ..=14) => (2_000, 0),
            (false, 15..=74) => (500, 28_350),
            (false, 75..) => (100, 73_750),
        };
        EquipmentProtectionScore {
            armor: self.armor.wrapping_mul(rate).wrapping_add(base),
            curses: self.curses.score(self.class, self.speed),
            bonuses: self.multiple_bonuses.wrapping_mul(3_000),
            identification: self.worn_needing_id.wrapping_mul(10_000)
                .wrapping_add(if self.unidentified_random_cloak { 999_999 } else { 0 }),
            weight: self.armor_weight.score(),
        }
    }
}

/// Score worn activations in donor lookup order. An earlier entry can mask
/// a later entry with the same engine ID, even when its weight is zero.
pub(crate) fn activation_power(
    ids: &ActivationIds,
    class: ScoringClass,
    level: i32,
    counts: &[i32],
) -> i32 {
    let weights = std::cell::OnceCell::new();
    counts.iter().enumerate().skip(1).filter(|(_, count)| **count != 0)
        .fold(0_i32, |score, (id, count)| {
            let weights = weights.get_or_init(|| activation_weights(ids, class, level));
            let weight = weights.iter().find(|(candidate, _)| *candidate == id as i32)
                .map_or(0, |(_, weight)| *weight);
            score.wrapping_add(weight.wrapping_mul(*count))
        })
}

fn activation_weights(a: &ActivationIds, class: ScoringClass, clevel: i32) -> [(i32, i32); 160] {
    use ScoringClass::*;
    let tele_other = if class == Mage { 500 } else { 500 + 500 };
    let rem_fear_pois = if class == Mage || class == Priest || class == Druid {
        500
    } else {
        500 + 200
    };
    let resist_all = (500 + 150) + if class != Mage { 25000 } else { 0 };
    let sleepii = 500
        + if class != Druid && class != Necromancer {
            200
        } else {
            0
        };
    let recharge = 500
        + if class != Mage && class != Rogue {
            100
        } else {
            0
        };
    let rage_bless_resist = (500 + 150) + if class != Mage { 25000 } else { 0 };
    let dispel_evil = 500 + (10 + clevel.wrapping_mul(5) / 2);

    [
        (a.illumination, 500),
        (a.mapping, 550),
        (a.clairvoyance, 600),
        (a.fire_bolt, 500 + (9 * (8 + 1) / 2)),
        (a.cold_bolt, 500 + (6 * (8 + 1) / 2)),
        (a.elec_bolt, 500 + (4 * (8 + 1) / 2)),
        (a.acid_bolt, 500 + (5 * (8 + 1) / 2)),
        (a.mana_bolt, 500 + (12 * (8 + 1) / 2)),
        (a.stinking_cloud, 500 + 24),
        (a.cold_ball50, 500 + 96),
        (a.cold_ball100, 500 + 200),
        (a.fire_ball72, 500 + 72),
        (a.cold_bolt2, 500 + (12 * (8 + 1) / 2)),
        (a.fire_ball, 500 + 144),
        (a.dispel_evil, dispel_evil),
        (a.confuse2, 0),
        (a.haste, 0),
        (a.haste1, 0),
        (a.haste2, 0),
        (a.detect_objects, 10),
        (a.probing, 0),
        (a.stone_to_mud, 0),
        (a.tele_other, tele_other),
        (a.drain_life1, 500 + 90),
        (a.drain_life2, 500 + 120),
        (a.berserker, 500),
        (a.cure_light, 0),
        (a.cure_serious, 0),
        (a.cure_critical, 0),
        (a.cure_full2, 0),
        (a.loskill, 500 + 200),
        (a.recall, 0),
        (a.arrow, 500 + 150),
        (a.rem_fear_pois, rem_fear_pois),
        (a.tele_phase, 500),
        (a.detect_all, 0),
        (a.cure_full, 0),
        (a.heal1, 0),
        (a.heal2, 0),
        (a.heal3, 0),
        (a.cure_nonorlybig, 0),
        (a.protevil, 0),
        (a.destroy_doors, 50),
        (a.banishment, 1000),
        (a.resist_all, resist_all),
        (a.sleepii, sleepii),
        (a.recharge, recharge),
        (a.tele_long, 300),
        (a.missile, 500 + (2 * (6 + 1) / 2)),
        (a.cure_temp, 500),
        (a.starlight2, 100 + (10 * (8 + 1)) / 2),
        (a.bizarre, 999999),
        (a.star_ball, 500 + 300),
        (a.rage_bless_resist, rage_bless_resist),
        (a.polymorph, 0),
        (a.starlight, 100 + (6 * (8 + 1)) / 2),
        (a.light, 0),
        (a.firebrand, 500),
        (a.restore_life, 0),
        (a.restore_exp, 0),
        (a.restore_st_lev, 0),
        (a.enlightenment, 500),
        (a.hero, 500),
        (a.shero, 500),
        (a.cure_paranoia, 100),
        (a.cure_mind, 1000),
        (a.cure_body, 1000),
        (a.mon_slow, 500),
        (a.mon_confuse, 500),
        (a.sleep_all, 500),
        (a.mon_scare, 500),
        (a.light_line, 50),
        (a.disable_traps, 50),
        (a.drain_life3, 500 + 150),
        (a.drain_life4, 500 + 250),
        (a.elec_ball, 500 + 64),
        (a.elec_ball2, 500 + 250),
        (a.acid_bolt2, 500 + (10 * (8 + 1) / 2)),
        (a.acid_bolt3, 500 + (12 * (8 + 1) / 2)),
        (a.acid_ball, 500 + 120),
        (a.cold_ball160, 500 + 160),
        (a.cold_ball2, 500 + 200),
        (a.fire_ball2, 500 + 120),
        (a.fire_ball200, 500 + 200),
        (a.fire_bolt2, 500 + (12 * (8 + 1) / 2)),
        (a.fire_bolt3, 500 + (16 * (8 + 1) / 2)),
        (a.dispel_evil60, 500 + 60),
        (a.dispel_undead, 500 + 60),
        (a.dispel_all, 500 + 60 * 2),
        (a.deep_descent, 0),
        (a.earthquakes, 500),
        (a.destruction2, 500),
        (a.losslow, 50),
        (a.lossleep, 100),
        (a.losconf, 100),
        (a.satisfy, 50),
        (a.blessing, 50),
        (a.blessing2, 50),
        (a.blessing3, 50),
        (a.glyph, 0),
        (a.tele_level, 5000),
        (a.confusing, 0),
        (a.enchant_tohit, 0),
        (a.enchant_todam, 0),
        (a.enchant_weapon, 0),
        (a.enchant_armor, 0),
        (a.enchant_armor2, 0),
        (a.remove_curse, 9000),
        (a.remove_curse2, 10000),
        (a.detect_treasure, 0),
        (a.detect_invis, 50),
        (a.detect_evil, 50),
        (a.restore_mana, 5000),
        (a.brawn, 0),
        (a.intellect, 0),
        (a.contemplation, 0),
        (a.toughness, 0),
        (a.nimbleness, 0),
        (a.restore_str, 50),
        (a.restore_int, 50),
        (a.restore_wis, 50),
        (a.restore_dex, 50),
        (a.restore_con, 50),
        (a.restore_all, 150),
        (a.tmd_free_act, 0),
        (a.tmd_infra, 0),
        (a.tmd_sinvis, 50),
        (a.tmd_esp, 50),
        (a.resist_acid, 100),
        (a.resist_elec, 100),
        (a.resist_fire, 100),
        (a.resist_cold, 100),
        (a.resist_pois, 150),
        (a.cure_confusion, 50),
        (a.wonder, 300),
        (a.wand_breath, 0),
        (a.staff_magi, 0),
        (a.staff_holy, 1000),
        (a.drink_breath, 0),
        (a.food_waybread, 50),
        (a.shroom_emergency, 0),
        (a.shroom_terror, 0),
        (a.shroom_stone, 50),
        (a.shroom_debility, 0),
        (a.shroom_sprinting, 0),
        (a.shroom_purging, 50),
        (a.ring_acid, 10000),
        (a.ring_flames, 25000),
        (a.ring_ice, 15000),
        (a.ring_lightning, 10000),
        (a.dragon_blue, 1100),
        (a.dragon_green, 2750),
        (a.dragon_red, 1100),
        (a.dragon_multihued, 3250),
        (a.dragon_gold, 5150),
        (a.dragon_chaos, 5150),
        (a.dragon_law, 5150),
        (a.dragon_balance, 5150),
        (a.dragon_shining, 5150),
        (a.dragon_power, 5150),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_chain_first_match() {
        let mut ids = ActivationIds::default();
        let mut counts = [0; 9];
        counts[0] = 100;
        counts[5] = 1;
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 1, &counts), 0);
        ids.mapping = 5;
        ids.dragon_power = 5;
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 1, &counts), 550);
        ids.mapping = 0;
        ids.haste = 5;
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 1, &counts), 0);
        ids.haste = 0;
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 1, &counts), 5150);
        counts[5] = 0;
        counts[7] = 1;
        ids.tele_other = 7;
        assert_eq!(activation_power(&ids, ScoringClass::Mage, 1, &counts), 500);
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 1, &counts), 1000);
        counts[7] = 0;
        counts[8] = 2;
        ids.dispel_evil = 8;
        assert_eq!(activation_power(&ids, ScoringClass::Warrior, 21, &counts), 2 * (500 + 10 + 52));
    }

    #[test]
    fn armor_weight_scoring_uses_post_penalty_mana_and_strict_weight_thresholds() {
        let weights = LowStrengthArmorWeights { body: 201, head: 30, shield: 11, feet: 50 };
        let input = ArmorWeight {
            low_strength: Some(weights), total: 110, class_allowance: 100,
            casts_spells: true, mana_adjustment: 10_000,
        };
        assert_eq!(input.score(), -1_865);
        assert_eq!(ArmorWeight { mana_adjustment: 9_999, ..input }.score(), -3_465);
        assert_eq!(ArmorWeight { mana_adjustment: 35_100, ..input }.score(), -265);
        assert_eq!(ArmorWeight { total: 109, ..input }.score(), -265);
    }
}
