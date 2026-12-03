//! The Borg's knowledge of the game (Track O, O7): what it knows of the
//! game without asking the engine.
//!
//! This first part holds the game's formulas the Borg computes itself:
//! transcriptions of C functions that read nothing of the game (`distance`,
//! `flag_has`, `flag_next`, `modify_stat_value`), moved here from the engine
//! boundary (`engine.rs`) unchanged, so that decision code that uses them
//! does not depend on the engine and runs in tests without it.

use crate::headers::z_type_h::loc;

/// `distance(grid1, grid2)` (cave-view.c): the game's approximate
/// distance, `max(ay, ax) + min(ay, ax) / 2`. Computed here exactly as C
/// does; panics where C's `int` arithmetic would overflow (`grid2 - grid1`
/// or `abs` of `INT_MIN`, or the final sum), which C leaves undefined.
pub fn distance(grid1: loc, grid2: loc) -> i32 {
    let abs_diff = |a: i32, b: i32| {
        b.checked_sub(a).and_then(i32::checked_abs).expect("distance: coordinate difference overflows int")
    };
    let ay = abs_diff(grid1.y, grid2.y);
    let ax = abs_diff(grid1.x, grid2.x);
    let r = if ay > ax { ay.checked_add(ax >> 1) } else { ax.checked_add(ay >> 1) };
    r.expect("distance: result overflows int")
}

/// `FLAG_END` (z-bitflag.h): no flag.
pub const FLAG_END: i32 = 0;

/// `FLAG_START` (z-bitflag.h): the first flag.
pub const FLAG_START: i32 = 1;

/// The precondition of C's `flag_has(flags, size, flag)` with
/// `size = size_bytes`: `flag` is `FLAG_END` (C returns false before it
/// reads anything) or a flag whose byte `FLAG_OFFSET(flag)` is below the
/// size. C only `assert`s the upper bound, and the engine is built with
/// `-DNDEBUG`; a negative flag gives a huge `size_t` offset. Panics
/// otherwise (C would read outside the array).
pub(crate) fn check_flag_has(size_bytes: usize, flag: i32) {
    assert!(
        flag == FLAG_END || (flag >= FLAG_START && ((flag - FLAG_START) as usize) / 8 < size_bytes),
        "flag {flag} out of range for a {size_bytes}-byte flag set"
    );
}

/// `flag_has(flags, size, flag)` (z-bitflag.c) on a whole flag array; the
/// function behind `of_has`, `kf_has`, `rf_has` and friends. `FLAG_END`
/// (0) gives false, as in C; a flag outside the array panics (see
/// `check_flag_has`). A transcription of the C function (no FFI call, so
/// it is testable without the engine): for a checked flag it reads the
/// same byte and bit (`FLAG_OFFSET`, `FLAG_BINARY`).
pub fn flag_has(flags: &[u8], flag: i32) -> bool {
    check_flag_has(flags.len(), flag);
    if flag == FLAG_END {
        return false;
    }
    let f = (flag - FLAG_START) as usize;
    flags[f / 8] & (1 << (f % 8)) != 0
}

/// `flag_next(flags, size, flag)` (z-bitflag.c) on a whole flag array: the
/// first set flag from `flag` on, or `FLAG_END` (0). Panics for
/// `flag < FLAG_START`: C reads before the array there (for `FLAG_END`,
/// which its comment says starts at the beginning, `FLAG_OFFSET(0)` is
/// `SIZE_MAX / 8` stored in an `int`, i.e. -1). A start past the last flag
/// reads nothing and gives `FLAG_END`, as in C.
///
/// A transcription of the C loop (no FFI call): `for (f = flag; f <
/// FLAG_MAX(size); f++) if (flags[FLAG_OFFSET(f)] & FLAG_BINARY(f)) return
/// f;`. From `flag >= FLAG_START` every offset is inside the array.
pub fn flag_next(flags: &[u8], flag: i32) -> i32 {
    assert!(flag >= FLAG_START, "flag_next from flag {flag} (before FLAG_START)");
    // C's `FLAG_MAX(size)` is an `int`.
    assert!(flags.len() <= (i32::MAX as usize - 1) / 8, "flag set too large");
    let max_flags = (flags.len() * 8) as i32 + FLAG_START;
    (flag..max_flags)
        .find(|&f| {
            let f0 = (f - FLAG_START) as usize;
            flags[f0 / 8] & (1 << (f0 % 8)) != 0
        })
        .unwrap_or(FLAG_END)
}

