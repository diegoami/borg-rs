//! Reach and damage for melee spells that move or strike several times.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Fear {
        afraid: bool,
        cursed: bool,
    },
    LeapReadiness(i32),
    Reach {
        distance: i32,
        limit: i32,
    },
    VampireRank {
        distance: i32,
        best_distance: i32,
    },
    VampireLanding {
        occupied: bool,
        floor: bool,
        web: bool,
        glyph: bool,
        player_grid: bool,
    },
    VampireSleeper {
        danger: i32,
        avoidance: i32,
    },
    PreviousMiss {
        target: i32,
        score: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Fear { afraid, cursed } => afraid || cursed,
            Self::LeapReadiness(closest) => closest >= 10,
            Self::Reach { distance, limit } => distance <= limit,
            Self::VampireRank {
                distance,
                best_distance,
            } => distance <= best_distance,
            Self::VampireLanding {
                occupied,
                floor,
                web,
                glyph,
                player_grid,
            } => floor && !(occupied || web || glyph || player_grid),
            Self::VampireSleeper { danger, avoidance } => danger > avoidance * 2,
            Self::PreviousMiss { target, score } => target < 0 && score > 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Blows {
    Whirlwind(i32),
    Leap { level: i32, distance: i32 },
    Maim(i32),
}

impl Blows {
    pub(crate) fn count(self) -> i32 {
        match self {
            Self::Whirlwind(level) => (level + 10) / 15,
            Self::Leap { level, distance } => (2 + distance * ((level + 5) / 15)) / 4 + 1,
            Self::Maim(level) => level / 15,
        }
    }
}
