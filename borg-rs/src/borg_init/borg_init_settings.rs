//! The Borg's settings: the settings file read, checked and applied, the ignore list, the game options.
//!
//! Moved from `borg_init.rs` (Track O2, O14), no body changed.

use super::*;

/// Settings exposed by the active C reference, with their Rust storage indices.
pub(crate) fn target_settings() -> impl Iterator<Item = (usize, &'static BorgSetting)> {
    let patched_only = BORG_RESTORE_IGNORE_SETTINGS as usize + 1..BORG_MAX_SETTINGS as usize;
    BORG_SETTINGS.iter().enumerate().filter(move |(index, _)| {
        !cfg!(feature = "vanilla-angband") || !patched_only.contains(index)
    })
}

pub(super) const fn retired(
    name: &'static CStr,
    kind: u8,
    inert: RetiredInert,
    advice: &'static str,
) -> RetiredSetting {
    RetiredSetting { name, kind, inert, advice }
}

/// The verdict on a retired setting's line: `Ok` with the warning to give,
/// or `Err` with the rejection.
pub fn retired_verdict(index: usize, value: i32) -> Result<String, String> {
    let r = &RETIRED_SETTINGS[index];
    let name = r.name.to_str().expect("ASCII setting name");
    let inert = match r.inert {
        RetiredInert::Value(v) => v == value,
        RetiredInert::Any => true,
    };
    if inert {
        Ok(format!("** borg.txt: {name} is retired and ignored (borg-rs#60): {}", r.advice))
    } else {
        Err(format!(
            "**STARTUP FAILURE** borg.txt: {name} = {value} would enable a removed mode (borg-rs#60): {}",
            r.advice
        ))
    }
}

/// `prefix_i(s, t)` (z-util.c): does `s` start with `t`, ignoring case?
/// `s` is a C string without its NUL (past its end C reads the NUL, which
/// matches no byte of `t`).
pub(super) fn prefix_i(s: &[u8], t: &[u8]) -> bool {
    t.iter()
        .enumerate()
        .all(|(k, &c)| c_toupper(c) == c_toupper(s.get(k).copied().unwrap_or(0)))
}

/// `atoi(s)` (glibc: `(int) strtol(s, NULL, 10)`).
pub(super) fn atoi(s: &[u8]) -> i32 {
    crate::borg_formulas::c_strtol(s).0 as i32
}

/// Read a line from the config file and parse the setting value, if there
/// is one (`borg_proc_setting`). `line` is the C string without its NUL.
/// Returns whether the line names the setting.
///
/// For an int setting, a byte after the name that is not ` `, `=`, `-` or
/// a digit ends the parse and keeps the default, and a `-` only negates a
/// number that follows it (milestone6 patches 0057/0058; before them the C
/// loop, and this one, spun forever there; c-bugs.md section 38).
pub(super) fn borg_proc_setting(
    cfg: &mut [i32],
    setting: usize,
    setting_string: &[u8],
    kind: u8,
    line: &[u8],
) -> bool {
    let at = |p: usize| line.get(p).copied().unwrap_or(0);
    let mut negative = false;
    let mut p = 0;

    // skip leading space
    while at(p) == b' ' {
        p += 1;
    }
    if !prefix_i(&line[p..], setting_string) {
        return false;
    }

    p += setting_string.len();

    // accept either
    // value true or
    // value=true or
    // value=1 or
    // value y
    while at(p) != 0 {
        let ch = at(p);
        if ch == b' ' || ch == b'=' {
            p += 1;
            continue;
        }

        if kind == b'b' {
            cfg[setting] = i32::from(matches!(ch, b'T' | b't' | b'1' | b'Y' | b'y'));
            break;
        }
        if kind == b'i' {
            if ch == b'-' {
                negative = true;
                p += 1;
                continue;
            }
            if c_isdigit(ch) {
                cfg[setting] = atoi(&line[p..]);
                if negative {
                    // C `*= -1` (int overflow on INT_MIN; wraps)
                    cfg[setting] = cfg[setting].wrapping_mul(-1);
                }
                break;
            }
        }

        // anything else is not a value: keep the default
        break;
    }

    true
}

/// Release resources allocated by `borg_init_txt_file()`
/// (`borg_free_txt_file`).
pub(super) fn borg_free_txt_file(st: &mut BorgState) {
    crate::borg_trait::borg_trait_free(st);
    crate::borg_formulas::borg_free_formulas(st);

    st.core.cfg = Vec::new();
}

