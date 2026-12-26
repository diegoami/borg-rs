//! Pure assessments over values captured by the native danger code.

use crate::headers::list_terrain_h::{
    FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_RUBBLE,
};

#[derive(Clone, Copy)]
pub(crate) enum Terrain {
    Granite,
    Vein,
    Rubble,
    Other,
}

impl From<u8> for Terrain {
    fn from(feature: u8) -> Self {
        match u32::from(feature) {
            FEAT_GRANITE => Self::Granite,
            FEAT_MAGMA | FEAT_MAGMA_K | FEAT_QUARTZ | FEAT_QUARTZ_K => Self::Vein,
            FEAT_RUBBLE => Self::Rubble,
            _ => Self::Other,
        }
    }
}

pub(crate) fn wall_like(terrain: Terrain) -> bool {
    matches!(terrain, Terrain::Granite | Terrain::Vein | Terrain::Rubble)
}

#[derive(Clone, Copy)]
pub(crate) struct MonsterDanger {
    pub(crate) physical: i32,
    pub(crate) ranged: i32,
    pub(crate) energy: i32,
    // None means the caller requests full damage. It does not read the
    // spell frequencies in that case.
    pub(crate) spell_frequency: Option<i32>,
}

impl MonsterDanger {
    pub(crate) fn score(self) -> i32 {
        let mut ranged = match self.spell_frequency {
            Some(..=10) => self.ranged * 4 / 10,
            Some(11..=25) => self.ranged * 6 / 10,
            Some(26..=50) => self.ranged * 8 / 10,
            _ => self.ranged,
        };
        if ranged != 0 {
            ranged = ranged * self.energy / 10;
        }
        GridDanger(self.physical.max(ranged)).score()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GridDanger(pub(crate) i32);

impl GridDanger {
    pub(crate) fn score(self) -> i32 {
        self.0.min(2000)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum EvilProtection {
    Inactive,
    NonEvil,
    AgainstEvil {
        player_level: i32,
        monster_level: i32,
    },
}

impl EvilProtection {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Inactive | Self::NonEvil => false,
            Self::AgainstEvil {
                player_level,
                monster_level,
            } => monster_level <= player_level,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SleepLimit {
    Physical(i32),
    Ranged(i32),
}

#[derive(Clone, Copy)]
pub(crate) enum SleepDanger {
    Inactive,
    Resistant,
    Unique,
    Eligible { monster_level: i32, limit: SleepLimit },
}

impl SleepDanger {
    pub(crate) fn applies(self) -> bool {
        let Self::Eligible { monster_level, limit } = self else {
            return false;
        };
        let maximum = match limit {
            SleepLimit::Physical(level) => level - 15,
            SleepLimit::Ranged(level) if level < 15 => level,
            SleepLimit::Ranged(level) => ((level - 10) / 4) * 3 + 10,
        };
        monster_level <= maximum
    }
}

#[derive(Clone, Copy)]
pub(crate) enum CrushDanger {
    Inactive,
    Active {
        power: i32,
        injury: i32,
        player_level: i32,
        visible_floor: Option<bool>,
    },
}

pub(crate) fn crush_hp(power: i32, injury: i32) -> i32 {
    if super::PATCHED_V19 { power } else { power * (100 - injury) / 100 }
}

impl CrushDanger {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Inactive => false,
            Self::Active { power, injury, player_level, visible_floor } => {
                crush_hp(power, injury) < player_level * 4
                    && visible_floor == Some(true)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SleepingDanger {
    pub(crate) score: i32,
    pub(crate) sleeping: Option<SleepingMonster>,
}

#[derive(Clone, Copy)]
pub(crate) struct SleepingMonster {
    pub(crate) alertness_percent: i32,
    pub(crate) halve_danger: bool,
}

impl SleepingDanger {
    pub(crate) fn adjusted(self) -> i32 {
        match self.sleeping {
            None => self.score,
            Some(monster) => {
                let score = if monster.halve_danger { self.score / 2 } else { self.score };
                score + score * monster.alertness_percent / 100
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ConditionDanger {
    pub(crate) score: i32,
    pub(crate) confused: bool,
    pub(crate) stunned: bool,
}

impl ConditionDanger {
    pub(crate) fn adjusted(self) -> i32 {
        let score = if self.confused { self.score / 2 } else { self.score };
        if self.stunned { score * 10 / 13 } else { score }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FearWeight {
    pub(crate) fear: u16,
    pub(crate) turns: i32,
}

impl FearWeight {
    pub(crate) fn score(self) -> i32 {
        i32::from(self.fear) * self.turns
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RegionalFear {
    pub(crate) score: i32,
    pub(crate) depth: i32,
}

impl RegionalFear {
    pub(crate) fn limited(self) -> i32 {
        if self.depth == 100 { self.score.min(300) } else { self.score }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum MeleePack {
    PlayerBelowFifteen,
    PlayerBelowTwenty,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ThreatPressure {
    Physical {
        score: i32,
        stalled: bool,
        cannot_blow: bool,
        immobile_outside_melee: bool,
        multiplies: bool,
        pack: Option<MeleePack>,
    },
    Ranged {
        score: i32,
        stalled: bool,
        multiplies: bool,
        pack: bool,
    },
}

impl ThreatPressure {
    pub(crate) fn adjusted(self) -> i32 {
        let boost = |score, tenths| score + score * tenths / 10;
        match self {
            Self::Physical { score, stalled, cannot_blow, immobile_outside_melee, multiplies, pack } => {
                if cannot_blow || immobile_outside_melee {
                    return 0;
                }
                let score = if stalled { score / 5 } else { score };
                let score = if multiplies { boost(score, 15) } else { score };
                match pack {
                    Some(MeleePack::PlayerBelowFifteen) => boost(score, 18),
                    Some(MeleePack::PlayerBelowTwenty) => boost(score, 13),
                    None => score,
                }
            }
            Self::Ranged { score, stalled, multiplies, pack } => {
                let score = if stalled { score / 5 } else { score };
                let score = if multiplies { boost(score, 12) } else { score };
                if pack { boost(score, 12) } else { score }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreatSpeed {
    pub(crate) player: i32,
    pub(crate) monster: i32,
    pub(crate) fast_near_unique: Option<bool>,
    pub(crate) hasted: bool,
    pub(crate) slow_monster: bool,
    pub(crate) low_max_hp_in_dungeon: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EffectiveSpeed {
    pub(crate) player: i32,
    pub(crate) monster: i32,
}

impl ThreatSpeed {
    pub(crate) fn effective(self) -> EffectiveSpeed {
        let player = match self.fast_near_unique {
            Some(true) => 120,
            Some(false) => 125,
            None => self.player,
        };
        EffectiveSpeed {
            player: player + 10 * i32::from(self.hasted),
            monster: self.monster - 10 * i32::from(self.slow_monster)
                + 3 * i32::from(self.low_max_hp_in_dungeon),
        }
    }
}

impl std::fmt::Display for EffectiveSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{{\"player\":{},\"monster\":{}}}", self.player, self.monster)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PlayerCadence(pub(crate) u8);

impl PlayerCadence {
    pub(crate) fn turns(self) -> i32 {
        let energy = i32::from(self.0);
        (99 + energy) / energy
    }
}

#[derive(Clone, Copy)]
pub(crate) struct MonsterMoves {
    pub(crate) horizon: i32,
    pub(crate) player_turns: i32,
    pub(crate) monster_energy: u8,
    pub(crate) full_damage: bool,
}

impl MonsterMoves {
    pub(crate) fn energy(self) -> i32 {
        let moves = self.horizon * (self.player_turns * i32::from(self.monster_energy) / 10);
        let moves = if self.full_damage { ((moves + 9) / 10) * 10 } else { moves };
        moves.max(10)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BlowDamage {
    pub(crate) score: i32,
    pub(crate) damage_reduction: i32,
}

impl BlowDamage {
    pub(crate) fn reduced(self) -> i32 {
        (self.score - self.damage_reduction).max(0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HitRule {
    Vanilla { unique_nearby: bool },
    Patched,
}

#[derive(Clone, Copy)]
pub(crate) struct BlowHit {
    pub(crate) armor: i16,
    pub(crate) level: i32,
    pub(crate) power: i32,
    pub(crate) rule: HitRule,
}

impl BlowHit {
    pub(crate) fn chance(self) -> i32 {
        let attack = self.level + self.power;
        let armor_score = i32::from(self.armor) * 300 / 4;
        match self.rule {
            HitRule::Vanilla { unique_nearby } if unique_nearby || attack > 0 => {
                (150 - (armor_score + attack * 3)).max(5)
            }
            HitRule::Patched if attack > 0 => (150 - armor_score / (attack * 3)).clamp(5, 100),
            _ => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlowElement {
    Acid,
    Electricity,
    Fire,
    Cold,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ElementalDefense {
    pub(crate) resistant: bool,
    pub(crate) temporary_resistance: bool,
    pub(crate) vulnerable: bool,
}

impl ElementalDefense {
    fn mitigate(self, damage: i32, temporary_overrides_vulnerability: bool) -> i32 {
        let damage = if self.resistant { (damage + 2) / 3 } else { damage };
        match (self.temporary_resistance, self.vulnerable) {
            (true, false) => (damage + 2) / 3,
            (true, true) if temporary_overrides_vulnerability => (damage + 2) / 3,
            (false, true) => damage * 4 / 3,
            _ => damage,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ElementalBlow {
    pub(crate) element: BlowElement,
    pub(crate) damage: i32,
    pub(crate) defense: ElementalDefense,
    pub(crate) protected_from_evil: bool,
}

impl ElementalBlow {
    pub(crate) fn score(self) -> i32 {
        let damage = self.defense.mitigate(self.damage, self.element == BlowElement::Cold);
        let damage = match self.element {
            BlowElement::Acid => damage + 200,
            BlowElement::Electricity | BlowElement::Fire | BlowElement::Cold => damage * 2,
        };
        if self.protected_from_evil { damage / 2 } else { damage }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlowStatus {
    Resisted,
    Poison,
    Disenchantment,
    DrainCharges,
    Blind { mage: bool },
    Confuse { mage: bool },
    Terrify,
    Paralyze,
    Hallucinate,
}

#[derive(Clone, Copy)]
pub(crate) struct StatusBlow {
    pub(crate) status: BlowStatus,
    pub(crate) damage: i32,
    pub(crate) protected_from_evil: bool,
}

impl StatusBlow {
    pub(crate) fn score(self) -> i32 {
        let damage = self.damage;
        let score = match self.status {
            BlowStatus::Resisted => return damage,
            BlowStatus::Poison => damage + 10,
            BlowStatus::Disenchantment => damage + 500,
            BlowStatus::DrainCharges => damage + 20,
            BlowStatus::Blind { mage } => damage + 10 + 75 * i32::from(mage),
            BlowStatus::Confuse { mage } => damage + 200 + 200 * i32::from(mage),
            BlowStatus::Terrify => damage * 2,
            BlowStatus::Paralyze => damage + 200,
            BlowStatus::Hallucinate => damage + 250,
        };
        if self.protected_from_evil { score / 2 } else { score }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StatLoss {
    Prevented,
    Ordinary,
    LowPhysicalStat,
    CastingStat,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExperienceLoss {
    Exp10,
    Exp20,
    Exp40,
    Exp80,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BlowLoss {
    Gold { low_level: bool, exposed: bool },
    Item { exposed: bool },
    Food { exposed: bool },
    Light { exposed: bool },
    Stat(StatLoss),
    Experience { severity: ExperienceLoss, exposed: bool },
}

#[derive(Clone, Copy)]
pub(crate) struct LossBlow {
    pub(crate) loss: BlowLoss,
    pub(crate) damage: i32,
    pub(crate) protected_from_evil: bool,
}

impl LossBlow {
    pub(crate) fn score(self) -> i32 {
        let damage = self.damage;
        let score = match self.loss {
            BlowLoss::Gold { low_level, exposed } => {
                let score = damage + 50 * i32::from(low_level);
                if !exposed {
                    return score;
                }
                score + 5
            }
            BlowLoss::Item { exposed } | BlowLoss::Food { exposed } | BlowLoss::Light { exposed } => {
                if !exposed {
                    return damage;
                }
                damage + 5
            }
            BlowLoss::Stat(status) => damage + match status {
                StatLoss::Prevented => return damage,
                StatLoss::Ordinary => 150,
                StatLoss::LowPhysicalStat => 250,
                StatLoss::CastingStat => 200,
            },
            BlowLoss::Experience { severity, exposed } => {
                if !exposed {
                    return damage;
                }
                damage + match severity {
                    ExperienceLoss::Exp10 => 100,
                    ExperienceLoss::Exp20 => 150,
                    ExperienceLoss::Exp40 => 200,
                    ExperienceLoss::Exp80 => 250,
                }
            }
        };
        if self.protected_from_evil { score / 2 } else { score }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BlowArmor {
    pub(crate) armor: i16,
    pub(crate) shielded: bool,
}

impl BlowArmor {
    pub(crate) fn effective(self) -> i16 {
        self.armor.wrapping_add(50 * i16::from(self.shielded))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ImpactKind {
    Hurt,
    Shatter { armor: i16 },
    LoseAllStats,
}

#[derive(Clone, Copy)]
pub(crate) struct ImpactBlow {
    pub(crate) kind: ImpactKind,
    pub(crate) dice: i32,
    pub(crate) sides: i32,
    pub(crate) protected_from_evil: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DamageThreat {
    pub(crate) damage: i32,
    pub(crate) extra_fear: i32,
}

impl std::fmt::Display for DamageThreat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{{\"damage\":{},\"extra_fear\":{}}}", self.damage, self.extra_fear)
    }
}

impl ImpactBlow {
    pub(crate) fn score(self) -> DamageThreat {
        let base = self.dice * self.sides;
        let (damage, extra_fear) = match self.kind {
            ImpactKind::Hurt => {
                let kicks = self.sides < 3 && self.dice > 5;
                (base, 400 * i32::from(kicks))
            }
            ImpactKind::Shatter { armor } => (base - base * i32::from(armor.min(150)) / 250 + 150, 0),
            ImpactKind::LoseAllStats => return DamageThreat { damage: base, extra_fear: 0 },
        };
        let damage = if self.protected_from_evil { damage / 2 } else { damage };
        DamageThreat { damage, extra_fear }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SpellElement {
    Element(BlowElement),
    Poison,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ElementalDelivery {
    Breath(i32),
    Ball(i32),
    Bolt(i32),
}

#[derive(Clone, Copy)]
pub(crate) struct ElementalSpell {
    pub(crate) element: SpellElement,
    pub(crate) delivery: ElementalDelivery,
    pub(crate) defense: Option<ElementalDefense>,
}

impl ElementalSpell {
    pub(crate) fn score(self) -> DamageThreat {
        use BlowElement::{Acid, Cold, Electricity, Fire};
        use ElementalDelivery::{Ball, Bolt, Breath};
        use SpellElement::{Element, Poison};

        let Some(defense) = self.defense else {
            return DamageThreat { damage: 0, extra_fear: 0 };
        };
        let damage = match (self.delivery, self.element) {
            (Breath(hp), Poison) => (hp / 3).min(800),
            (Breath(hp), Element(_)) => (hp / 3).min(1600),
            (Ball(power), Element(Acid)) => power * 3 + 15,
            (Ball(power), Element(Electricity)) => power * 3 / 2 + 8,
            (Ball(power), Element(Fire)) => power * 7 / 2 + 10,
            (Ball(power), Element(Cold)) => power * 3 / 2 + 10,
            (Ball(power), Poison) => (power / 2 + 3) * 4,
            (Bolt(power), element) => {
                let dice = match element {
                    Element(Acid) => 7,
                    Element(Electricity) => 4,
                    Element(Cold) => 6,
                    Element(Fire) | Poison => 9,
                };
                dice * 8 + power / 3
            }
        };
        let extra_fear = match self.element {
            Element(Acid | Fire) => 40,
            Element(Electricity | Cold) => 20,
            Poison if defense.resistant || defense.temporary_resistance || matches!(self.delivery, Bolt(_)) => 0,
            Poison => 20,
        };
        DamageThreat { damage: defense.mitigate(damage, false), extra_fear }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SummonKind {
    Kin,
    GreaterDemon,
    Monster,
    Monsters,
    Beast,
    Hydra,
    Ainu,
    DemonUndeadDragon,
    GreaterUndead,
    GreaterDragon,
    Unique,
}

#[derive(Clone, Copy)]
pub(crate) struct SummonThreat {
    pub(crate) kind: SummonKind,
    pub(crate) power: i32,
    pub(crate) safe_spots: i32,
    pub(crate) protected_from_evil: bool,
    pub(crate) warded: bool,
    pub(crate) near_unique: bool,
    pub(crate) unique_summoner: bool,
}

impl SummonThreat {
    pub(crate) fn fear(self) -> i32 {
        use SummonKind::*;
        let [protected, sheltered, exposed] = match self.kind {
            Kin | Ainu | DemonUndeadDragon => [1, 3, 7],
            GreaterDemon | GreaterUndead => [1, 6, 12],
            GreaterDragon => [0, 6, 12],
            Monster | Beast => [0, 0, 5],
            Monsters => [0, 0, 7],
            Hydra => [1, 2, 5],
            Unique => [1, 3, 6],
        };
        let multiplier = if self.protected_from_evil || (self.kind == Ainu && self.near_unique) {
            protected
        } else if self.warded || (self.near_unique && self.kind != Unique) {
            sheltered
        } else {
            exposed
        };
        // A warded summon can skip division entirely.
        let fear = if multiplier == 0 { 0 } else { self.power * multiplier / self.safe_spots };
        if self.unique_summoner && self.kind != Monster { fear * 75 / 100 } else { fear }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SpellEffectThreat {
    pub(crate) damage: i32,
    pub(crate) fear: i32,
    pub(crate) max_depth: i32,
}

impl SpellEffectThreat {
    pub(crate) fn score(self) -> i32 {
        self.damage + if self.max_depth < 75 { self.fear } else { 0 }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SpellMean {
    pub(crate) total: i32,
    pub(crate) damage_reduction: i32,
    pub(crate) sheltered: bool,
    pub(crate) count: i32,
}

impl SpellMean {
    pub(crate) fn score(self) -> i32 {
        let total = (self.total - self.damage_reduction).max(0);
        let total = if self.sheltered { total * 7 / 10 } else { total };
        total / self.count
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpellPeak {
    pub(crate) damage: i32,
    pub(crate) current_hp: Option<i32>,
}

#[derive(Clone, Copy)]
pub(crate) struct SpellScore {
    pub(crate) mean: i32,
    pub(crate) peak: Option<SpellPeak>,
}

impl SpellScore {
    pub(crate) fn score(self) -> i32 {
        let Some(peak) = self.peak else {
            return self.mean;
        };
        if peak.damage >= self.mean * 15 / 10
            || peak.current_hp.is_some_and(|hp| peak.damage > hp * 8 / 10)
        {
            peak.damage
        } else {
            self.mean
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Projectile {
    Shot,
    Arrow,
    Bolt,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UtilitySpell {
    Prevented,
    Shriek,
    Whip(i32),
    Spit(i32),
    Projectile { kind: Projectile, power: i32 },
    MagicMissile(i32),
    Scare,
    Blind,
    Confuse,
    Slow,
    Hold,
    Haste,
    Heal,
    Teleport,
    TeleportTo,
    TeleportAway,
    TeleportLevel,
    Darkness,
    Traps,
    Forget { mana: i32 },
    Shapechange,
}

impl UtilitySpell {
    pub(crate) fn score(self) -> DamageThreat {
        let damage = match self {
            Self::Whip(distance) => 100 * i32::from(distance < 3),
            Self::Spit(distance) => 100 * i32::from(distance < 4),
            Self::Projectile { kind, power } => {
                let multiplier = match kind {
                    Projectile::Shot => 5,
                    Projectile::Arrow => 6,
                    Projectile::Bolt => 7,
                };
                (power / 8 + 1) * multiplier
            }
            Self::MagicMissile(power) => 12 + power / 3,
            _ => 0,
        };
        let extra_fear = match self {
            Self::Shriek | Self::Slow | Self::Darkness => 5,
            Self::Scare | Self::Blind | Self::Confuse | Self::Haste | Self::Heal
            | Self::Teleport | Self::TeleportAway => 10,
            Self::TeleportTo => 20,
            Self::TeleportLevel | Self::Traps => 50,
            Self::Hold => 150,
            Self::Shapechange => 200,
            Self::Forget { mana } if mana < 15 => 500,
            Self::Forget { .. } => 30,
            _ => 0,
        };
        DamageThreat { damage, extra_fear }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StunExposure {
    pub(crate) stunned: bool,
    pub(crate) heavily_stunned: bool,
}

impl StunExposure {
    pub(crate) fn penalty(self, stunned: i32, heavy: i32) -> i32 {
        stunned * i32::from(self.stunned) + heavy * i32::from(self.heavily_stunned)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LightEffectDefense {
    Resistant,
    BlindnessResisted,
    Mage,
    Ordinary,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SpecialBreath {
    Nether { resistant: bool },
    LightOrDark(LightEffectDefense),
    Sound { resistant: bool, stun: Option<StunExposure> },
    Chaos { resistant: bool },
    Disenchantment { resistant: bool },
    Nexus { resistant: bool },
    Time,
    Inertia,
    Gravity(Option<StunExposure>),
    Shards { resistant: bool },
    Plasma(Option<StunExposure>),
    Force(Option<StunExposure>),
    Mana,
}

#[derive(Clone, Copy)]
pub(crate) struct BreathThreat {
    pub(crate) kind: SpecialBreath,
    pub(crate) hp: i32,
}

impl BreathThreat {
    pub(crate) fn score(self) -> DamageThreat {
        use LightEffectDefense::*;
        use SpecialBreath::*;

        let (divisor, cap) = match self.kind {
            Nether { .. } | Chaos { .. } => (6, 600),
            LightOrDark(_) | Sound { .. } | Disenchantment { .. } | Shards { .. } => (6, 500),
            Nexus { .. } => (6, 400),
            Inertia | Force(_) => (6, 200),
            Plasma(_) => (6, 150),
            Time => (3, 150),
            Gravity(_) => (3, 200),
            Mana => (3, 1600),
        };
        let base = (self.hp / divisor).min(cap);
        let (damage, extra_fear) = match self.kind {
            Nether { resistant: true } | Shards { resistant: true } => (base * 6 / 9, 0),
            Nether { resistant: false } => (base, 125),
            Shards { resistant: false } => (base, 50),
            LightOrDark(Resistant) => (base * 2 / 3, 0),
            LightOrDark(BlindnessResisted) => (base, 0),
            LightOrDark(Mage) => (base, 40),
            LightOrDark(Ordinary) => (base, 20),
            Sound { resistant: true, .. } => (base * 5 / 9, 0),
            Sound { stun: Some(stun), .. } => (base + stun.penalty(500, 1000), 50),
            Sound { stun: None, .. } => (base, 0),
            Chaos { resistant: true } => (base * 6 / 9, 100),
            Chaos { resistant: false } => (base, 300),
            Disenchantment { resistant: true } | Nexus { resistant: true } => (base * 6 / 10, 0),
            Disenchantment { resistant: false } => (base, 500),
            Nexus { resistant: false } | Inertia => (base, 100),
            Time => (base, 250),
            Gravity(stun) => (base + stun.map_or(0, |stun| stun.penalty(500, 1000)), 100),
            Plasma(Some(stun)) => (base + stun.penalty(500, 1000), 100),
            Force(Some(stun)) => (base + stun.penalty(100, 500), 50),
            Plasma(None) | Force(None) | Mana => (base, 0),
        };
        DamageThreat { damage, extra_fear }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NetherDelivery {
    Ball,
    Bolt,
    Beam,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WaterExposure {
    pub(crate) stun: StunExposure,
    pub(crate) confusion: ConfusionExposure,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ConfusionExposure {
    Resistant,
    Mage,
    Ordinary,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SpecialSpell {
    Boulder,
    ShardBall { resistant: bool },
    Nether { delivery: NetherDelivery, resistant: bool },
    Water { bolt: bool, exposure: Option<WaterExposure> },
    Mana { bolt: bool },
    HolyBall,
    LightOrDarkBall { dark: bool, defense: LightEffectDefense },
    Storm(Option<StunExposure>),
    DrainMana { has_mana: bool },
    MindBlast { unresisted_confusion: Option<bool> },
    BrainSmash { saving_throw: i32 },
    Wound { saving_throw: Option<i32> },
    PlasmaBolt(Option<StunExposure>),
    IceBolt(Option<StunExposure>),
    ElectricBeam(Option<ElementalDefense>),
}

#[derive(Clone, Copy)]
pub(crate) struct SpecialSpellThreat {
    pub(crate) spell: SpecialSpell,
    pub(crate) power: i32,
}

impl SpecialSpellThreat {
    pub(crate) fn score(self) -> DamageThreat {
        use SpecialSpell::*;
        let power = self.power;
        let (damage, extra_fear) = match self.spell {
            Boulder => ((1 + power / 7) * 12, 0),
            ShardBall { resistant } => {
                let base = power * 3 / 2 + 10;
                if resistant { (base * 6 / 9, 0) } else { (base, 20) }
            }
            Nether { delivery, resistant } => {
                let (base, fear) = match delivery {
                    NetherDelivery::Ball => (power * 4 + 100, 250),
                    NetherDelivery::Bolt => (75 + power * 3 / 2, 200),
                    NetherDelivery::Beam => (55 + power * 2, 0),
                };
                if resistant { (base * 6 / 8, 0) } else { (base, fear) }
            }
            Water { bolt, exposure } => {
                let damage = if bolt { 100 + power } else { power * 5 / 2 + 50 };
                let fear = exposure.map_or(0, |exposure| {
                    let confusion = if bolt { 20 } else { 50 };
                    let fear = match exposure.confusion {
                        ConfusionExposure::Resistant => 0,
                        ConfusionExposure::Mage => confusion + 20,
                        ConfusionExposure::Ordinary => confusion,
                    };
                    exposure.stun.penalty(500, 1000) + fear
                });
                (damage, fear)
            }
            Mana { bolt: true } => (power * 5 / 2 + 50, 50),
            Mana { bolt: false } => (power * 5 + 100, 50),
            HolyBall => (10 + (power * 3 / 2 + 1) / 2, 50),
            LightOrDarkBall { dark, defense } => {
                let base = if dark { power * 4 + 100 } else { 10 + power * 3 / 2 };
                match defense {
                    LightEffectDefense::Resistant => (base * 6 / 9, 0),
                    LightEffectDefense::BlindnessResisted => (base, 0),
                    LightEffectDefense::Mage => (base, 40),
                    LightEffectDefense::Ordinary => (base, 20),
                }
            }
            Storm(stun) => (70 + power * 5, stun.map_or(0, |stun| stun.penalty(500, 1000))),
            DrainMana { has_mana } => (0, 100 * i32::from(has_mana)),
            MindBlast { unresisted_confusion: Some(unresisted_confusion) } => (64, 10 * i32::from(unresisted_confusion)),
            MindBlast { unresisted_confusion: None } => (0, 0),
            BrainSmash { saving_throw } => (96, (200 - 2 * saving_throw).max(0)),
            Wound { saving_throw } => (saving_throw.map_or(0, |save| (power / 3 * 2) * 5 * (120 - save) / 100), 0),
            PlasmaBolt(stun) => (66 + power + stun.map_or(0, |stun| stun.penalty(500, 1000)), 0),
            IceBolt(stun) => (36 + power + stun.map_or(0, |stun| stun.penalty(50, 1000)), 20),
            ElectricBeam(defense) => (defense.map_or(0, |defense| defense.mitigate(55 + power * 2, false)), 0),
        };
        DamageThreat { damage, extra_fear }
    }
}
