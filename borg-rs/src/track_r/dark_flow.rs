//! Candidate and route policy for exploring unknown or useful grids.

use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_NONE, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE,
};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Unknown,
    Vein,
    VaultWall,
    Rubble,
    Door,
    Ignore,
}

impl fmt::Display for Target {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn target(feature: u32) -> Target {
    match feature {
        FEAT_NONE => Target::Unknown,
        FEAT_MAGMA_K | FEAT_QUARTZ_K if !super::PATCHED_V19 => Target::Vein,
        FEAT_GRANITE | FEAT_MAGMA | FEAT_QUARTZ => Target::VaultWall,
        FEAT_RUBBLE => Target::Rubble,
        FEAT_CLOSED => Target::Door,
        _ => Target::Ignore,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Start {
        rune_sea: bool,
        morgoth: bool,
    },
    Vein {
        confused: bool,
        gold: i32,
        lit: bool,
    },
    VaultWall {
        confused: bool,
        vault: bool,
    },
    VaultEdge {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Rubble {
        weak: bool,
    },
    Door {
        breeder: bool,
        closed_by_borg: bool,
    },
    Reachable {
        known: bool,
        floor: bool,
    },
    FarthestStair {
        best: i32,
        distance: i32,
    },
    Dungeon {
        depth: i32,
        panel: bool,
        vault: bool,
    },
    RadiusPoint {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    RadiusTarget {
        unknown: bool,
        visible: bool,
    },
    Terrain {
        floor: bool,
        lava: bool,
        fire_immune: bool,
    },
    CheckTrap {
        trap: bool,
        avoidance: i32,
        hp: i32,
        scary: bool,
    },
    Trap {
        hp: i32,
        clumsy: bool,
    },
    DirectRisk {
        danger: i32,
        fear: i32,
    },
    DirectCost {
        current: i32,
        step: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Start { rune_sea, morgoth } => !rune_sea || !morgoth,
            Self::Vein {
                confused,
                gold,
                lit,
            } => !confused && gold < 100_000 && lit,
            Self::VaultWall { confused, vault } => !confused && vault,
            Self::VaultEdge {
                x,
                y,
                width,
                height,
            } => (2..width - 1).contains(&x) && (2..height - 1).contains(&y),
            Self::Rubble { weak } => !weak,
            Self::Door {
                breeder,
                closed_by_borg,
            } => !breeder || !closed_by_borg,
            Self::Reachable { known, floor } => known && floor,
            Self::FarthestStair { best, distance } => distance > best,
            Self::Dungeon {
                depth,
                panel,
                vault,
            } => depth != 0 && !(panel && vault),
            Self::RadiusPoint {
                x,
                y,
                width,
                height,
            } => (1..=width - 2).contains(&x) && (1..=height - 2).contains(&y),
            Self::RadiusTarget { unknown, visible } => unknown && visible,
            Self::Terrain {
                floor,
                lava,
                fire_immune,
            } => floor && (!lava || fire_immune),
            Self::CheckTrap {
                trap,
                avoidance,
                hp,
                scary,
            } => trap && avoidance <= hp && !scary,
            Self::Trap { hp, clumsy } => hp >= 60 && !clumsy,
            Self::DirectRisk { danger, fear } => danger <= fear,
            Self::DirectCost { current, step } => current > step,
        }
    }
}

pub(crate) fn clumsy(physical: i32, magical: i32, level: i32) -> bool {
    let required = if level < 10 {
        45
    } else if level < 20 {
        30
    } else {
        return false;
    };
    physical.min(magical) < required
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Torch,
    TorchEdge,
    Local,
    Panel,
    Level,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub &'static [Method]);

impl fmt::Display for Methods {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods(near: bool) -> Methods {
    use Method::*;
    if near {
        Methods(&[Torch, TorchEdge, Local])
    } else {
        Methods(&[Panel, Level])
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Extent {
    TorchEdge { light: i32 },
    LocalScan,
    PanelScan,
    LocalSpread,
    PanelSpread { level: i32, leash: i32 },
    LevelSpread { level: i32, brave: bool, leash: i32 },
}

impl Extent {
    pub(crate) fn distance(self) -> i32 {
        match self {
            Self::TorchEdge { light } => light + 1,
            Self::LocalScan => 4,
            Self::PanelScan => 11,
            Self::LocalSpread => 5,
            Self::PanelSpread { level, leash } if level < 15 => leash,
            Self::LevelSpread {
                level,
                brave: true,
                leash,
            } if level <= 30 => leash,
            Self::PanelSpread { .. } | Self::LevelSpread { .. } => 250,
        }
    }
}