/// The default borg.txt that `borg_init_txt_file()` writes when there is
/// none (each piece is one `file_putf()`).
pub(crate) fn default_txt_file() -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![
        b"# BORG.txt default settings \n".to_vec(),
        b"# A more descriptive version of this file is delivered. \n".to_vec(),
        b"# Check your original install for borg.txt and \n".to_vec(),
        b"# replace this one with the delivered version. \n\n".to_vec(),
    ];
    for (_, s) in target_settings() {
        let name = s.name.to_str().expect("ASCII setting name");
        if s.kind == b'b' {
            let v = if s.default_value != 0 {
                "TRUE"
            } else {
                "FALSE"
            };
            out.push(format!("{name} = {v}\n").into_bytes());
        }
        if s.kind == b'i' {
            out.push(format!("{name} = {}\n", s.default_value).into_bytes());
        }
    }
    out
}

/// The parse loop of `borg_init_txt_file()`: start `borg_cfg` with the
/// defaults and read the settings. Returns `(formulas_found,
/// old_formulas_found)`.
pub(crate) fn read_txt_settings<E: TxtEnv>(env: &mut E) -> (bool, bool) {
    let mut formulas_found = false;
    let mut old_formulas_found = false;
    let n = BORG_SETTINGS.len();

    // allocate the config data and start it with the default values
    env.st().core.cfg = BORG_SETTINGS.iter().map(|s| s.default_value).collect();

    let mut buf = [0u8; TXT_BUF];

    // Parse the file
    while env.getl(&mut buf) {
        // Skip comments and blank lines
        if buf[0] == 0 || buf[0] == b'#' {
            continue;
        }

        // Chop the buffer
        buf[TXT_BUF - 1] = 0;
        let len = buf.iter().position(|&c| c == 0).expect("NUL-terminated");
        let line = &buf[..len];

        let mut i = 0;
        while i < n {
            let s = &BORG_SETTINGS[i];
            if borg_proc_setting(&mut env.st().core.cfg, i, s.name.to_bytes(), s.kind, line) {
                break;
            }
            i += 1;
        }
        if i != n {
            continue;
        }

        // a retired setting (borg-rs#60): parse its value with its old
        // kind, judge it once the file is read
        let retired = RETIRED_SETTINGS.iter().enumerate().find_map(|(r, rs)| {
            let mut value = [match rs.inert {
                RetiredInert::Value(v) => v,
                RetiredInert::Any => 0,
            }];
            borg_proc_setting(&mut value, 0, rs.name.to_bytes(), rs.kind, line)
                .then_some((r, value[0]))
        });
        if let Some(seen) = retired {
            env.st().init.retired_seen.push(seen);
            continue;
        }

        // other settings
        if prefix_i(line, b"REQ") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"FORMULA") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"CND") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"POWER") {
            old_formulas_found = true;
            continue;
        }

        if prefix_i(line, b"[BEGIN FORMULA SECTION]") {
            formulas_found = true;
            env.load_formulas();
        }
    }

    (formulas_found, old_formulas_found)
}

