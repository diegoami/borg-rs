//! Teleport restrictions and targeted landing selection.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Teleport {
        arena: bool,
        forbidden_grid: bool,
        cursed: bool,
    },
    ShadowShift {
        hp: i32,
    },
    Landing {
        known_floor: bool,
        lava: bool,
        occupied: bool,
    },
    Improves {
        danger: i32,
        best_danger: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Teleport {
                arena,
                forbidden_grid,
                cursed,
            } => !(arena || forbidden_grid || cursed),
            Self::ShadowShift { hp } => hp >= 12,
            Self::Landing {
                known_floor,
                lava,
                occupied,
            } => known_floor && !lava && !occupied,
            Self::Improves {
                danger,
                best_danger,
            } => danger < best_danger,
        }
    }
}

pub(crate) const SEARCH_RANGE: i32 = 50;
