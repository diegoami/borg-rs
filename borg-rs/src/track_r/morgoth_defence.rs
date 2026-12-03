//! Reactive displacement and illumination during the Morgoth encounter.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Depth(i32),
    GlyphSupply(i32),
    Empty {
        empty: bool,
        simulation: bool,
    },
    ProjectedCount {
        count: i32,
        minimum: i32,
        simulation: bool,
    },
    Fresh(i32),
    LightDistance(i32),
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Depth(depth) => depth == 100,
            Self::GlyphSupply(supply) => supply >= 10,
            Self::Empty { empty, simulation } => !empty || !simulation,
            Self::ProjectedCount {
                count,
                minimum,
                simulation,
            } => !simulation || count >= minimum,
            Self::Fresh(age) => age <= 2,
            Self::LightDistance(distance) => distance > 5,
        }
    }
}

pub(crate) fn teleport_score(value: i32) -> i32 {
    value.min(1000)
}

pub(crate) fn banishment_weight(distance: i32) -> i32 {
    if distance <= 7 {
        2
    } else {
        1
    }
}
