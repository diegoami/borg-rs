//! Port of `borg-formulas.c`: the dynamic formulas (power, depth and
//! restock) read from the FORMULA SECTION of borg.txt.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!
//! The parsers work on byte buffers holding C strings: like the C code
//! they cut strings by writing NULs into their copy, and a "string" is the
//! bytes up to the first NUL (or the end of the buffer). That keeps the
//! texts in the error notes exactly as C prints them.

use crate::borg_danger::Me;
use std::ffi::{CStr, CString};

use crate::borg_formulas_calc::{
    calculate_dynamic_in, calculations_free, parse_calculation_line_in, CalcEnv,
};
use crate::borg_item_activation::borg_findact;
use crate::borg_item_val::borg_lookup_kind;
use crate::borg_util::borg_trim;
use crate::cctype::{c_isdigit, c_isspace};
use crate::borg_headers::borg_formulas_h::{
    value_type, VT_ACTIVATION, VT_CLASS, VT_CONFIG, VT_MAX, VT_NONE, VT_RANGE_INDEX, VT_TRAIT,
};
use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
use crate::borg_headers::borg_trait_h::{
    BI_ADIGGER, BI_AENCH_ARM, BI_AENCH_TOD, BI_AENCH_TOH, BI_CARRY, BI_CLASS, BI_GOLD, BI_MAX,
    BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXSP, BI_NEED_ENCHANT_TO_A, BI_NEED_ENCHANT_TO_D,
    BI_NEED_ENCHANT_TO_H, BI_QUIVER_SLOTS, BI_SP_ADJ, BI_STR, BI_STR_INDEX, BI_WEIGHT,
};
use crate::headers::list_player_flags_h::PF_ZERO_FAIL;
use crate::headers::list_tvals_h::{TV_DIGGING, TV_POTION, TV_SCROLL, VT_NULL};
use crate::state::BorgState;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::{borg_io, engine};

/// `struct value_sec`: a parsed `value(type, name)`. The donor's `type`
/// and `index` are one variant each, so that the index carries its kind
/// (#510).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueSec {
    /// `VT_ACTIVATION`: an activation (`borg.activation`)
    Activation(crate::borg_types::ActIdx),
    /// `VT_TRAIT`: a Borg trait (`borg.trait`)
    Trait(crate::borg_types::TraitIdx),
    /// `VT_CONFIG`: a Borg setting (`borg_cfg`)
    Config(crate::borg_types::ConfigIdx),
    /// `VT_CLASS`: true when the Borg is this class
    Class(crate::borg_types::ClassIdx),
    /// `VT_RANGE_INDEX`: the position in the range being evaluated (the
    /// donor's index is a placeholder 1, never read)
    RangeIndex,
    /// an object type (`VT_NULL + tval`): the count of an object kind
    /// (`borg.has`)
    Item(value_type, crate::borg_types::KindIdx),
}

/// `struct math_section`: a number or the index of a calculation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MathSection {
    pub is_calculation: bool,
    pub calculation_index: i32,
}

/// `struct range_sec`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeSec {
    pub from: i32,
    pub to: i32,
}

/// `struct borg_power_line`. `reward` is always there; `value` is there
/// whenever `range` is.
#[derive(Clone, Copy, Debug)]
pub struct PowerLine {
    pub range: Option<RangeSec>,
    pub reward: MathSection,
    pub value: Option<ValueSec>,
    pub condition: Option<MathSection>,
}

/// `struct borg_depth_line`
#[derive(Clone, Debug)]
pub struct DepthLine {
    pub dlevel: i32,
    /// The condition section as read, without its closing ')'
    /// (`condition(...`); returned by `borg_prepared_dynamic()`.
    pub reason: CString,
    pub condition: MathSection,
}

/// borg-formulas.c globals (`borg_formulas`).
#[derive(Default)]
pub struct FormulasState {
    /// power formulas
    pub power: Vec<PowerLine>,
    /// depth formulas
    pub depth: Vec<DepthLine>,
    /// depth formulas for restocking
    pub restock: Vec<DepthLine>,
}

