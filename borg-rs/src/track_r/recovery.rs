//! Pure recovery decisions and ordered rest effects.

use std::fmt;

pub(crate) mod cures;

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRisk {
    pub(crate) danger: i32,
    pub(crate) avoidance: i32,
}

impl RecoveryRisk {
    pub(crate) fn allows_recovery(self) -> bool {
        self.danger <= self.avoidance / 4
    }
}

#[derive(Clone, Copy)]
pub(crate) struct RecoveryRoll {
    pub(crate) roll: i32,
    pub(crate) below_half_hp: bool,
    pub(crate) below_quarter_hp: bool,
}

impl RecoveryRoll {
    pub(crate) fn adjusted(self) -> i32 {
        let penalties = i32::from(self.below_half_hp) + i32::from(self.below_quarter_hp);
        self.roll - 10 * penalties
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CombatHealing {
    pub(crate) missing_hp: i32,
    pub(crate) vanilla: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HealingAmounts {
    pub(crate) light: i32,
    pub(crate) serious: i32,
    pub(crate) critical: i32,
    pub(crate) major: i32,
}

impl CombatHealing {
    pub(crate) fn amounts(self) -> HealingAmounts {
        let scaled = |percent: i32, minimum: i32| (self.missing_hp * percent / 100).max(minimum);
        let (light, serious, critical) = if self.vanilla {
            (scaled(15, 15), scaled(20, 25), scaled(25, 30))
        } else {
            (20, 40, 60)
        };
        HealingAmounts { light, serious, critical, major: scaled(35, 300) }
    }
}

impl fmt::Display for HealingAmounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{\"light\":{},\"serious\":{},\"critical\":{},\"major\":{}}}",
               self.light, self.serious, self.critical, self.major)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HealingUrgency {
    LethalBeforeHealing,
    PriestOrPaladin,
    OtherClass,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CombatHealingRoll {
    pub(crate) draw: i32,
    pub(crate) near_unique: bool,
    pub(crate) urgency: HealingUrgency,
    pub(crate) risky: bool,
    pub(crate) percent_missing: i32,
}

impl CombatHealingRoll {
    pub(crate) fn defer(self) -> bool {
        let modifier = match self.urgency {
            HealingUrgency::LethalBeforeHealing => 75,
            HealingUrgency::PriestOrPaladin => 0,
            HealingUrgency::OtherClass => -25,
        };
        let chance = self.draw + 10 * i32::from(self.near_unique) + modifier - 5 * i32::from(self.risky);
        let threshold = match self.percent_missing {
            ..=15 => 98,
            16..=25 => 95,
            26..=50 => 80,
            51..=65 => 50,
            66..=74 => 25,
            _ => 1,
        };
        chance < threshold
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RestKind {
    Healing,
    Mana,
    RechargeRod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestEffect {
    NoteHealing,
    NoteMana,
    NoteRodRecharge,
    RestUntil(u8),
    Rest100Turns,
    ResetBounceTimer,
    ResetInvisibilityTimer,
    LeaveShop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RestPlan(pub(crate) &'static [RestEffect]);

impl RestKind {
    pub(crate) fn plan(self) -> RestPlan {
        use RestEffect::*;

        match self {
            Self::Healing => RestPlan(&[
                NoteHealing,
                RestUntil(b'&'),
                ResetBounceTimer,
                ResetInvisibilityTimer,
            ]),
            Self::Mana => RestPlan(&[NoteMana, RestUntil(b'*'), LeaveShop]),
            Self::RechargeRod => RestPlan(&[NoteRodRecharge, ResetBounceTimer, Rest100Turns, LeaveShop]),
        }
    }
}

impl fmt::Display for RestPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RestResource {
    HitPoints,
    HealingMana { depth: i32 },
    RefillMana,
}

#[derive(Clone, Copy)]
pub(crate) struct RestNeed {
    pub(crate) resource: RestResource,
    pub(crate) current: i32,
    pub(crate) maximum: i32,
}

impl RestNeed {
    pub(crate) fn needs_rest(self) -> bool {
        let target = match self.resource {
            RestResource::HitPoints => self.maximum,
            RestResource::HealingMana { depth: 86.. } => self.maximum * 7 / 10,
            RestResource::HealingMana { .. } => self.maximum * 6 / 10,
            RestResource::RefillMana => self.maximum * 8 / 10,
        };
        self.current < target
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestAilment {
    Blind,
    Poisoned,
    Cut,
    Weak,
    Hungry,
}

impl RestKind {
    pub(crate) fn blockers(self) -> &'static [RestAilment] {
        use RestAilment::*;
        match self {
            Self::Healing => &[Blind, Poisoned, Cut, Weak, Hungry],
            Self::Mana | Self::RechargeRod => &[Weak, Cut, Hungry, Poisoned],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RestGate {
    Clear(Option<RestAilment>),
    ChargingRod { healing: bool, recall: bool },
    HealingReason { condition: bool, hp: bool, mana: bool },
    HealingPosition { scary: bool, danger: i32, fear: i32, recovering: bool },
    ManaCandidate { max_mana: i32, level: i32, depth: i32 },
    ManaDanger { danger: i32, avoidance: i32 },
    ManaFood(i32),
}

impl RestGate {
    pub(crate) fn allows_rest(self) -> bool {
        match self {
            Self::Clear(blocker) => blocker.is_none(),
            Self::ChargingRod { healing, recall } => healing || recall,
            Self::HealingReason { condition, hp, mana } => condition || hp || mana,
            Self::HealingPosition { scary, danger, fear, recovering } => {
                !scary && danger <= fear && !recovering
            }
            Self::ManaCandidate { max_mana, level, depth } => max_mana != 0 && (level <= 40 || depth >= 85),
            Self::ManaDanger { danger, avoidance } => danger < avoidance / 10,
            Self::ManaFood(food) => food > 2,
        }
    }
}

#[cfg(test)]
#[test]
fn rest_gates_preserve_blocker_order_and_separate_danger_bounds() {
    use RestAilment::*;
    assert_eq!(RestKind::Healing.blockers(), &[Blind, Poisoned, Cut, Weak, Hungry]);
    assert_eq!(RestKind::RechargeRod.blockers(), &[Weak, Cut, Hungry, Poisoned]);
    assert!(!RestGate::ManaDanger { danger: 9, avoidance: 90 }.allows_rest());
    assert!(RestGate::HealingPosition { scary: false, danger: 9, fear: 9, recovering: false }.allows_rest());
    assert!(!RestGate::ManaFood(2).allows_rest());
    assert!(RestGate::ManaFood(3).allows_rest());
}
