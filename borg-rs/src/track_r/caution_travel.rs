//! Stair, survival and movement decisions during caution.

pub(crate) fn just_fled(now: i32, then: i32) -> bool {
    super::PATCHED_V19 && then != 0 && now >= then && now.saturating_sub(then) < 5
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    RecheckDive { intent: bool, depth: i32, fleeing: bool, scary: bool, danger: i32, avoidance: i32 },
    StairPlan {
        leaving: bool,
        fleeing: bool,
        scary: bool,
        danger: i32,
        avoidance: i32,
        novice: bool,
        on_up: bool,
    },
    Ascend {
        allowed: bool,
        forced_down: bool,
    },
    Descend {
        allowed: bool,
        recalling: i32,
    },
    Stair {
        here: bool,
        tracked: bool,
    },
    Dungeon(i32),
    DesperationStair { best: i32, distance: i32, occupied: bool },
    Breeders {
        nearby: bool,
        level: i32,
    },
    Desperate {
        stairs: bool,
        fleeing: bool,
        scary: bool,
        danger: i32,
        avoidance: i32,
        level: i32,
    },
    Danger {
        retreat: bool,
        danger: i32,
        avoidance: i32,
    },
    Pressure {
        high: bool,
        nasty: bool,
        no_retreat: bool,
        surrounded: bool,
        danger: i32,
    },
    Move {
        sea: bool,
        corridor_age: i32,
        confused: bool,
    },
    Health(i32),
    CheckOneHit { vanilla: bool, retreat: bool },
    CanFight { afraid: bool },
    KnownRace { index: i32, count: i32 },
    RecentAdjacent { age: i32, distance: i32 },
    LethalHit { damage: i32, hp: i32 },
    LoneKillable { adjacent: i32, killable: i32 },
    HealWhileFleeing { vanilla: bool, danger: i32, hp: i32 },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::RecheckDive { intent, depth, fleeing, scary, danger, avoidance } => {
                intent && depth != 0 && !fleeing && !scary && danger <= avoidance
            }
            Self::StairPlan {
                leaving,
                fleeing,
                scary,
                danger,
                avoidance,
                novice,
                on_up,
            } => {
                leaving
                    || fleeing
                    || scary
                    || (on_up && (danger > avoidance || (novice && danger > avoidance / 2)))
            }
            Self::Ascend {
                allowed,
                forced_down,
            } => allowed && !forced_down,
            Self::Descend { allowed, recalling } => allowed && recalling == 0,
            Self::Stair { here, tracked } => here || tracked,
            Self::Dungeon(depth) => depth != 0,
            Self::DesperationStair { best, distance, occupied } => {
                !occupied && if super::STOCK_CAUTION {
                    distance > best
                } else {
                    best == -1 || distance < best
                }
            }
            Self::Breeders { nearby, level } => nearby && level < 15,
            Self::Desperate {
                stairs,
                fleeing,
                scary,
                danger,
                avoidance,
                level,
            } => stairs && (fleeing || scary || (danger > avoidance && level < 35)),
            Self::Danger {
                retreat,
                danger,
                avoidance,
            } => {
                danger
                    > if retreat {
                        avoidance / 3
                    } else {
                        avoidance * 4 / 10
                    }
            }
            Self::Pressure {
                high,
                nasty,
                no_retreat,
                surrounded,
                danger,
            } => (high && !nasty && !no_retreat) || (surrounded && danger != 0),
            Self::Move {
                sea,
                corridor_age,
                confused,
            } => !sea && corridor_age >= 50 && !confused,
            Self::Health(hp) => hp < 500,
            Self::CheckOneHit { vanilla, retreat } => !vanilla && retreat,
            Self::CanFight { afraid } => !afraid,
            Self::KnownRace { index, count } => index < count - 1,
            Self::RecentAdjacent { age, distance } => age <= 2 && distance == 1,
            Self::LethalHit { damage, hp } => damage >= hp,
            Self::LoneKillable { adjacent, killable } => adjacent == 1 && killable == 1,
            Self::HealWhileFleeing { vanilla, danger, hp } => !vanilla && danger < hp,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BackAwayGrid {
    Evaluate,
    Skip,
    Stop,
}

pub(crate) fn back_away_grid(trap: bool, glyph: bool) -> BackAwayGrid {
    if !trap || glyph {
        BackAwayGrid::Evaluate
    } else if super::STOCK_CAUTION {
        BackAwayGrid::Stop
    } else {
        BackAwayGrid::Skip
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoodMethod {
    Eat,
    RemoveHunger,
    HerbalCuring,
    ManaPotion,
    ManaActivation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FoodOrder(pub [FoodMethod; 5]);

impl std::fmt::Display for FoodOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn food_order() -> FoodOrder {
    use FoodMethod::*;
    FoodOrder([Eat, RemoveHunger, HerbalCuring, ManaPotion, ManaActivation])
}

#[cfg(test)]
#[test]
fn consumer_caution_preserves_build_switch_and_lethal_boundaries() {
    assert!(Check::CheckOneHit { vanilla: false, retreat: true }.matches());
    assert!(!Check::CheckOneHit { vanilla: true, retreat: true }.matches());
    assert!(!Check::KnownRace { index: 1, count: 0 }.matches());
    assert!(!Check::KnownRace { index: 2, count: 3 }.matches());
    assert!(Check::RecentAdjacent { age: 2, distance: 1 }.matches());
    assert!(Check::LethalHit { damage: 12, hp: 12 }.matches());
    assert!(Check::LoneKillable { adjacent: 1, killable: 1 }.matches());
    assert!(!Check::LoneKillable { adjacent: 2, killable: 1 }.matches());
    assert!(Check::HealWhileFleeing { vanilla: false, danger: 11, hp: 12 }.matches());
    assert!(!Check::HealWhileFleeing { vanilla: false, danger: 12, hp: 12 }.matches());
    assert!(!Check::HealWhileFleeing { vanilla: true, danger: 11, hp: 12 }.matches());
}

#[cfg(test)]
#[test]
fn desperation_stairs_and_trap_scan_follow_the_profile() {
    let stock = cfg!(all(feature = "vanilla-angband", not(feature = "test-frozen-vanilla-caution")));
    let stair = |best, distance, occupied| {
        Check::DesperationStair { best, distance, occupied }.matches()
    };
    assert!(stair(-1, 2, false));
    assert!(!stair(-1, 2, true));
    assert!(!stair(2, 2, false));
    assert_eq!(stair(2, 1, false), !stock);
    assert_eq!(stair(2, 3, false), stock);

    assert_eq!(back_away_grid(false, false), BackAwayGrid::Evaluate);
    assert_eq!(back_away_grid(true, true), BackAwayGrid::Evaluate);
    assert_eq!(
        back_away_grid(true, false),
        if stock { BackAwayGrid::Stop } else { BackAwayGrid::Skip },
    );
}
