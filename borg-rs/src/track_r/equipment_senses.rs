//! See-invisible, free action, and blindness protection at equipment closeout.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_FRACT, BI_RBLIND, BI_RDARK, BI_RLITE, BI_SAV, BI_SINV,
};

pub(super) fn apply<S>(
    state: &mut S,
    see_inv: i16,
    mut trait_value: impl FnMut(&S, u32) -> i32,
    sense_invisible_legal: impl FnOnce(&S) -> bool,
    mut write: impl FnMut(&mut S, Write),
) {
    if see_inv >= 1 {
        write(state, Write::Set(BI_SINV, 1));
    }
    // Only credit the spell in town, so it does not prevent recalling down.
    if trait_value(state, BI_CDEPTH) == 0 && sense_invisible_legal(state) {
        write(state, Write::Set(BI_SINV, 1));
    }
    if trait_value(state, BI_SAV) >= 100 {
        write(state, Write::Set(BI_FRACT, 1));
    }
    if trait_value(state, BI_SAV) >= 100
        && trait_value(state, BI_RDARK) != 0
        && trait_value(state, BI_RLITE) != 0
    {
        write(state, Write::Set(BI_RBLIND, 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Read(u32),
        Spell(i32),
        Update(Write),
    }

    struct Fixture {
        traits: [i32; crate::borg_headers::borg_trait_h::BI_MAX as usize],
        events: RefCell<Vec<Event>>,
    }

    fn trace(
        see_inv: i16,
        depth: i32,
        saving: i32,
        dark: i32,
        light: i32,
        legal: bool,
    ) -> Vec<Event> {
        trace_inputs(see_inv, [depth, saving, dark, light], legal, false)
    }

    fn trace_inputs(see_inv: i16, inputs: [i32; 4], legal: bool, donor: bool) -> Vec<Event> {
        let mut state = Fixture {
            traits: [0; crate::borg_headers::borg_trait_h::BI_MAX as usize],
            events: RefCell::default(),
        };
        for (index, value) in [BI_CDEPTH, BI_SAV, BI_RDARK, BI_RLITE]
            .into_iter()
            .zip(inputs)
        {
            state.traits[index as usize] = value;
        }
        let read = |state: &Fixture, index: u32| {
            state.events.borrow_mut().push(Event::Read(index));
            state.traits[index as usize]
        };
        let spell = |state: &Fixture| {
            state
                .events
                .borrow_mut()
                .push(Event::Spell(state.traits[BI_SINV as usize]));
            legal
        };
        let write = |state: &mut Fixture, write| {
            state.events.get_mut().push(Event::Update(write));
            let Write::Set(index, value) = write else {
                panic!("expected a trait assignment")
            };
            state.traits[index as usize] = value;
        };
        if donor {
            // Inline equipment rules at a5921baf with their trait accesses traced.
            if see_inv >= 1 {
                write(&mut state, Write::Set(BI_SINV, 1));
            }
            if read(&state, BI_CDEPTH) == 0 && spell(&state) {
                write(&mut state, Write::Set(BI_SINV, 1));
            }
            if read(&state, BI_SAV) >= 100 {
                write(&mut state, Write::Set(BI_FRACT, 1));
            }
            if read(&state, BI_SAV) >= 100
                && read(&state, BI_RDARK) != 0
                && read(&state, BI_RLITE) != 0
            {
                write(&mut state, Write::Set(BI_RBLIND, 1));
            }
        } else {
            crate::track_r::equipment_senses(&mut state, see_inv, read, spell, write);
        }
        state.events.into_inner()
    }

    #[test]
    fn equipment_senses_match_the_donor_on_30000_inputs() {
        let mut seed = 0xb414_6638_b9a7_4acf_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for case in 0..30_000 {
            let see_inv = (next() % 5) as i16 - 2;
            let inputs = [
                (next() % 4) as i32 - 1,
                (next() % 6) as i32 + 97,
                (next() % 5) as i32 - 2,
                (next() % 5) as i32 - 2,
            ];
            let legal = next() % 2 == 0;
            assert_eq!(
                trace_inputs(see_inv, inputs, legal, false),
                trace_inputs(see_inv, inputs, legal, true),
                "case {case}"
            );
        }
    }

    #[test]
    fn equipment_senses_preserve_order_and_both_see_invisible_writes() {
        use Event::{Read, Spell, Update};
        assert_eq!(
            trace(1, 0, 100, -1, 1, true),
            [
                Update(Write::Set(BI_SINV, 1)),
                Read(BI_CDEPTH),
                Spell(1),
                Update(Write::Set(BI_SINV, 1)),
                Read(BI_SAV),
                Update(Write::Set(BI_FRACT, 1)),
                Read(BI_SAV),
                Read(BI_RDARK),
                Read(BI_RLITE),
                Update(Write::Set(BI_RBLIND, 1)),
            ],
        );
        assert_eq!(
            trace(0, 0, 99, 1, 1, true),
            [
                Read(BI_CDEPTH),
                Spell(0),
                Update(Write::Set(BI_SINV, 1)),
                Read(BI_SAV),
                Read(BI_SAV)
            ],
        );
    }

    #[test]
    fn equipment_senses_keep_spell_and_resistance_reads_conditional() {
        use Event::{Read, Spell, Update};
        assert_eq!(
            trace(0, 1, 99, 1, 1, true),
            [Read(BI_CDEPTH), Read(BI_SAV), Read(BI_SAV)],
        );
        assert_eq!(
            trace(0, 0, 101, 0, 1, false),
            [
                Read(BI_CDEPTH),
                Spell(0),
                Read(BI_SAV),
                Update(Write::Set(BI_FRACT, 1)),
                Read(BI_SAV),
                Read(BI_RDARK)
            ],
        );
        assert_eq!(
            trace(0, 1, 100, 1, 0, true),
            [
                Read(BI_CDEPTH),
                Read(BI_SAV),
                Update(Write::Set(BI_FRACT, 1)),
                Read(BI_SAV),
                Read(BI_RDARK),
                Read(BI_RLITE)
            ],
        );
    }
}
