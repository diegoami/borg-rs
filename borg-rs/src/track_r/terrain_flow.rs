//! Target policy for veins, vault excavation and lighted floors.

use crate::headers::list_terrain_h::{
    FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_RUBBLE,
};
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Vein {
        known: bool,
        gold: i32,
    },
    FarthestStair {
        best: i32,
        distance: i32,
    },
    Glow {
        glowing: bool,
        count: usize,
        capacity: usize,
    },
    VaultRange {
        distance: i32,
        nearness: i32,
    },
    VaultWall {
        feature: u32,
        dig_granite: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Vein { known, gold } => known && gold < 100_000,
            Self::FarthestStair { best, distance } => distance > best,
            Self::Glow {
                glowing,
                count,
                capacity,
            } => glowing && count < capacity,
            Self::VaultRange { distance, nearness } => distance <= nearness,
            Self::VaultWall {
                feature,
                dig_granite,
            } => {
                matches!(
                    feature,
                    FEAT_RUBBLE | FEAT_QUARTZ | FEAT_MAGMA | FEAT_QUARTZ_K | FEAT_MAGMA_K
                ) || (dig_granite && feature == FEAT_GRANITE)
            }
        }
    }
}

pub(crate) fn minimum_vein(twitch: i32) -> u8 {
    if twitch <= 21 {
        FEAT_QUARTZ_K as u8
    } else {
        FEAT_MAGMA_K as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Vein,
    Light,
    Vault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub range: i32,
    pub avoid_unknown: bool,
}

impl fmt::Display for Plan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{{\"range\":{},\"avoid_unknown\":{}}}",
            self.range, self.avoid_unknown
        )
    }
}

impl Route {
    pub(crate) fn plan(self, nearness: i32, viewable: bool) -> Plan {
        match self {
            Self::Vein => Plan {
                range: nearness,
                avoid_unknown: !viewable,
            },
            Self::Light | Self::Vault => Plan {
                range: 250,
                avoid_unknown: false,
            },
        }
    }
}
