//! Branding and enchantment demand for ammunition accepted by the inventory scan.
//!
//! The Borg saves enchantments for a strong shooter and starts requesting missile
//! enchantments above level 35, when it expects to have enough gold.
//! Upstream Angband counts branding demand twice per qualifying stack (C bug 48).
//! Adoption patch 0035 (brand-240) removed the duplicate, so both Rust and the
//! patched C add 10 once. See `angband/src/borg/borg-trait.c:1164-1198`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_AMMO_POWER, BI_AMMO_TVAL, BI_CLEVEL, BI_NEED_BRAND_WEAPON, BI_NEED_ENCHANT_TO_D,
    BI_NEED_ENCHANT_TO_H,
};
use crate::borg_item::BorgItem;

pub(super) fn apply<S>(
    state: &mut S,
    item: &BorgItem,
    mut trait_value: impl FnMut(&S, u32) -> i32,
    can_brand: impl FnOnce(&mut S) -> bool,
    can_enchant: impl FnOnce(&S) -> bool,
    mut write: impl FnMut(&mut S, Write),
) {
    // Save enchants for a stronger shooter.
    if trait_value(state, BI_AMMO_POWER) < 3 {
        return;
    }
    if can_brand(state)
        && item.iqty >= 5
        && item.ego_idx == 0
        && item.art_idx == 0
        && item.ident
        && i32::from(item.tval) == trait_value(state, BI_AMMO_TVAL)
    {
        write(state, Write::Add(BI_NEED_BRAND_WEAPON, 10));
    }
    if trait_value(state, BI_CLEVEL) > 35 {
        let limit = if can_enchant(state) && item.iqty >= 5 {
            10
        } else {
            8
        };
        let to_h = i32::from(item.to_h);
        let to_d = i32::from(item.to_d);
        if to_h < limit {
            write(state, Write::Add(BI_NEED_ENCHANT_TO_H, limit - to_h));
        }
        if to_d < limit {
            write(state, Write::Add(BI_NEED_ENCHANT_TO_D, limit - to_d));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Read(u32),
        Brand,
        Enchant,
        Write(Write),
    }

    struct Fixture {
        traits: [i32; crate::borg_headers::borg_trait_h::BI_MAX as usize],
        events: RefCell<Vec<Event>>,
    }

    // The inline rules at c47239b6 (angband/src/borg/borg-trait.c:1164-1198),
    // with their accesses traced.
    fn donor(
        state: &mut Fixture,
        item: &BorgItem,
        trait_value: impl Fn(&Fixture, u32) -> i32,
        can_brand: impl FnOnce(&mut Fixture) -> bool,
        can_enchant: impl FnOnce(&Fixture) -> bool,
        write: impl Fn(&mut Fixture, Write),
    ) {
        if trait_value(state, BI_AMMO_POWER) >= 3 {
            if can_brand(state)
                && item.iqty >= 5
                /* Skip artifacts and ego-items */
                && item.ego_idx == 0
                && item.art_idx == 0
                && item.ident
                && i32::from(item.tval) == trait_value(state, BI_AMMO_TVAL)
            {
                write(state, Write::Add(BI_NEED_BRAND_WEAPON, 10));
            }

            /* if we have loads of cash (as we will at level 35),  */
            /* enchant missiles */
            if trait_value(state, BI_CLEVEL) > 35 {
                let limit = if can_enchant(state) && item.iqty >= 5 {
                    10
                } else {
                    8
                };
                if i32::from(item.to_h) < limit {
                    write(
                        state,
                        Write::Add(BI_NEED_ENCHANT_TO_H, limit - i32::from(item.to_h)),
                    );
                }

                if i32::from(item.to_d) < limit {
                    write(
                        state,
                        Write::Add(BI_NEED_ENCHANT_TO_D, limit - i32::from(item.to_d)),
                    );
                }
            }
        } /* Ammo Power > 3 */
    }

    fn trace(
        item: &BorgItem,
        inputs: [i32; 3],
        brand: bool,
        enchant: bool,
        original: bool,
    ) -> Vec<Event> {
        let mut state = Fixture {
            traits: [0; crate::borg_headers::borg_trait_h::BI_MAX as usize],
            events: RefCell::default(),
        };
        for (index, value) in [BI_AMMO_POWER, BI_CLEVEL, BI_AMMO_TVAL]
            .into_iter()
            .zip(inputs)
        {
            state.traits[index as usize] = value;
        }
        let read = |state: &Fixture, index: u32| {
            state.events.borrow_mut().push(Event::Read(index));
            state.traits[index as usize]
        };
        let can_brand = |state: &mut Fixture| {
            state.events.borrow_mut().push(Event::Brand);
            brand
        };
        let can_enchant = |state: &Fixture| {
            state.events.borrow_mut().push(Event::Enchant);
            enchant
        };
        let write = |state: &mut Fixture, change| {
            state.events.get_mut().push(Event::Write(change));
            let Write::Add(index, amount) = change else {
                panic!("expected an additive write")
            };
            state.traits[index as usize] += amount;
        };
        if original {
            donor(&mut state, item, read, can_brand, can_enchant, write);
        } else {
            crate::track_r::ammo_enchantments(
                &mut state,
                item,
                read,
                can_brand,
                can_enchant,
                write,
            );
        }
        state.events.into_inner()
    }

    #[test]
    fn ammo_enchantments_preserve_thresholds_and_observation_order() {
        use Event::{Brand, Enchant, Read, Write as Change};
        let mut item = blank_item();
        item.iqty = 5;
        item.ident = true;
        item.tval = 17;
        item.to_h = 8;
        item.to_d = 7;

        assert_eq!(
            trace(&item, [2, 36, 17], true, true, false),
            [Read(BI_AMMO_POWER)]
        );
        assert_eq!(
            trace(&item, [3, 35, 17], true, true, false),
            [
                Read(BI_AMMO_POWER),
                Brand,
                Read(BI_AMMO_TVAL),
                Change(Write::Add(BI_NEED_BRAND_WEAPON, 10)),
                Read(BI_CLEVEL)
            ],
        );
        assert_eq!(
            trace(&item, [3, 36, 17], true, true, false),
            [
                Read(BI_AMMO_POWER),
                Brand,
                Read(BI_AMMO_TVAL),
                Change(Write::Add(BI_NEED_BRAND_WEAPON, 10)),
                Read(BI_CLEVEL),
                Enchant,
                Change(Write::Add(BI_NEED_ENCHANT_TO_H, 2)),
                Change(Write::Add(BI_NEED_ENCHANT_TO_D, 3)),
            ],
        );
        item.iqty = 4;
        assert_eq!(
            trace(&item, [3, 36, 17], true, true, false),
            [
                Read(BI_AMMO_POWER),
                Brand,
                Read(BI_CLEVEL),
                Enchant,
                Change(Write::Add(BI_NEED_ENCHANT_TO_D, 1)),
            ],
        );
    }

    #[test]
    fn ammo_enchantments_match_the_inline_donor_on_30000_inputs() {
        let mut seed = 0x7dba_fa72_998e_3d21_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let mut item = blank_item();
            item.iqty = (next() % 9) as u8;
            item.ident = next() % 2 == 0;
            item.art_idx = u8::from(next() % 4 == 0);
            item.ego_idx = u8::from(next() % 4 == 0);
            item.tval = 17;
            item.to_h = (next() % 21) as i16 - 4;
            item.to_d = (next() % 21) as i16 - 4;
            let inputs = [
                (next() % 6) as i32,
                33 + (next() % 6) as i32,
                16 + (next() % 3) as i32,
            ];
            let brand = next() % 2 == 0;
            let enchant = next() % 2 == 0;
            assert_eq!(
                trace(&item, inputs, brand, enchant, false),
                trace(&item, inputs, brand, enchant, true),
                "case {case}"
            );
        }
    }
}
