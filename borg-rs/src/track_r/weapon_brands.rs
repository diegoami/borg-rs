//! Weapon brands in acid, electricity, fire, cold and poison order.

use super::PATCHED_V17;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_mon_race_flags_h::{
    RF_HURT_COLD, RF_HURT_FIRE, RF_IM_ACID, RF_IM_COLD, RF_IM_ELEC, RF_IM_FIRE, RF_IM_POIS,
};

pub(crate) const WEAK_TRAITS: [u32; 5] =
    [BI_WB_ACID, BI_WB_ELEC, BI_WB_FIRE, BI_WB_COLD, BI_WB_POIS];
pub(crate) const STRONG_TRAITS: [u32; 5] =
    [BI_WB_ACID3, BI_WB_ELEC3, BI_WB_FIRE3, BI_WB_COLD3, BI_WB_POIS3];

const WEAK_INDEX: [usize; 5] = [5, 4, 3, 2, 1];
const STRONG_INDEX: [usize; 5] = [10, 9, 8, 7, 6];
const IMMUNITIES: [u32; 5] = [RF_IM_ACID, RF_IM_ELEC, RF_IM_FIRE, RF_IM_COLD, RF_IM_POIS];
const VULNERABILITIES: [u32; 5] = [0, 0, RF_HURT_FIRE, RF_HURT_COLD, 0];
pub(crate) const ENGINE_BRAND_COUNT: usize = 11;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WeaponBrands {
    pub(crate) weak: [bool; 5],
    pub(crate) strong: [bool; 5],
}

impl WeaponBrands {
    pub(crate) fn from_item(raw: &[bool], patched_v17: bool) -> Self {
        if patched_v17 {
            Self {
                weak: WEAK_INDEX.map(|index| raw[index]),
                strong: STRONG_INDEX.map(|index| raw[index]),
            }
        } else {
            Self {
                weak: std::array::from_fn(|index| raw[index]),
                strong: [false; 5],
            }
        }
    }

    pub(crate) fn present_traits(self) -> impl Iterator<Item = u32> {
        WEAK_TRAITS.into_iter().zip(self.weak)
            .chain(STRONG_TRAITS.into_iter().zip(self.strong))
            .filter_map(|(id, present)| present.then_some(id))
    }

    pub(crate) fn from_traits(tr: impl Fn(u32) -> i32) -> Self {
        Self {
            weak: WEAK_TRAITS.map(|id| tr(id) != 0),
            strong: STRONG_TRAITS.map(|id| PATCHED_V17 && tr(id) != 0),
        }
    }
}

pub(crate) fn expected_engine_brand(index: usize) -> Option<(i32, i32, i32)> {
    let band = |indices: &[usize; 5], multiplier| {
        indices.iter().position(|&i| i == index).map(|i| {
            (IMMUNITIES[i] as i32, VULNERABILITIES[i] as i32, multiplier)
        })
    };
    band(&WEAK_INDEX, 2).or_else(|| band(&STRONG_INDEX, 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patched_v17_wielded_brands_keep_strength_in_the_trait_projection() {
        for (index, expected) in [(6, BI_WB_POIS3), (7, BI_WB_COLD3), (8, BI_WB_FIRE3),
                                  (9, BI_WB_ELEC3), (10, BI_WB_ACID3)] {
            let mut raw = [false; ENGINE_BRAND_COUNT];
            raw[index] = true;
            let equipped: Vec<_> = WeaponBrands::from_item(&raw, true).present_traits().collect();
            assert_eq!(equipped, [expected]);
        }
    }

    #[test]
    fn patched_v17_brand_data_checks_fire_and_cold_vulnerability_for_both_strengths() {
        for (index, expected) in [
            (1, (RF_IM_POIS, 0, 2)), (2, (RF_IM_COLD, RF_HURT_COLD, 2)),
            (3, (RF_IM_FIRE, RF_HURT_FIRE, 2)), (4, (RF_IM_ELEC, 0, 2)),
            (5, (RF_IM_ACID, 0, 2)), (6, (RF_IM_POIS, 0, 3)),
            (7, (RF_IM_COLD, RF_HURT_COLD, 3)), (8, (RF_IM_FIRE, RF_HURT_FIRE, 3)),
            (9, (RF_IM_ELEC, 0, 3)), (10, (RF_IM_ACID, 0, 3)),
        ] {
            assert_eq!(expected_engine_brand(index), Some((expected.0 as i32, expected.1 as i32, expected.2)));
        }
        assert_eq!(expected_engine_brand(0), None);
        assert_eq!(expected_engine_brand(ENGINE_BRAND_COUNT), None);
    }

    #[test]
    fn patched_v17_brand_indices_distinguish_every_element_and_strength() {
        for (index, expected) in [
            (0, None),
            (1, Some((4, 2))), (2, Some((3, 2))), (3, Some((2, 2))),
            (4, Some((1, 2))), (5, Some((0, 2))),
            (6, Some((4, 3))), (7, Some((3, 3))), (8, Some((2, 3))),
            (9, Some((1, 3))), (10, Some((0, 3))),
        ] {
            let mut raw = [false; ENGINE_BRAND_COUNT];
            raw[index] = true;
            let brands = WeaponBrands::from_item(&raw, true);
            assert_eq!(brands.weak, std::array::from_fn(|i| expected == Some((i, 2))));
            assert_eq!(brands.strong, std::array::from_fn(|i| expected == Some((i, 3))));
        }
        let mut legacy = [false; ENGINE_BRAND_COUNT];
        legacy[1] = true;
        let brands = WeaponBrands::from_item(&legacy, false);
        assert_eq!(brands.weak, [false, true, false, false, false]);
        assert_eq!(brands.strong, [false; 5]);
    }
}
