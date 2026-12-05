//! Combat selection over scores already obtained by the native caller.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum CombatDomain {
    Attack,
    Defence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CombatChoice {
    pub(crate) index: i32,
    pub(crate) score: i32,
}

impl CombatChoice {
    pub(crate) const NONE: Self = Self { index: -1, score: 0 };
}

impl fmt::Display for CombatChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"index\":{},\"score\":{}}}", self.index, self.score)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CombatSelection {
    pub(crate) domain: CombatDomain,
    pub(crate) best: CombatChoice,
    pub(crate) candidate: CombatChoice,
}

impl CombatSelection {
    pub(crate) fn winner(self) -> CombatChoice {
        if self.candidate.score > self.best.score {
            self.candidate
        } else {
            self.best
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeScore {
    pub(crate) damage: i32,
    pub(crate) danger: i32,
    pub(crate) partial_at_high_level: bool,
}

impl MeleeScore {
    pub(crate) fn score(self) -> i32 {
        let danger = if self.partial_at_high_level { self.danger / 10 } else { self.danger };
        self.damage + danger
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeTarget {
    pub(crate) previous: Option<i32>,
    pub(crate) score: i32,
}

impl MeleeTarget {
    pub(crate) fn preferred(self) -> bool {
        self.previous.is_none_or(|best| self.score >= best)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeSlays {
    pub(crate) lesser: bool,
    pub(crate) slay_or_brand: bool,
    pub(crate) greater: bool,
}

impl MeleeSlays {
    fn multiplier(self) -> i32 {
        match (self.greater, self.slay_or_brand, self.lesser) {
            (true, _, _) => 5,
            (_, true, _) => 3,
            (_, _, true) => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeDamage {
    pub(crate) dice: i32,
    pub(crate) sides: i32,
    pub(crate) slays: MeleeSlays,
    pub(crate) weapon_bonus: i32,
    pub(crate) player_bonus: i32,
    pub(crate) blows: i32,
}

impl MeleeDamage {
    pub(crate) fn damage(self) -> i32 {
        let dice_damage = self.dice * (self.sides + 1) / 2;
        (dice_damage * self.slays.multiplier() + self.weapon_bonus + self.player_bonus) * self.blows
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleeHit {
    pub(crate) damage: i32,
    pub(crate) skill: i32,
    pub(crate) player_to_hit: i32,
    pub(crate) weapon_to_hit: i32,
    pub(crate) armor: i32,
    pub(crate) experienced: bool,
    pub(crate) caster_with_mana: bool,
}

impl MeleeHit {
    pub(crate) fn expected_damage(self) -> i32 {
        let chance = self.skill + (self.player_to_hit + self.weapon_to_hit) * 3;
        let armor_cutoff = (self.armor * 3 / 4) * 8 / 10;
        if chance < armor_cutoff {
            return 1;
        }
        let chance = chance.clamp(5, 95) + 10 * i32::from(self.experienced) - 10 * i32::from(self.caster_with_mana);
        (self.damage * chance / 100).max(1)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MeleePriority {
    pub(crate) damage: i32,
    pub(crate) cap: Option<i32>,
    pub(crate) prefer_casting: bool,
    pub(crate) dungeon_unique: bool,
    pub(crate) town_unique_below_level_five: Option<bool>,
    pub(crate) breeder: bool,
    pub(crate) summoner: bool,
    pub(crate) questor: bool,
}

impl MeleePriority {
    pub(crate) fn score(self) -> i32 {
        let damage = self.cap.map_or(self.damage, |cap| self.damage.min(cap));
        let damage = if self.prefer_casting { damage * 8 / 10 + 1 } else { damage };
        let damage = if self.dungeon_unique { damage + damage * 5 } else { damage };
        let damage = match self.town_unique_below_level_five {
            Some(true) => 0,
            Some(false) => damage * 2 / 3,
            None => damage,
        };
        let damage = if self.breeder { damage * 3 / 2 } else { damage };
        let damage = if self.summoner { damage + damage * 3 / 2 } else { damage };
        if self.questor { damage + damage * 5 } else { damage }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NetherTarget {
    Undead,
    BreathesNether,
    Evil,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ProjectileRule {
    Arrow { multiplier: i32, point_blank_nonunique: bool, chance: i32, armor: i32 },
    Element { immune: bool, vulnerable: bool },
    DoubleIf(bool),
    DamageIf(bool),
    OldDrain { adjacent: bool, immune: bool },
    Nether(NetherTarget),
    Chaos { resists: bool, unique: bool },
    BreathResistance { resists: bool, water: bool },
    TapUnlife { undead: bool, mana_drained: i32, target_hp: i32 },
    Curse { level: i32, injury: i32 },
}

impl ProjectileRule {
    pub(crate) fn damage(self, base: i32) -> i32 {
        match self {
            Self::Arrow { multiplier, point_blank_nonunique, chance, armor } => {
                let damage = base * multiplier;
                let damage = if point_blank_nonunique { damage / 5 } else { damage };
                if chance < armor * 8 / 10 { 0 } else { damage }
            }
            Self::Element { immune: true, .. } | Self::DamageIf(false) => 0,
            Self::Element { vulnerable: true, .. } | Self::DoubleIf(true) => base * 2,
            Self::Element { .. } | Self::DoubleIf(false) | Self::DamageIf(true) => base,
            Self::OldDrain { immune: true, .. } | Self::Nether(NetherTarget::Undead) => 0,
            Self::OldDrain { adjacent: true, .. } => base / 5,
            Self::OldDrain { .. } | Self::Nether(NetherTarget::Other) => base,
            Self::Nether(NetherTarget::BreathesNether) => base * 3 / 9,
            Self::Nether(NetherTarget::Evil) => base / 2,
            Self::Chaos { unique: false, .. } => -999,
            Self::Chaos { resists: true, .. } => base * 3 / 9,
            Self::Chaos { .. } => base,
            Self::BreathResistance { resists, water } => {
                let damage = if resists { base * 3 / 9 } else { base };
                if water { damage / 2 } else { damage }
            }
            Self::TapUnlife { undead: false, .. } => 0,
            Self::TapUnlife { mana_drained, target_hp, .. } if mana_drained < target_hp => target_hp - mana_drained,
            Self::TapUnlife { .. } => base,
            Self::Curse { level, injury } => (level / 12) * (50 + injury + 1) / 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectilePriority {
    pub damage: i32,
    pub nonunique_cap: Option<i32>,
    pub player_depth: i32,
    pub player_level: i32,
    pub breeder: bool,
    pub summoner: bool,
    pub questor: bool,
    pub conserve_arrow: bool,
}

impl ProjectilePriority {
    pub(crate) fn adjusted(self) -> i32 {
        let mut value = match self.nonunique_cap {
            Some(cap) => self.damage.min(cap),
            None if self.player_depth >= 1 => self.damage * 3,
            None if self.player_depth == 0 && self.player_level < 5 => 0,
            None if self.player_depth == 0 => self.damage * 2 / 3,
            None => self.damage,
        };
        if self.breeder {
            value = value * 3 / 2;
        }
        if self.summoner {
            value += value * 3 / 2;
        }
        if self.questor {
            value += value * 9;
        }
        if self.conserve_arrow { 0 } else { value }
    }
}

#[cfg(test)]
pub(crate) fn native_combat_selection(input: CombatSelection) -> CombatChoice {
    if input.candidate.score <= input.best.score {
        return input.best;
    }
    input.candidate
}

pub(crate) fn first_best_breath(scores: &[i32]) -> usize {
    scores.iter().enumerate().rev().max_by_key(|&(_, score)| score)
        .map_or(0, |(index, _)| index)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RangedTarget {
    pub(crate) has_target: bool,
    pub(crate) score: i32,
    pub(crate) distance: i32,
    pub(crate) best_score: i32,
    pub(crate) best_distance: i32,
}

impl RangedTarget {
    pub(crate) fn preferred(self) -> bool {
        (!self.has_target || self.score >= self.best_score)
            && (self.score != self.best_score || self.distance <= self.best_distance)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AmmoChoice {
    pub(crate) score: i32,
    pub(crate) value: i32,
    pub(crate) best_score: i32,
    pub(crate) best_value: i32,
}

impl AmmoChoice {
    pub(crate) fn preferred(self) -> bool {
        self.score > self.best_score || (self.score == self.best_score && self.value < self.best_value)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ManaReserves {
    pub(crate) small_pool: bool,
    pub(crate) below_half: bool,
    pub(crate) below_third: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpellCost {
    pub(crate) score: i32,
    pub(crate) mana: i32,
    pub(crate) ordinary: Option<ManaReserves>,
    pub(crate) uses_escape_reserve: bool,
}

impl SpellCost {
    pub(crate) fn score(self) -> i32 {
        let mut score = self.score;
        if let Some(reserves) = self.ordinary {
            score -= self.mana;
            if reserves.small_pool && self.mana > score {
                score -= self.mana;
            }
            if reserves.below_half {
                score -= self.mana * 3;
            }
            if reserves.below_third {
                score -= self.mana * 5;
            }
        }
        if self.uses_escape_reserve { score - self.mana * 750 } else { score }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DefenceFailure {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
    pub(crate) base: i32,
    pub(crate) mid: i32,
    pub(crate) low: i32,
}

impl DefenceFailure {
    pub(crate) fn allowed(self) -> i32 {
        let adjustment = if self.danger > self.avoidance {
            -19
        } else if self.danger > self.avoidance * 2 / 3 {
            -self.mid
        } else if self.danger < self.avoidance / 3 {
            self.low
        } else {
            0
        };
        self.base + adjustment
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DefenceImprovement {
    pub(crate) before: i32,
    pub(crate) after: i32,
    pub(crate) cap: Option<i32>,
    pub(crate) minimum: Option<i32>,
}

impl DefenceImprovement {
    pub(crate) fn useful(self) -> bool {
        self.before > self.after
            && self.cap.is_some_and(|cap| self.after <= cap)
            && self.minimum.is_some_and(|minimum| self.before > minimum)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DefenceWindow {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
    pub(crate) near_unique: Option<bool>,
}

impl DefenceWindow {
    pub(crate) fn allows_buff(self) -> bool {
        let Some(near_unique) = self.near_unique else {
            return false;
        };
        let tenths = if near_unique { 7 } else { 5 };
        self.danger > self.avoidance / 10 && self.danger < self.avoidance * tenths / 10
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Resistance {
    Fire,
    Electricity,
    Cold,
    Acid,
    Poison,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ResistanceProfile {
    All,
    Single(Resistance),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ResistancePlan(pub(crate) &'static [Resistance]);

impl ResistanceProfile {
    pub(crate) fn plan(self) -> ResistancePlan {
        use Resistance::*;

        ResistancePlan(match self {
            Self::All => &[Fire, Electricity, Cold, Acid, Poison],
            Self::Single(Fire) => &[Fire],
            Self::Single(Electricity) => &[Electricity],
            Self::Single(Cold) => &[Cold],
            Self::Single(Acid) => &[Acid],
            Self::Single(Poison) => &[Poison],
        })
    }
}

impl fmt::Display for ResistancePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum AttackWait {
    BeforeScan { waiting: Option<bool> },
    AfterScan { simulation: Option<bool> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaitDecision {
    Clear,
    Scan,
    Reject,
    Score,
    Execute,
}

impl AttackWait {
    pub(crate) fn decision(self) -> WaitDecision {
        match self {
            Self::BeforeScan { waiting: Some(true) } => WaitDecision::Clear,
            Self::BeforeScan { .. } => WaitDecision::Scan,
            Self::AfterScan { simulation: None } => WaitDecision::Reject,
            Self::AfterScan { simulation: Some(true) } => WaitDecision::Score,
            Self::AfterScan { simulation: Some(false) } => WaitDecision::Execute,
        }
    }
}

impl fmt::Display for WaitDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WaitEffect {
    QueueWait,
    NoteMonster,
    SetWaiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WaitEffects(pub(crate) [WaitEffect; 3]);

impl WaitEffects {
    pub(crate) fn plan() -> Self {
        Self([WaitEffect::QueueWait, WaitEffect::NoteMonster, WaitEffect::SetWaiting])
    }
}

impl fmt::Display for WaitEffects {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AttackRoll {
    pub(crate) draw: i32,
    pub(crate) threshold: i32,
}

impl AttackRoll {
    pub(crate) fn skip(self) -> bool {
        self.draw < self.threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_combat_selection_keeps_first_positive_best_score() {
        for domain in [CombatDomain::Attack, CombatDomain::Defence] {
            let mut best = CombatChoice::NONE;
            for (index, score, expected) in [(0, -3, -1), (1, 0, -1), (2, 5, 2), (3, 5, 2), (4, 6, 4)] {
                let selection = CombatSelection {
                    domain, best, candidate: CombatChoice { index, score },
                };
                best = selection.winner();
                assert_eq!(native_combat_selection(selection), best);
                assert_eq!(best.index, expected);
            }
        }
    }
}

#[cfg(test)]
mod breath_choice_tests {
    use super::first_best_breath;

    #[test]
    fn equal_and_negative_scores_keep_the_first_best_effect() {
        assert_eq!(first_best_breath(&[0, 0, 0]), 0);
        assert_eq!(first_best_breath(&[-8, -2, -2, -3]), 1);
        assert_eq!(first_best_breath(&[4, 2, 8, 8, 5]), 2);
    }
}

/// An observed applicable missile brand or slay.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Affinity {
    Brand { multiplier: i32, vulnerable: bool },
    Slay(i32),
}

impl Affinity {
    pub(crate) fn best(self, previous: i32) -> i32 {
        let strength = match self {
            Self::Brand { multiplier, vulnerable: true } => multiplier * 2,
            Self::Brand { multiplier, vulnerable: false } | Self::Slay(multiplier) => multiplier,
        };
        previous.max(strength)
    }
}

#[cfg(test)]
#[test]
fn missile_affinity_doubles_only_vulnerable_brands_and_keeps_the_maximum() {
    assert_eq!(Affinity::Brand { multiplier: 3, vulnerable: true }.best(5), 6);
    assert_eq!(Affinity::Brand { multiplier: 3, vulnerable: false }.best(5), 5);
    assert_eq!(Affinity::Slay(6).best(6), 6);
}
