//! Inventory nutrition and cure counts for food and mushrooms.
//!
//! The standard route follows `angband/src/borg/borg-trait.c:2331-2367`.
//! The Rust-only town-capability route counts nourishment effects directly.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_ACUREPOIS, BI_FOOD_CURE_BLIND, BI_FOOD_CURE_CONF, BI_FOOD_HI, BI_FOOD_LO,
};
use crate::borg_item::BorgItem;
use crate::borg_item_val::ItemValState;
use crate::headers::list_effects_h::{EF_CRUNCH, EF_CURE, EF_NOURISH, EF_TIMED_INC};
use crate::headers::list_player_timed_h::{TMD_BLIND, TMD_CONFUSED, TMD_POISONED};
use crate::headers::list_tvals_h::TV_MUSHROOM;

pub(super) fn observe(
    item: &BorgItem,
    kinds: &ItemValState,
    capability_mode: bool,
    mut has_effect: impl FnMut(i32, i32) -> bool,
    mut write: impl FnMut(Write),
) {
    if (!capability_mode && has_effect(EF_CRUNCH as i32, -1))
        || has_effect(EF_TIMED_INC as i32, TMD_CONFUSED as i32)
    {
        return;
    }

    let quantity = i32::from(item.iqty);
    if capability_mode {
        if has_effect(EF_NOURISH as i32, 0) || has_effect(EF_NOURISH as i32, 3) {
            write(Write::Add(BI_FOOD_LO, quantity));
        }
    } else if u32::from(item.tval) == TV_MUSHROOM {
        if has_effect(EF_NOURISH as i32, 0) {
            write(Write::Add(BI_FOOD_LO, quantity));
        }
    } else {
        let sval = i32::from(item.sval);
        let low = [
            kinds.sv_food_apple,
            kinds.sv_food_handful,
            kinds.sv_food_slime_mold,
            kinds.sv_food_pint,
            kinds.sv_food_sip,
        ];
        let high = [
            kinds.sv_food_ration,
            kinds.sv_food_slice,
            kinds.sv_food_honey_cake,
            kinds.sv_food_waybread,
            kinds.sv_food_draught,
        ];
        if low.contains(&sval) {
            write(Write::Add(BI_FOOD_LO, quantity));
        } else if high.contains(&sval) {
            write(Write::Add(BI_FOOD_HI, quantity));
        }
    }

    for (subtype, trait_index) in [
        (TMD_POISONED, BI_ACUREPOIS),
        (TMD_CONFUSED, BI_FOOD_CURE_CONF),
        (TMD_BLIND, BI_FOOD_CURE_BLIND),
    ] {
        if has_effect(EF_CURE as i32, subtype as i32) {
            write(Write::Add(trait_index, quantity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use crate::headers::list_tvals_h::TV_FOOD;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Effect(i32, i32),
        Write(Write),
    }

    // Inline Rust scan at 3d55c763. The standard path follows the C block above.
    // The town-capability branch has no C counterpart.
    fn donor(
        item: &BorgItem,
        v: &ItemValState,
        capability_mode: bool,
        mut has_effect: impl FnMut(i32, i32) -> bool,
        mut write: impl FnMut(Write),
    ) {
        let iqty = i32::from(item.iqty);

        /* check for food that hurts us */
        if (!capability_mode && has_effect(EF_CRUNCH as i32, -1))
            || has_effect(EF_TIMED_INC as i32, TMD_CONFUSED as i32)
        {
            return;
        }

        let sval = i32::from(item.sval);

        /* check for food that gives nutrition */
        if capability_mode {
            if has_effect(EF_NOURISH as i32, 0) || has_effect(EF_NOURISH as i32, 3) {
                write(Write::Add(BI_FOOD_LO, iqty));
            }
        } else if u32::from(item.tval) == TV_MUSHROOM {
            /* mushrooms that increase nutrition are low effect */
            if has_effect(EF_NOURISH as i32, 0) {
                write(Write::Add(BI_FOOD_LO, iqty));
            }
        } else
        /* TV_FOOD */
        {
            if sval == v.sv_food_apple
                || sval == v.sv_food_handful
                || sval == v.sv_food_slime_mold
                || sval == v.sv_food_pint
                || sval == v.sv_food_sip
            {
                write(Write::Add(BI_FOOD_LO, iqty));
            } else if sval == v.sv_food_ration
                || sval == v.sv_food_slice
                || sval == v.sv_food_honey_cake
                || sval == v.sv_food_waybread
                || sval == v.sv_food_draught
            {
                write(Write::Add(BI_FOOD_HI, iqty));
            }
        }

        /* check for food that does stuff */
        if has_effect(EF_CURE as i32, TMD_POISONED as i32) {
            write(Write::Add(BI_ACUREPOIS, iqty));
        }
        if has_effect(EF_CURE as i32, TMD_CONFUSED as i32) {
            write(Write::Add(BI_FOOD_CURE_CONF, iqty));
        }
        if has_effect(EF_CURE as i32, TMD_BLIND as i32) {
            write(Write::Add(BI_FOOD_CURE_BLIND, iqty));
        }
    }

    fn trace(
        item: &BorgItem,
        kinds: &ItemValState,
        capability_mode: bool,
        effects: u8,
        original: bool,
    ) -> Vec<Event> {
        let effect_queries = [
            (EF_CRUNCH as i32, -1),
            (EF_TIMED_INC as i32, TMD_CONFUSED as i32),
            (EF_NOURISH as i32, 0),
            (EF_NOURISH as i32, 3),
            (EF_CURE as i32, TMD_POISONED as i32),
            (EF_CURE as i32, TMD_CONFUSED as i32),
            (EF_CURE as i32, TMD_BLIND as i32),
        ];
        let events = RefCell::new(Vec::new());
        let has_effect = |index, subtype| {
            events.borrow_mut().push(Event::Effect(index, subtype));
            let bit = effect_queries
                .iter()
                .position(|query| *query == (index, subtype))
                .expect("known food effect query");
            effects & (1 << bit) != 0
        };
        let write = |write| events.borrow_mut().push(Event::Write(write));
        if original {
            donor(item, kinds, capability_mode, has_effect, write);
        } else {
            crate::track_r::inventory_food(item, kinds, capability_mode, has_effect, write);
        }
        events.into_inner()
    }

    #[test]
    fn harmful_food_skips_nutrition_and_all_cures() {
        let kinds = ItemValState {
            sv_food_ration: 6,
            ..ItemValState::default()
        };
        let mut item = blank_item();
        item.tval = TV_FOOD as u8;
        item.sval = 6;
        item.iqty = 7;

        let crunch = Event::Effect(EF_CRUNCH as i32, -1);
        let confusion = Event::Effect(EF_TIMED_INC as i32, TMD_CONFUSED as i32);
        assert_eq!(trace(&item, &kinds, false, 0b111_1111, false), [crunch]);
        assert_eq!(
            trace(&item, &kinds, false, 0b111_1110, false),
            [Event::Effect(EF_CRUNCH as i32, -1), confusion],
        );
        assert_eq!(
            trace(&item, &kinds, true, 0b111_1111, false),
            [Event::Effect(EF_TIMED_INC as i32, TMD_CONFUSED as i32)],
        );
    }

    #[test]
    fn nourishing_mushrooms_count_as_low_even_with_a_high_food_subtype() {
        let kinds = ItemValState {
            sv_food_ration: 6,
            ..ItemValState::default()
        };
        let mut item = blank_item();
        item.tval = TV_MUSHROOM as u8;
        item.sval = 6;
        item.iqty = 7;

        for (capability_mode, effects) in [(false, 0b100), (true, 0b100), (true, 0b1000)] {
            let writes = trace(&item, &kinds, capability_mode, effects, false)
                .into_iter()
                .filter_map(|event| match event {
                    Event::Write(write) => Some(write),
                    Event::Effect(..) => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(writes, [Write::Add(BI_FOOD_LO, 7)]);
        }
        let stock_without_nourish = trace(&item, &kinds, false, 0b1000, false);
        assert!(stock_without_nourish
            .iter()
            .all(|event| matches!(event, Event::Effect(..))));
    }

    #[test]
    fn inventory_food_matches_inline_scan_on_every_effect_combination() {
        let kinds = ItemValState {
            sv_food_apple: 1,
            sv_food_handful: 2,
            sv_food_slime_mold: 3,
            sv_food_pint: 4,
            sv_food_sip: 5,
            sv_food_ration: 6,
            sv_food_slice: 7,
            sv_food_honey_cake: 8,
            sv_food_waybread: 9,
            sv_food_draught: 10,
            ..ItemValState::default()
        };
        let overlapping = ItemValState {
            sv_food_ration: kinds.sv_food_apple,
            ..kinds
        };
        let mut item = blank_item();
        item.iqty = 7;

        for kinds in [&kinds, &overlapping] {
            for capability_mode in [false, true] {
                for tval in [TV_FOOD, TV_MUSHROOM] {
                    item.tval = tval as u8;
                    for sval in 0..=11 {
                        item.sval = sval;
                        for effects in 0..128 {
                            assert_eq!(
                                trace(&item, kinds, capability_mode, effects, false),
                                trace(&item, kinds, capability_mode, effects, true),
                                "mode={capability_mode} tval={tval} sval={sval} effects={effects:#09b}",
                            );
                        }
                    }
                }
            }
        }
    }
}
