//! Reading the formulas file: its sections, values, conditions and depth and power lines.
//!
//! Moved from `borg_formulas.rs` (Track O2, O14), no body changed.

use super::*;
use crate::borg_types::{ActIdx, ClassIdx, ConfigIdx, KindIdx, TraitIdx};

/// `parse_calculation_line(line, full_line)` (borg-formulas-calc.c).
pub(super) fn parse_calculation<E: FormulaEnv>(env: &mut E, line: &[u8], full_line: &[u8]) -> i32 {
    // Moved out while parsing: value() parsing never touches them.
    let mut calculations = std::mem::take(&mut env.st().formulas_calc.calculations);
    let r = parse_calculation_line_in(&mut Calc(&mut *env), &mut calculations, line, full_line);
    env.st().formulas_calc.calculations = calculations;
    r
}

/// `borg_calculate_dynamic(formula, range_index)` (borg-formulas-calc.c).
pub(super) fn calculate<E: FormulaEnv>(env: &mut E, formula: i32, range_index: i32) -> i32 {
    let calculations = std::mem::take(&mut env.st().formulas_calc.calculations);
    let r = calculate_dynamic_in(&mut Calc(&mut *env), &calculations, formula, range_index);
    env.st().formulas_calc.calculations = calculations;
    r
}

/// `borg_formula_error(section, full_line, section_label, error)`: give an
/// error for when a formula fails.
pub(super) fn formula_error<E: FormulaEnv>(
    env: &mut E,
    section: &[u8],
    full_line: &[u8],
    section_label: &str,
    error: Option<&[u8]>,
) {
    env.note(b"** borg formula failure ** ");
    env.note(&[b"** error on line '", full_line, b"'"].concat());
    env.note(
        &[
            b"** error for section ",
            section_label.as_bytes(),
            b" '",
            section,
            b"'",
        ]
        .concat(),
    );
    if let Some(error) = error {
        env.note(error);
    }
    env.note(b"** formulas disabled ** ");
}

/// `borg_formula_error(section, full_line, section_label, format(...))`.
/// C's `format()` returns its static buffer, and borg_formula_error()
/// formats its own notes with `format()` before it notes `error`, so the
/// error note repeats the "error for section" note and the message built
/// by the caller is never shown (docs/c-bugs.md).
pub(super) fn formula_error_format<E: FormulaEnv>(
    env: &mut E,
    section: &[u8],
    full_line: &[u8],
    section_label: &str,
) {
    let last_format = [
        b"** error for section ",
        section_label.as_bytes(),
        b" '",
        section,
        b"'",
    ]
    .concat();
    formula_error(env, section, full_line, section_label, Some(&last_format))
}

/// `parse_depth()`: the line looks like `depth(nnn)`; returns nnn, or -1
/// if it fails.
pub(super) fn parse_depth(line: &[u8]) -> i32 {
    let Some(open) = strchr(line, 0, b'(') else {
        return -1;
    };

    // skip the "(" and leading whitespace
    let p = skip_space(line, open + 1);

    let (l, used) = c_strtol(cstr(line, p));
    if used == 0 {
        return -1;
    }

    // skip whitespace in case the string is "depth( nn )"
    let end = skip_space(line, p + used);

    // make sure it ends ")"
    if at(line, end) != b')' {
        return -1;
    }

    // long to int
    l as i32
}

/// `is_all_number()`: does the string hold only digits (or nothing)?
pub(super) fn is_all_number(line: &[u8]) -> bool {
    cstr(line, 0).iter().all(|&c| c_isdigit(c))
}

/// `parse_formula_section()`: a number, or else a formula to parse.
pub(super) fn parse_formula_section<E: FormulaEnv>(
    env: &mut E,
    line: &[u8],
    full_line: &[u8],
) -> Option<MathSection> {
    // skip leading whitespace
    let line = cstr(line, skip_space(line, 0));

    if is_all_number(line) {
        return Some(MathSection {
            is_calculation: false,
            calculation_index: c_atol(line) as i32,
        });
    }

    // parse the formula so it can be calculated from; it is stored in the
    // calculations and its index is returned
    let formula = parse_calculation(env, line, full_line);
    if formula == -1 {
        return None;
    }

    Some(MathSection {
        is_calculation: true,
        calculation_index: formula,
    })
}

