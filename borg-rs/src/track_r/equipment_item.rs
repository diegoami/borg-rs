//! Slot admission, curse markers, weight and identification in equipment notice.

use super::equipment_traits::{cursed_nonartifact, Write};
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::{borg_item_weight, BorgItem};

pub(crate) struct EquipmentItem<'a> {
    item: &'a BorgItem,
    slot: i32,
    needs_id: bool,
}

impl<'a> EquipmentItem<'a> {
    pub(crate) fn from_item(item: &'a BorgItem, slot: i32, needs_id: bool) -> Self {
        Self {
            item,
            slot,
            needs_id,
        }
    }

    pub(super) fn apply(self, mut trait_value: impl FnMut(u32) -> i32) -> SlotNotice {
        let mut out = SlotNotice::default();
        if self.item.iqty == 0 {
            return out;
        }

        if self.item.uncursable {
            out.where_cursed = Some(trait_value(BI_WHERE_CURSED) | BORG_EQUIP as i32);
            out.first_cursed = (trait_value(BI_FIRST_CURSED) == 0).then(|| self.slot + 1);
        }

        if !cursed_nonartifact(self.item) {
            out.weight = Some(i32::from(borg_item_weight(self.item)));
            out.needs_id = self.needs_id;
        }
        out
    }
}

#[derive(Default)]
pub(crate) struct SlotNotice {
    where_cursed: Option<i32>,
    first_cursed: Option<i32>,
    weight: Option<i32>,
    needs_id: bool,
}

impl SlotNotice {
    pub(crate) fn scan_modifiers(&self) -> bool {
        self.weight.is_some()
    }

    pub(crate) fn writes(self) -> impl Iterator<Item = Write> {
        [
            self.where_cursed
                .map(|value| Write::Set(BI_WHERE_CURSED, value)),
            self.first_cursed
                .map(|value| Write::Set(BI_FIRST_CURSED, value)),
            self.weight.map(|value| Write::Add(BI_WEIGHT, value)),
            self.needs_id.then_some(Write::Add(BI_ALL_NEED_ID, 1)),
            self.needs_id.then_some(Write::Add(BI_WORN_NEED_ID, 1)),
        ]
        .into_iter()
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn curse_and_weight_writes_use_the_donor_bindings_and_order() {
        let mut item = blank_item();
        item.uncursable = true;
        item.cursed = true;
        item.iqty = 3;
        item.weight = 101;
        let mut reads = Vec::new();
        let notice = EquipmentItem::from_item(&item, 19, true).apply(|index| {
            reads.push(index);
            match index {
                BI_WHERE_CURSED => 8,
                BI_FIRST_CURSED => 0,
                _ => panic!("unexpected trait read {index}"),
            }
        });
        assert!(notice.scan_modifiers());
        assert_eq!(reads, [BI_WHERE_CURSED, BI_FIRST_CURSED]);
        assert_eq!(
            notice.writes().collect::<Vec<_>>(),
            [
                Write::Set(BI_WHERE_CURSED, 8 | BORG_EQUIP as i32),
                Write::Set(BI_FIRST_CURSED, 20),
                Write::Add(BI_WEIGHT, 303),
                Write::Add(BI_ALL_NEED_ID, 1),
                Write::Add(BI_WORN_NEED_ID, 1),
            ]
        );

        item.iqty = 0;
        let notice = EquipmentItem::from_item(&item, 19, true)
            .apply(|index| panic!("empty slot read trait {index}"));
        assert!(!notice.scan_modifiers());
        assert_eq!(notice.writes().next(), None);
    }
}
