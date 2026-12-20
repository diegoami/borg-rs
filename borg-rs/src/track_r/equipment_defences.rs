//! Equipped protections, resistances, sustains and multipurpose-item bonuses.

use super::equipment_traits::Write;
use crate::borg::BorgTemp;
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;
use crate::headers::list_elements_h::*;
use crate::headers::list_object_flags_h::*;

const PROTECTIONS: [(u32, u32); 9] = [
    (OF_REGEN, BI_REG),
    (OF_TELEPATHY, BI_ESP),
    (OF_SEE_INVIS, BI_SINV),
    (OF_FEATHER, BI_FEATH),
    (OF_FREE_ACT, BI_FRACT),
    (OF_HOLD_LIFE, BI_HLIFE),
    (OF_PROT_CONF, BI_RCONF),
    (OF_PROT_BLIND, BI_RBLIND),
    (OF_PROT_STUN, BI_PSTUN),
];

const IMMUNITIES: [(u32, u32, u32, TemporaryResistance); 4] = [
    (ELEM_FIRE, BI_IFIRE, BI_RFIRE, TemporaryResistance::Fire),
    (ELEM_ACID, BI_IACID, BI_RACID, TemporaryResistance::Acid),
    (ELEM_COLD, BI_ICOLD, BI_RCOLD, TemporaryResistance::Cold),
    (ELEM_ELEC, BI_IELEC, BI_RELEC, TemporaryResistance::Elec),
];

const RESISTANCES: [(u32, u32); 13] = [
    (ELEM_ACID, BI_RACID),
    (ELEM_ELEC, BI_RELEC),
    (ELEM_FIRE, BI_RFIRE),
    (ELEM_COLD, BI_RCOLD),
    (ELEM_POIS, BI_RPOIS),
    (ELEM_SOUND, BI_RSND),
    (ELEM_LIGHT, BI_RLITE),
    (ELEM_DARK, BI_RDARK),
    (ELEM_CHAOS, BI_RKAOS),
    (ELEM_DISEN, BI_RDIS),
    (ELEM_SHARD, BI_RSHRD),
    (ELEM_NEXUS, BI_RNXUS),
    (ELEM_NETHER, BI_RNTHR),
];

const SUSTAINS: [(u32, u32); 5] = [
    (OF_SUST_STR, BI_SSTR),
    (OF_SUST_INT, BI_SINT),
    (OF_SUST_WIS, BI_SWIS),
    (OF_SUST_DEX, BI_SDEX),
    (OF_SUST_CON, BI_SCON),
];

const HIGH_RESISTS: [u32; 7] = [
    ELEM_POIS,
    ELEM_SOUND,
    ELEM_SHARD,
    ELEM_NEXUS,
    ELEM_NETHER,
    ELEM_CHAOS,
    ELEM_DISEN,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TemporaryResistance {
    Fire,
    Acid,
    Cold,
    Elec,
}

impl TemporaryResistance {
    pub(crate) fn apply(self, temp: &mut BorgTemp) {
        match self {
            Self::Fire => temp.res_fire = true,
            Self::Acid => temp.res_acid = true,
            Self::Cold => temp.res_cold = true,
            Self::Elec => temp.res_elec = true,
        }
    }
}

pub(crate) struct EquipmentDefences<'a> {
    item: &'a BorgItem,
}

impl<'a> EquipmentDefences<'a> {
    pub(crate) fn from_item(item: &'a BorgItem) -> Self {
        Self { item }
    }

