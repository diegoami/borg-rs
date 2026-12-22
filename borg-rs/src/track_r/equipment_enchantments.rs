//! Enchantment demand for equipped weapons, launchers, and armour.

use super::equipment_traits::{cursed_nonartifact, Write};
use crate::borg_headers::borg_magic_h::{borg_spells, ENCHANT_ARMOUR, ENCHANT_WEAPON};
use crate::borg_headers::borg_trait_h::{
    BI_AENCH_SARM, BI_AENCH_SWEP, BI_AMMO_POWER, BI_NEED_ENCHANT_TO_A, BI_NEED_ENCHANT_TO_D,
    BI_NEED_ENCHANT_TO_H,
};
use crate::borg_item::BorgItem;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slot {
    Weapon,
    Launcher,
    Armour,
}

impl Slot {
    pub(crate) fn equipped(wield: i32) -> impl Iterator<Item = (i32, Self)> {
        [(wield, Self::Weapon), (wield + 1, Self::Launcher)]
            .into_iter()
            .chain((wield + 6..=wield + 11).map(|index| (index, Self::Armour)))
    }

    pub(super) fn needs(
        self,
        item: &BorgItem,
        limit: i32,
        spell: impl FnOnce(borg_spells, i32) -> bool,
        mut trait_value: impl FnMut(u32) -> i32,
    ) -> [Option<Write>; 2] {
        if item.iqty == 0 || !item.ident || cursed_nonartifact(item) {
            return [None; 2];
        }

        // Save enchants until we have a 3x shooter, ego launcher, or artifact.
        if self == Self::Launcher
            && trait_value(BI_AMMO_POWER) < 3
            && item.art_idx == 0
            && item.ego_idx == 0
        {
            return [None; 2];
        }

        if self == Self::Armour {
            let to_a = i32::from(item.to_a);
            let cap = if spell(ENCHANT_ARMOUR, 65) || trait_value(BI_AENCH_SARM) >= 1 {
                limit
            } else {
                8
            };
            [shortfall(BI_NEED_ENCHANT_TO_A, to_a, cap), None]
        } else {
            let (to_h, to_d) = (i32::from(item.to_h), i32::from(item.to_d));
            let cap = if spell(ENCHANT_WEAPON, 65) || trait_value(BI_AENCH_SWEP) >= 1 {
                limit
            } else {
                8
            };
            [
                shortfall(BI_NEED_ENCHANT_TO_H, to_h, cap),
                shortfall(BI_NEED_ENCHANT_TO_D, to_d, cap),
            ]
        }
    }
}

