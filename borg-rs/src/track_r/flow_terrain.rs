//! Doors, digging and progress on the committed flow.

use std::fmt;

use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_LAVA, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_SECRET,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Diggable {
        hungry: bool,
        feature: u32,
    },
    DoorToClose {
        open: bool,
        occupied: bool,
        goal: bool,
    },
    TrackDoor {
        index: i32,
        count: i32,
        capacity: i32,
    },
    DoorRisk {
        occupied: bool,
        level: i32,
        afraid: bool,
    },
    DoorAlternate {
        draw: i32,
        bounces: i16,
    },
    Blocked {
        permanent: bool,
        lava: bool,
        immune: bool,
    },
    DigDuringExplore {
        rubble: bool,
        exploring: bool,
    },
    DigAbort {
        draw: i32,
        vault: bool,
    },
    FlowGoal {
        current: i32,
        expected: i32,
    },
    Progress {
        cost: i32,
        best: i32,
    },
    CorridorArrival {
        digging: bool,
        at_origin: bool,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Diggable { hungry, feature } => {
                !hungry
                    && (feature >= FEAT_SECRET || feature == FEAT_CLOSED)
                    && feature != FEAT_PERM
                    && feature != FEAT_LAVA
            }
            Self::DoorToClose {
                open,
                occupied,
                goal,
            } => open && !occupied && !goal,
            Self::TrackDoor {
                index,
                count,
                capacity,
            } => index == count && index < capacity,
            Self::DoorRisk {
                occupied,
                level,
                afraid,
            } => occupied && level < 15 && !afraid,
            Self::DoorAlternate { draw, bounces } => draw == 0 || bounces >= 500,
            Self::Blocked {
                permanent,
                lava,
                immune,
            } => permanent || (lava && !immune),
            Self::DigDuringExplore { rubble, exploring } => rubble || !exploring,
            Self::DigAbort { draw, vault } => draw <= 5 && !vault,
            Self::FlowGoal { current, expected } => current == expected,
            Self::Progress { cost, best } => cost <= best,
            Self::CorridorArrival { digging, at_origin } => digging && at_origin,
        }
    }
}

pub(crate) fn digging_threshold(feature: u32, twitch: i32) -> i32 {
    let base = match feature {
        FEAT_GRANITE | FEAT_CLOSED | FEAT_SECRET => 40,
        FEAT_QUARTZ | FEAT_QUARTZ_K => 20,
        _ => 10,
    };
    if twitch > 10 {
        base - (twitch - 10).min(19)
    } else {
        base
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Melt {
    StoneToMud,
    ShatterStone,
    Ring,
    Activation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MeltSources(pub [Melt; 4]);

impl fmt::Display for MeltSources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn melt_sources() -> MeltSources {
    MeltSources([
        Melt::StoneToMud,
        Melt::ShatterStone,
        Melt::Ring,
        Melt::Activation,
    ])
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Roll {
    DoorPause,
    DoorAlternate,
    DigAbort,
}