/// `value_type_names[]`: entry `i` names the value type `i - 1`
/// (`VT_NONE` is -1), so `VT_GOLD` (40) is the last of the 42.
const VALUE_TYPE_NAMES: [&[u8]; 42] = [
    b"error",
    b"range",
    b"trait",
    b"config",
    b"activation",
    b"class",
    b"none",
    b"chest",
    b"shot",
    b"arrow",
    b"bolt",
    b"bow",
    b"digger",
    b"hafted",
    b"polearm",
    b"sword",
    b"boots",
    b"gloves",
    b"helm",
    b"crown",
    b"shield",
    b"cloak",
    b"soft armor",
    b"hard armor",
    b"dragon armor",
    b"light",
    b"amulet",
    b"ring",
    b"staff",
    b"wand",
    b"rod",
    b"scroll",
    b"potion",
    b"flask",
    b"food",
    b"mushroom",
    b"magic book",
    b"prayer book",
    b"nature book",
    b"shadow book",
    b"other book",
    b"gold",
];

/// The size of the line buffer in `borg_load_formulas()`.
const LINE_BUF: usize = 1024;

// ---------------------------------------------------------------------------
// C string helpers

/// `s[i]` on a C string: bytes past the end of the slice read as NUL.
fn at(s: &[u8], i: usize) -> u8 {
    s.get(i).copied().unwrap_or(0)
}

/// The C string starting at `buf[i]`: the bytes up to the first NUL.
fn cstr(buf: &[u8], i: usize) -> &[u8] {
    let s = buf.get(i..).unwrap_or(&[]);
    &s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())]
}

/// `strchr(buf + from, c)` as an index into `buf`.
fn strchr(buf: &[u8], from: usize, c: u8) -> Option<usize> {
    cstr(buf, from)
        .iter()
        .position(|&b| b == c)
        .map(|i| from + i)
}

/// Skip `isspace()` bytes from `buf[p]`.
fn skip_space(buf: &[u8], mut p: usize) -> usize {
    while c_isspace(at(buf, p)) {
        p += 1;
    }
    p
}

/// The index of `line[strlen(line) - 1]` for the C string at `buf[p]`
/// (`p >= 1`): for an empty string it is the byte before it, as in C.
fn last_index(buf: &[u8], p: usize) -> usize {
    p + cstr(buf, p).len() - 1
}

/// `prefix_i(s, t)` (z-util.c): case-insensitive prefix test.
fn prefix_i(s: &[u8], t: &[u8]) -> bool {
    t.iter()
        .enumerate()
        .all(|(i, c)| c.eq_ignore_ascii_case(&at(s, i)))
}

/// `!my_stricmp(a, b)` (z-util.c): equal ignoring (ASCII) case.
fn stricmp_eq(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// `strtol(s, &end, 10)` (glibc): the value, saturated at the `long`
/// limits, and the number of bytes used (0 when there are no digits).
pub(crate) fn c_strtol(s: &[u8]) -> (i64, usize) {
    let mut p = skip_space(s, 0);
    let mut neg = false;
    if at(s, p) == b'-' || at(s, p) == b'+' {
        neg = at(s, p) == b'-';
        p += 1;
    }
    if !c_isdigit(at(s, p)) {
        return (0, 0);
    }
    let limit: u64 = if neg {
        i64::MAX as u64 + 1
    } else {
        i64::MAX as u64
    };
    let mut mag: u64 = 0;
    let mut overflow = false;
    while c_isdigit(at(s, p)) {
        let d = u64::from(at(s, p) - b'0');
        match mag.checked_mul(10).and_then(|m| m.checked_add(d)) {
            Some(m) if m <= limit => mag = m,
            _ => overflow = true,
        }
        p += 1;
    }
    let v = if overflow {
        if neg {
            i64::MIN
        } else {
            i64::MAX
        }
    } else if neg {
        (mag as i64).wrapping_neg()
    } else {
        mag as i64
    };
    (v, p)
}

/// `atol(s)` (glibc: `strtol(s, NULL, 10)`).
fn c_atol(s: &[u8]) -> i64 {
    c_strtol(s).0
}

// ---------------------------------------------------------------------------
// Environment

/// What this module needs from the engine and the rest of the Borg. The
/// real one is [`StEnv`]; unit tests use a fake (there is no game there).
pub(crate) trait FormulaEnv {
    /// The Borg state.
    fn st(&mut self) -> &mut BorgState;
    /// `borg_note(what)`
    fn note(&mut self, what: &[u8]);
    /// `borg_findact(name)`
    fn findact(&mut self, name: &[u8]) -> i32;
    /// `borg_get_class(name)`: walk the engine's class list.
    fn find_class(&mut self, name: &[u8]) -> i32;
    /// `lookup_sval(tval, name)`
    fn lookup_sval(&mut self, tval: i32, name: &[u8]) -> i32;
    /// `env.lookup_kind(tval, sval)`
    fn lookup_kind(&mut self, tval: i32, sval: i32) -> i32;
    /// `calculate_from_value(value, range_index)` on the Borg's records
    /// (the live ones unless the environment carries a view, Track O O4).
    fn value(&mut self, value: &ValueSec, range_index: i32) -> i32 {
        let st = &*self.st();
        calculate_from_value(st, &Me::of(st), value, range_index)
    }
}

/// The real environment.
struct StEnv<'a>(&'a mut BorgState);

