//! Book, fuel, and digging-tool counts from the pack scan.
//! See `angband/src/borg/borg-trait.c:2294-2305` and `:2551-2595`.

use super::equipment_traits::{add_i16, Write};
use crate::borg_headers::borg_trait_h::{BI_ADIGGER, BI_AFUEL};
use crate::borg_item::BorgItem;

/// `BORG_DIG` (borg-flow.h) is the minimum skill for carrying a digger.
const BORG_DIG: i32 = 10;

pub(super) fn books(
    counts: &mut [i16],
    quantity: i32,
    can_browse: impl FnOnce() -> bool,
    book_index: impl FnOnce() -> i32,
) {
    if can_browse() {
        add_i16(&mut counts[book_index() as usize], quantity);
    }
}

pub(crate) enum Fuel<'a> {
    Oil { lantern_sval: i32 },
    Torch { torch_sval: i32, item: &'a BorgItem },
}

pub(super) fn fuel(source: Fuel<'_>, equipped: &BorgItem, quantity: i32) -> Option<Write> {
    let fits = match source {
        Fuel::Oil { lantern_sval } => i32::from(equipped.sval) == lantern_sval,
        Fuel::Torch { torch_sval, item } => {
            i32::from(item.sval) == torch_sval
                && item.timeout >= 1
                && i32::from(equipped.sval) == torch_sval
                && equipped.iqty != 0
        }
    };
    fits.then_some(Write::Add(BI_AFUEL, quantity))
}

pub(super) fn digger(item: &BorgItem, digging: impl FnOnce() -> i32) -> Option<Write> {
    if item.value <= 0 || item.cursed || digging() < BORG_DIG {
        return None;
    }
    Some(Write::Add(BI_ADIGGER, i32::from(item.iqty)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    // Inline Rust at c15dc3ba with the original scalar inputs supplied by the test.
    fn donor_book(counts: &mut [i16], quantity: i32, browse: bool, book: usize) {
        if !browse {
            return;
        }
        counts[book] = (i32::from(counts[book]) + quantity) as i16;
    }

    fn donor_fuel(oil: bool, subtype: i32, item: &BorgItem, equipped: &BorgItem) -> Option<Write> {
        if oil {
            if i32::from(equipped.sval) == subtype {
                return Some(Write::Add(BI_AFUEL, i32::from(item.iqty)));
            }
        } else if (i32::from(item.sval) == subtype && item.timeout >= 1)
            && i32::from(equipped.sval) == subtype
            && equipped.iqty != 0
        {
            return Some(Write::Add(BI_AFUEL, i32::from(item.iqty)));
        }
        None
    }

    fn donor_digger(item: &BorgItem, digging: i32) -> Option<Write> {
        if item.value <= 0 {
            return None;
        }
        if item.cursed {
            return None;
        }
        if digging < 10 {
            return None;
        }
        Some(Write::Add(BI_ADIGGER, i32::from(item.iqty)))
    }

    fn trace_supply_inputs(kind: u8, qty: u8, timeout: i16, cursed: bool, value: i32) -> BorgItem {
        let mut item = blank_item();
        item.sval = kind;
        item.iqty = qty;
        item.timeout = timeout;
        item.cursed = cursed;
        item.value = value;
        item
    }

    #[test]
    fn pack_supplies_match_the_inline_donor() {
        for quantity in [0, 1, 7, 255] {
            for browse in [false, true] {
                for index in 0..3 {
                    let mut expected = [17, i16::MAX, i16::MIN];
                    let mut actual = expected;
                    donor_book(&mut expected, quantity, browse, index);
                    books(&mut actual, quantity, || browse, || index as i32);
                    assert_eq!(actual, expected);
                }
            }
            for sval in [3, 4] {
                for timeout in [-1, 0, 1] {
                    let item = trace_supply_inputs(sval, quantity as u8, timeout, false, 1);
                    for equipped_sval in [3, 4] {
                        for equipped_quantity in [0, 1] {
                            let equipped =
                                trace_supply_inputs(equipped_sval, equipped_quantity, 0, false, 0);
                            assert_eq!(
                                fuel(Fuel::Oil { lantern_sval: 4 }, &equipped, quantity),
                                donor_fuel(true, 4, &item, &equipped)
                            );
                            assert_eq!(
                                fuel(
                                    Fuel::Torch {
                                        torch_sval: 4,
                                        item: &item
                                    },
                                    &equipped,
                                    quantity
                                ),
                                donor_fuel(false, 4, &item, &equipped)
                            );
                        }
                    }
                }
            }
            for value in [-1, 0, 1] {
                for cursed in [false, true] {
                    let item = trace_supply_inputs(0, quantity as u8, 0, cursed, value);
                    for skill in [9, 10, 11] {
                        assert_eq!(digger(&item, || skill), donor_digger(&item, skill));
                    }
                }
            }
        }
    }

    #[test]
    fn book_count_skips_unbrowsable_books_and_preserves_wrapping() {
        let mut counts = [i16::MAX, 17];
        books(
            &mut counts,
            2,
            || false,
            || panic!("unbrowsable book queried"),
        );
        assert_eq!(counts, [i16::MAX, 17]);

        books(&mut counts, 2, || true, || 0);
        assert_eq!(counts, [i16::MIN + 1, 17]);
    }

    #[test]
    fn fuel_requires_the_matching_light_and_a_lit_torch_stack() {
        let mut equipped = blank_item();
        equipped.sval = 4;
        assert_eq!(
            fuel(Fuel::Oil { lantern_sval: 4 }, &equipped, 3),
            Some(Write::Add(BI_AFUEL, 3))
        );
        assert_eq!(fuel(Fuel::Oil { lantern_sval: 5 }, &equipped, 3), None);
        let mut torch = blank_item();
        torch.sval = 4;
        torch.timeout = 1;
        assert_eq!(
            fuel(
                Fuel::Torch {
                    torch_sval: 4,
                    item: &torch
                },
                &equipped,
                3
            ),
            None
        );
        equipped.iqty = 1;
        assert_eq!(
            fuel(
                Fuel::Torch {
                    torch_sval: 4,
                    item: &torch
                },
                &equipped,
                3
            ),
            Some(Write::Add(BI_AFUEL, 3))
        );
        torch.timeout = 0;
        assert_eq!(
            fuel(
                Fuel::Torch {
                    torch_sval: 4,
                    item: &torch
                },
                &equipped,
                3
            ),
            None
        );
    }

    #[test]
    fn digger_checks_worth_and_curses_before_digging_skill() {
        let mut item = blank_item();
        item.iqty = 3;
        assert_eq!(
            digger(&item, || panic!("worthless item checked digging")),
            None
        );
        item.value = 1;
        item.cursed = true;
        assert_eq!(
            digger(&item, || panic!("cursed item checked digging")),
            None
        );
        item.cursed = false;
        assert_eq!(digger(&item, || 9), None);
        assert_eq!(digger(&item, || 10), Some(Write::Add(BI_ADIGGER, 3)));
    }
}
