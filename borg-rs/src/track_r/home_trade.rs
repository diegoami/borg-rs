//! Eligibility and power comparisons for home withdrawals and deposits.

use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_store::BORG_HOME;
use crate::borg_store_buy::BoughtItem;

pub(super) fn grab_has_room(hole: i32, pack_slots: impl FnOnce() -> i32) -> bool {
    hole != -1 && hole + 1 < pack_slots()
}

pub(crate) fn grab_candidate(
    item: &borg_item,
    sales: impl Iterator<Item = (i32, i32, i32)>,
) -> bool {
    if item.iqty == 0 {
        return false;
    }
    // The donor scans the entire history even after a match.
    let mut recently_sold = false;
    for sale in sales {
        recently_sold |= sale == (i32::from(item.tval), i32::from(item.sval), BORG_HOME as i32);
    }
    !recently_sold
}

pub(super) fn existing_swap_slot(slot: i32, value: i32) -> Option<i32> {
    (slot > 0 && value > 0).then(|| slot - 1)
}

pub(crate) fn swap_candidate(quantity: u8, matches_slot: impl FnOnce() -> bool) -> bool {
    super::decide(super::Entry::HomeSwapCandidate, || {
        quantity != 0 && matches_slot()
    })
}

pub(crate) struct BestWare {
    power: i32,
    ware: Option<i32>,
}

impl BestWare {
    pub(crate) fn new(power: i32) -> Self {
        Self { power, ware: None }
    }

    pub(crate) fn consider_grab(&mut self, ware: i32, power: i32) {
        super::decide(super::Entry::HomeConsiderGrab, || {
            if power >= self.power {
                self.power = power;
                self.ware = Some(ware);
            }
        })
    }

    pub(crate) fn consider_swap(&mut self, ware: i32, power: i32) {
        super::decide(super::Entry::HomeConsiderSwap, || {
            if power > self.power {
                self.power = power;
                self.ware = Some(ware);
            }
        })
    }

    pub(crate) fn grab_ware(&self) -> Option<i32> {
        self.ware
    }

    pub(crate) fn swap_ware(&self, current_power: impl FnOnce() -> i32) -> Option<i32> {
        super::decide(super::Entry::HomeSwapWare, || {
            self.ware.filter(|_| self.power > current_power())
        })
    }
}

pub(super) fn deposit_candidate(
    item: &borg_item,
    is_swap: impl FnOnce() -> bool,
    randarts: impl FnOnce() -> bool,
    mut purchases: impl Iterator<Item = BoughtItem>,
) -> bool {
    if item.iqty == 0 || !item.aware || is_swap() {
        return false;
    }
    if (randarts() && item.art_idx != 0 && !item.ident) || item.value == 0 {
        return false;
    }
    !purchases.any(|purchase| {
        purchase.store == BORG_HOME as i32
            && purchase.tval == i32::from(item.tval)
            && purchase.sval == i32::from(item.sval)
            && purchase.pval == i32::from(item.pval)
    })
}

pub(crate) fn increases_home_power(with_item: i32, empty: i32) -> bool {
    super::decide(super::Entry::HomeIncreasesPower, || with_item > empty)
}

pub(crate) fn preserves_player_power(without_item: i32, current: i32) -> bool {
    super::decide(super::Entry::HomePreservesPower, || without_item >= current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn withdrawals_preserve_room_rules_and_distinct_tie_breaks() {
        assert!(!grab_has_room(-1, || panic!("no first slot")));
        assert!(!grab_has_room(8, || 9));
        assert!(grab_has_room(8, || 10));
        assert_eq!(existing_swap_slot(0, 7), None);
        assert_eq!(existing_swap_slot(1, 0), None);
        assert_eq!(existing_swap_slot(3, 10), Some(2));
        assert!(!swap_candidate(0, || panic!(
            "empty ware has no slot query"
        )));
        assert!(!swap_candidate(1, || false));

        let mut best = BestWare::new(100);
        assert_eq!(best.swap_ware(|| panic!("no candidate")), None);
        best.consider_grab(1, 100);
        best.consider_grab(2, 100);
        best.consider_grab(3, 99);
        assert_eq!(best.grab_ware(), Some(2));

        let mut best = BestWare::new(100);
        best.consider_swap(1, 100);
        assert_eq!(best.swap_ware(|| panic!("tie rejected")), None);
        best.consider_swap(2, 101);
        best.consider_swap(3, 101);
        assert_eq!(best.swap_ware(|| 101), None);
        assert_eq!(best.swap_ware(|| 100), Some(2));
    }

    #[test]
    fn home_sale_and_purchase_history_match_different_item_fields() {
        let home = BORG_HOME as i32;
        let item = borg_item {
            iqty: 1,
            aware: true,
            tval: 7,
            sval: 8,
            pval: 9,
            value: 100,
            ..blank_item()
        };
        let sales = [(7, 8, home), (7, 8, 1)];
        let mut visited = 0;
        assert!(!grab_candidate(
            &item,
            sales.into_iter().inspect(|_| visited += 1)
        ));
        assert_eq!(visited, 2);
        assert!(grab_candidate(&item, [(7, 8, 1)].into_iter()));

        let purchase = BoughtItem {
            tval: 7,
            sval: 8,
            pval: 9,
            store: home,
        };
        assert!(!deposit_candidate(
            &item,
            || false,
            || false,
            [purchase].into_iter()
        ));
        let other_charges = BoughtItem {
            pval: 8,
            ..purchase
        };
        assert!(deposit_candidate(
            &item,
            || false,
            || false,
            [other_charges].into_iter()
        ));
        assert!(!deposit_candidate(
            &item,
            || true,
            || panic!("swap exits first"),
            std::iter::empty()
        ));
        assert!(!deposit_candidate(
            &borg_item { art_idx: 1, ..item },
            || false,
            || true,
            std::iter::empty()
        ));
        assert!(!increases_home_power(100, 100));
        assert!(increases_home_power(101, 100));
        assert!(preserves_player_power(100, 100));
        assert!(!preserves_player_power(99, 100));
    }
}