/// `parse_condition()` / `parse_reward()`: the line looks like
/// `name({formula})`. The closing ')' is cut off `buf` (C changes its
/// copy in place, and a depth line keeps it as its reason).
pub(super) fn parse_bracketed_formula<E: FormulaEnv>(
    env: &mut E,
    buf: &mut [u8],
    full_line: &[u8],
    label: &str,
    no_open_error: Option<&[u8]>,
) -> Option<MathSection> {
    let Some(open) = strchr(buf, 0, b'(') else {
        formula_error(env, cstr(buf, 0), full_line, label, no_open_error);
        return None;
    };

    // skip the "("
    let p = open + 1;

    // remove the end )
    let last = last_index(buf, p);
    if buf[last] != b')' {
        formula_error(
            env,
            cstr(buf, 0),
            full_line,
            label,
            Some(b"** no ending ')'"),
        );
        return None;
    }
    buf[last] = 0;

    let formula = cstr(buf, p).to_vec();
    parse_formula_section(env, &formula, full_line)
}

/// `parse_condition()`: the line looks like `condition({formula})`.
pub(super) fn parse_condition<E: FormulaEnv>(
    env: &mut E,
    buf: &mut [u8],
    full_line: &[u8],
) -> Option<MathSection> {
    parse_bracketed_formula(env, buf, full_line, "condition", None)
}

/// `parse_reward()`: the line looks like `reward({formula})`.
pub(super) fn parse_reward<E: FormulaEnv>(
    env: &mut E,
    buf: &mut [u8],
    full_line: &[u8],
) -> Option<MathSection> {
    parse_bracketed_formula(env, buf, full_line, "reward", Some(b"** no starting '('"))
}

/// `parse_range()`: the line looks like `range(n1, n2)` (for now n1 and n2
/// must be numbers).
pub(super) fn parse_range<E: FormulaEnv>(env: &mut E, line: &[u8], full_line: &[u8]) -> Option<RangeSec> {
    let mut buf = line.to_vec();

    let Some(open) = strchr(&buf, 0, b'(') else {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "range",
            Some(b"** no starting '('"),
        );
        return None;
    };

    // skip the "("
    let val1 = skip_space(&buf, open + 1);

    let Some(comma) = strchr(&buf, val1, b',') else {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "range",
            Some(b"** range needs two numbers separated by a ','"),
        );
        return None;
    };
    // remove the ","
    buf[comma] = 0;
    let val2 = skip_space(&buf, comma + 1);

    // remove the end )
    let last = last_index(&buf, val2);
    if buf[last] != b')' {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "range",
            Some(b"** first value is not a number"),
        );
        return None;
    }
    buf[last] = 0;

    if !is_all_number(cstr(&buf, val1)) {
        return None;
    }
    if !is_all_number(cstr(&buf, val2)) {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "range",
            Some(b"** second value is not a number"),
        );
        return None;
    }

    let from = c_atol(cstr(&buf, val1)) as i32;
    let to = c_atol(cstr(&buf, val2)) as i32;
    let error = if from < 1 {
        Some(&b"** first value less than one"[..])
    } else if to < 0 {
        Some(&b"** second value less than one"[..])
    } else if to < from {
        Some(&b"** second value less first value"[..])
    } else {
        None
    };
    if let Some(error) = error {
        formula_error(env, cstr(&buf, 0), full_line, "range", Some(error));
        return None;
    }

    Some(RangeSec { from, to })
}

/// `get_value_type()`: the value type with this name, or `VT_NONE`.
pub(super) fn get_value_type(value_type_name: &[u8]) -> value_type {
    VALUE_TYPE_NAMES
        .iter()
        .position(|n| stricmp_eq(value_type_name, n))
        .map_or(VT_NONE, |i| i as value_type - 1)
}

