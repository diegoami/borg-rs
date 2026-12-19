//! Equipped skill, speed, combat, and light modifiers.

use super::{equipment_traits::Write, minimum::CLASS_NECROMANCER};
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;
use crate::headers::list_object_flags_h::{
    OF_DIG_1, OF_DIG_2, OF_DIG_3, OF_LIGHT_2, OF_LIGHT_3, OF_NO_FUEL,
};
use crate::headers::list_object_modifiers_h::{
    OBJ_MOD_BLOWS, OBJ_MOD_DAM_RED, OBJ_MOD_INFRA, OBJ_MOD_LIGHT, OBJ_MOD_MIGHT, OBJ_MOD_MOVES,
    OBJ_MOD_SEARCH, OBJ_MOD_SHOTS, OBJ_MOD_SPEED, OBJ_MOD_STEALTH, OBJ_MOD_TUNNEL,
};
use crate::headers::list_tvals_h::TV_DIGGING;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LauncherBonuses {
    pub(crate) shots: i32,
    pub(crate) might: i32,
}

pub(crate) struct EquipmentModifiers<'a> {
    item: &'a BorgItem,
    primary_weapon: bool,
    light_slot: bool,
    necromancer: bool,
}

impl<'a> EquipmentModifiers<'a> {
    pub(crate) fn from_item(item: &'a BorgItem, slot: i32, wield: i32, class: i32) -> Self {
        Self {
            item,
            primary_weapon: slot == wield,
            light_slot: slot == wield + 5,
            necromancer: class == CLASS_NECROMANCER,
        }
    }