/// `modify_stat_value(value, amount)` (player-util.c): a stat value
/// raised or lowered by `amount` points.
pub fn modify_stat_value(value: i32, amount: i32) -> i16 {
    // player-util.c, step by step as C does it; panics where C's `int`
    // arithmetic would overflow (`value += 10` past INT_MAX, `0 - amount`
    // for INT_MIN), which C leaves undefined.
    let mut value = value;
    if amount > 0 {
        for _ in 0..amount {
            if value < 18 {
                value += 1;
            } else {
                value = value.checked_add(10).expect("modify_stat_value: value overflows int");
            }
        }
    } else if amount < 0 {
        let n = 0i32.checked_sub(amount).expect("modify_stat_value: -amount overflows int");
        for _ in 0..n {
            if value >= 18 + 10 {
                value -= 10;
            } else if value > 18 {
                value = 18;
            } else if value > 3 {
                value -= 1;
            }
        }
    }
    // `return (value);` from an int to `int16_t`: gcc keeps the low 16 bits
    value as i16
}

#[cfg(test)]
mod tests {
    //! `flag_has`/`flag_next` need no engine: these are the boundaries of
    //! review finding 2 (docs/SELF-REVIEW.md F2).
    use super::*;

    #[test]
    fn flag_has_end_is_false_even_on_an_empty_set() {
        assert!(!flag_has(&[], FLAG_END));
        assert!(!flag_has(&[0xff], FLAG_END));
    }

    #[test]
    fn flag_has_matches_the_c_macros() {
        // FLAG_OFFSET(2) = 0, FLAG_BINARY(2) = 1 << 1
        assert!(flag_has(&[0x02], 2));
        assert!(!flag_has(&[0x02], 1));
        assert!(flag_has(&[0x01], 1));
        assert!(flag_has(&[0x80], 8));
        assert!(flag_has(&[0x00, 0x01], 9));
        assert!(flag_has(&[0x00, 0x80], 16));
        assert!(!flag_has(&[0xff, 0x7f], 16));
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_an_empty_set_panics() {
        // the reviewer's reproducer: C read address 0x2
        flag_has(&[], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_past_the_last_byte_panics() {
        // C read the byte after a one-byte allocation
        flag_has(&[0], 9);
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn flag_has_negative_panics() {
        flag_has(&[0xff; 8], -1);
    }

    #[test]
    fn flag_next_matches_the_c_loop() {
        let f = [0b0000_0101u8, 0, 0b1000_0000];
        assert_eq!(flag_next(&f, FLAG_START), 1);
        assert_eq!(flag_next(&f, 2), 3);
        assert_eq!(flag_next(&f, 4), 24);
        assert_eq!(flag_next(&f, 25), FLAG_END);
        // a start past FLAG_MAX reads nothing
        assert_eq!(flag_next(&f, 1000), FLAG_END);
        assert_eq!(flag_next(&[], FLAG_START), FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_from_flag_end_panics() {
        // C reads flags[-1]
        flag_next(&[0xff], FLAG_END);
    }

    #[test]
    #[should_panic(expected = "before FLAG_START")]
    fn flag_next_negative_panics() {
        flag_next(&[0xff], -5);
    }
}

#[cfg(test)]
mod arith_tests {
    //! `distance` and `modify_stat_value` are computed in Rust, as C does
    //! (checked against the C functions on 547,157 inputs, see
    //! docs/REVIEW-RESPONSE-821cad310.md); the inputs where C's `int`
    //! arithmetic overflows panic (second review of 821cad310, finding 2).
    use super::{distance, loc, modify_stat_value};

    #[test]
    fn values_as_c() {
        assert_eq!(distance(loc { x: 0, y: 0 }, loc { x: 3, y: 4 }), 5);
        assert_eq!(distance(loc { x: 10, y: -2 }, loc { x: -10, y: -2 }), 20);
        assert_eq!(modify_stat_value(17, 2), 28);
        assert_eq!(modify_stat_value(28, -1), 18);
        assert_eq!(modify_stat_value(20, -1), 18);
        assert_eq!(modify_stat_value(5, -3), 3);
        assert_eq!(modify_stat_value(32760, 1), 32770i32 as i16); // C's int16_t
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn distance_min_int() {
        distance(loc { x: i32::MIN, y: 0 }, loc { x: 1, y: 0 });
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_max_int() {
        modify_stat_value(i32::MAX, 1);
    }

    #[test]
    #[should_panic(expected = "overflows int")]
    fn stat_min_amount() {
        modify_stat_value(18, i32::MIN);
    }
}
