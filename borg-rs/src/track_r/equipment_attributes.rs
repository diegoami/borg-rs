//! Post-scan equipment penalties and effective attributes.
//! C reference: `angband/src/borg/borg-trait.c`, unlight through mana and spell failure.

use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};

use super::equipment_traits::Write;
use super::minimum::CLASS_NECROMANCER;

// v19 applies stat curses before projecting the equipment-adjusted stats.
const CURSE_STAT_BASE: u32 = if super::PATCHED_V19 { BI_ASTR } else { BI_CSTR };

const CURSES: &[(u32, &[Write])] = &[
    (
        BI_CRSVULN,
        &[Write::Set(BI_CRSAGRV, 1), Write::Add(BI_ARMOR, -50)],
    ),
    (
        BI_CRSDULL,
        &[Write::Add(CURSE_STAT_BASE + STAT_INT, -5), Write::Add(CURSE_STAT_BASE + STAT_WIS, -5)],
    ),
    (
        BI_CRSSICK,
        &[
            Write::Add(CURSE_STAT_BASE + STAT_STR, -5),
            Write::Add(CURSE_STAT_BASE + STAT_DEX, -5),
            Write::Add(CURSE_STAT_BASE + STAT_CON, -5),
        ],
    ),
    (BI_CRSWEAK, &[Write::Add(CURSE_STAT_BASE + STAT_STR, -10)]),
    (BI_CRSCLUM, &[Write::Add(CURSE_STAT_BASE + STAT_DEX, -10)]),
    (BI_CRSSLOW, &[Write::Add(BI_SPEED, -5)]),
    (
        BI_CRSANNOY,
        &[
            Write::Add(BI_SPEED, -10),
            Write::Add(BI_STL, -10),
            Write::Set(BI_CRSAGRV, 1),
        ],
    ),
];