    pub(super) fn apply(
        self,
        mut write: impl FnMut(Write),
        mut mark: impl FnMut(TemporaryResistance),
        mut has_flag: impl FnMut(&[u8], u32) -> bool,
    ) {
        let level = |element: u32| self.item.el_info[element as usize].res_level;
        let mut flag = |index| has_flag(&self.item.flags, index);

        for (index, trait_index) in PROTECTIONS {
            if flag(index) {
                write(Write::Set(trait_index, 1));
            }
        }

        for (element, immunity, resistance, temporary) in IMMUNITIES {
            if level(element) == 3 {
                write(Write::Set(immunity, 1));
                write(Write::Set(resistance, 1));
                mark(temporary);
            }
        }

        for (element, trait_index) in RESISTANCES {
            if level(element) > 0 {
                write(Write::Set(trait_index, 1));
            }
        }

        for (index, trait_index) in SUSTAINS {
            if flag(index) {
                write(Write::Set(trait_index, 1));
            }
        }

        let high = HIGH_RESISTS
            .into_iter()
            .filter(|&element| level(element) > 0)
            .count() as i32;
        let base4 = [ELEM_FIRE, ELEM_COLD, ELEM_ELEC, ELEM_ACID]
            .into_iter()
            .all(|element| level(element) > 0);
        let sust_all = SUSTAINS.into_iter().all(|(index, _)| flag(index));
        let bonuses = high + i32::from(base4) + i32::from(sust_all);
        if bonuses > 2 {
            write(Write::Add(BI_MULTIPLE_BONUSES, bonuses));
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
        Temporary(TemporaryResistance),
    }

    // The donor block at c6588377, with each update recorded as an event.
    fn donor(
        item: &BorgItem,
        mut write: impl FnMut(Write),
        mut mark: impl FnMut(TemporaryResistance),
        mut of_has: impl FnMut(&[u8], u32) -> bool,
    ) {
        let r = |e: u32| i32::from(item.el_info[e as usize].res_level);

        for (flag, bi) in [
            (OF_REGEN, BI_REG),
            (OF_TELEPATHY, BI_ESP),
            (OF_SEE_INVIS, BI_SINV),
            (OF_FEATHER, BI_FEATH),
            (OF_FREE_ACT, BI_FRACT),
            (OF_HOLD_LIFE, BI_HLIFE),
            (OF_PROT_CONF, BI_RCONF),
            (OF_PROT_BLIND, BI_RBLIND),
            (OF_PROT_STUN, BI_PSTUN),
        ] {
            if of_has(&item.flags, flag) {
                write(Write::Set(bi, 1));
            }
        }

        /* Immunity flags */
        /* if you are immune you automatically resist */
        if r(ELEM_FIRE) == 3 {
            write(Write::Set(BI_IFIRE, 1));
            write(Write::Set(BI_RFIRE, 1));
            mark(TemporaryResistance::Fire);
        }
        if r(ELEM_ACID) == 3 {
            write(Write::Set(BI_IACID, 1));
            write(Write::Set(BI_RACID, 1));
            mark(TemporaryResistance::Acid);
        }
        if r(ELEM_COLD) == 3 {
            write(Write::Set(BI_ICOLD, 1));
            write(Write::Set(BI_RCOLD, 1));
            mark(TemporaryResistance::Cold);
        }
        if r(ELEM_ELEC) == 3 {
            write(Write::Set(BI_IELEC, 1));
            write(Write::Set(BI_RELEC, 1));
            mark(TemporaryResistance::Elec);
        }

        /* Resistance flags */
        for (elem, bi) in [
            (ELEM_ACID, BI_RACID),
            (ELEM_ELEC, BI_RELEC),
            (ELEM_FIRE, BI_RFIRE),
            (ELEM_COLD, BI_RCOLD),
            (ELEM_POIS, BI_RPOIS),
            (ELEM_SOUND, BI_RSND),
            (ELEM_LIGHT, BI_RLITE),
            (ELEM_DARK, BI_RDARK),
            (ELEM_CHAOS, BI_RKAOS),
            (ELEM_DISEN, BI_RDIS),
            (ELEM_SHARD, BI_RSHRD),
            (ELEM_NEXUS, BI_RNXUS),
            (ELEM_NETHER, BI_RNTHR),
        ] {
            if r(elem) > 0 {
                write(Write::Set(bi, 1));
            }
        }

        /* Sustain flags */
        for (flag, bi) in [
            (OF_SUST_STR, BI_SSTR),
            (OF_SUST_INT, BI_SINT),
            (OF_SUST_WIS, BI_SWIS),
            (OF_SUST_DEX, BI_SDEX),
            (OF_SUST_CON, BI_SCON),
        ] {
            if of_has(&item.flags, flag) {
                write(Write::Set(bi, 1));
            }
        }

        /* Good to have one item with multiple high resists */
        let high = [
            ELEM_POIS,
            ELEM_SOUND,
            ELEM_SHARD,
            ELEM_NEXUS,
            ELEM_NETHER,
            ELEM_CHAOS,
            ELEM_DISEN,
        ]
        .into_iter()
        .filter(|&e| r(e) > 0)
        .count() as i32;
        /* resist base 4 */
        let base4 = r(ELEM_FIRE) > 0 && r(ELEM_COLD) > 0 && r(ELEM_ELEC) > 0 && r(ELEM_ACID) > 0;
        /* sustains all stats  */
        let sust_all = [
            OF_SUST_STR,
            OF_SUST_INT,
            OF_SUST_WIS,
            OF_SUST_DEX,
            OF_SUST_CON,
        ]
        .into_iter()
        .all(|f| of_has(&item.flags, f));
        let bonuses = high + i32::from(base4) + i32::from(sust_all);

        if bonuses > 2 {
            write(Write::Add(BI_MULTIPLE_BONUSES, bonuses));
        }
    }

    fn trace(item: &BorgItem, original: bool) -> Vec<Event> {
        let events = RefCell::new(Vec::new());
        let write = |write| events.borrow_mut().push(Event::Write(write));
        let mark = |resistance| events.borrow_mut().push(Event::Temporary(resistance));
        let flag = |flags: &[u8], index| {
            assert_eq!(flags, item.flags);
            events.borrow_mut().push(Event::Flag(index));
            crate::engine::flag_has(flags, index as i32)
        };
        if original {
            donor(item, write, mark, flag);
        } else {
            crate::track_r::equipment_defences(
                EquipmentDefences::from_item(item),
                write,
                mark,
                flag,
            );
        }
        events.into_inner()
    }

    #[test]
    fn equipment_defences_keep_immunity_order_and_sustain_short_circuit() {
        use Event::{Flag, Temporary, Write as TraitWrite};

        let mut item = blank_item();
        item.el_info[ELEM_FIRE as usize].res_level = 3;
        item.el_info[ELEM_ACID as usize].res_level = 4;
        item.el_info[ELEM_COLD as usize].res_level = -1;
        item.el_info[ELEM_ELEC as usize].res_level = 3;
        let sustain_strength = (OF_SUST_STR - 1) as usize;
        item.flags[sustain_strength / 8] |= 1 << (sustain_strength % 8);

        assert_eq!(
            trace(&item, false),
            [
                Flag(OF_REGEN),
                Flag(OF_TELEPATHY),
                Flag(OF_SEE_INVIS),
                Flag(OF_FEATHER),
                Flag(OF_FREE_ACT),
                Flag(OF_HOLD_LIFE),
                Flag(OF_PROT_CONF),
                Flag(OF_PROT_BLIND),
                Flag(OF_PROT_STUN),
                TraitWrite(Write::Set(BI_IFIRE, 1)),
                TraitWrite(Write::Set(BI_RFIRE, 1)),
                Temporary(TemporaryResistance::Fire),
                TraitWrite(Write::Set(BI_IELEC, 1)),
                TraitWrite(Write::Set(BI_RELEC, 1)),
                Temporary(TemporaryResistance::Elec),
                TraitWrite(Write::Set(BI_RACID, 1)),
                TraitWrite(Write::Set(BI_RELEC, 1)),
                TraitWrite(Write::Set(BI_RFIRE, 1)),
                Flag(OF_SUST_STR),
                TraitWrite(Write::Set(BI_SSTR, 1)),
                Flag(OF_SUST_INT),
                Flag(OF_SUST_WIS),
                Flag(OF_SUST_DEX),
                Flag(OF_SUST_CON),
                Flag(OF_SUST_STR),
                Flag(OF_SUST_INT),
            ],
        );
    }

    #[test]
    fn equipment_defences_match_donor_events_on_30000_inputs() {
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
            for element in &mut item.el_info {
                element.res_level = (next() % 7) as i16 - 2;
            }
            assert_eq!(trace(&item, false), trace(&item, true), "case {case}");
        }
    }
}
