//! Main-weapon traits and the bare-hands reset in the equipment notice.

use super::equipment_traits::{cursed_nonartifact, heavy_penalty, Write};
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;

#[derive(Clone, Copy)]
struct WeaponValues {
    to_hit: i16,
    to_dam: i16,
    identified: bool,
    dice: u8,
    sides: u8,
    weight: i16,
}

impl WeaponValues {
    const BARE_HANDS: Self = Self {
        to_hit: 0,
        to_dam: 0,
        identified: true,
        dice: 0,
        sides: 0,
        weight: 0,
    };
}

pub(crate) struct MainWeapon {
    values: WeaponValues,
    present: bool,
    bare_hands: bool,
    hold: i32,
}

impl MainWeapon {
    pub(crate) fn from_item(item: &BorgItem, hold: i32) -> Self {
        Self {
            values: WeaponValues {
                to_hit: item.to_h,
                to_dam: item.to_d,
                identified: item.ident,
                dice: item.dd,
                sides: item.ds,
                weight: item.weight,
            },
            present: item.iqty != 0,
            bare_hands: item.iqty == 0 || cursed_nonartifact(item),
            hold,
        }
    }

    pub(super) fn apply(self) -> WeaponTraits {
        let reset = self.bare_hands.then_some(WeaponValues::BARE_HANDS);
        let values = reset.unwrap_or(self.values);
        let weight_in_pounds = i32::from(values.weight) / 10;
        let heavy_penalty = heavy_penalty(self.hold, weight_in_pounds);
        WeaponTraits {
            values,
            reset,
            heavy_penalty,
            held_weight: (self.present && heavy_penalty.is_none()).then_some(weight_in_pounds),
        }
    }
}

pub(crate) struct WeaponTraits {
    values: WeaponValues,
    reset: Option<WeaponValues>,
    heavy_penalty: Option<i32>,
    held_weight: Option<i32>,
}

impl WeaponTraits {
    /// Apply the donor's item writes before publishing the traits. Quantity,
    /// subtype, flags and modifiers still belong to the original item.
    pub(crate) fn reset_item(&self, item: &mut BorgItem) {
        if let Some(values) = self.reset {
            item.ds = values.sides;
            item.dd = values.dice;
            item.to_d = values.to_dam;
            item.to_h = values.to_hit;
            item.weight = values.weight;
            item.ident = values.identified;
        }
    }

    pub(crate) fn writes(&self) -> impl Iterator<Item = Write> {
        [
            Some(Write::Set(BI_WTOHIT, i32::from(self.values.to_hit))),
            Some(Write::Set(BI_WTODAM, i32::from(self.values.to_dam))),
            Some(Write::Set(BI_WID, i32::from(self.values.identified))),
            Some(Write::Set(BI_WDD, i32::from(self.values.dice))),
            Some(Write::Set(BI_WDS, i32::from(self.values.sides))),
            self.heavy_penalty.map(|_| Write::Set(BI_HEAVYWEPON, 1)),
            self.heavy_penalty
                .map(|penalty| Write::Add(BI_TOHIT, penalty)),
        ]
        .into_iter()
        .flatten()
    }

    /// The donor calculates blows after writing the weapon traits and only
    /// on the held branch. A cursed item can still be held after its reset.
    pub(crate) fn held_writes(&self, calc_blows: impl FnOnce() -> i32) -> Option<[Write; 2]> {
        self.held_weight.map(|weight| {
            [
                Write::Set(BI_BLOWS, calc_blows()),
                Write::Add(BI_DIG, weight),
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn distinct_weapon_fields_feed_ordered_donor_writes() {
        let mut item = blank_item();
        item.iqty = 2;
        item.weight = 79;
        item.to_h = -3;
        item.to_d = 5;
        item.dd = 7;
        item.ds = 11;
        item.ident = true;

        let heavy = MainWeapon::from_item(&item, 6).apply();
        assert_eq!(
            heavy.writes().collect::<Vec<_>>(),
            [
                Write::Set(BI_WTOHIT, -3),
                Write::Set(BI_WTODAM, 5),
                Write::Set(BI_WID, 1),
                Write::Set(BI_WDD, 7),
                Write::Set(BI_WDS, 11),
                Write::Set(BI_HEAVYWEPON, 1),
                Write::Add(BI_TOHIT, -2),
            ],
        );
        assert_eq!(
            heavy.held_writes(|| panic!("read blows for a heavy weapon")),
            None
        );

        let held = MainWeapon::from_item(&item, 7).apply();
        assert_eq!(
            held.held_writes(|| 13),
            Some([Write::Set(BI_BLOWS, 13), Write::Add(BI_DIG, 7)]),
        );
    }
}