/// The end of `borg_init_txt_file()`, after the file is closed: the
/// dynamic calculation warnings and the range checks. Returns whether a
/// warning was given.
pub(crate) fn finish_txt_settings<E: TxtEnv>(
    env: &mut E,
    formulas_found: bool,
    old_formulas_found: bool,
) -> bool {
    let mut warning = false;
    let dyn_calcs = BORG_USES_DYNAMIC_CALCS as usize;

    if env.st().core.cfg[dyn_calcs] != 0 {
        warning = true;
        if old_formulas_found {
            env.warning(
                "** Borg's dynamic calculations enabled but old formulas found in borg.txt.",
            );
            env.warning("** formulas disabled ** ");
            env.st().core.cfg[dyn_calcs] = 0;
        } else if !formulas_found {
            env.warning(
                "** Borg's dynamic calculations enabled but no formulas found in borg.txt.",
            );
            env.warning("** formulas disabled ** ");
            env.st().core.cfg[dyn_calcs] = 0;
        } else {
            env.warning(
                "Borg's dynamic calculations enabled.  You may see some performance loss (~20 percent).",
            );
        }

        // Flush it
        env.term_fresh();
    }

    // the retired settings (borg-rs#60): warn about the inert ones, refuse
    // to start with one that would enable a removed mode
    let seen = std::mem::take(&mut env.st().init.retired_seen);
    for &(r, value) in &seen {
        match retired_verdict(r, value) {
            Ok(note) => {
                env.warning(&note);
                warning = true;
            }
            Err(error) => {
                env.warning(&error);
                env.st().init.init_failure = true;
                warning = true;
            }
        }
    }
    env.st().init.retired_seen = seen;

    #[cfg(feature = "vanilla-angband")]
    {
        use crate::borg_headers::borg_h::{BORG_VANILLA_LUNAL_MODE, BORG_VANILLA_MUNCHKIN_START};
        let cfg = &env.st().core.cfg;
        if cfg[BORG_VANILLA_MUNCHKIN_START] != 0
            || cfg[BORG_VANILLA_LUNAL_MODE] != 0
            || cfg[BORG_VANILLA_LUNAL_MODE + 1] != 0
        {
            env.warning("Vanilla parity supports stock play with munchkin and lunal modes off.");
            env.st().init.init_failure = true;
            warning = true;
        }
    }

    let cfg = &mut env.st().core.cfg;

    let enchant = BORG_ENCHANT_LIMIT as usize;
    cfg[enchant] = cfg[enchant].clamp(8, 15);

    let race = BORG_RESPAWN_RACE as usize;
    if cfg[race] >= MAX_RACES || cfg[race] < -1 {
        cfg[race] = 0;
    }

    let class = BORG_RESPAWN_CLASS as usize;
    if cfg[class] >= MAX_CLASSES || cfg[class] < -1 {
        cfg[class] = 0;
    }

    // make sure it continues to run if reset
    if cfg[BORG_RESPAWN_WINNERS as usize] != 0 {
        cfg[BORG_STOP_KING as usize] = 0;
    }

    // Post-M10 family settings are Rust-only behaviour. The C parser carries
    // the same fields so the default `current` control keeps identical input.
    if let Some(error) = crate::borg_buy_strategy::config_error(cfg) {
        env.warning(error);
        env.st().init.init_failure = true;
    }
    if !matches!(env.st().cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN), 0 | 1) {
        env.warning("borg_town_plan must be 0 (control) or 1 (live planner)");
        env.st().init.init_failure = true;
    }
    if let Some(error) = crate::borg_trip::config_error(&env.st().core.cfg) {
        env.warning(error);
        env.st().init.init_failure = true;
    }

    // Success
    warning
}

/// Initialize borg.txt (`borg_init_txt_file`). Returns whether a warning
/// was given.
///
/// The config starts with the default values before borg.txt is opened, so
/// a borg.txt that is missing and cannot be written, or cannot be read back,
/// leaves the defaults in place (milestone6 patch 0059; before it, C read
/// through a NULL `borg_cfg` and the first Rust `cfg` read panicked;
/// c-bugs.md section 38).
pub fn borg_init_txt_file(st: &mut BorgState) -> bool {
    borg_free_txt_file(st);
    crate::borg_trait::borg_trait_init(st);

    // a couple of spot checks on settings definitions
    if BORG_SETTINGS[BORG_STOP_DLEVEL as usize].name != c"borg_stop_dlevel"
        || BORG_SETTINGS[BORG_RESPAWN_RACE as usize].name != c"borg_respawn_race"
    {
        engine::msg(st, b"borg settings structures not correct.  aborting. ");
        st.init.init_failure = true;
    }

    // allocate the config data and start it with the default values, so
    // every early return below leaves the defaults in place
    st.core.cfg = BORG_SETTINGS.iter().map(|s| s.default_value).collect();

    let path = engine::path_build_user(TXT_BUF, b"borg.txt");

    // Open the file
    let mut fp = engine::file_open_read(&path);

    // No file, use defaults
    if fp.is_none() {
        // Complain
        engine::msg(st, b"*****WARNING***** You do not have a proper BORG.TXT file!");
        engine::msg(st, b"writing borg.txt to the \\user\\ subdirectory with default values");
        engine::msg(st, &[b"Which is: ".as_slice(), &path].concat());
        engine::event_signal(st, EVENT_MESSAGE_FLUSH);

        let Some(mut out) = engine::file_open(&path, engine::WriteMode::Write) else {
            borg_warning(
                st,
                "*****WARNING***** unable to write default BORG.TXT file!",
            );
            return true;
        };
        for piece in default_txt_file() {
            // file_putf(fp, ...): file_put of the formatted text
            out.put(&piece);
        }
        out.close();
        fp = engine::file_open_read(&path);
        if fp.is_none() {
            borg_warning(st, "*****WARNING***** unable to read default BORG.TXT file!");
            return true;
        }
    }

    let fp = fp.expect("borg.txt opened above");
    let mut file = TxtFile { st, fp: Some(fp) };
    let (formulas_found, old_formulas_found) = read_txt_settings(&mut file);

    // Close it
    if let Some(fp) = file.fp.take() {
        fp.close();
    }

    finish_txt_settings(&mut file, formulas_found, old_formulas_found)
}

