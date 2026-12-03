//! Stat restoration and prioritized healing during questor combat.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Role {
    IntelligenceCaster,
    WisdomCaster,
    Mage,
    Priest,
    Warrior,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Drains {
    pub attributes: [bool; 5],
    pub role: Role,
    pub max_hp: i32,
    pub max_mana: i32,
}

impl Drains {
    pub(crate) fn urgency(self) -> i32 {
        let [_, intelligence, wisdom, _, constitution] = self.attributes;
        let class_vote = match self.role {
            Role::Mage | Role::IntelligenceCaster => intelligence,
            Role::Priest | Role::WisdomCaster => wisdom,
            Role::Warrior => constitution,
            Role::Other => false,
        };
        let health_votes = if constitution {
            i32::from(self.max_hp <= 850) + 3 * i32::from(self.max_hp <= 700)
        } else {
            0
        };
        let caster = (matches!(self.role, Role::Mage) && intelligence)
            || (matches!(self.role, Role::Priest) && wisdom);
        self.attributes
            .into_iter()
            .filter(|drained| *drained)
            .count() as i32
            + i32::from(class_vote)
            + health_votes
            + 5 * i32::from(caster && self.max_mana < 100)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Combat(i32),
    Heal(i32),
    Restore { urgency: i32, unique: i32, hp: i32 },
    LowHp(i32),
    HighHp(i32),
    BalancedHp(i32),
    UrgentStats(i32),
    LifeFallback(i32),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Combat(unique) => unique >= 10,
            Self::Heal(hp) => hp <= 700,
            Self::Restore {
                urgency,
                unique,
                hp,
            } => urgency >= 5 && unique >= 10 && hp > 650,
            Self::LowHp(hp) => hp < 250,
            Self::HighHp(hp) => hp > 550,
            Self::BalancedHp(hp) => hp > 250,
            Self::UrgentStats(urgency) => urgency >= 5,
            Self::LifeFallback(missing) => missing > 500,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    HolyWordBalanced,
    FixStatsWithLife,
    LifeWithoutStarHealing,
    StarHealing,
    HealingPotion,
    HealOne,
    HealTwo,
    HealThree,
    HolyWordLow,
    HolyWordHigh,
    HealingSpell,
    Life,
    HealingRod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order(pub [Method; 13]);

impl std::fmt::Display for Order {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn order() -> Order {
    use Method::*;
    Order([
        HolyWordBalanced,
        FixStatsWithLife,
        LifeWithoutStarHealing,
        StarHealing,
        HealingPotion,
        HealOne,
        HealTwo,
        HealThree,
        HolyWordLow,
        HolyWordHigh,
        HealingSpell,
        Life,
        HealingRod,
    ])
}
