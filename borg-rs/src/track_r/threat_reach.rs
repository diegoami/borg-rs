//! Movement reach and control effects in per-monster danger.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Reach {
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