    /// The callbacks keep trait writes and conditional flag reads in donor order.
    pub(super) fn apply(
        self,
        launcher: &mut LauncherBonuses,
        mut write: impl FnMut(Write),
        mut has_flag: impl FnMut(&[u8], u32) -> bool,
    ) {
        let modifier = |index: u32| i32::from(self.item.modifiers[index as usize]);
        let mut flag = |index| has_flag(&self.item.flags, index);

        write(Write::Add(BI_INFRA, modifier(OBJ_MOD_INFRA)));
        write(Write::Add(BI_STL, modifier(OBJ_MOD_STEALTH)));
        write(Write::Add(BI_SRCH, modifier(OBJ_MOD_SEARCH) * 5));

        let dig = if u32::from(self.item.tval) != TV_DIGGING {
            0
        } else if flag(OF_DIG_1) {
            1
        } else if flag(OF_DIG_2) {
            2
        } else if flag(OF_DIG_3) {
            3
        } else {
            0
        };
        write(Write::Add(BI_DIG, (dig + modifier(OBJ_MOD_TUNNEL)) * 20));
        write(Write::Add(BI_SPEED, modifier(OBJ_MOD_SPEED)));
        if !self.primary_weapon {
            write(Write::Add(BI_EXTRA_BLOWS, modifier(OBJ_MOD_BLOWS)));
        }
        launcher.shots += modifier(OBJ_MOD_SHOTS);
        launcher.might += modifier(OBJ_MOD_MIGHT);

        if !self.light_slot || flag(OF_NO_FUEL) || self.item.timeout != 0 {
            let light = modifier(OBJ_MOD_LIGHT);
            write(Write::Add(BI_LIGHT, light));
            if flag(OF_LIGHT_2) {
                write(Write::Add(BI_LIGHT, 2));
            } else if flag(OF_LIGHT_3) {
                write(Write::Add(BI_LIGHT, 3));
            }
            if light > 0 && self.necromancer {
                write(Write::Add(BI_LIGHT, -1));
            }
        }

        write(Write::Add(BI_MOD_MOVES, modifier(OBJ_MOD_MOVES)));
        write(Write::Add(BI_DAM_RED, modifier(OBJ_MOD_DAM_RED)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Write(Write),
        Flag(u32),
    }

    fn trace(
        item: &BorgItem,
        slot: i32,
        wield: i32,
        class: i32,
        mut launcher: LauncherBonuses,
        original: bool,
    ) -> (LauncherBonuses, Vec<Event>) {
        let events = RefCell::new(Vec::new());
        let write = |write| events.borrow_mut().push(Event::Write(write));
        let flag = |flags: &[u8], index| {
            assert_eq!(flags, item.flags);
            events.borrow_mut().push(Event::Flag(index));
            crate::engine::flag_has(flags, index as i32)
        };
        if original {
            donor(item, slot, wield, class, &mut launcher, write, flag);
        } else {
            crate::track_r::equipment_modifiers(
                EquipmentModifiers::from_item(item, slot, wield, class),
                &mut launcher,
                write,
                flag,
            );
        }
        (launcher, events.into_inner())
    }

    #[test]
    fn equipment_modifiers_keep_donor_bindings_and_flag_order() {
        use Event::{Flag, Write as TraitWrite};

        let mut item = blank_item();
        item.tval = TV_DIGGING as u8;
        for (index, value) in [
            (OBJ_MOD_INFRA, 2),
            (OBJ_MOD_STEALTH, 3),
            (OBJ_MOD_SEARCH, -4),
            (OBJ_MOD_TUNNEL, 5),
            (OBJ_MOD_SPEED, -6),
            (OBJ_MOD_BLOWS, 7),
            (OBJ_MOD_SHOTS, 8),
            (OBJ_MOD_MIGHT, 9),
            (OBJ_MOD_LIGHT, 10),
            (OBJ_MOD_MOVES, 11),
            (OBJ_MOD_DAM_RED, 12),
        ] {
            item.modifiers[index as usize] = value;
        }
        for flag in [OF_DIG_1, OF_DIG_3, OF_LIGHT_2, OF_LIGHT_3] {
            let index = (flag - 1) as usize;
            item.flags[index / 8] |= 1 << (index % 8);
        }

        let start = LauncherBonuses {
            shots: 19,
            might: 23,
        };
        let (launcher, events) = trace(&item, 9, 8, 4, start, false);
        assert_eq!(
            launcher,
            LauncherBonuses {
                shots: 27,
                might: 32
            }
        );
        assert_eq!(
            events,
            [
                TraitWrite(Write::Add(BI_INFRA, 2)),
                TraitWrite(Write::Add(BI_STL, 3)),
                TraitWrite(Write::Add(BI_SRCH, -20)),
                Flag(OF_DIG_1),
                TraitWrite(Write::Add(BI_DIG, 120)),
                TraitWrite(Write::Add(BI_SPEED, -6)),
                TraitWrite(Write::Add(BI_EXTRA_BLOWS, 7)),
                TraitWrite(Write::Add(BI_LIGHT, 10)),
                Flag(OF_LIGHT_2),
                TraitWrite(Write::Add(BI_LIGHT, 2)),
                TraitWrite(Write::Add(BI_LIGHT, -1)),
                TraitWrite(Write::Add(BI_MOD_MOVES, 11)),
                TraitWrite(Write::Add(BI_DAM_RED, 12)),
            ]
        );

        let (_, events) = trace(&item, 13, 8, 4, start, false);
        assert_eq!(
            &events[7..],
            [
                Flag(OF_NO_FUEL),
                TraitWrite(Write::Add(BI_MOD_MOVES, 11)),
                TraitWrite(Write::Add(BI_DAM_RED, 12)),
            ]
        );
        let (_, events) = trace(&item, 8, 8, 4, start, false);
        assert!(!events.contains(&TraitWrite(Write::Add(BI_EXTRA_BLOWS, 7))));
    }

    // The donor block at 9477aceb, with each trait update recorded as a write.
    fn donor(
        item: &BorgItem,
        i: i32,
        wield: i32,
        class: i32,
        launcher: &mut LauncherBonuses,
        mut write: impl FnMut(Write),
        mut of_has: impl FnMut(&[u8], u32) -> bool,
    ) {
        let m = |k: u32| i32::from(item.modifiers[k as usize]);
        /* Affect infravision */
        write(Write::Add(BI_INFRA, m(OBJ_MOD_INFRA)));

        /* Affect stealth */
        write(Write::Add(BI_STL, m(OBJ_MOD_STEALTH)));

        /* Affect searching ability (factor of five) */
        write(Write::Add(BI_SRCH, m(OBJ_MOD_SEARCH) * 5));

        /* weapons of digging type get a special bonus */
        let mut dig = 0;
        if u32::from(item.tval) == TV_DIGGING {
            if of_has(&item.flags, OF_DIG_1) {
                dig = 1;
            } else if of_has(&item.flags, OF_DIG_2) {
                dig = 2;
            } else if of_has(&item.flags, OF_DIG_3) {
                dig = 3;
            }
        }
        dig += m(OBJ_MOD_TUNNEL);

        /* Affect digging (factor of 20) */
        write(Write::Add(BI_DIG, dig * 20));

        /* Affect speed */
        write(Write::Add(BI_SPEED, m(OBJ_MOD_SPEED)));

        /* Affect blows (not from primary weapon) */
        if i != wield {
            write(Write::Add(BI_EXTRA_BLOWS, m(OBJ_MOD_BLOWS)));
        }

        /* Boost shots */
        launcher.shots += m(OBJ_MOD_SHOTS);

        /* Boost might */
        launcher.might += m(OBJ_MOD_MIGHT);

        if i != wield + 5 || of_has(&item.flags, OF_NO_FUEL) || item.timeout != 0 {
            /* Item makes player glow or has a light radius  */
            write(Write::Add(BI_LIGHT, m(OBJ_MOD_LIGHT)));

            /* LIGHT_2 and LIGHT_3 */
            if of_has(&item.flags, OF_LIGHT_2) {
                write(Write::Add(BI_LIGHT, 2));
            } else if of_has(&item.flags, OF_LIGHT_3) {
                write(Write::Add(BI_LIGHT, 3));
            }

            /* people with "unlight" can use radius 1 light artifacts */
            if m(OBJ_MOD_LIGHT) > 0 && class == 4 {
                write(Write::Add(BI_LIGHT, -1));
            }
        }

        /* Boost mod moves */
        write(Write::Add(BI_MOD_MOVES, m(OBJ_MOD_MOVES)));

        /* Boost damage reduction */
        write(Write::Add(BI_DAM_RED, m(OBJ_MOD_DAM_RED)));
    }

    #[test]
    fn equipment_modifiers_match_donor_writes_and_flag_reads_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328fu64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let mut item = blank_item();
            item.tval = if next() & 1 == 0 { TV_DIGGING as u8 } else { 0 };
            item.timeout = (next() % 3) as i16 - 1;
            for modifier in &mut item.modifiers {
                *modifier = next() as i16;
            }
            for byte in &mut item.flags {
                *byte = next() as u8;
            }
            let wield = (next() % 24) as i32;
            let slot = wield + (next() % 12) as i32;
            let class = if next() & 1 == 0 { 4 } else { 3 };
            let launcher = LauncherBonuses {
                shots: i32::from(next() as i16),
                might: i32::from(next() as i16),
            };
            assert_eq!(
                trace(&item, slot, wield, class, launcher, false),
                trace(&item, slot, wield, class, launcher, true),
                "case {case}"
            );
        }
    }
}