pub(crate) fn apply_curse_penalties<S>(
    state: &mut S,
    mut read: impl FnMut(&S, u32) -> i32,
    mut write: impl FnMut(&mut S, Write),
) {
    if read(state, BI_CLASS) == CLASS_NECROMANCER && read(state, BI_LIGHT) <= 0 {
        write(state, Write::Set(BI_LIGHT, 1));
    }
    for (flag, changes) in CURSES {
        if read(state, *flag) != 0 {
            for change in *changes {
                write(state, *change);
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Stat {
    pub(crate) index: i32,
    pub(crate) effective: i32,
}

pub(crate) fn stat_projection(
    current: i32,
    equipment: i32,
    race: i32,
    class: i32,
    modify: impl FnOnce(i32, i32) -> i32,
) -> Stat {
    let effective = modify(current, equipment + (race + class));
    let index = if effective <= 18 {
        effective - 3
    } else {
        // The last table entry groups every stat at 18/220 or higher.
        (15 + (effective - 18) / 10).min(37)
    };
    Stat { index, effective }
}

pub(crate) fn hp_adjustment(base_hp: i32, index: i32, level: i32) -> i32 {
    base_hp + BORG_ADJ_CON_MHP[index as usize] * level / 100
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SpellAdjustments {
    pub(crate) mana: i32,
    pub(crate) failure_adjustment: i32,
    pub(crate) minimum_failure: i32,
}

pub(crate) fn spell_adjustments(index: i32, level: i32, spell_first: i32) -> SpellAdjustments {
    let index = index as usize;
    SpellAdjustments {
        mana: BORG_ADJ_MAG_MANA[index] * (level - spell_first + 1) / 2,
        failure_adjustment: BORG_ADJ_MAG_STAT[index],
        minimum_failure: BORG_ADJ_MAG_FAIL[index],
    }
}

/// MAJOR HACK copied in because it is static in the main code
/// (`borg_adj_mag_mana`).
const BORG_ADJ_MAG_MANA: [i32; 38] = [
    0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200,
    225, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 800, 800, 800, 800,
];

/// `borg_adj_con_mhp`
const BORG_ADJ_CON_MHP: [i32; 38] = [
    -250, -150, -100, -75, -50, -25, -10, -5, 0, 5, 10, 25, 50, 75, 100, 150, 175, 200, 225, 250,
    275, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 900, 1000, 1100, 1250, 1250, 1250,
];

/// Stat Table (INT/WIS) -- Minimum failure rate (percentage)
/// (`borg_adj_mag_fail`)
const BORG_ADJ_MAG_FAIL: [i32; 38] = [
    99, 99, 99, 99, 99, 50, 30, 20, 15, 12, 11, 10, 9, 8, 7, 6, 6, 5, 5, 5, 4, 4, 4, 4, 3, 3, 2, 2,
    2, 2, 1, 1, 1, 1, 1, 0, 0, 0,
];

/// Stat Table (INT/WIS) -- failure rate adjustment (`borg_adj_mag_stat`)
const BORG_ADJ_MAG_STAT: [i32; 38] = [
    -5, -4, -3, -3, -2, -1, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 18, 21, 24,
    27, 30, 33, 36, 39, 42, 45, 48, 51, 54, 57,
];
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Read(u32),
        Write(Write),
    }

    struct Trace {
        traits: [i32; BI_MAX as usize],
        events: RefCell<Vec<Event>>,
    }

    impl Trace {
        fn read(&self, id: u32) -> i32 {
            self.events.borrow_mut().push(Event::Read(id));
            self.traits[id as usize]
        }

        fn write(&mut self, write: Write) {
            self.events.get_mut().push(Event::Write(write));
            match write {
                Write::Set(id, value) => self.traits[id as usize] = value,
                Write::Add(id, value) => self.traits[id as usize] += value,
            }
        }
    }

    fn donor_curses(st: &mut Trace) {
        let [str_, int, wis, dex, con] = if super::super::PATCHED_V19 {
            [BI_ASTR, BI_AINT, BI_AWIS, BI_ADEX, BI_ACON]
        } else {
            [BI_CSTR, BI_CINT, BI_CWIS, BI_CDEX, BI_CCON]
        };
        /* if the player has unlight count them as having light if they have none */
        if st.read(BI_CLASS) == CLASS_NECROMANCER && st.read(BI_LIGHT) <= 0 {
            st.write(Write::Set(BI_LIGHT, 1));
        }

        if st.read(BI_CRSVULN) != 0 {
            st.write(Write::Set(BI_CRSAGRV, 1));
            st.write(Write::Add(BI_ARMOR, -50));
        }
        if st.read(BI_CRSDULL) != 0 {
            st.write(Write::Add(int, -5));
            st.write(Write::Add(wis, -5));
        }
        if st.read(BI_CRSSICK) != 0 {
            st.write(Write::Add(str_, -5));
            st.write(Write::Add(dex, -5));
            st.write(Write::Add(con, -5));
        }
        if st.read(BI_CRSWEAK) != 0 {
            st.write(Write::Add(str_, -10));
        }
        if st.read(BI_CRSCLUM) != 0 {
            st.write(Write::Add(dex, -10));
        }
        if st.read(BI_CRSSLOW) != 0 {
            st.write(Write::Add(BI_SPEED, -5));
        }
        if st.read(BI_CRSANNOY) != 0 {
            st.write(Write::Add(BI_SPEED, -10));
            st.write(Write::Add(BI_STL, -10));
            st.write(Write::Set(BI_CRSAGRV, 1));
        }
    }

    fn donor_stat_index(value: i32) -> i32 {
        let index = if value <= 18 {
            value - 3
        } else if value <= 18 + 219 {
            15 + (value - 18) / 10
        } else {
            37
        };
        if index > 37 {
            37
        } else {
            index
        }
    }

    #[test]
    fn curse_penalties_preserve_order_and_accumulate() {
        let flags = [
            BI_CRSVULN,
            BI_CRSDULL,
            BI_CRSSICK,
            BI_CRSWEAK,
            BI_CRSCLUM,
            BI_CRSSLOW,
            BI_CRSANNOY,
        ];
        for class in [0, CLASS_NECROMANCER] {
            for light in [-1, 0, 1, 2] {
                for mask in 0..1 << flags.len() {
                    let mut traits = [0; BI_MAX as usize];
                    traits[BI_CLASS as usize] = class;
                    traits[BI_LIGHT as usize] = light;
                    traits[BI_SPEED as usize] = 110;
                    traits[BI_ARMOR as usize] = 5;
                    for (bit, flag) in flags.into_iter().enumerate() {
                        traits[flag as usize] = if mask & (1 << bit) != 0 { -1 } else { 0 };
                    }
                    let trace = || Trace {
                        traits,
                        events: RefCell::new(Vec::new()),
                    };
                    let mut expected = trace();
                    let mut actual = trace();
                    donor_curses(&mut expected);
                    apply_curse_penalties(&mut actual, Trace::read, Trace::write);
                    assert_eq!(actual.events, expected.events);
                    assert_eq!(actual.traits, expected.traits);
                }
            }
        }
    }

    #[test]
    fn projected_stat_preserves_the_engine_call_and_index_boundaries() {
        for effective in (-1..=270).chain([i32::MAX]) {
            assert_eq!(
                stat_projection(18, -3, 5, -1, |current, adjustment| {
                    assert_eq!((current, adjustment), (18, 1));
                    effective
                }),
                Stat {
                    effective,
                    index: donor_stat_index(effective)
                },
            );
        }
    }

    #[test]
    fn hp_and_spell_adjustments_preserve_integer_rounding_and_offsets() {
        assert_eq!(hp_adjustment(31, 0, 3), 24);
        assert_eq!(hp_adjustment(55, 37, 7), 142);
        assert_eq!(
            spell_adjustments(0, 1, 1),
            SpellAdjustments {
                mana: 0,
                failure_adjustment: -5,
                minimum_failure: 99,
            }
        );
        assert_eq!(
            spell_adjustments(37, 7, 3),
            SpellAdjustments {
                mana: 2000,
                failure_adjustment: 57,
                minimum_failure: 0,
            }
        );
        assert_eq!(spell_adjustments(9, 3, 5).mana, -45);
    }
}