/// `get_value_index()`: turn the name in `value(type, name)` into a value
/// that `calculate_from_value()` can use, its index typed by `t` (#510);
/// `None` where the donor returns -1.
pub(super) fn get_value_index<E: FormulaEnv>(
    env: &mut E,
    t: value_type,
    name: &[u8],
    full_line: &[u8],
) -> Option<ValueSec> {
    match t {
        VT_ACTIVATION => {
            // borg.txt is ASCII; a non-UTF-8 name cannot match an
            // activation name either way.
            let i = env.findact(name);
            if i == -1 {
                formula_error(
                    env,
                    name,
                    full_line,
                    "value",
                    Some(b"** unable to find activation"),
                );
                return None;
            }
            Some(ValueSec::Activation(ActIdx(i)))
        }
        VT_TRAIT => {
            for i in 0..BI_MAX as usize {
                if stricmp_eq(crate::borg_trait::trait_name(i), name) {
                    return Some(ValueSec::Trait(TraitIdx(i as u32)));
                }
            }
            formula_error(
                env,
                name,
                full_line,
                "value",
                Some(b"** unable to find trait"),
            );
            None
        }
        VT_CONFIG => {
            // (the table's NULL entry ends the C loop)
            for (i, setting) in crate::borg_init::BORG_SETTINGS.iter().enumerate() {
                // +5 to get rid of borg_
                if stricmp_eq(&setting.name.to_bytes()[5..], name) {
                    return Some(ValueSec::Config(ConfigIdx(i as u16)));
                }
            }
            formula_error(
                env,
                name,
                full_line,
                "value",
                Some(b"** unable to find config"),
            );
            None
        }
        VT_RANGE_INDEX => Some(ValueSec::RangeIndex),
        VT_CLASS => {
            let i = env.find_class(name);
            if i == -1 {
                formula_error(env, name, full_line, "value", Some(b"** invalid class"));
                return None;
            }
            Some(ValueSec::Class(ClassIdx(i as u32)))
        }
        VT_NONE | VT_NULL | VT_MAX => {
            formula_error(
                env,
                name,
                full_line,
                "value",
                Some(b"** invalid value type"),
            );
            None
        }
        // lookup in the borg.has array
        _ => {
            let tval = t - VT_NULL;
            // C's error text, "** value error for object type '%s' subtype
            // '%s'" (with `value_type_names[t].name`, the name of type
            // t - 1), is lost to format()'s buffer.
            let sval = env.lookup_sval(tval, name);
            if sval == -1 {
                formula_error_format(env, name, full_line, "value");
                return None;
            }
            let i = env.lookup_kind(tval, sval);
            if i == -1 {
                formula_error_format(env, name, full_line, "value");
                return None;
            }
            Some(ValueSec::Item(t, KindIdx(i as u16)))
        }
    }
}

/// `calculate_from_value()`: turn a value into a number that can be used
/// in a formula.
pub fn calculate_from_value(st: &BorgState, me: &Me, value: &ValueSec, range_index: i32) -> i32 {
    match *value {
        ValueSec::Activation(a) => me.borg.activation[a.ix()],
        ValueSec::Trait(t) => me.borg.trait_[t.ix()],
        ValueSec::Config(c) => st.core.cfg[c.ix()],
        ValueSec::Class(c) => (me.borg.tr(BI_CLASS) == c.0 as i32) as i32,
        ValueSec::RangeIndex => range_index,
        ValueSec::Item(_, k) => me.borg.has[k.ix()],
    }
}

/// `parse_value()`: the line looks like `value(v1, v2)`. The possible
/// values for v1 are the value types; the possible values for v2 depend
/// on v1. `None` if it fails.
pub(super) fn parse_value_in<E: FormulaEnv>(env: &mut E, line: &[u8], full_line: &[u8]) -> Option<ValueSec> {
    let mut buf = line.to_vec();

    let Some(open) = strchr(&buf, 0, b'(') else {
        formula_error(env, cstr(&buf, 0), full_line, "value", None);
        return None;
    };

    // skip the "(" and leading space
    let val1 = skip_space(&buf, open + 1);

    let Some(comma) = strchr(&buf, val1, b',') else {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "value",
            Some(b"** value needs two values separated by a ',' "),
        );
        return None;
    };
    // remove the "," and leading space
    buf[comma] = 0;
    let val2 = skip_space(&buf, comma + 1);

    // remove the end )
    let last = last_index(&buf, val2);
    if buf[last] != b')' {
        formula_error(
            env,
            cstr(&buf, 0),
            full_line,
            "value",
            Some(b"** no ending ')' "),
        );
        return None;
    }
    buf[last] = 0;

    let t = get_value_type(cstr(&buf, val1));
    if t == VT_NONE {
        // C's "** value type (first parameter '%s') not found" is lost to
        // format()'s buffer.
        formula_error_format(env, cstr(&buf, 0), full_line, "value");
        return None;
    }

    get_value_index(env, t, cstr(&buf, val2), full_line)
}

/// `get_section()`: dynamic formula lines are `name(xxx):name(xxx);`. If
/// `line` starts with `name`, store that section (up to the next ':', or
/// the end without a final ';') in `value`.
pub(super) fn get_section<E: FormulaEnv>(
    env: &mut E,
    line: &[u8],
    name: &[u8],
    value: &mut Option<Vec<u8>>,
    full_line: &[u8],
) -> bool {
    if prefix_i(line, name) {
        // this value already exists
        if value.is_some() {
            formula_error(env, line, full_line, "value", Some(b"** section repeated"));
            return false;
        }

        let mut len = strchr(line, 0, b':').unwrap_or(line.len());
        if line[len - 1] == b';' {
            len -= 1;
        }
        *value = Some(line[..len].to_vec());
        return true;
    }

    false
}

