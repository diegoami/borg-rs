//! Pure assessments over values captured by the native danger code.

use crate::headers::list_terrain_h::{
    FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_RUBBLE,
};

#[derive(Clone, Copy)]
pub(crate) enum Terrain {
    Granite,
    Vein,
    Rubble,
    Other,
}

impl From<u8> for Terrain {
    fn from(feature: u8) -> Self {
        match u32::from(feature) {
            FEAT_GRANITE => Self::Granite,
            FEAT_MAGMA | FEAT_MAGMA_K | FEAT_QUARTZ | FEAT_QUARTZ_K => Self::Vein,
            FEAT_RUBBLE => Self::Rubble,
            _ => Self::Other,
        }
    }
}

pub(crate) fn wall_like(terrain: Terrain) -> bool {
    matches!(terrain, Terrain::Granite | Terrain::Vein | Terrain::Rubble)
}

#[derive(Clone, Copy)]
pub(crate) struct MonsterDanger {
    pub(crate) physical: i32,
    pub(crate) ranged: i32,
    pub(crate) energy: i32,
    // None means the caller requests full damage. It does not read the
    // spell frequencies in that case.
    pub(crate) spell_frequency: Option<i32>,
}

impl MonsterDanger {
    pub(crate) fn score(self) -> i32 {
        let mut ranged = match self.spell_frequency {
            Some(..=10) => self.ranged * 4 / 10,
            Some(11..=25) => self.ranged * 6 / 10,
            Some(26..=50) => self.ranged * 8 / 10,
            _ => self.ranged,
        };
        if ranged != 0 {
            ranged = ranged * self.energy / 10;
        }
        GridDanger(self.physical.max(ranged)).score()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GridDanger(pub(crate) i32);

impl GridDanger {
    pub(crate) fn score(self) -> i32 {
        self.0.min(2000)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum EvilProtection {
    Inactive,
    NonEvil,
    AgainstEvil {
        player_level: i32,
        monster_level: i32,
    },
}

impl EvilProtection {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Inactive | Self::NonEvil => false,
            Self::AgainstEvil {
                player_level,
                monster_level,
            } => monster_level <= player_level,
        }
    }
}
