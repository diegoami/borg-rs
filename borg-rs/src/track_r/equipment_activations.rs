//! Activation counts and the Staff of the Magi bonus from equipped items.

use core::ops::Range;

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::BI_ASTFMAGI;
use crate::borg_item::BorgItem;
use crate::borg_item_activation::ActivationIds;

pub(crate) struct EquipmentActivations<'a> {
    equipment: &'a [BorgItem],
    staff_magi: usize,
}

impl<'a> EquipmentActivations<'a> {
    pub(crate) fn from_sources(
        items: &'a [BorgItem],
        equipment_slots: Range<usize>,
        activations: &ActivationIds,
    ) -> Self {
        Self {
            equipment: &items[equipment_slots],
            staff_magi: activations.staff_magi as usize,
        }
    }

    /// The donor counts every nonzero activation ID before checking the
    /// resulting Staff of the Magi count. Quantity and charge are irrelevant
    /// to this pass, including for hypothetical equipment.
    pub(super) fn apply(self, counts: &mut [i32]) -> Option<Write> {
        for item in self.equipment {
            let activation = item.activ_idx;
            if activation != 0 {
                counts[activation as usize] += 1;
            }
        }

        (counts[self.staff_magi] != 0).then_some(Write::Add(BI_ASTFMAGI, 10))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn equipment_activations_bind_slots_ids_and_bonus() {
        let mut items = [blank_item(); 14];
        items[0].activ_idx = 1; // Pack
        items[1].activ_idx = 3; // First equipment slot, zero quantity
        items[2].activ_idx = 5;
        items[2].iqty = 6;
        items[2].timeout = 9;
        items[12].activ_idx = 3; // Last equipment slot
        items[13].activ_idx = 2; // Quiver
        let activations = ActivationIds {
            staff_magi: 3,
            staff_holy: 4,
            ..ActivationIds::default()
        };
        let mut counts = [11, 0, 0, 0, 0, 2];

        let write = crate::track_r::equipment_activations(
            EquipmentActivations::from_sources(&items, 1..13, &activations),
            &mut counts,
        );

        assert_eq!(counts, [11, 0, 0, 2, 0, 3]);
        assert_eq!(write, Some(Write::Add(BI_ASTFMAGI, 10)));
    }

    #[test]
    fn equipment_activations_test_the_final_magi_count_for_nonzero() {
        let mut items = [blank_item(); 1];
        items[0].activ_idx = 2;
        let activations = ActivationIds {
            staff_magi: 2,
            ..ActivationIds::default()
        };
        let input = || EquipmentActivations::from_sources(&items, 0..1, &activations);
        let mut counts = [0, 0, -2];
        assert_eq!(
            input().apply(&mut counts),
            Some(Write::Add(BI_ASTFMAGI, 10))
        );
        assert_eq!(counts, [0, 0, -1]);
        assert_eq!(input().apply(&mut counts), None);
        assert_eq!(counts, [0, 0, 0]);
    }

    // Activation block from borg_notice_equipment at a5c5869e.
    fn donor(
        items: &[BorgItem],
        wield: usize,
        total: usize,
        counts: &mut [i32],
        staff_magi: i32,
        astfmagi: &mut i32,
    ) {
        for i in wield..total {
            let a = items[i].activ_idx;
            if a != 0 {
                counts[a as usize] += 1;
            }
        }

        if counts[staff_magi as usize] != 0 {
            *astfmagi += 10;
        }
    }

    #[test]
    fn equipment_activations_match_the_donor_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328fu64;
        let mut next = |modulus| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % modulus
        };
        let mut items = [blank_item(); 17];
        for case in 0..30_000 {
            let wield = next(6) as usize;
            let total = wield + 12;
            for item in &mut items {
                item.activ_idx = next(16) as i32;
                item.iqty = next(9) as u8;
            }
            let activations = ActivationIds {
                staff_magi: next(16) as i32,
                staff_holy: next(16) as i32,
                ..ActivationIds::default()
            };
            let mut actual = std::array::from_fn::<_, 16, _>(|_| next(5) as i32 - 2);
            let mut expected = actual;
            let before = next(20) as i32 - 10;
            let mut expected_bonus = before;
            donor(
                &items,
                wield,
                total,
                &mut expected,
                activations.staff_magi,
                &mut expected_bonus,
            );

            let write = EquipmentActivations::from_sources(&items, wield..total, &activations)
                .apply(&mut actual);
            let expected_write = (expected_bonus != before)
                .then_some(Write::Add(BI_ASTFMAGI, expected_bonus - before));
            assert_eq!(actual, expected, "activation counts, case {case}");
            assert_eq!(
                write, expected_write,
                "Staff of the Magi write, case {case}"
            );
        }
    }
}
