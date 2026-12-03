//! Pack-object throwing policy.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    WorthThrowing { value: i32, damage: i32, potion: bool },
    ReserveOil { planned: bool, reserve: i32, fuel: i32, unique: bool },
    BetterCandidate { device: bool, best: Option<i32>, damage: i32 },
}

impl Check {
    pub(crate) fn passes(self) -> bool {
        match self {
            Self::WorthThrowing { value, damage, potion } => {
                !potion && damage > 0 && (value <= 100 || damage >= 5)
            }
            Self::ReserveOil { planned, reserve, fuel, unique } => {
                !unique && if planned { reserve > 0 && fuel <= reserve } else { fuel <= 1 }
            }
            Self::BetterCandidate { device, best, damage } => {
                !device && best.is_none_or(|previous| damage > previous)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Score {
    AverageDamage { dice: i32, sides: i32 },
    TargetRange(i32),
}

impl Score {
    pub(crate) fn value(self) -> i32 {
        match self {
            Self::AverageDamage { dice, sides } => dice * (sides + 1) / 2,
            Self::TargetRange(ammo_power) => 6 + 2 * ammo_power,
        }
    }
}

#[cfg(test)]
#[test]
fn throwing_keeps_first_tie_and_allows_damage_at_the_value_threshold() {
    assert!(Check::WorthThrowing { value: 101, damage: 5, potion: false }.passes());
    assert!(!Check::WorthThrowing { value: 101, damage: 4, potion: false }.passes());
    assert!(!Check::BetterCandidate { device: false, best: Some(5), damage: 5 }.passes());
    assert!(Check::BetterCandidate { device: false, best: Some(5), damage: 6 }.passes());
    assert_eq!(Score::AverageDamage { dice: 3, sides: 4 }.value(), 7);
}
