//! Movement reach and control effects in per-monster danger.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Reach {
    Nearby(i32),
    SpreadNearby(i32),
    RangedAbility { innate: i32, spell: i32 },
    WithinSpellRange { distance: i32, maximum: i32 },
    RegionalFearDepth(i32),
    LocalFearBounce(i32),
    MeleeMove {
        energy: i32,
        distance: i32,
        immobile: bool,
    },
    RangedDirect(i32),
    RangedMove(i32),
    CandidateGrid {
        occupied: bool,
        door: bool,
        permanent: bool,
    },
}

impl Reach {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Nearby(distance) => distance <= 20,
            Self::SpreadNearby(distance) => distance < 20,
            Self::RangedAbility { innate, spell } => innate != 0 || spell != 0,
            Self::WithinSpellRange { distance, maximum } => distance <= maximum,
            Self::RegionalFearDepth(depth) => depth <= 80,
            Self::LocalFearBounce(steps) => steps <= 200,
            Self::MeleeMove {
                energy,
                distance,
                immobile,
            } => !immobile && energy > 10 && distance > 1,
            Self::RangedDirect(energy) => energy <= 10,
            Self::RangedMove(energy) => energy >= 20,
            Self::CandidateGrid {
                occupied,
                door,
                permanent,
            } => !(occupied || door || permanent),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Control {
    AdjacentSleep,
    DistanceSleep(i32),
    Confused,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Adjustment {
    RangedEnergy(i32),
    GhostDanger,
    SpreadMonster(i32),
    UnseenContact { hit: bool, depth: i32 },
    Control {
        score: i32,
        effect: Control,
        critical_health: bool,
    },
    MeleeMove {
        score: i32,
        energy: i32,
        distance: i32,
    },
    MeleeStationary {
        score: i32,
        energy: i32,
        distance: i32,
    },
    RangedMove {
        score: i32,
        energy: i32,
    },
}

impl Adjustment {
    pub(crate) fn adjusted(self) -> i32 {
        match self {
            Self::RangedEnergy(energy) => energy.min(20),
            Self::GhostDanger => 100,
            Self::SpreadMonster(score) => score / 10,
            Self::UnseenContact { hit, depth } => (if hit { 4 } else { 2 }) * (depth / 5 + 1),
            Self::Control {
                critical_health: true,
                ..
            } => 0,
            Self::Control { score, effect, .. } => {
                score
                    / match effect {
                        Control::AdjacentSleep => 3,
                        Control::DistanceSleep(distance) => distance + 2,
                        Control::Confused => 6,
                    }
            }
            Self::MeleeMove {
                score,
                energy,
                distance,
            } => score * (energy / (distance * 10)),
            Self::MeleeStationary {
                score,
                energy,
                distance,
            } => {
                if energy > 10 && distance == 1 {
                    score * energy / 10
                } else if energy == 10 && distance > 1 {
                    0
                } else {
                    score
                }
            }
            Self::RangedMove { score, energy } => score * energy / 10,
        }
    }
}

#[cfg(test)]
#[test]
fn threat_range_keeps_cutoffs_and_ranged_energy_cap() {
    assert!(Reach::Nearby(20).allowed());
    assert!(!Reach::Nearby(21).allowed());
    assert!(Reach::SpreadNearby(19).allowed());
    assert!(!Reach::SpreadNearby(20).allowed());
    assert!(Reach::RegionalFearDepth(80).allowed());
    assert!(!Reach::RegionalFearDepth(81).allowed());
    assert!(Reach::LocalFearBounce(200).allowed());
    assert!(!Reach::LocalFearBounce(201).allowed());
    assert_eq!(Adjustment::RangedEnergy(19).adjusted(), 19);
    assert_eq!(Adjustment::RangedEnergy(21).adjusted(), 20);
}
