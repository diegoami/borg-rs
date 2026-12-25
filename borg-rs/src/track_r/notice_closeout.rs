//! Swap resistance, encumbrance, and final-fight supply rules for the trait notice.

use crate::borg_headers::borg_magic_h::{borg_spells, RESISTANCE, RESIST_POISON};
use crate::borg_headers::borg_trait_h::*;
use crate::borg_trait_swap::SwapFlags;

struct Resistance {
    current: u32,
    with_swap: u32,
    swap_flag: fn(&SwapFlags) -> bool,
    spell: Option<borg_spells>,
}

impl Resistance {
    const fn new(
        current: u32,
        with_swap: u32,
        swap_flag: fn(&SwapFlags) -> bool,
        spell: Option<borg_spells>,
    ) -> Self {
        Self {
            current,
            with_swap,
            swap_flag,
            spell,
        }
    }
}

const RESISTANCES: &[Resistance] = &[
    Resistance::new(BI_RACID, BI_SRACID, |s| s.resist_acid, Some(RESISTANCE)),
    Resistance::new(BI_RELEC, BI_SRELEC, |s| s.resist_elec, Some(RESISTANCE)),
    Resistance::new(BI_RFIRE, BI_SRFIRE, |s| s.resist_fire, Some(RESISTANCE)),
    Resistance::new(BI_RCOLD, BI_SRCOLD, |s| s.resist_cold, Some(RESISTANCE)),
    Resistance::new(BI_RPOIS, BI_SRPOIS, |s| s.resist_pois, Some(RESIST_POISON)),
    Resistance::new(BI_RFEAR, BI_SRFEAR, |s| s.resist_fear, None),
    Resistance::new(BI_RLITE, BI_SRLITE, |s| s.resist_light, None),
    Resistance::new(BI_RDARK, BI_SRDARK, |s| s.resist_dark, None),
    Resistance::new(BI_RBLIND, BI_SRBLIND, |s| s.resist_blind, None),
    Resistance::new(BI_RCONF, BI_SRCONF, |s| s.resist_conf, None),
    Resistance::new(BI_RSND, BI_SRSND, |s| s.resist_sound, None),
    Resistance::new(BI_RSHRD, BI_SRSHRD, |s| s.resist_shard, None),
    Resistance::new(BI_RNXUS, BI_SRNXUS, |s| s.resist_nexus, None),
    Resistance::new(BI_RNTHR, BI_SRNTHR, |s| s.resist_neth, None),
    Resistance::new(BI_RKAOS, BI_SRKAOS, |s| s.resist_chaos, None),
    Resistance::new(BI_RDIS, BI_SRDIS, |s| s.resist_disen, None),
    Resistance::new(BI_HLIFE, BI_SHLIFE, |s| s.hold_life, None),
    Resistance::new(BI_FRACT, BI_SFRACT, |s| s.free_act, None),
];

pub(crate) fn swap_resistances<S>(
    state: &mut S,
    armour: &SwapFlags,
    weapon: &SwapFlags,
    mut current: impl FnMut(&S, u32) -> i32,
    mut spell_legal: impl FnMut(&S, borg_spells, i32) -> bool,
    mut write: impl FnMut(&mut S, u32, i32),
) {
    for rule in RESISTANCES {
        let available = current(state, rule.current) != 0
            || (rule.swap_flag)(armour)
            || (rule.swap_flag)(weapon)
            || rule
                .spell
                .is_some_and(|spell| spell_legal(state, spell, 15));
        write(state, rule.with_swap, i32::from(available));
    }
}

