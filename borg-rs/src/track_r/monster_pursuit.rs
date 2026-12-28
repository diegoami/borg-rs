//! Policy for approaching known monsters.

pub(crate) mod follow;
pub(crate) mod locate;
pub(crate) mod near;
pub(crate) mod threat;

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Town {
        depth: i32,
        level: i32,
        scum_amount: i32,
    },
    Caster {
        fragile: bool,
        depth: i32,
        level: i32,
    },
    Travel {
        hungry: bool,
        weak: bool,
        food: i32,
        rune_sea: bool,
    },
    Adjacent {
        distance: i32,
        afraid: bool,
        curse_fear: bool,
    },
    IgnoreBreeder {
        ignoring: bool,
        afraid: bool,
        multiplies: bool,
    },
    Immobile {
        maximum_level: i32,
        never_moves: bool,
    },
    Scary {
        present: bool,
    },
    Breeder {
        level: i32,
        multiplies: bool,
    },
    EarlyUnique {
        unique: bool,
        depth: i32,
        level: i32,
    },
    View {
        requested: bool,
        visible: bool,
    },
    Danger {
        level: i32,
        unique: bool,
        danger: i32,
        avoidance: i32,
    },
    StairProbe {
        present: bool,
        level: i32,
    },
    StairDistance {
        player: i32,
        target: i32,
        level: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Town {
                depth,
                level,
                scum_amount,
            } => depth != 0 || level >= 20 || scum_amount != 0,
            Self::Caster {
                fragile,
                depth,
                level,
            } => !fragile || level >= if depth == 0 { 25 } else { 35 },
            Self::Travel {
                hungry,
                weak,
                food,
                rune_sea,
            } => !hungry && !weak && food != 0 && !rune_sea,
            Self::Adjacent {
                distance,
                afraid,
                curse_fear,
            } => distance != 1 || !(afraid || curse_fear),
            Self::IgnoreBreeder {
                ignoring,
                afraid,
                multiplies,
            } => !ignoring || afraid || !multiplies,
            Self::Immobile {
                maximum_level,
                never_moves,
            } => maximum_level >= 10 || !never_moves,
            Self::Scary { present } => !present,
            Self::Breeder { level, multiplies } => level >= 10 || !multiplies,
            Self::EarlyUnique {
                unique,
                depth,
                level,
            } => !unique || depth != 0 || level >= 5,
            Self::View { requested, visible } => !requested || visible,
            Self::Danger {
                level,
                unique,
                danger,
                avoidance,
            } => match level {
                ..=15 => danger <= avoidance / 3,
                26.. if !unique => danger <= avoidance / 2,
                _ => true,
            },
            Self::StairProbe { present, level } => present && level < 10,
            Self::StairDistance {
                player,
                target,
                level,
            } => {
                let leash = level * 5 + 9;
                player > leash || target < leash
            }
        }
    }
}

pub(crate) fn closer_stair(best: i32, distance: i32) -> bool {
    best == -1 || distance <= best
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HallCheck {
    Player { walls: i32 },
    Group { in_hall: bool, group_ai: bool },
}

impl HallCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Player { walls } => walls >= 5,
            Self::Group { in_hall, group_ai } => in_hall && group_ai,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HallState {
    pub walls: i32,
    pub skip: bool,
}

impl fmt::Display for HallState {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{{\"walls\":{},\"skip\":{}}}", self.walls, self.skip)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum HallStep {
    NewCandidate {
        vanilla: bool,
    },
    StartGroup {
        vanilla: bool,
    },
    GroupGrid {
        wall: bool,
        vanilla: bool,
    },
    EndGroup,
    Space {
        distance: i32,
        ranged: bool,
        never_moves: bool,
    },
}

impl HallState {
    pub(crate) fn next(mut self, step: HallStep) -> Self {
        match step {
            HallStep::NewCandidate { vanilla } => self.skip &= vanilla,
            HallStep::StartGroup { vanilla } => {
                if !vanilla {
                    self.walls = 0;
                }
            }
            HallStep::GroupGrid { wall, vanilla } => {
                self.walls += i32::from(wall);
                self.skip |= vanilla && self.walls < 4;
            }
            HallStep::EndGroup => self.skip |= self.walls < 4,
            HallStep::Space {
                distance,
                ranged,
                never_moves,
            } => {
                self.skip |= distance == 2 && !ranged && !never_moves;
            }
        }
        self
    }
}
