//! Stair and level-changing alternatives to a local escape.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ascending { on_stair: bool, forced_down: bool },
    Pending { recall: i32, descent: i32 },
    TownAilment { depth: i32, needs_shop: bool },
    SeaOfRunes { depth: i32, hp: i32, max_hp: i32 },
    EnoughGlyphs(i32),
    StarvingAtOne { weak: bool, depth: i32 },
    AfterFailedTeleport {
        tier: FailedTier,
        goal: Goal,
        already_set: bool,
        unique: bool,
        level: i32,
        vault: bool,
    },
    PhaseAfterAntisummon(i32),
    WeakCaster { caster: bool, level: i32, limit: i32 },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Ascending {
                on_stair,
                forced_down,
            } => on_stair && !forced_down,
            Self::Pending { recall, descent } => recall != 0 || descent != 0,
            Self::TownAilment { depth, needs_shop } => depth == 0 && needs_shop,
            Self::SeaOfRunes { depth, hp, max_hp } => depth == 100 && hp >= max_hp * 5 / 10,
            Self::EnoughGlyphs(count) => count >= 3,
            Self::StarvingAtOne { weak, depth } => weak && depth == 1,
            Self::AfterFailedTeleport { tier, goal, already_set, unique, level, vault } => {
                !already_set && match (tier, goal) {
                    (FailedTier::StunOrFear, _) => !vault && (!unique || level < 35),
                    (FailedTier::Compromised, Goal::Flee) => !vault && !unique && level < 25,
                    (FailedTier::Compromised, Goal::Leave) => !vault && !unique,
                    (FailedTier::NewCharacter, _) => !unique,
                }
            }
            Self::PhaseAfterAntisummon(age) => age > 50,
            Self::WeakCaster { caster, level, limit } => caster && level <= limit,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FailedTier {
    StunOrFear,
    Compromised,
    NewCharacter,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Goal {
    Flee,
    Leave,
}

#[cfg(test)]
#[test]
fn failed_teleport_flee_and_leave_keep_distinct_thresholds() {
    let eligible = |tier, goal, level, unique, vault| Check::AfterFailedTeleport {
        tier, goal, already_set: false, unique, level, vault,
    }.matches();
    assert!(eligible(FailedTier::StunOrFear, Goal::Flee, 34, true, false));
    assert!(!eligible(FailedTier::StunOrFear, Goal::Flee, 35, true, false));
    assert!(!eligible(FailedTier::Compromised, Goal::Flee, 25, false, false));
    assert!(eligible(FailedTier::Compromised, Goal::Leave, 25, false, false));
    assert!(eligible(FailedTier::NewCharacter, Goal::Leave, 8, false, true));
    assert!(!Check::PhaseAfterAntisummon(50).matches());
    assert!(Check::PhaseAfterAntisummon(51).matches());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    TeleportScroll,
    TeleportActivation,
    DescentActivation,
    DescentScroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub &'static [Method]);

impl std::fmt::Display for Methods {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods(allow_delayed: bool) -> Methods {
    use Method::*;
    if allow_delayed {
        Methods(&[
            TeleportScroll,
            TeleportActivation,
            DescentActivation,
            DescentScroll,
        ])
    } else {
        Methods(&[TeleportScroll, TeleportActivation])
    }
}