/// Look for each named section at `line[*p..]` in turn, moving `*p` past
/// each one found (the scan loops of `parse_depth_line()` and
/// `parse_power_line()`). Returns false (after an error) when the text
/// there is not a section separator.
pub(super) fn scan_sections<E: FormulaEnv>(
    env: &mut E,
    line: &[u8],
    p: &mut usize,
    sections: &mut [(&[u8], &mut Option<Vec<u8>>)],
    full_line: &[u8],
    label: &str,
) -> bool {
    for (name, value) in sections.iter_mut() {
        let rest = line.get(*p..).unwrap_or(&[]);
        if get_section(env, rest, name, value, full_line) {
            *p += value.as_ref().map_or(0, Vec::len);
        }
    }

    let c = at(line, *p);
    if c != 0 && !c_isspace(c) && c != b':' && c != b';' {
        let err = [
            &b"** unparsed information '"[..],
            line.get(*p..).unwrap_or(&[]),
            b"' in ",
            label.as_bytes(),
            b" line",
        ]
        .concat();
        formula_error(env, line, full_line, label, Some(&err));
        return false;
    }
    true
}

/// `parse_depth_line()`: depth lines appear as `depth(nnn):condition(xxx)`.
/// Returns true on failure.
pub(super) fn parse_depth_line<E: FormulaEnv>(
    env: &mut E,
    restock: bool,
    line: &[u8],
    full_line: &[u8],
) -> bool {
    let start = line;
    let mut fail = false;
    let mut s_depth: Option<Vec<u8>> = None;
    let mut s_condition: Option<Vec<u8>> = None;

    let mut p = 0;
    while at(line, p) != 0 {
        let mut sections: [(&[u8], &mut Option<Vec<u8>>); 2] =
            [(b"depth", &mut s_depth), (b"condition", &mut s_condition)];
        if !scan_sections(env, line, &mut p, &mut sections, full_line, "depth") {
            fail = true;
            break;
        }
        p += 1;
    }

    if !fail && s_depth.is_none() {
        formula_error(
            env,
            start,
            full_line,
            "value",
            Some(b"** depth section missing"),
        );
        fail = true;
    }
    if !fail && s_condition.is_none() {
        formula_error(
            env,
            start,
            full_line,
            "value",
            Some(b"** condition section missing"),
        );
        fail = true;
    }

    let mut dlevel = 0;
    if let Some(s_depth) = s_depth {
        if !fail {
            dlevel = parse_depth(&s_depth);
            if dlevel < 0 {
                formula_error(
                    env,
                    start,
                    full_line,
                    "value",
                    Some(b"** depth section can't be parsed"),
                );
                fail = true;
            }
        }
    }

    let mut line_out = None;
    if let Some(mut s_condition) = s_condition {
        if !fail {
            let condition = parse_condition(env, &mut s_condition, full_line);
            match condition {
                Some(condition) => {
                    let reason = CString::new(cstr(&s_condition, 0)).expect("no NUL");
                    line_out = Some(DepthLine {
                        dlevel,
                        reason,
                        condition,
                    });
                }
                None => fail = true,
            }
        }
    }

    // add to the depth array
    if let (false, Some(d)) = (fail, line_out) {
        if restock {
            env.st().formulas.restock.push(d);
        } else {
            env.st().formulas.depth.push(d);
        }
    }

    fail
}

/// `parse_power_line()`: power lines appear as
/// `value(a, b):condition(xxx):range(n1, n2):reward(xxx)`; value and range
/// are optional. Returns true on failure.
pub(super) fn parse_power_line<E: FormulaEnv>(env: &mut E, line: &[u8], full_line: &[u8]) -> bool {
    let start = line;
    let mut fail = false;
    let mut s_range: Option<Vec<u8>> = None;
    let mut s_reward: Option<Vec<u8>> = None;
    let mut s_value: Option<Vec<u8>> = None;
    let mut s_condition: Option<Vec<u8>> = None;

    let mut p = 0;
    while at(line, p) != 0 {
        let mut sections: [(&[u8], &mut Option<Vec<u8>>); 4] = [
            (b"range", &mut s_range),
            (b"reward", &mut s_reward),
            (b"value", &mut s_value),
            (b"condition", &mut s_condition),
        ];
        if !scan_sections(env, line, &mut p, &mut sections, full_line, "power") {
            fail = true;
            break;
        }
        p += 1;
    }

    if !fail && s_range.is_some() && s_value.is_none() {
        formula_error(
            env,
            start,
            full_line,
            "power",
            Some(b"** if range() is specified value() must also be specified"),
        );
        fail = true;
    }

    if !fail && s_reward.is_none() {
        formula_error(
            env,
            start,
            full_line,
            "power",
            Some(b"** reward() must be specified specified"),
        );
        fail = true;
    }

    let mut range = None;
    if let Some(s_range) = s_range {
        if !fail {
            range = parse_range(env, &s_range, full_line);
            if range.is_none() {
                fail = true;
            }
        }
    }

    let mut reward = None;
    if let Some(mut s_reward) = s_reward {
        if !fail {
            reward = parse_reward(env, &mut s_reward, full_line);
            if reward.is_none() {
                fail = true;
            }
        }
    }

    let mut value = None;
    if let Some(s_value) = s_value {
        if !fail {
            value = parse_value_in(env, &s_value, full_line);
            if value.is_none() {
                fail = true;
            }
        }
    }

    let mut condition = None;
    if let Some(mut s_condition) = s_condition {
        if !fail {
            condition = parse_condition(env, &mut s_condition, full_line);
            if condition.is_none() {
                fail = true;
            }
        }
    }

    if let (false, Some(reward)) = (fail, reward) {
        env.st().formulas.power.push(PowerLine {
            range,
            reward,
            value,
            condition,
        });
    }

    fail
}