fn shortfall(index: u32, bonus: i32, cap: i32) -> Option<Write> {
    (bonus < cap).then(|| Write::Add(index, cap - bonus))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Spell(borg_spells, i32),
        Trait(u32),
        Write(Write),
    }

    // The inline weapon and armour loops in 9b625dc4, evaluated for one slot.
    fn donor(
        item: &BorgItem,
        slot: Slot,
        limit: i32,
        spell: impl FnOnce(borg_spells, i32) -> bool,
        mut trait_value: impl FnMut(u32) -> i32,
        mut write: impl FnMut(Write),
    ) {
        if item.iqty == 0 {
            return;
        }
        if !item.ident {
            return;
        }
        if item.iqty != 0 && item.art_idx == 0 && !item.uncursable && item.cursed {
            return;
        }
        if slot == Slot::Armour {
            let to_a = i32::from(item.to_a);
            if spell(ENCHANT_ARMOUR, 65) || trait_value(BI_AENCH_SARM) >= 1 {
                if to_a < limit {
                    write(Write::Add(BI_NEED_ENCHANT_TO_A, limit - to_a));
                }
            } else if to_a < 8 {
                write(Write::Add(BI_NEED_ENCHANT_TO_A, 8 - to_a));
            }
            return;
        }
        if slot == Slot::Launcher
            && trait_value(BI_AMMO_POWER) < 3
            && (item.art_idx == 0 && item.ego_idx == 0)
        {
            return;
        }
        let (to_h, to_d) = (i32::from(item.to_h), i32::from(item.to_d));
        if spell(ENCHANT_WEAPON, 65) || trait_value(BI_AENCH_SWEP) >= 1 {
            if to_h < limit {
                write(Write::Add(BI_NEED_ENCHANT_TO_H, limit - to_h));
            }
            if to_d < limit {
                write(Write::Add(BI_NEED_ENCHANT_TO_D, limit - to_d));
            }
        } else {
            if to_h < 8 {
                write(Write::Add(BI_NEED_ENCHANT_TO_H, 8 - to_h));
            }
            if to_d < 8 {
                write(Write::Add(BI_NEED_ENCHANT_TO_D, 8 - to_d));
            }
        }
    }

    struct Capabilities {
        cast: bool,
        launcher_power: i32,
        weapon_scrolls: i32,
        armour_scrolls: i32,
    }

    fn trace(
        item: &BorgItem,
        slot: Slot,
        limit: i32,
        cap: &Capabilities,
        original: bool,
    ) -> Vec<Event> {
        let events = RefCell::new(Vec::new());
        let spell = |index, fail| {
            events.borrow_mut().push(Event::Spell(index, fail));
            cap.cast
        };
        let trait_value = |index| {
            events.borrow_mut().push(Event::Trait(index));
            match index {
                BI_AMMO_POWER => cap.launcher_power,
                BI_AENCH_SWEP => cap.weapon_scrolls,
                BI_AENCH_SARM => cap.armour_scrolls,
                _ => panic!("unexpected trait {index}"),
            }
        };
        let write = |write| events.borrow_mut().push(Event::Write(write));
        if original {
            donor(item, slot, limit, spell, trait_value, write);
        } else {
            for change in
                super::super::equipment_enchantments(slot, item, limit, spell, trait_value)
                    .into_iter()
                    .flatten()
            {
                write(change);
            }
        }
        events.into_inner()
    }

    #[test]
    fn enchantment_slots_match_the_legacy_ranges() {
        use Slot::*;
        assert_eq!(
            Slot::equipped(23).collect::<Vec<_>>(),
            [
                (23, Weapon),
                (24, Launcher),
                (29, Armour),
                (30, Armour),
                (31, Armour),
                (32, Armour),
                (33, Armour),
                (34, Armour)
            ],
        );
    }

    #[test]
    fn enchantment_gate_preserves_observation_and_write_order() {
        use Event::{Spell, Trait, Write as Change};
        let mut item = blank_item();
        item.iqty = 1;
        item.ident = true;
        item.to_h = 7;
        item.to_d = 6;
        item.to_a = 9;
        let mut cap = Capabilities {
            cast: false,
            launcher_power: 2,
            weapon_scrolls: 0,
            armour_scrolls: 1,
        };

        assert_eq!(
            trace(&item, Slot::Launcher, 10, &cap, false),
            [Trait(BI_AMMO_POWER)]
        );
        cap.launcher_power = 3;
        assert_eq!(
            trace(&item, Slot::Launcher, 10, &cap, false),
            [
                Trait(BI_AMMO_POWER),
                Spell(ENCHANT_WEAPON, 65),
                Trait(BI_AENCH_SWEP),
                Change(Write::Add(BI_NEED_ENCHANT_TO_H, 1)),
                Change(Write::Add(BI_NEED_ENCHANT_TO_D, 2))
            ],
        );
        assert_eq!(
            trace(&item, Slot::Armour, 10, &cap, false),
            [
                Spell(ENCHANT_ARMOUR, 65),
                Trait(BI_AENCH_SARM),
                Change(Write::Add(BI_NEED_ENCHANT_TO_A, 1))
            ],
        );
        cap.cast = true;
        item.to_h = 10;
        assert_eq!(
            trace(&item, Slot::Weapon, 10, &cap, false),
            [
                Spell(ENCHANT_WEAPON, 65),
                Change(Write::Add(BI_NEED_ENCHANT_TO_D, 4))
            ],
        );
        item.ident = false;
        assert!(trace(&item, Slot::Launcher, 10, &cap, false).is_empty());
    }

    #[test]
    fn enchantment_needs_match_the_donor_on_30000_inputs() {
        let mut seed = 0xb414_6638_b9a7_4acf_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let limit = (next() % 18) as i32;
            let mut item = blank_item();
            item.iqty = (next() % 4) as u8;
            item.ident = next() % 4 != 0;
            item.art_idx = u8::from(next() % 4 == 0);
            item.ego_idx = u8::from(next() % 4 == 0);
            item.cursed = next() % 2 == 0;
            item.uncursable = next() % 2 == 0;
            item.to_h = (next() % 29) as i16 - 8;
            item.to_d = (next() % 29) as i16 - 8;
            item.to_a = (next() % 29) as i16 - 8;
            let slot = [Slot::Weapon, Slot::Launcher, Slot::Armour][(next() % 3) as usize];
            let cap = Capabilities {
                cast: next() % 2 == 0,
                launcher_power: (next() % 6) as i32,
                weapon_scrolls: (next() % 3) as i32 - 1,
                armour_scrolls: (next() % 3) as i32 - 1,
            };

            assert_eq!(
                trace(&item, slot, limit, &cap, false),
                trace(&item, slot, limit, &cap, true),
                "case {case}"
            );
        }
    }
}
