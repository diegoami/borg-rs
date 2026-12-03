//! Eligibility and danger-weighted value of a bolt's monster target.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Recent(i32),
    KnownPhasingTerrain {
        passes_walls: bool,
        open_floor: bool,
        trap: bool,
    },
    PhasingNeighbors {
        walls: i32,
        unknown: i32,
    },
    WakesDanger {
        awake: bool,
        danger: i32,
        avoidance: i32,
        damage: i32,
        hp: i32,
    },
    TownSleeper {
        depth: i32,
        awake: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Recent(age) => age <= 2,
            Self::KnownPhasingTerrain {
                passes_walls,
                open_floor,
                trap,
            } => !passes_walls || open_floor || trap,
            Self::PhasingNeighbors { walls, unknown } => walls >= 2 && unknown >= 1,
            Self::WakesDanger {
                awake,
                danger,
                avoidance,
                damage,
                hp,
            } => !awake && danger > avoidance / 2 && damage <= hp,
            Self::TownSleeper { depth, awake } => depth == 0 && !awake,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Score {
    pub damage: i32,
    pub danger: i32,
    pub hp: i32,
    pub equal_hp_is_lethal: bool,
}

impl Score {
    pub(crate) fn adjusted(self) -> i32 {
        let lethal = self.damage > self.hp || (self.equal_hp_is_lethal && self.damage == self.hp);
        self.danger + if lethal { self.damage * 2 } else { self.damage }
    }
}