/// Restore the player's ignore settings saved by `borg_reinit_options()`
/// (if `borg_restore_ignore_settings` is on) and drop the saved copy
/// (`borg_reset_ignore`).
pub fn borg_reset_ignore(st: &mut BorgState) {
    let e_max = usize::from(crate::knowledge::z_info().e_max);

    if st.cfg(BORG_RESTORE_IGNORE_SETTINGS) != 0 {
        let save = &st.borg.init_save;
        if !save.kinfo_ignore.is_empty() {
            // Reset ignore bits
            for (k, &v) in save.kinfo_ignore.iter().enumerate() {
                engine::set_kind_ignore(k, v);
            }
        }

        // Clear the ignore bytes
        engine::set_ignore_level(&save.ignore_level);

        // Clear ego ignore
        if !save.ego_ignore_types.is_empty() {
            for (e, types) in save.ego_ignore_types.iter().enumerate() {
                engine::set_ego_ignore_types(e, types);
            }
        }
    }

    // C frees `ego_ignore_types[i]` for every ego, reading through the
    // array pointer even when it is NULL
    assert!(
        !st.borg.init_save.ego_ignore_types.is_empty() || e_max == 0,
        "borg_reset_ignore() without saved ignore settings (C reads through NULL)"
    );
    st.borg.init_save.ego_ignore_types = Vec::new();
    st.borg.init_save.kinfo_ignore = Vec::new();
}

/// Save the player's ignore settings and reset them (`borg_init_ignore`).
pub(super) fn borg_init_ignore(st: &mut BorgState) {
    let save = &mut st.borg.init_save;

    // (C allocates new arrays here; a previous copy is leaked)
    // Reset ignore bits
    save.kinfo_ignore = (0..crate::knowledge::k_max()).map(engine::kind_ignore).collect();

    // Clear the ignore bytes
    save.ignore_level = engine::ignore_level();

    // Clear ego ignore
    let e_max = usize::from(crate::knowledge::z_info().e_max);
    save.ego_ignore_types = (0..e_max).map(engine::ego_ignore_types).collect();

    // clear the saved flags
    engine::ignore_birth_init();
}

/// Reset the required options when returning from user control
/// (`borg_reinit_options`).
pub fn borg_reinit_options(st: &mut BorgState) {
    // Save current key mode
    st.borg.init_save.key_mode = if st.game.opt(OPT_rogue_like_commands) {
        KEYMAP_MODE_ROGUE as i32
    } else {
        KEYMAP_MODE_ORIG as i32
    };

    borg_init_ignore(st);

    // The Borg uses the original keypress codes
    engine::option_set(&mut st.game, c"rogue_like_commands", false);

    // No auto_more
    engine::option_set(&mut st.game, c"auto_more", false);

    // We pick up items when we step on them
    engine::option_set(&mut st.game, c"pickup_always", true);

    // We do not want verbose messages
    engine::option_set(&mut st.game, c"pickup_detail", false);

    // We specify targets by hand
    engine::option_set(&mut st.game, c"use_old_target", false);

    // We must pick items up without verification
    engine::option_set(&mut st.game, c"pickup_inven", true);

    // Pile symbol '&' confuse the borg
    engine::option_set(&mut st.game, c"show_piles", false);

    // We need space
    engine::option_set(&mut st.game, c"show_labels", false);

    // flavors are confusing
    engine::option_set(&mut st.game, c"show_flavors", false);

    // The "easy" options confuse the Borg
    engine::option_set(&mut st.game, c"easy_open", false);
    engine::option_set(&mut st.game, c"easy_alter", false);

    // Efficiency
    engine::set_player_hitpoint_warn(0);
}

/// Restore the user's settings (`borg_reset_settings`).
pub fn borg_reset_settings(st: &mut BorgState) {
    // Restore user key mode
    if st.borg.init_save.key_mode == KEYMAP_MODE_ROGUE as i32 {
        engine::option_set(&mut st.game, c"rogue_like_commands", true);
    } else if st.borg.init_save.key_mode == KEYMAP_MODE_ORIG as i32 {
        engine::option_set(&mut st.game, c"rogue_like_commands", false);
    }

    borg_reset_ignore(st);
    crate::borg_update::borg_free_detection(st);
}
