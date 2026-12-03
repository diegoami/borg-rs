//! Nearby threat counts, usable neighboring grids, and stair proximity.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Race {
        id: i32,
        limit: i32,
    },
    Nearby(i32),
    WallWalker {
        passes: bool,
        digs: bool,
    },
    Adjoins(i32),
    Blocked {
        floor: bool,
        unknown: bool,
        occupied: bool,
    },
    Unsafe {
        shop: bool,
        trap: bool,
        glyph: bool,
    },
    Crowded {
        blocked: i32,
        adjacent: i32,
        monsters: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Race { id, limit } => id != 0 && id < limit - 1,
            Self::Nearby(distance) => distance <= 3,
            Self::WallWalker { passes, digs } => passes || digs,
            Self::Adjoins(distance) => distance == 1,
            Self::Blocked {
                floor,
                unknown,
                occupied,
            } => !floor || unknown || occupied,
            Self::Unsafe { shop, trap, glyph } => shop || (trap && !glyph),
            Self::Crowded {
                blocked,
                adjacent,
                monsters,
            } => {
                let safe = 8 - blocked;
                (safe != 1 || adjacent != 1) && monsters > safe
            }
        }
    }
}

pub(crate) fn stair_proximity(distance: Option<i32>) -> i32 {
    distance.map_or(0, |distance| {
        let near = if distance < 4 {
            2000 - 500 * distance
        } else {
            0
        };
        1000 - distance + near
    })
}