impl FormulaEnv for StEnv<'_> {
    fn st(&mut self) -> &mut BorgState {
        self.0
    }
    fn note(&mut self, what: &[u8]) {
        borg_io::borg_note_bytes(&self.0.log, what)
    }
    fn findact(&mut self, name: &[u8]) -> i32 {
        // borg.txt is ASCII; a non-UTF-8 name cannot match an activation
        // name either way (only the failure note could differ).
        borg_findact(self.0, &String::from_utf8_lossy(name)).0
    }
    fn find_class(&mut self, name: &[u8]) -> i32 {
        crate::knowledge::find_class(name)
    }
    fn lookup_sval(&mut self, tval: i32, name: &[u8]) -> i32 {
        engine::lookup_sval_bytes(tval, name)
    }
    fn lookup_kind(&mut self, tval: i32, sval: i32) -> i32 {
        borg_lookup_kind(self.0, tval, sval)
    }
}

/// The real environment computing on a view of the Borg's records
/// (Track O, O4): the values come from `me`, everything else as `StEnv`.
struct MeEnv<'a, 'm> {
    st: &'a mut BorgState,
    me: &'a Me<'m>,
}

impl FormulaEnv for MeEnv<'_, '_> {
    fn st(&mut self) -> &mut BorgState {
        self.st
    }
    fn note(&mut self, what: &[u8]) {
        StEnv(self.st).note(what)
    }
    fn findact(&mut self, name: &[u8]) -> i32 {
        StEnv(self.st).findact(name)
    }
    fn find_class(&mut self, name: &[u8]) -> i32 {
        StEnv(self.st).find_class(name)
    }
    fn lookup_sval(&mut self, tval: i32, name: &[u8]) -> i32 {
        StEnv(self.st).lookup_sval(tval, name)
    }
    fn lookup_kind(&mut self, tval: i32, sval: i32) -> i32 {
        StEnv(self.st).lookup_kind(tval, sval)
    }
    fn value(&mut self, value: &ValueSec, range_index: i32) -> i32 {
        calculate_from_value(self.st, self.me, value, range_index)
    }
}

/// The calculator's environment: `value()`s and errors come back here.
struct Calc<'a, E>(&'a mut E);

impl<E: FormulaEnv> CalcEnv for Calc<'_, E> {
    fn parse_value(&mut self, value: &[u8], full_line: &[u8]) -> Option<ValueSec> {
        parse_value_in(self.0, value, full_line)
    }
    fn calculate_from_value(&mut self, value: &ValueSec, range_index: i32) -> i32 {
        self.0.value(value, range_index)
    }
    fn formula_error(&mut self, section: &[u8], full_line: &[u8], label: &str, error: &str) {
        formula_error(self.0, section, full_line, label, Some(error.as_bytes()))
    }
    fn note(&mut self, what: &str) {
        self.0.note(what.as_bytes())
    }
}

// ---------------------------------------------------------------------------
// Parsing

// ---------------------------------------------------------------------------
// Evaluation

// ---------------------------------------------------------------------------
// Loading

