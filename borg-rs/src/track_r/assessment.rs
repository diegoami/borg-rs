//! Terrain input for the first Track R assessment policy.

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
