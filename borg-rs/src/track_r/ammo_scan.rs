//! Inventory counts and enchantment eligibility for one pack or quiver stack.
//! The corresponding C scan is in `angband/src/borg/borg-trait.c:1120-1162`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_AMISSILES_CURSED, BI_AMISSILES_SPECIAL, BI_AMMO_COUNT, BI_AMMO_TVAL,
    BI_FIRST_CURSED, BI_QUIVER_SLOTS, BI_WEIGHT, BI_WHERE_CURSED, BORG_QUILL,
};
use crate::borg_item::{borg_item_weight, BorgItem};

/// Return whether the inventory adapter should check this stack for enchantment.
pub(super) fn observe<S>(
    state: &mut S,
    item: &BorgItem,
    slot: i32,
    quiver_start: impl FnOnce() -> i32,
    mut trait_value: impl FnMut(&S, u32) -> i32,
    mut write: impl FnMut(&mut S, Write),
) -> bool {
    if item.iqty == 0 {
        return false;
    }

    let quantity = i32::from(item.iqty);
    if slot >= quiver_start() {
        write(state, Write::Add(BI_QUIVER_SLOTS, 1));
    }
    write(
        state,
        Write::Add(BI_WEIGHT, i32::from(borg_item_weight(item))),
    );
    write(state, Write::Add(BI_AMMO_COUNT, quantity));
    if i32::from(item.tval) != trait_value(state, BI_AMMO_TVAL) {
        return false;
    }

    write(state, Write::Add(BI_AMISSILES, quantity));
    if item.uncursable {
        let cursed_locations = trait_value(state, BI_WHERE_CURSED);
        write(
            state,
            Write::Set(BI_WHERE_CURSED, cursed_locations | BORG_QUILL as i32),
        );
        if trait_value(state, BI_FIRST_CURSED) == 0 {
            write(state, Write::Set(BI_FIRST_CURSED, slot + 1));
        }
        write(state, Write::Add(BI_AMISSILES_CURSED, quantity));
        return false;
    }

    if item.ego_idx != 0 {
        write(state, Write::Add(BI_AMISSILES_SPECIAL, quantity));
    }
    item.value > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Event {
        QuiverStart,
        Read(u32),
        Write(Write),
    }

    struct RecordingTraits {
        values: [i32; crate::borg_headers::borg_trait_h::BI_MAX as usize],
        events: Rc<RefCell<Vec<Event>>>,
    }

    impl RecordingTraits {
        fn read(&self, index: u32) -> i32 {
            self.events.borrow_mut().push(Event::Read(index));
            self.values[index as usize]
        }

        fn write(&mut self, write: Write) {
            self.events.borrow_mut().push(Event::Write(write));
            match write {
                Write::Set(index, value) => self.values[index as usize] = value,
                Write::Add(index, value) => self.values[index as usize] += value,
            }
        }
    }

    // Inline scan at 490ffcc3, with accesses traced. Patched C reference:
    // angband/src/borg/borg-trait.c:1120-1162.
    fn donor(
        traits: &mut RecordingTraits,
        item: &BorgItem,
        slot: i32,
        quiver_start: impl FnOnce() -> i32,
    ) -> bool {
        if item.iqty == 0 {
            return false;
        }
        let iqty = i32::from(item.iqty);
        if slot >= quiver_start() {
            traits.write(Write::Add(BI_QUIVER_SLOTS, 1));
        }
        traits.write(Write::Add(BI_WEIGHT, i32::from(borg_item_weight(item))));
        traits.write(Write::Add(BI_AMMO_COUNT, iqty));
        if i32::from(item.tval) != traits.read(BI_AMMO_TVAL) {
            return false;
        }
        traits.write(Write::Add(BI_AMISSILES, iqty));
        if item.uncursable {
            let locations = traits.read(BI_WHERE_CURSED) | BORG_QUILL as i32;
            traits.write(Write::Set(BI_WHERE_CURSED, locations));
            if traits.read(BI_FIRST_CURSED) == 0 {
                traits.write(Write::Set(BI_FIRST_CURSED, slot + 1));
            }
            traits.write(Write::Add(BI_AMISSILES_CURSED, iqty));
            return false;
        }
        if item.ego_idx != 0 {
            traits.write(Write::Add(BI_AMISSILES_SPECIAL, iqty));
        }
        if item.value <= 0 {
            return false;
        }
        true
    }

    fn trace(item: &BorgItem, slot: i32, ammo_tval: i32, first_cursed: i32) -> (bool, Vec<Event>) {
        let events = RefCell::new(Vec::new());
        let reached = crate::track_r::ammo_scan(
            &mut (),
            item,
            slot,
            || {
                events.borrow_mut().push(Event::QuiverStart);
                35
            },
            |_, trait_index| {
                events.borrow_mut().push(Event::Read(trait_index));
                match trait_index {
                    BI_AMMO_TVAL => ammo_tval,
                    BI_WHERE_CURSED => 1,
                    BI_FIRST_CURSED => first_cursed,
                    _ => panic!("unexpected trait read: {trait_index}"),
                }
            },
            |_, write| events.borrow_mut().push(Event::Write(write)),
        );
        (reached, events.into_inner())
    }

    #[test]
    fn ammo_scan_matches_the_inline_donor() {
        let mut seed = 0x134e_7e51_6c0a_cb28_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let mut item = blank_item();
            item.iqty = (next() % 6) as u8;
            item.tval = 16 + (next() % 3) as u8;
            item.weight = [i16::MIN, i16::MAX, next() as i16][case % 3];
            item.value = (next() % 11) as i32 - 5;
            item.ego_idx = (next() % 3) as u8;
            item.uncursable = next() % 2 == 0;
            let slot = (next() % 40) as i32;
            let boundary = 30 + (next() % 8) as i32;
            let mut traits = RecordingTraits {
                values: [(next() % 100) as i32; crate::borg_headers::borg_trait_h::BI_MAX as usize],
                events: Rc::default(),
            };
            traits.values[BI_AMMO_TVAL as usize] = 16 + (next() % 3) as i32;
            traits.values[BI_FIRST_CURSED as usize] = [0, 7, 39][(next() % 3) as usize];
            traits.values[BI_WHERE_CURSED as usize] = [0, 1, 4, 0x8004][(next() % 4) as usize];

            let mut expected = RecordingTraits {
                values: traits.values,
                events: Rc::default(),
            };
            let donor_events = Rc::clone(&expected.events);
            let expected_handoff = donor(&mut expected, &item, slot, || {
                donor_events.borrow_mut().push(Event::QuiverStart);
                boundary
            });
            let actual_events = Rc::clone(&traits.events);
            let actual_handoff = crate::track_r::ammo_scan(
                &mut traits,
                &item,
                slot,
                || {
                    actual_events.borrow_mut().push(Event::QuiverStart);
                    boundary
                },
                RecordingTraits::read,
                RecordingTraits::write,
            );
            assert_eq!(actual_handoff, expected_handoff, "handoff in case {case}");
            assert_eq!(
                traits.events, expected.events,
                "operation order in case {case}"
            );
            assert!(
                traits.values == expected.values,
                "trait values in case {case}"
            );
        }
    }

    #[test]
    fn ammo_scan_counts_all_stacks_before_filtering_by_launcher() {
        use Event::{QuiverStart, Read, Write as Change};
        let mut item = blank_item();
        item.tval = 17;
        assert_eq!(trace(&item, 35, 17, 0), (false, vec![]));

        item.iqty = 2;
        item.weight = i16::MAX;
        assert_eq!(
            trace(&item, 35, 18, 0),
            (
                false,
                vec![
                    QuiverStart,
                    Change(Write::Add(BI_QUIVER_SLOTS, 1)),
                    Change(Write::Add(BI_WEIGHT, -2)),
                    Change(Write::Add(BI_AMMO_COUNT, 2)),
                    Read(BI_AMMO_TVAL),
                ],
            ),
        );
    }

    #[test]
    fn ammo_scan_records_curses_before_checking_special_ammo_and_value() {
        use Event::{QuiverStart, Read, Write as Change};
        let mut item = blank_item();
        item.tval = 17;
        item.iqty = 3;
        item.weight = 9;
        item.ego_idx = 1;
        item.uncursable = true;

        let mut expected = vec![
            QuiverStart,
            Change(Write::Add(BI_WEIGHT, 27)),
            Change(Write::Add(BI_AMMO_COUNT, 3)),
            Read(BI_AMMO_TVAL),
            Change(Write::Add(BI_AMISSILES, 3)),
            Read(BI_WHERE_CURSED),
            Change(Write::Set(BI_WHERE_CURSED, 1 | BORG_QUILL as i32)),
            Read(BI_FIRST_CURSED),
            Change(Write::Set(BI_FIRST_CURSED, 35)),
            Change(Write::Add(BI_AMISSILES_CURSED, 3)),
        ];
        assert_eq!(trace(&item, 34, 17, 0), (false, expected.clone()));
        expected.remove(8);
        assert_eq!(trace(&item, 34, 17, 9), (false, expected.clone()));

        item.uncursable = false;
        expected.truncate(5);
        expected.push(Change(Write::Add(BI_AMISSILES_SPECIAL, 3)));
        for (value, eligible) in [(-1, false), (0, false), (1, true)] {
            item.value = value;
            assert_eq!(trace(&item, 34, 17, 0), (eligible, expected.clone()));
        }
    }
}