/// Sections of the formula part of borg.txt (`enum e_section`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Power,
    Depth,
    Restock,
}

/// `borg_free_formulas()`: free all memory used in dynamic calculations.
pub fn borg_free_formulas(st: &mut BorgState) {
    st.formulas.restock.clear();
    st.formulas.depth.clear();
    st.formulas.power.clear();

    calculations_free(st);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fake environment: notes are collected, and the engine lookups
    /// know a few names (the same stubs as the C differential test).
    pub(crate) struct TestEnv {
        pub st: BorgState,
        pub notes: Vec<String>,
    }

    impl FormulaEnv for TestEnv {
        fn st(&mut self) -> &mut BorgState {
            &mut self.st
        }
        fn note(&mut self, what: &[u8]) {
            self.notes.push(String::from_utf8_lossy(what).into_owned());
        }
        fn findact(&mut self, name: &[u8]) -> i32 {
            if stricmp_eq(name, b"FIRE_BOLT") {
                7
            } else {
                0
            }
        }
        fn find_class(&mut self, name: &[u8]) -> i32 {
            if stricmp_eq(name, b"warrior") {
                0
            } else if stricmp_eq(name, b"mage") {
                1
            } else {
                -1
            }
        }
        fn lookup_sval(&mut self, tval: i32, name: &[u8]) -> i32 {
            if tval == TV_POTION as i32 && stricmp_eq(name, b"Cure Light Wounds") {
                2
            } else {
                -1
            }
        }
        fn lookup_kind(&mut self, tval: i32, sval: i32) -> i32 {
            tval * 100 + sval
        }
    }

    impl TestEnv {
        pub(crate) fn new(dynamic: bool) -> TestEnv {
            let mut st = BorgState::default();
            st.core.cfg = vec![0; crate::borg_headers::borg_h::BORG_MAX_SETTINGS as usize];
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = dynamic as i32;
            st.borg.trait_ = vec![0; BI_MAX as usize];
            TestEnv {
                st,
                notes: Vec::new(),
            }
        }

        fn take_notes(&mut self) -> Vec<String> {
            std::mem::take(&mut self.notes)
        }

        /// Run `load_formulas` on the given text (lines read as
        /// file_getl() would, for text without tabs or `\r`).
        pub(crate) fn load(&mut self, text: &str) -> bool {
            let mut lines = text.lines();
            load_formulas(self, |buf| match lines.next() {
                Some(l) => {
                    let n = l.len().min(LINE_BUF - 2);
                    buf[..n].copy_from_slice(&l.as_bytes()[..n]);
                    buf[n] = 0;
                    true
                }
                None => {
                    buf[0] = 0;
                    false
                }
            })
        }

        fn reason(&mut self, restock: bool, depth: i32) -> Option<String> {
            let i = dynamic_reason(self, restock, depth)?;
            let r = &depth_lines(&self.st.formulas, restock)[i].reason;
            Some(r.to_str().unwrap().to_string())
        }
    }

    #[test]
    fn value_type_table_matches_header() {
        use crate::headers::list_tvals_h::{VT_GOLD, VT_POTION};
        assert_eq!(get_value_type(b"error"), VT_NONE);
        assert_eq!(get_value_type(b"RANGE"), VT_RANGE_INDEX);
        assert_eq!(get_value_type(b"Trait"), VT_TRAIT);
        assert_eq!(get_value_type(b"config"), VT_CONFIG);
        assert_eq!(get_value_type(b"activation"), VT_ACTIVATION);
        assert_eq!(get_value_type(b"class"), VT_CLASS);
        assert_eq!(get_value_type(b"none"), VT_NULL);
        assert_eq!(get_value_type(b"potion"), VT_POTION);
        assert_eq!(get_value_type(b"gold"), VT_GOLD);
        assert_eq!(get_value_type(b"gold "), VT_NONE);
        assert_eq!(VT_MAX as usize, VALUE_TYPE_NAMES.len() - 1);
    }

    #[test]
    fn strtol_and_depth() {
        assert_eq!(c_strtol(b"  -12x"), (-12, 5));
        assert_eq!(c_strtol(b"+"), (0, 0));
        assert_eq!(c_strtol(b"x"), (0, 0));
        assert_eq!(c_strtol(b"99999999999999999999"), (i64::MAX, 20));
        assert_eq!(parse_depth(b"depth(5)"), 5);
        assert_eq!(parse_depth(b"depth(  7  )"), 7);
        assert_eq!(parse_depth(b"depth(-3)"), -3);
        assert_eq!(parse_depth(b"depth(5"), -1);
        assert_eq!(parse_depth(b"depth()"), -1);
        assert_eq!(parse_depth(b"depth 5"), -1);
        assert_eq!(parse_depth(b"depth(5x)"), -1);
        // long -> int truncation
        assert_eq!(parse_depth(b"depth(4294967301)"), 5);
        assert_eq!(parse_depth(b"depth(99999999999999999999)"), -1);
    }

    #[test]
    fn helpers() {
        assert!(is_all_number(b""));
        assert!(is_all_number(b"0123"));
        assert!(!is_all_number(b"12 "));
        assert!(!is_all_number(b"-1"));
        assert!(prefix_i(b"POWER x", b"power"));
        assert!(!prefix_i(b"pow", b"power"));
        assert_eq!(cstr(b"ab\0cd", 0), b"ab");
        assert_eq!(cstr(b"ab\0cd", 3), b"cd");
        assert_eq!(cstr(b"ab", 5), b"");
        assert_eq!(last_index(b"(x)", 1), 2);
        assert_eq!(last_index(b"(", 1), 0);
    }

    #[test]
    fn get_section_cuts_at_colon_and_semicolon() {
        let mut env = TestEnv::new(true);
        let mut v = None;
        assert!(get_section(
            &mut env,
            b"depth(5):condition(1);",
            b"depth",
            &mut v,
            b""
        ));
        assert_eq!(v.as_deref(), Some(&b"depth(5)"[..]));
        let mut v = None;
        assert!(get_section(
            &mut env,
            b"Condition(1);",
            b"condition",
            &mut v,
            b""
        ));
        assert_eq!(v.as_deref(), Some(&b"Condition(1)"[..]));
        let mut v = None;
        assert!(get_section(
            &mut env,
            b"reward(1);;",
            b"reward",
            &mut v,
            b""
        ));
        assert_eq!(v.as_deref(), Some(&b"reward(1);"[..]));
        assert!(!get_section(
            &mut env,
            b"reward(2);",
            b"reward",
            &mut v,
            b"full"
        ));
        assert_eq!(
            env.take_notes(),
            [
                "** borg formula failure ** ",
                "** error on line 'full'",
                "** error for section value 'reward(2);'",
                "** section repeated",
                "** formulas disabled ** ",
            ]
        );
    }

    #[test]
    fn loads_and_evaluates() {
        let mut env = TestEnv::new(true);
        let off = env.load(
            "# comment\n\
             \n\
             Power\n\
             [\n\
             \tcondition(value(trait, str) > 3): reward(value(trait, str) * 10);\n\
             reward(7);\n\
             value(trait, int):range(2, 4):reward(value(range, x) + 100);\n\
             ]\n\
             Depth Requirement\n\
             [\n\
             depth(5): condition(value(trait, str) < 10);\n\
             depth(20): condition(1);\n\
             ]\n\
             Restock Requirement\n\
             [\n\
             depth(1):condition(0);\n\
             ]\n\
             [END FORMULA SECTION]\n\
             not read\n",
        );
        assert!(!off, "{:?}", env.take_notes());
        assert!(env.take_notes().is_empty());
        assert_eq!(env.st.formulas.power.len(), 3);
        assert_eq!(env.st.formulas.depth.len(), 2);
        assert_eq!(env.st.formulas.restock.len(), 1);
        assert_eq!(
            env.st.formulas.power[1].reward,
            MathSection {
                is_calculation: false,
                calculation_index: 7
            }
        );
        assert_eq!(
            env.st.formulas.power[2].range,
            Some(RangeSec { from: 2, to: 4 })
        );
        assert_eq!(
            env.st.formulas.power[2].value,
            Some(ValueSec::Trait(crate::borg_types::TraitIdx(
                crate::borg_headers::borg_trait_h::BI_INT
            )))
        );
        assert_eq!(
            env.st.formulas.depth[0].reason.as_bytes(),
            b"condition(value(trait, str) < 10"
        );
        assert_eq!(env.st.formulas.depth[1].reason.as_bytes(), b"condition(1");

        // str 5, int 3: 50 + 7 + (range 2..=3: (1 + 100) + (2 + 100))
        env.st.borg.trait_[BI_STR as usize] = 5;
        env.st.borg.trait_[crate::borg_headers::borg_trait_h::BI_INT as usize] = 3;
        let mut total = 0;
        for i in 0..env.st.formulas.power.len() {
            let p = env.st.formulas.power[i];
            total += calc_power(&mut env, &p);
        }
        assert_eq!(total, 50 + 7 + 101 + 102);
        env.st.borg.trait_[BI_STR as usize] = 2;
        let p = env.st.formulas.power[0];
        assert_eq!(calc_power(&mut env, &p), 0);

        assert_eq!(env.reason(false, 4), None);
        assert_eq!(
            env.reason(false, 5).as_deref(),
            Some("condition(value(trait, str) < 10")
        );
        env.st.borg.trait_[BI_STR as usize] = 10;
        assert_eq!(env.reason(false, 19), None);
        assert_eq!(env.reason(false, 20).as_deref(), Some("condition(1"));
        assert_eq!(env.reason(true, 50), None);

        borg_free_formulas(&mut env.st);
        assert!(env.st.formulas.power.is_empty());
        assert!(env.st.formulas.depth.is_empty());
        assert!(env.st.formulas.restock.is_empty());
        assert!(env.st.formulas_calc.calculations.is_empty());
    }

    #[test]
    fn off_when_not_dynamic() {
        let mut env = TestEnv::new(false);
        assert!(env.load("Power\n[\nbad line\n]\n[END FORMULA SECTION]\n"));
        assert!(env.st.formulas.power.is_empty());
        assert!(env.take_notes().is_empty());
    }

    /// Errors as the C code reports them (checked against borg-formulas.c
    /// compiled with stubs).
    #[test]
    fn errors_match_c() {
        let check = |text: &str, want_off: bool, want: &[String]| {
            let mut env = TestEnv::new(true);
            let off = env.load(text);
            assert_eq!(off, want_off, "{text}");
            assert_eq!(env.take_notes(), want, "{text}");
            if want_off {
                assert_eq!(env.st.cfg(BORG_USES_DYNAMIC_CALCS), 0);
            }
        };
        let fail = |line: &str, label: &str, section: &str, error: Option<&str>| {
            let mut v = vec![
                "** borg formula failure ** ".to_string(),
                format!("** error on line '{line}'"),
                format!("** error for section {label} '{section}'"),
            ];
            v.extend(error.map(str::to_string));
            v.push("** formulas disabled ** ".to_string());
            v
        };

        let w = fail(
            "  reward(1)",
            "power",
            "  reward(1)",
            Some("** line must end in a ;"),
        );
        check("Power\n[\n  reward(1)\n", true, &w);

        let w = fail(
            "x;",
            "base",
            "x;",
            Some("** line must be part of a Power or Depth section"),
        );
        check("x;\n", true, &w);

        let w = fail(
            "reward(1):junk;",
            "power",
            "reward(1):junk;",
            Some("** unparsed information 'junk;' in power line"),
        );
        check("Power\n[\nreward(1):junk;\n", true, &w);

        let w = fail(
            "range(1,2):reward(1);",
            "power",
            "range(1,2):reward(1);",
            Some("** if range() is specified value() must also be specified"),
        );
        check("Power\n[\nrange(1,2):reward(1);\n", true, &w);

        let w = fail(
            "condition(1);",
            "power",
            "condition(1);",
            Some("** reward() must be specified specified"),
        );
        check("Power\n[\ncondition(1);\n", true, &w);

        // the section printed is cut at the ',' (C writes a NUL there)
        let w = fail(
            "value(trait,str):range(1, 2:reward(1);",
            "range",
            "range(1",
            Some("** first value is not a number"),
        );
        check(
            "Power\n[\nvalue(trait,str):range(1, 2:reward(1);\n",
            true,
            &w,
        );

        // a first value that is not a number fails silently
        check(
            "Power\n[\nvalue(trait,str):range(x, 2):reward(1);\n",
            true,
            &[],
        );

        let w = fail(
            "value(trait,str):range(3, 2):reward(1);",
            "range",
            "range(3",
            Some("** second value less first value"),
        );
        check(
            "Power\n[\nvalue(trait,str):range(3, 2):reward(1);\n",
            true,
            &w,
        );

        let w = fail(
            "value(trait,str):range(0, 2):reward(1);",
            "range",
            "range(0",
            Some("** first value less than one"),
        );
        check(
            "Power\n[\nvalue(trait,str):range(0, 2):reward(1);\n",
            true,
            &w,
        );

        let w = fail(
            "reward(value(bogus, x));",
            "value",
            "value(bogus",
            Some("** error for section value 'value(bogus'"),
        );
        check("Power\n[\nreward(value(bogus, x));\n", true, &w);

        let w = fail(
            "reward(value(trait, nope));",
            "value",
            "nope",
            Some("** unable to find trait"),
        );
        check("Power\n[\nreward(value(trait, nope));\n", true, &w);

        let w = fail(
            "reward(value(none, x));",
            "value",
            "x",
            Some("** invalid value type"),
        );
        check("Power\n[\nreward(value(none, x));\n", true, &w);

        let w = fail("reward(1;", "reward", "reward(1", Some("** no ending ')'"));
        check("Power\n[\nreward(1;\n", true, &w);

        let w = fail(
            "depth(x):condition(1);",
            "value",
            "depth(x):condition(1);",
            Some("** depth section can't be parsed"),
        );
        check("Depth Requirement\n[\ndepth(x):condition(1);\n", true, &w);

        let w = fail(
            "depth(1);",
            "value",
            "depth(1);",
            Some("** condition section missing"),
        );
        check("Depth Requirement\n[\ndepth(1);\n", true, &w);

        let w = fail("condition;", "condition", "condition", None);
        check("Restock Requirement\n[\ndepth(1):condition;\n", true, &{
            let mut w = w;
            w[1] = "** error on line 'depth(1):condition;'".to_string();
            w
        });

        // an unknown object name: the error note repeats the one before
        let w = fail(
            "reward(value(potion, Healing));",
            "value",
            "Healing",
            Some("** error for section value 'Healing'"),
        );
        check("Power\n[\nreward(value(potion, Healing));\n", true, &w);
        let mut env = TestEnv::new(true);
        assert!(!env.load("Power\n[\nreward(value(potion, cure light wounds));\n"));
        let want = ValueSec::Item(
            crate::headers::list_tvals_h::VT_POTION,
            crate::borg_types::KindIdx((TV_POTION as i32 * 100 + 2) as u16),
        );
        let c = &env.st.formulas_calc.calculations[0];
        assert!(
            matches!(c.tokens[0].kind, crate::borg_formulas_calc::TokenKind::Value(v) if v == want)
        );

        // a repeated section: two errors
        let mut w = fail(
            "reward(2):reward(3);",
            "value",
            "reward(3);",
            Some("** section repeated"),
        );
        w.extend(fail(
            "reward(2):reward(3);",
            "power",
            "reward(2):reward(3);",
            Some("** unparsed information 'reward(3);' in power line"),
        ));
        check("Power\n[\nreward(2):reward(3);\n", true, &w);

        // a second '[' without a section header in between turns formulas
        // off without a note; ']' outside a section returns at once
        check("Power\n[\n[\n", true, &[]);
        let mut env = TestEnv::new(true);
        assert!(!env.load("]\nx;\n"));
        assert!(env.take_notes().is_empty());
        assert_eq!(env.st.cfg(BORG_USES_DYNAMIC_CALCS), 1);

        // config values drop the "borg_" prefix
        check(
            "Power\n[\ncondition(value(config, worships_damage)): reward(1);\n]\n",
            false,
            &[],
        );
    }
}

// The parts of this module (Track O2, O14).
mod borg_formulas_parse;
#[allow(unused_imports)]
pub use borg_formulas_parse::*;
mod borg_formulas_power;
#[allow(unused_imports)]
pub use borg_formulas_power::*;
