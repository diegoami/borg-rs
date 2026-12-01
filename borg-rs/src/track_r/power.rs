//! Equipment power from the traits of the current or trial equipment.

use std::fmt;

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
    pub brand_acid: bool,
    pub brand_electricity: bool,
    pub brand_fire: bool,
    pub brand_cold: bool,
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
            (modifiers.brand_acid, 4),
            (modifiers.brand_electricity, 5),
            (modifiers.brand_fire, 3),
            (modifiers.brand_cold, 3),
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
