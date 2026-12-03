//! Eligibility for the ordered list of attack candidates.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Fresh(i32),
    IgnoreBreeder { ignoring: bool, afraid: bool, multiplies: bool },
    SpareFarmer { mage: bool, level: i32, depth: i32, farmer: bool },
    Close { distance: i32, limit: i32 },
    ShallowBreeder { depth: i32, multiplies: bool },
    Lingering { level_age: i32, town_age: i32 },
    Forced { boosted: bool, no_retreat: i32, recalling: bool, descending: bool },
    HighLevel { depth: i32, level: i32 },
    OnScreen { on_panel: bool, in_view: bool },
    MeleeReady { afraid: bool, fear_curse: bool },
    MeleeAdjacent(i32),
    PositiveDamage(i32),
    SleepingThreat { danger: i32, avoidance: i32 },
    SleepingInTown { depth: i32, awake: bool },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Fresh(age) => age <= 2,
            Self::IgnoreBreeder { ignoring, afraid, multiplies } => ignoring && !afraid && multiplies,
            Self::SpareFarmer { mage, level, depth, farmer } => mage && level < 10 && depth == 0 && farmer,
            Self::Close { distance, limit } => distance <= limit,
            Self::ShallowBreeder { depth, multiplies } => depth <= 5 && depth != 0 && multiplies,
            Self::Lingering { level_age, town_age } => level_age >= 2000 || town_age >= 3000,
            Self::Forced { boosted, no_retreat, recalling, descending } => {
                boosted || no_retreat >= 1 || recalling || descending
            }
            Self::HighLevel { depth, level } => depth * 4 <= level && level > 10,
            Self::OnScreen { on_panel, in_view } => on_panel && in_view,
            Self::MeleeReady { afraid, fear_curse } => !afraid && !fear_curse,
            Self::MeleeAdjacent(distance) => distance == 1,
            Self::PositiveDamage(damage) => damage > 0,
            Self::SleepingThreat { danger, avoidance } => danger > avoidance * 2,
            Self::SleepingInTown { depth, awake } => depth == 0 && !awake,
        }
    }
}

#[cfg(test)]
#[test]
fn scary_target_eligibility_keeps_strict_level_and_clock_boundaries() {
    assert!(!Check::HighLevel { depth: 2, level: 10 }.matches());
    assert!(Check::HighLevel { depth: 3, level: 12 }.matches());
    assert!(!Check::HighLevel { depth: 3, level: 11 }.matches());
    assert!(!Check::Lingering { level_age: 1999, town_age: 2999 }.matches());
    assert!(Check::Lingering { level_age: 1999, town_age: 3000 }.matches());
    assert!(Check::Fresh(2).matches());
    assert!(!Check::Fresh(3).matches());
}
