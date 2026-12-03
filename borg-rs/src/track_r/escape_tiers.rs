//! Eligibility for the donor's ordered escape tiers.

use super::escape::EscapeThreshold;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Tier {
    ImminentDeath,
    StayWithUnique,
    Teleport,
    StunOrFear,
    Compromised,
    NewCharacter,
    LowMana,
    Twitching,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Threat {
    pub danger: i32,
    pub avoidance: i32,
    pub risky_boost: i32,
    pub heavy_stun: bool,
    pub unique: i32,
    pub depth: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub level: i32,
    pub max_level: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub mage: bool,
    pub priest: bool,
    pub necromancer: bool,
    pub warrior: bool,
    pub afraid: bool,
    pub missiles: i32,
    pub twitch: i32,
}

impl Threat {
    pub(crate) fn eligible(self, tier: Tier) -> bool {
        let threshold = |tenths| {
            EscapeThreshold {
                avoidance: self.avoidance,
                tenths,
                risky_boost: self.risky_boost,
            }
            .danger()
        };
        let above = |tenths| self.danger > threshold(tenths);
        let ordinary_unique = (1..=8).contains(&self.unique);
        match tier {
            Tier::ImminentDeath => {
                self.heavy_stun
                    || above(45)
                    || (above(40) && self.unique >= 10 && self.depth == 100 && self.hp < 600)
                    || (above(30) && self.unique >= 10 && self.depth == 99 && self.hp < 600)
                    || (above(25) && ordinary_unique && self.depth >= 95 && self.hp < 550)
                    || (above(17) && ordinary_unique && self.depth < 95)
                    || (above(15) && self.unique == 0)
            }
            Tier::StayWithUnique => {
                self.danger < threshold(25) && (1..=3).contains(&self.unique) && self.depth >= 97
            }
            Tier::Teleport => {
                self.heavy_stun
                    || (above(3) && self.mage && self.mana <= 20 && self.max_level >= 45)
                    || (above(13) && ordinary_unique && self.depth != 99)
                    || (above(11) && self.unique == 0)
            }
            Tier::StunOrFear => {
                self.heavy_stun
                    || (above(13) && (2..=8).contains(&self.unique))
                    || (above(10)
                        && (self.unique == 0
                            || (self.afraid && self.missiles <= 0 && self.warrior)))
            }
            Tier::Compromised => {
                let weakened = self.level < 35 || self.hp <= self.max_hp / 3;
                (above(8) && weakened)
                    || (above(9) && ordinary_unique && weakened)
                    || (above(6) && self.level <= 35)
            }
            Tier::NewCharacter => self.level < 10 && (above(5) || (above(7) && ordinary_unique)),
            Tier::LowMana => {
                (self.mage || self.priest || self.necromancer)
                    && (above(6) || (above(8) && ordinary_unique))
                    && self.mana <= self.max_mana / 10
                    && self.max_mana >= 100
            }
            Tier::Twitching => self.twitch > 50,
        }
    }
}
