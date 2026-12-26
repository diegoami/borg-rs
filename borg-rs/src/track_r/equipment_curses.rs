//! Object flags, curses and elemental vulnerabilities from an equipped item.

use super::equipment_traits::Write;
use crate::borg_headers::borg_item_h::*;
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;
use crate::headers::list_elements_h::{ELEM_ACID, ELEM_COLD, ELEM_ELEC, ELEM_FIRE};
use crate::headers::list_object_flags_h::{
    OF_AFRAID, OF_AGGRAVATE, OF_DRAIN_EXP, OF_IMPAIR_HP, OF_IMPAIR_MANA, OF_SLOW_DIGEST,
};

const OBJECT_FLAGS: [(u32, u32); 6] = [
    (OF_SLOW_DIGEST, BI_SDIG),
    (OF_AGGRAVATE, BI_CRSAGRV),
    (OF_IMPAIR_HP, BI_CRSHPIMP),
    (OF_IMPAIR_MANA, BI_CRSMPIMP),
    (OF_AFRAID, BI_CRSFEAR),
    (OF_DRAIN_EXP, BI_CRSDRAIN_XP),
];

const STAT_CURSES: [(u32, u32); 4] = [
    (BORG_CURSE_DULLNESS, BI_CRSDULL),
    (BORG_CURSE_SICKLINESS, BI_CRSSICK),
    (BORG_CURSE_WEAKNESS, BI_CRSWEAK),
    (BORG_CURSE_CLUMSINESS, BI_CRSCLUM),
];

pub(crate) fn worn_stat_curses(item: &borg_item, mut write: impl FnMut(Write)) {
    if item.iqty == 0 {
        return;
    }
    for (curse, trait_id) in STAT_CURSES {
        if item.curses[curse as usize] {
            write(Write::Set(trait_id, 1));
        }
    }
}

// Irritation, Burning Up and Chilled to the Bone each set a second trait.
const CURSES: [(u32, u32, Option<u32>); 28] = [
    (BORG_CURSE_VULNERABILITY, BI_CRSVULN, None),
    (BORG_CURSE_TELEPORTATION, BI_CRSTELE, None),
    (BORG_CURSE_DULLNESS, BI_CRSDULL, None),
    (BORG_CURSE_SICKLINESS, BI_CRSSICK, None),
    (BORG_CURSE_ENVELOPING, BI_CRSENVELOPING, None),
    (BORG_CURSE_IRRITATION, BI_CRSAGRV, Some(BI_CRSIRRITATION)),
    (BORG_CURSE_WEAKNESS, BI_CRSWEAK, None),
    (BORG_CURSE_CLUMSINESS, BI_CRSCLUM, None),
    (BORG_CURSE_SLOWNESS, BI_CRSSLOW, None),
    (BORG_CURSE_ANNOYANCE, BI_CRSANNOY, None),
    (BORG_CURSE_POISON, BI_CRSPOIS, None),
    (BORG_CURSE_SIREN, BI_CRSSIREN, None),
    (BORG_CURSE_HALLUCINATION, BI_CRSHALU, None),
    (BORG_CURSE_PARALYSIS, BI_CRSPARA, None),
    (BORG_CURSE_DEMON_SUMMON, BI_CRSSDEM, None),
    (BORG_CURSE_DRAGON_SUMMON, BI_CRSSDRA, None),
    (BORG_CURSE_UNDEAD_SUMMON, BI_CRSSUND, None),
    (BORG_CURSE_IMPAIR_MANA_RECOVERY, BI_CRSMPIMP, None),
    (BORG_CURSE_IMPAIR_HITPOINT_RECOVERY, BI_CRSHPIMP, None),
    (BORG_CURSE_COWARDICE, BI_CRSFEAR, None),
    (BORG_CURSE_STONE, BI_CRSSTONE, None),
    (BORG_CURSE_ANTI_TELEPORTATION, BI_CRSNOTEL, None),
    (BORG_CURSE_TREACHEROUS_WEAPON, BI_CRSTWEP, None),
    (BORG_CURSE_BURNING_UP, BI_CRSFVULN, Some(BI_RCOLD)),
    (BORG_CURSE_CHILLED_TO_THE_BONE, BI_CRSCVULN, Some(BI_RFIRE)),
    (BORG_CURSE_STEELSKIN, BI_CRSSTEELSKIN, None),
    (BORG_CURSE_AIR_SWING, BI_CRSAIRSWING, None),
    (BORG_CURSE_UNKNOWN, BI_CRSUNKNO, None),
];

const VULNERABILITIES: [(u32, u32); 4] = [
    (ELEM_FIRE, BI_CRSFVULN),
    (ELEM_ACID, BI_CRSAVULN),
    (ELEM_COLD, BI_CRSCVULN),
    (ELEM_ELEC, BI_CRSEVULN),
];