/// `borg_load_formulas(fp)` reading the lines with `getl(buf, len)`
/// (`file_getl(fp, buf, len)`): borg-init.c passes its open borg.txt.
pub fn borg_load_formulas_from(
    st: &mut BorgState,
    mut getl: impl FnMut(&mut [u8], usize) -> bool,
) -> bool {
    load_formulas(&mut StEnv(st), |buf| getl(buf, LINE_BUF - 1))
}

/// `borg_load_formulas()` reading lines with `getl` (`file_getl()` into a
/// `LINE_BUF` buffer).
pub(super) fn load_formulas<E: FormulaEnv>(env: &mut E, mut getl: impl FnMut(&mut [u8]) -> bool) -> bool {
    let mut buf = [0u8; LINE_BUF];
    let mut formulas_off = false;
    let mut section = Section::None;
    let mut skip_open = true;

    env.st().formulas.restock.clear();
    env.st().formulas.depth.clear();
    env.st().formulas.power.clear();

    // read but don't process formulas if we aren't using them
    if env.st().cfg(BORG_USES_DYNAMIC_CALCS) == 0 {
        formulas_off = true;
    }

    // Parse the formula section of the file
    while getl(&mut buf) {
        let off = borg_trim(&mut buf);
        let line = cstr(&buf, off).to_vec();
        let full = cstr(&buf, 0).to_vec();

        // Skip comments and blank lines
        if line.is_empty() || line[0] == b'#' {
            continue;
        }

        if prefix_i(&line, b"[END FORMULA SECTION]") {
            break;
        }

        // if we failed anywhere
        if formulas_off {
            continue;
        }

        // sections are bounded in []
        if line[0] == b'[' {
            if !skip_open {
                formulas_off = true;
            }

            skip_open = false;
            continue;
        }
        if line[0] == b']' {
            if section == Section::None {
                return formulas_off;
            }
            section = Section::None;
            continue;
        }

        if prefix_i(&line, b"Power") {
            if section != Section::None {
                formulas_off = true;
            }

            section = Section::Power;
            skip_open = true;
            continue;
        }
        if prefix_i(&line, b"Depth Requirement") {
            if section != Section::None {
                formulas_off = true;
            }

            section = Section::Depth;
            skip_open = true;
            continue;
        }
        if prefix_i(&line, b"Restock Requirement") {
            if section != Section::None {
                formulas_off = true;
            }

            section = Section::Restock;
            skip_open = true;
            continue;
        }

        // lines must end in ;
        if line[line.len() - 1] != b';' {
            let label = match section {
                Section::Depth => "depth",
                Section::Power => "power",
                Section::Restock => "restock",
                Section::None => "base",
            };
            formula_error(env, &full, &full, label, Some(b"** line must end in a ;"));
            formulas_off = true;
        } else {
            match section {
                Section::Depth => formulas_off = parse_depth_line(env, false, &line, &full),
                Section::Restock => formulas_off = parse_depth_line(env, true, &line, &full),
                Section::Power => formulas_off = parse_power_line(env, &line, &full),
                Section::None => {
                    formula_error(
                        env,
                        &full,
                        &full,
                        "base",
                        Some(b"** line must be part of a Power or Depth section"),
                    );
                    formulas_off = true;
                }
            }
        }
    }
    if formulas_off && env.st().cfg(BORG_USES_DYNAMIC_CALCS) != 0 {
        env.st().core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 0;
    }

    formulas_off
}