/// Carry limits in pounds by the strength index (`borg_adj_str_wgt`).
const CARRY_LIMITS: [i32; 38] = [
    5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 22, 24, 26, 28, 30, 30, 30, 30, 30,
    30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Pace {
    pub(crate) carry: i32,
    pub(crate) speed: i32,
    pub(crate) game_ratio: i16,
}

pub(crate) fn encumbrance(strength_index: i32, weight: i32, speed: i32) -> Pace {
    let carry = CARRY_LIMITS[strength_index as usize] * 100;
    let penalty = if weight > carry / 2 {
        (weight - carry / 2) / (carry / 10)
    } else {
        0
    };
    let speed = (speed - penalty).min(199);
    let game_ratio = if speed > 110 {
        (100_000 / ((speed - 110) * 10 + 100)) as i16
    } else {
        1000
    };
    Pace {
        carry,
        speed,
        game_ratio,
    }
}

pub(crate) fn stocking_for_final_fight<S>(
    state: &mut S,
    max_depth: i32,
    home_and_pack_healing: impl FnOnce(&mut S) -> [i32; 6],
    home_and_pack_speed: impl FnOnce(&S) -> (i32, i32),
) -> bool {
    if max_depth < 99 {
        return false;
    }
    let healing: i32 = home_and_pack_healing(state).into_iter().sum();
    healing < 30 || {
        let (home, pack) = home_and_pack_speed(state);
        home + pack < 15
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Read(u32),
        Spell(borg_spells, i32),
        Write(u32, i32),
    }

    struct ResistanceTrace {
        events: RefCell<Vec<Event>>,
        worn: [i32; BI_MAX as usize],
        available_spells: u32,
        next_spell: Cell<u32>,
    }

    impl ResistanceTrace {
        fn read(&self, trait_id: u32) -> i32 {
            self.events.borrow_mut().push(Event::Read(trait_id));
            self.worn[trait_id as usize]
        }

        fn spell(&self, spell: borg_spells, max_failure: i32) -> bool {
            self.events
                .borrow_mut()
                .push(Event::Spell(spell, max_failure));
            let next = self.next_spell.get();
            self.next_spell.set(next + 1);
            self.available_spells & (1 << next) != 0
        }

        fn write(&mut self, trait_id: u32, available: i32) {
            self.events
                .get_mut()
                .push(Event::Write(trait_id, available));
        }
    }

    fn donor_resistances(st: &mut ResistanceTrace, a: &SwapFlags, w: &SwapFlags) {
        let v =
            st.read(BI_RACID) != 0 || a.resist_acid || w.resist_acid || st.spell(RESISTANCE, 15);
        st.write(BI_SRACID, i32::from(v));
        let v =
            st.read(BI_RELEC) != 0 || a.resist_elec || w.resist_elec || st.spell(RESISTANCE, 15);
        st.write(BI_SRELEC, i32::from(v));
        let v =
            st.read(BI_RFIRE) != 0 || a.resist_fire || w.resist_fire || st.spell(RESISTANCE, 15);
        st.write(BI_SRFIRE, i32::from(v));
        let v =
            st.read(BI_RCOLD) != 0 || a.resist_cold || w.resist_cold || st.spell(RESISTANCE, 15);
        st.write(BI_SRCOLD, i32::from(v));
        let v =
            st.read(BI_RPOIS) != 0 || a.resist_pois || w.resist_pois || st.spell(RESIST_POISON, 15);
        st.write(BI_SRPOIS, i32::from(v));

        let mut swap = |with_swap, base, armour, weapon| {
            let v = st.read(base) != 0 || armour || weapon;
            st.write(with_swap, i32::from(v));
        };
        swap(BI_SRFEAR, BI_RFEAR, a.resist_fear, w.resist_fear);
        swap(BI_SRLITE, BI_RLITE, a.resist_light, w.resist_light);
        swap(BI_SRDARK, BI_RDARK, a.resist_dark, w.resist_dark);
        swap(BI_SRBLIND, BI_RBLIND, a.resist_blind, w.resist_blind);
        swap(BI_SRCONF, BI_RCONF, a.resist_conf, w.resist_conf);
        swap(BI_SRSND, BI_RSND, a.resist_sound, w.resist_sound);
        swap(BI_SRSHRD, BI_RSHRD, a.resist_shard, w.resist_shard);
        swap(BI_SRNXUS, BI_RNXUS, a.resist_nexus, w.resist_nexus);
        swap(BI_SRNTHR, BI_RNTHR, a.resist_neth, w.resist_neth);
        swap(BI_SRKAOS, BI_RKAOS, a.resist_chaos, w.resist_chaos);
        swap(BI_SRDIS, BI_RDIS, a.resist_disen, w.resist_disen);
        swap(BI_SHLIFE, BI_HLIFE, a.hold_life, w.hold_life);
        swap(BI_SFRACT, BI_FRACT, a.free_act, w.free_act);
    }

    fn donor_pace(strength_index: usize, weight: i32, initial_speed: i32) -> Pace {
        let limits = [
            5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 22, 24, 26, 28, 30, 30, 30,
            30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
        ];
        let carry = limits[strength_index] * 100;
        let mut speed = initial_speed;
        if weight > carry / 2 {
            speed -= (weight - (carry / 2)) / (carry / 10);
        }
        if speed > 199 {
            speed = 199;
        }
        let game_ratio = if speed > 110 {
            (100000 / (((speed - 110) * 10) + 100)) as i16
        } else {
            1000
        };
        Pace {
            carry,
            speed,
            game_ratio,
        }
    }

    fn donor_final_stock(
        depth: i32,
        healing: impl FnOnce() -> [i32; 6],
        speed: impl FnOnce() -> (i32, i32),
    ) -> bool {
        if depth >= 99 {
            let [pack_heal, pack_ezheal, pack_life, home_heal, home_ezheal, home_life] = healing();
            let mut total_big_heal = pack_heal;
            total_big_heal += pack_ezheal;
            total_big_heal += pack_life;
            total_big_heal += home_heal;
            total_big_heal += home_ezheal;
            total_big_heal += home_life;
            return total_big_heal < 30 || {
                let (home_speed, pack_speed) = speed();
                home_speed + pack_speed < 15
            };
        }
        false
    }

    fn swap_flags(bits: u32) -> SwapFlags {
        let flag = |i: u32| bits & (1u32 << i) != 0;
        SwapFlags {
            resist_acid: flag(0),
            resist_elec: flag(1),
            resist_fire: flag(2),
            resist_cold: flag(3),
            resist_pois: flag(4),
            resist_fear: flag(5),
            resist_light: flag(6),
            resist_dark: flag(7),
            resist_blind: flag(8),
            resist_conf: flag(9),
            resist_sound: flag(10),
            resist_shard: flag(11),
            resist_nexus: flag(12),
            resist_neth: flag(13),
            resist_chaos: flag(14),
            resist_disen: flag(15),
            hold_life: flag(16),
            free_act: flag(17),
            ..SwapFlags::default()
        }
    }

    #[test]
    fn notice_closeout_resistance_reads_and_writes_match_the_donor() {
        for mask in std::iter::once(0)
            .chain((0..18).map(|i| 1u32 << i))
            .chain(std::iter::once(u32::MAX))
        {
            for source in 0..3 {
                for available_spells in [0, 0b10101, 0b01010, 0b11111] {
                    let mut worn = [0; BI_MAX as usize];
                    if source == 0 {
                        for (i, trait_id) in [
                            BI_RACID, BI_RELEC, BI_RFIRE, BI_RCOLD, BI_RPOIS, BI_RFEAR, BI_RLITE,
                            BI_RDARK, BI_RBLIND, BI_RCONF, BI_RSND, BI_RSHRD, BI_RNXUS, BI_RNTHR,
                            BI_RKAOS, BI_RDIS, BI_HLIFE, BI_FRACT,
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if mask & (1 << i) != 0 {
                                worn[trait_id as usize] = -1;
                            }
                        }
                    }
                    let armour = swap_flags(if source == 1 { mask } else { 0 });
                    let weapon = swap_flags(if source == 2 { mask } else { 0 });
                    let trace = || ResistanceTrace {
                        worn,
                        available_spells,
                        next_spell: Cell::new(0),
                        events: RefCell::new(Vec::new()),
                    };
                    let mut expected = trace();
                    let mut actual = trace();
                    donor_resistances(&mut expected, &armour, &weapon);
                    swap_resistances(
                        &mut actual,
                        &armour,
                        &weapon,
                        ResistanceTrace::read,
                        ResistanceTrace::spell,
                        ResistanceTrace::write,
                    );
                    assert_eq!(
                        actual.events, expected.events,
                        "mask {mask}, source {source}, spells {available_spells}"
                    );
                }
            }
        }
    }

    #[test]
    fn notice_closeout_pace_matches_the_donor_at_all_strength_indices() {
        for index in 0..38 {
            let carry = donor_pace(index, 0, 110).carry;
            let half = carry / 2;
            for weight in [
                i32::MIN,
                0,
                half,
                half + 1,
                half + carry / 10 - 1,
                half + carry / 10,
                carry,
                8000,
            ] {
                for speed in [109, 110, 111, 199, 200, 201] {
                    assert_eq!(
                        encumbrance(index as i32, weight, speed),
                        donor_pace(index, weight, speed),
                        "strength {index}, weight {weight}, speed {speed}"
                    );
                }
            }
        }
    }

    #[test]
    fn notice_closeout_final_stock_matches_the_donor_and_its_lazy_reads() {
        for depth in [98, 99, 100] {
            for healing in [
                [1, 2, 3, 4, 5, 14],
                [1, 2, 3, 4, 5, 15],
                [1, 2, 3, 4, 5, 16],
            ] {
                for speed in [(10, 4), (10, 5), (10, 6)] {
                    let expected_calls = RefCell::new(Vec::new());
                    let expected = donor_final_stock(
                        depth,
                        || {
                            expected_calls.borrow_mut().push("home and healing");
                            healing
                        },
                        || {
                            expected_calls.borrow_mut().push("speed");
                            speed
                        },
                    );
                    let mut actual_calls = RefCell::new(Vec::new());
                    let actual = stocking_for_final_fight(
                        &mut actual_calls,
                        depth,
                        |calls| {
                            calls.get_mut().push("home and healing");
                            healing
                        },
                        |calls| {
                            calls.borrow_mut().push("speed");
                            speed
                        },
                    );
                    assert_eq!(
                        actual, expected,
                        "depth {depth}, healing {healing:?}, speed {speed:?}"
                    );
                    assert_eq!(actual_calls, expected_calls);
                }
            }
        }
    }
}