pub(crate) struct EquipmentCurses<'a> {
    item: &'a BorgItem,
}

impl<'a> EquipmentCurses<'a> {
    pub(crate) fn from_item(item: &'a BorgItem) -> Self {
        Self { item }
    }

    pub(super) fn apply(
        self,
        mut write: impl FnMut(Write),
        mut has_flag: impl FnMut(&[u8], u32) -> bool,
    ) {
        for (flag, index) in OBJECT_FLAGS {
            if has_flag(&self.item.flags, flag) {
                write(Write::Set(index, 1));
            }
        }

        for (curse, index, additional) in CURSES {
            if self.item.curses[curse as usize] {
                write(Write::Set(index, 1));
                if let Some(additional) = additional {
                    write(Write::Set(additional, 1));
                }
            }
        }

        for (element, index) in VULNERABILITIES {
            if self.item.el_info[element as usize].res_level == -1 {
                write(Write::Set(index, 1));
            }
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
        Flag(u32),
        Write(Write),
    }

    // The donor block at c0701cf2, with each trait update recorded as a write.
    fn donor(
        item: &BorgItem,
        mut write: impl FnMut(Write),
        mut of_has: impl FnMut(&[u8], u32) -> bool,
    ) {
        /* Various flags */
        for (flag, bi) in [
            (OF_SLOW_DIGEST, BI_SDIG),
            (OF_AGGRAVATE, BI_CRSAGRV),
            (OF_IMPAIR_HP, BI_CRSHPIMP),
            (OF_IMPAIR_MANA, BI_CRSMPIMP),
            (OF_AFRAID, BI_CRSFEAR),
            (OF_DRAIN_EXP, BI_CRSDRAIN_XP),
        ] {
            if of_has(&item.flags, flag) {
                write(Write::Set(bi, 1));
            }
        }

        /* curses that don't have flags or stat changes that are tracked
         * elsewhere */
        let c = |k: u32| item.curses[k as usize];
        if c(BORG_CURSE_VULNERABILITY) {
            write(Write::Set(BI_CRSVULN, 1));
        }
        if c(BORG_CURSE_TELEPORTATION) {
            write(Write::Set(BI_CRSTELE, 1));
        }
        if c(BORG_CURSE_DULLNESS) {
            write(Write::Set(BI_CRSDULL, 1));
        }
        if c(BORG_CURSE_SICKLINESS) {
            write(Write::Set(BI_CRSSICK, 1));
        }
        if c(BORG_CURSE_ENVELOPING) {
            write(Write::Set(BI_CRSENVELOPING, 1));
        }
        if c(BORG_CURSE_IRRITATION) {
            write(Write::Set(BI_CRSAGRV, 1));
            write(Write::Set(BI_CRSIRRITATION, 1));
        }
        if c(BORG_CURSE_WEAKNESS) {
            write(Write::Set(BI_CRSWEAK, 1));
        }
        if c(BORG_CURSE_CLUMSINESS) {
            write(Write::Set(BI_CRSCLUM, 1));
        }
        if c(BORG_CURSE_SLOWNESS) {
            write(Write::Set(BI_CRSSLOW, 1));
        }
        if c(BORG_CURSE_ANNOYANCE) {
            write(Write::Set(BI_CRSANNOY, 1));
        }
        if c(BORG_CURSE_POISON) {
            write(Write::Set(BI_CRSPOIS, 1));
        }
        if c(BORG_CURSE_SIREN) {
            write(Write::Set(BI_CRSSIREN, 1));
        }
        if c(BORG_CURSE_HALLUCINATION) {
            write(Write::Set(BI_CRSHALU, 1));
        }
        if c(BORG_CURSE_PARALYSIS) {
            write(Write::Set(BI_CRSPARA, 1));
        }
        if c(BORG_CURSE_DEMON_SUMMON) {
            write(Write::Set(BI_CRSSDEM, 1));
        }
        if c(BORG_CURSE_DRAGON_SUMMON) {
            write(Write::Set(BI_CRSSDRA, 1));
        }
        if c(BORG_CURSE_UNDEAD_SUMMON) {
            write(Write::Set(BI_CRSSUND, 1));
        }
        if c(BORG_CURSE_IMPAIR_MANA_RECOVERY) {
            write(Write::Set(BI_CRSMPIMP, 1));
        }
        if c(BORG_CURSE_IMPAIR_HITPOINT_RECOVERY) {
            write(Write::Set(BI_CRSHPIMP, 1));
        }
        if c(BORG_CURSE_COWARDICE) {
            write(Write::Set(BI_CRSFEAR, 1));
        }
        if c(BORG_CURSE_STONE) {
            write(Write::Set(BI_CRSSTONE, 1));
        }
        if c(BORG_CURSE_ANTI_TELEPORTATION) {
            write(Write::Set(BI_CRSNOTEL, 1));
        }
        if c(BORG_CURSE_TREACHEROUS_WEAPON) {
            write(Write::Set(BI_CRSTWEP, 1));
        }
        if c(BORG_CURSE_BURNING_UP) {
            write(Write::Set(BI_CRSFVULN, 1));
            write(Write::Set(BI_RCOLD, 1));
        }
        if c(BORG_CURSE_CHILLED_TO_THE_BONE) {
            write(Write::Set(BI_CRSCVULN, 1));
            write(Write::Set(BI_RFIRE, 1));
        }
        if c(BORG_CURSE_STEELSKIN) {
            write(Write::Set(BI_CRSSTEELSKIN, 1));
        }
        if c(BORG_CURSE_AIR_SWING) {
            write(Write::Set(BI_CRSAIRSWING, 1));
        }
        if c(BORG_CURSE_UNKNOWN) {
            write(Write::Set(BI_CRSUNKNO, 1));
        }

        let r = |e: u32| i32::from(item.el_info[e as usize].res_level);
        if r(ELEM_FIRE) == -1 {
            write(Write::Set(BI_CRSFVULN, 1));
        }
        if r(ELEM_ACID) == -1 {
            write(Write::Set(BI_CRSAVULN, 1));
        }
        if r(ELEM_COLD) == -1 {
            write(Write::Set(BI_CRSCVULN, 1));
        }
        if r(ELEM_ELEC) == -1 {
            write(Write::Set(BI_CRSEVULN, 1));
        }
    }

    fn trace(item: &BorgItem, original: bool) -> Vec<Event> {
        let events = RefCell::new(Vec::new());
        let write = |write| events.borrow_mut().push(Event::Write(write));
        let flag = |flags: &[u8], index| {
            assert_eq!(flags, item.flags);
            events.borrow_mut().push(Event::Flag(index));
            crate::engine::flag_has(flags, index as i32)
        };
        if original {
            donor(item, write, flag);
        } else {
            crate::track_r::equipment_curses(EquipmentCurses::from_item(item), write, flag);
        }
        events.into_inner()
    }

    #[test]
    fn equipment_curses_keep_flag_order_and_secondary_curse_effects() {
        use Event::{Flag, Write as TraitWrite};

        let mut item = blank_item();
        let aggravate = (OF_AGGRAVATE - 1) as usize;
        item.flags[aggravate / 8] |= 1 << (aggravate % 8);
        for curse in [
            BORG_CURSE_IRRITATION,
            BORG_CURSE_BURNING_UP,
            BORG_CURSE_CHILLED_TO_THE_BONE,
            BORG_CURSE_UNKNOWN,
        ] {
            item.curses[curse as usize] = true;
        }
        item.el_info[ELEM_FIRE as usize].res_level = -1;
        item.el_info[ELEM_ACID as usize].res_level = -2;
        item.el_info[ELEM_COLD as usize].res_level = 1;
        item.el_info[ELEM_ELEC as usize].res_level = -1;

        assert_eq!(
            trace(&item, false),
            [
                Flag(OF_SLOW_DIGEST),
                Flag(OF_AGGRAVATE),
                TraitWrite(Write::Set(BI_CRSAGRV, 1)),
                Flag(OF_IMPAIR_HP),
                Flag(OF_IMPAIR_MANA),
                Flag(OF_AFRAID),
                Flag(OF_DRAIN_EXP),
                TraitWrite(Write::Set(BI_CRSAGRV, 1)),
                TraitWrite(Write::Set(BI_CRSIRRITATION, 1)),
                TraitWrite(Write::Set(BI_CRSFVULN, 1)),
                TraitWrite(Write::Set(BI_RCOLD, 1)),
                TraitWrite(Write::Set(BI_CRSCVULN, 1)),
                TraitWrite(Write::Set(BI_RFIRE, 1)),
                TraitWrite(Write::Set(BI_CRSUNKNO, 1)),
                TraitWrite(Write::Set(BI_CRSFVULN, 1)),
                TraitWrite(Write::Set(BI_CRSEVULN, 1)),
            ]
        );
    }

    #[test]
    fn equipment_curses_match_donor_writes_and_flag_reads_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328fu64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..30_000 {
            let mut item = blank_item();
            for byte in &mut item.flags {
                *byte = next() as u8;
            }
            for curse in &mut item.curses {
                *curse = next() & 1 != 0;
            }
            for element in &mut item.el_info {
                element.res_level = (next() % 6) as i16 - 2;
            }
            assert_eq!(trace(&item, false), trace(&item, true), "case {case}");
        }
    }
}
