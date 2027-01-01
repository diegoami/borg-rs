//! Device charge and pval rules used during item analysis.
//!
//! Patched-v16 donor: `angband/src/borg/borg-item-analyze.c`, lines 557–595.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.

use crate::borg_item::BorgItem;
use crate::headers::list_tvals_h::{TV_ROD, TV_STAFF, TV_WAND};

/// Interpret pval from the known view and, for devices, the live object.
/// The callbacks preserve the donor reads, including the initial pval read
/// for identified devices whose charge rule subsequently replaces it.
pub(crate) fn resolve_pval(
    item: &BorgItem,
    observed_pval: impl Fn() -> i16,
    real_pval: impl FnOnce() -> i16,
    timeout: impl FnOnce() -> i16,
    recharge_base: impl FnOnce() -> i32,
) -> i16 {
    let pval = if item.ident { observed_pval() } else { item.pval };

    match u32::from(item.tval) {
        TV_ROD if item.iqty == 1 => i16::from(timeout() == 0),
        TV_ROD => {
            let time = match recharge_base() {
                0 => 1,
                time => time,
            };
            // Round up the number of rods still charging.
            let charging = i32::from(timeout()).wrapping_add(time.wrapping_sub(1)).wrapping_div(time);
            i16::from(charging < i32::from(item.iqty))
        }
        TV_STAFF | TV_WAND => {
            let charges = if item.ident { real_pval() } else { 1 };
            if !item.aware && observed_pval() == 0 { 0 } else { charges }
        }
        _ => pval,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn rod_pval_distinguishes_ready_charging_and_zero_base_stacks() {
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_ROD as u8;
        item.iqty = 1;
        let unavailable = || panic!("unexpected field read");
        assert_eq!(resolve_pval(&item, unavailable, unavailable, || 0, || panic!("single rod")), 1);
        assert_eq!(resolve_pval(&item, unavailable, unavailable, || 9, || panic!("single rod")), 0);

        item.iqty = 3;
        for (base, timeout, expected) in [(5, 10, 1), (5, 11, 0), (0, 2, 1), (0, 3, 0)] {
            let reads = RefCell::new(Vec::new());
            let actual = resolve_pval(
                &item, unavailable, unavailable,
                || { reads.borrow_mut().push("timeout"); timeout },
                || { reads.borrow_mut().push("base"); base },
            );
            assert_eq!(actual, expected);
            assert_eq!(*reads.borrow(), ["base", "timeout"]);
        }
    }

    #[test]
    fn staff_and_wand_pval_preserve_known_and_empty_read_order() {
        let mut item = crate::borg_item::blank_item();
        for tval in [TV_STAFF, TV_WAND] {
            item.tval = tval as u8;
            let reads = RefCell::new(Vec::new());
            let resolve = |item: &BorgItem, observed| {
                reads.borrow_mut().clear();
                resolve_pval(
                    item,
                    || { reads.borrow_mut().push("observed"); observed },
                    || { reads.borrow_mut().push("real"); 8 },
                    || panic!("no timeout"),
                    || panic!("no recharge base"),
                )
            };

            item.ident = false;
            item.aware = true;
            assert_eq!(resolve(&item, 0), 1);
            assert!(reads.borrow().is_empty());
            item.aware = false;
            assert_eq!(resolve(&item, 1), 1);
            assert_eq!(*reads.borrow(), ["observed"]);
            assert_eq!(resolve(&item, 0), 0);
            assert_eq!(resolve(&item, -1), 1);
            item.ident = true;
            assert_eq!(resolve(&item, 0), 0);
            assert_eq!(*reads.borrow(), ["observed", "real", "observed"]);
            item.aware = true;
            assert_eq!(resolve(&item, 0), 8);
            assert_eq!(*reads.borrow(), ["observed", "real"]);
        }
    }

    #[test]
    fn non_device_pval_uses_the_known_view_only_when_identified() {
        let mut item = crate::borg_item::blank_item();
        item.pval = -5;
        let unused = || panic!("unexpected field read");
        assert_eq!(resolve_pval(&item, unused, unused, unused, || panic!("not a device")), -5);
        item.ident = true;
        assert_eq!(resolve_pval(&item, || -2, unused, unused, || panic!("not a device")), -2);
    }
}
