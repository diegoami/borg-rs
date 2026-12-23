//! Elemental vulnerability closeout from patch 0136 (C: angband/src/borg/borg-trait.c:2184-2214).
//!
//! A vulnerability trait can come from a curse or an item's elemental vulnerability.
//! Unless immune, it cancels one level of permanent resistance. With no permanent
//! resistance, it marks vulnerability, which the damage model rates at 4/3 damage.
//! Temporary resistance is tracked separately.
//!
//! The Rust vanilla profile deliberately retains the existing Rust rule.
//! Stock Angband omits this closeout.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_CRSAVULN, BI_CRSCVULN, BI_CRSEVULN, BI_CRSFVULN, BI_IACID, BI_ICOLD, BI_IELEC, BI_IFIRE,
    BI_RACID, BI_RCOLD, BI_RELEC, BI_RFIRE, BI_VACID, BI_VCOLD, BI_VELEC, BI_VFIRE,
};

pub(super) fn apply<S>(
    state: &mut S,
    mut trait_value: impl FnMut(&S, u32) -> i32,
    mut write: impl FnMut(&mut S, Write),
) {
    for (curse, immunity, resistance, vulnerability) in [
        (BI_CRSFVULN, BI_IFIRE, BI_RFIRE, BI_VFIRE),
        (BI_CRSCVULN, BI_ICOLD, BI_RCOLD, BI_VCOLD),
        (BI_CRSEVULN, BI_IELEC, BI_RELEC, BI_VELEC),
        (BI_CRSAVULN, BI_IACID, BI_RACID, BI_VACID),
    ] {
        if trait_value(state, curse) != 0 && trait_value(state, immunity) == 0 {
            let change = if trait_value(state, resistance) != 0 {
                Write::Set(resistance, 0)
            } else {
                Write::Set(vulnerability, 1)
            };
            write(state, change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Read(u32),
        Update(Write),
    }

    struct Fixture {
        traits: [i32; crate::borg_headers::borg_trait_h::BI_MAX as usize],
        events: RefCell<Vec<Event>>,
    }

    // Trace the inline 0136 block at beb8176a. The C counterpart is
    // angband/src/borg/borg-trait.c:2184-2214.
    fn donor(
        state: &mut Fixture,
        trait_value: impl Fn(&Fixture, u32) -> i32,
        write: impl Fn(&mut Fixture, Write),
    ) {
        if trait_value(state, BI_CRSFVULN) != 0 && trait_value(state, BI_IFIRE) == 0 {
            if trait_value(state, BI_RFIRE) != 0 {
                write(state, Write::Set(BI_RFIRE, 0));
            } else {
                write(state, Write::Set(BI_VFIRE, 1));
            }
        }
        if trait_value(state, BI_CRSCVULN) != 0 && trait_value(state, BI_ICOLD) == 0 {
            if trait_value(state, BI_RCOLD) != 0 {
                write(state, Write::Set(BI_RCOLD, 0));
            } else {
                write(state, Write::Set(BI_VCOLD, 1));
            }
        }
        if trait_value(state, BI_CRSEVULN) != 0 && trait_value(state, BI_IELEC) == 0 {
            if trait_value(state, BI_RELEC) != 0 {
                write(state, Write::Set(BI_RELEC, 0));
            } else {
                write(state, Write::Set(BI_VELEC, 1));
            }
        }
        if trait_value(state, BI_CRSAVULN) != 0 && trait_value(state, BI_IACID) == 0 {
            if trait_value(state, BI_RACID) != 0 {
                write(state, Write::Set(BI_RACID, 0));
            } else {
                write(state, Write::Set(BI_VACID, 1));
            }
        }
    }

    fn trace(inputs: &[(u32, i32)], original: bool) -> Vec<Event> {
        let mut state = Fixture {
            traits: [0; crate::borg_headers::borg_trait_h::BI_MAX as usize],
            events: RefCell::default(),
        };
        for &(index, value) in inputs {
            state.traits[index as usize] = value;
        }
        let read = |state: &Fixture, index: u32| {
            state.events.borrow_mut().push(Event::Read(index));
            state.traits[index as usize]
        };
        let write = |state: &mut Fixture, change| {
            state.events.get_mut().push(Event::Update(change));
            let Write::Set(index, value) = change else {
                panic!("expected a trait assignment")
            };
            state.traits[index as usize] = value;
        };
        if original {
            donor(&mut state, read, write);
        } else {
            crate::track_r::equipment_vulnerabilities(&mut state, read, write);
        }
        state.events.into_inner()
    }

    #[test]
    fn equipment_vulnerabilities_preserve_element_order_and_conditional_reads() {
        use Event::{Read, Update};
        assert_eq!(
            trace(
                &[
                    (BI_CRSFVULN, -1),
                    (BI_IFIRE, -1),
                    (BI_RFIRE, 1),
                    (BI_CRSCVULN, 1),
                    (BI_RCOLD, -1),
                    (BI_CRSAVULN, 1),
                ],
                false
            ),
            [
                Read(BI_CRSFVULN),
                Read(BI_IFIRE),
                Read(BI_CRSCVULN),
                Read(BI_ICOLD),
                Read(BI_RCOLD),
                Update(Write::Set(BI_RCOLD, 0)),
                Read(BI_CRSEVULN),
                Read(BI_CRSAVULN),
                Read(BI_IACID),
                Read(BI_RACID),
                Update(Write::Set(BI_VACID, 1)),
            ],
        );
    }

    #[test]
    fn equipment_vulnerabilities_match_inline_donor_on_30000_inputs() {
        let indices = [
            BI_CRSFVULN,
            BI_IFIRE,
            BI_RFIRE,
            BI_VFIRE,
            BI_CRSCVULN,
            BI_ICOLD,
            BI_RCOLD,
            BI_VCOLD,
            BI_CRSEVULN,
            BI_IELEC,
            BI_RELEC,
            BI_VELEC,
            BI_CRSAVULN,
            BI_IACID,
            BI_RACID,
            BI_VACID,
        ];
        let mut seed = 0xc093_a6cf_2b78_491d_u64;
        for case in 0..30_000 {
            let inputs = indices.map(|index| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (index, (seed % 5) as i32 - 2)
            });
            assert_eq!(trace(&inputs, false), trace(&inputs, true), "case {case}");
        }
    }
}
