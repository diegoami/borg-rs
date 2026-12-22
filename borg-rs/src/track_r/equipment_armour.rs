//! Equipped armour and non-weapon combat bonuses.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{BI_ARMOR, BI_TODAM, BI_TOHIT};
use crate::borg_item::BorgItem;

pub(crate) struct EquipmentArmour<'a> {
    item: &'a BorgItem,
    slot: i32,
    wield: i32,
}

pub(crate) struct Bonuses {
    adjusted_to_a: Option<i16>,
    armour: [Write; 2],
    combat: Option<[Write; 2]>,
}

impl<'a> EquipmentArmour<'a> {
    pub(crate) fn from_item(item: &'a BorgItem, slot: i32, wield: i32) -> Self {
        Self { item, slot, wield }
    }

    pub(super) fn bonuses(self) -> Bonuses {
        let item = self.item;
        let ac = i32::from(item.ac);
        // Discourage heavy, non-protective equipment that the Borg can misread.
        let adjusted_to_a =
            (item.art_idx == 0 && item.ego_idx == 0 && ac >= 1 && i32::from(item.to_a) + ac <= 0)
                .then_some(-20);
        let combat = (self.slot != self.wield && self.slot != self.wield + 1).then(|| {
            [
                Write::Add(BI_TOHIT, i32::from(item.to_h)),
                Write::Add(BI_TODAM, i32::from(item.to_d)),
            ]
        });
        Bonuses {
            adjusted_to_a,
            armour: [
                Write::Add(BI_ARMOR, ac),
                Write::Add(BI_ARMOR, i32::from(adjusted_to_a.unwrap_or(item.to_a))),
            ],
            combat,
        }
    }
}

impl Bonuses {
    pub(crate) fn apply(self, item: &mut BorgItem, mut write: impl FnMut(Write)) {
        if let Some(to_a) = self.adjusted_to_a {
            item.to_a = to_a;
        }
        for change in self
            .armour
            .into_iter()
            .chain(self.combat.into_iter().flatten())
        {
            write(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    // Original block at 935d81b6, with return replacing continue and writes recorded.
    fn donor(item: &mut BorgItem, i: i32, wield: i32, mut write: impl FnMut(Write)) {
        /* HACK: Net-zero The borg will miss read acid damaged items such as
         * Leather Gloves [2,-2] and falsely assume they help his power.
         * this hack rewrites the bonus to an extremely negative value
         * thus encouraging him to remove the non-helpful-non-harmful but
         * heavy-none-the-less item.
         */
        if (item.art_idx == 0 && item.ego_idx == 0)
            && item.ac >= 1
            && i32::from(item.to_a) + i32::from(item.ac) <= 0
        {
            item.to_a = -20;
        }

        /* Modify the base armor class */
        write(Write::Add(BI_ARMOR, i32::from(item.ac)));

        /* Apply the bonuses to armor class */
        write(Write::Add(BI_ARMOR, i32::from(item.to_a)));

        /* Do not apply "weapon" bonuses */
        if i == wield {
            return;
        }

        /* Do not apply "bow" bonuses */
        if i == wield + 1 {
            return;
        }

        /* Apply the bonuses to hit/damage */
        write(Write::Add(BI_TOHIT, i32::from(item.to_h)));
        write(Write::Add(BI_TODAM, i32::from(item.to_d)));
    }

    #[test]
    fn equipment_armour_matches_donor_item_and_ordered_writes() {
        let mut seed = 0x7f32_884c_847b_7711_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let mut item = blank_item();
            item.art_idx = (next() % 3) as u8;
            item.ego_idx = (next() % 3) as u8;
            let ac = next() as i16;
            let to_a = next() as i16;
            // Cycle through all nine boundary pairs for half of the cases.
            if case % 2 == 0 {
                item.ac = ((case / 2) % 3) as i16;
                item.to_a = -item.ac + ((case / 6) % 3) as i16 - 1;
            } else {
                item.ac = ac;
                item.to_a = to_a;
            }
            item.to_h = next() as i16;
            item.to_d = next() as i16;
            let wield = (next() % 40) as i32;
            let slot = wield + (next() % 12) as i32;
            let mut original = item.clone();
            let mut expected = Vec::new();
            let mut actual = Vec::new();

            donor(&mut original, slot, wield, |write| expected.push(write));
            super::super::equipment_armour(EquipmentArmour::from_item(&item, slot, wield))
                .apply(&mut item, |write| actual.push(write));

            assert_eq!(item.to_a, original.to_a, "case {case}");
            assert_eq!(actual, expected, "case {case}");
        }
    }

    #[test]
    fn equipment_armour_preserves_net_zero_exception_and_slot_boundaries() {
        let wield = 3;
        for (slot, artefact, ego, ac, to_a, adjusted_to_a) in [
            (wield, 0, 0, 2, -2, -20),
            (wield + 1, 0, 0, 2, -3, -20),
            (wield + 2, 0, 0, 2, -1, -1),
            (wield + 2, 0, 0, 1, -1, -20),
            (wield + 2, 0, 0, 1, 0, 0),
            (wield + 2, 1, 0, 2, -2, -2),
            (wield + 2, 0, 1, 2, -2, -2),
            (wield + 2, 0, 0, 0, -2, -2),
        ] {
            let mut item = blank_item();
            item.art_idx = artefact;
            item.ego_idx = ego;
            item.ac = ac;
            item.to_a = to_a;
            item.to_h = 13;
            item.to_d = -7;
            let mut actual = Vec::new();
            let mut expected = vec![
                Write::Add(BI_ARMOR, i32::from(ac)),
                Write::Add(BI_ARMOR, i32::from(adjusted_to_a)),
            ];
            if slot == wield + 2 {
                expected.extend([Write::Add(BI_TOHIT, 13), Write::Add(BI_TODAM, -7)]);
            }
            EquipmentArmour::from_item(&item, slot, wield)
                .bonuses()
                .apply(&mut item, |write| actual.push(write));
            assert_eq!(item.to_a, adjusted_to_a);
            assert_eq!(actual, expected);
        }
    }
}
