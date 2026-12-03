//! Danger inferred from an unseen monster's spell reaction.

use crate::headers::list_mon_spells_h::*;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reaction {
    MarkLevelUnsafe,
    MysteryAttack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub score: i32,
    pub reaction: Option<Reaction>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Player {
    pub old_hp: i32,
    pub hp: i32,
    pub mana: i32,
    pub max_mana: i32,
    pub level: i32,
    pub depth: i32,
    pub immune_acid: bool,
    pub immune_electricity: bool,
    pub immune_fire: bool,
    pub immune_cold: bool,
    pub immune_poison: bool,
    pub resist_poison: bool,
    pub temporary_poison: bool,
    pub resist_nether: bool,
    pub hold_life: bool,
    pub resist_light: bool,
    pub resist_dark: bool,
    pub resist_blind: bool,
    pub resist_sound: bool,
    pub resist_chaos: bool,
    pub resist_confusion: bool,
    pub resist_disenchantment: bool,
    pub resist_nexus: bool,
    pub resist_shards: bool,
    pub stunned: bool,
    pub heavily_stunned: bool,
}

impl Player {
    pub(crate) fn fear(self, spell: u32) -> Report {
        let hit = if self.old_hp > self.hp {
            (self.old_hp - self.hp) * 2
        } else {
            0
        };
        let mut reaction = None;
        let score = match spell {
            RSF_SHRIEK => {
                reaction = (self.level <= 5).then_some(Reaction::MarkLevelUnsafe);
                10
            }
            RSF_WHIP => 100,
            RSF_SPIT | RSF_WEAVE | RSF_HEAL_KIN | RSF_BLINK | RSF_DARKNESS => 0,
            RSF_SHOT | RSF_ARROW | RSF_BOLT | RSF_BA_MANA | RSF_BO_MANA | RSF_MISSILE => hit,
            RSF_BR_ACID | RSF_BA_ACID | RSF_BO_ACID => if self.immune_acid { 0 } else { hit + 40 },
            RSF_BR_ELEC | RSF_BA_ELEC | RSF_BO_ELEC => if self.immune_electricity { 0 } else { hit + 20 },
            RSF_BR_FIRE | RSF_BA_FIRE | RSF_BO_FIRE => if self.immune_fire { 0 } else { hit + 40 },
            RSF_BR_COLD | RSF_BA_COLD | RSF_BO_COLD => if self.immune_cold { 0 } else { hit + 20 },
            RSF_BR_POIS => hit + 20 * i32::from(!(self.resist_poison || self.temporary_poison)),
            RSF_BA_POIS => hit + 20 * i32::from(!self.resist_poison),
            RSF_BO_POIS => if self.immune_poison { 0 } else { hit + 20 },
            RSF_BR_NETH => {
                let drain = if self.resist_nether {
                    0
                } else {
                    50 + 150 * i32::from(!self.hold_life && self.level < 50)
                };
                hit + 100 + drain
            }
            RSF_BA_NETH => hit + 100 + 300 * i32::from(!self.resist_nether),
            RSF_BO_NETH => hit + 100 + 200 * i32::from(!self.resist_nether),
            RSF_BR_LIGHT | RSF_BA_LIGHT => hit + 20 * i32::from(!(self.resist_light || self.resist_blind)),
            RSF_BR_DARK | RSF_BA_DARK => hit + 20 * i32::from(!(self.resist_dark || self.resist_blind)),
            RSF_BR_SOUN | RSF_BR_PLAS | RSF_BR_WALL => hit + 50 * i32::from(!self.resist_sound),
            RSF_BR_CHAO => {
                if self.resist_chaos {
                    hit
                } else {
                    let secondary = i32::from(!self.resist_nether)
                        + i32::from(!self.hold_life)
                        + i32::from(!self.resist_confusion);
                    hit + 200 + 50 * secondary + 100 * i32::from(self.level != 50)
                }
            }
            RSF_BR_DISE => hit + 500 * i32::from(!self.resist_disenchantment),
            RSF_BR_NEXU => hit + 100 * i32::from(!self.resist_nexus),
            RSF_BR_TIME => hit + 200,
            RSF_BR_INER | RSF_BA_WATE | RSF_BA_HOLY | RSF_BE_NETH => hit + 50,
            RSF_BR_GRAV => hit + 50 + 50 * i32::from(!self.resist_sound),
            RSF_BR_SHAR => hit + 50 * i32::from(!self.resist_shards),
            RSF_BA_SHAR => hit + 20 * i32::from(!self.resist_shards),
            RSF_BR_MANA | RSF_S_UNIQUE | RSF_TRAPS => 50,
            RSF_BOULDER => hit + 40,
            RSF_STORM => {
                if self.resist_sound {
                    hit
                } else {
                    hit + 50 * i32::from(self.stunned)
                        + 100 * i32::from(self.heavily_stunned)
                        + 100 * i32::from(!self.resist_confusion)
                }
            }
            RSF_DRAIN_MANA => 10 * i32::from(self.max_mana != 0),
            RSF_MIND_BLAST => 20,
            RSF_BRAIN_SMASH | RSF_WOUND => 12 * 15 + 100,
            RSF_BO_WATE | RSF_BO_PLAS | RSF_BO_ICE | RSF_BE_ELEC => hit + 20,
            RSF_SCARE | RSF_BLIND | RSF_CONF | RSF_HEAL | RSF_TPORT | RSF_TELE_AWAY => 10,
            RSF_SLOW => 5,
            RSF_HOLD | RSF_TELE_TO | RSF_TELE_SELF_TO => 20,
            RSF_HASTE => 10 + self.depth,
            RSF_TELE_LEVEL => 25,
            RSF_FORGET => if self.mana > 10 { 500 } else { 30 },
            RSF_SHAPECHANGE => 200,
            RSF_S_KIN | RSF_S_MONSTER => 55,
            RSF_S_HI_DEMON | RSF_S_HI_UNDEAD | RSF_S_HI_DRAGON | RSF_S_WRAITH => 95,
            RSF_S_MONSTERS => 30,
            RSF_S_ANIMAL => 15,
            RSF_S_SPIDER => 25,
            RSF_S_HOUND => 45,
            RSF_S_HYDRA => 70,
            RSF_S_AINU | RSF_S_DEMON | RSF_S_UNDEAD | RSF_S_DRAGON => 80,
            _ => {
                reaction = Some(Reaction::MysteryAttack);
                1000
            }
        };
        Report { score: score + self.depth * 2, reaction }
    }
}
