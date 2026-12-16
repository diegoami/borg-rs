//! Port of `borg-think.c`: the entry point for the Borg thinking about
//! what to do.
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
//! `borg_think` runs once per Borg decision: it refreshes what the Borg
//! knows (items, spells, equipment, the screen, its power) and hands over
//! to the store or the dungeon thinker. The globals `shop_num` and
//! `borg_do_spell` and the statics of `borg_check_save` live in
//! `ThinkState`. C bugs kept are listed in `docs/c-bugs.md` (section 51).
use crate::headers::z_type_h::loc;
use crate::borg_decision::{Change, Decision};
use crate::borg::BorgTime;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_io::{borg_flush, borg_note, borg_warning, borg_what_text};
use crate::cctype::{c_isalpha, c_iscntrl, c_isdigit};
use crate::engine;
use crate::borg_headers::borg_h::BORG_DUMP_LEVEL;
use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_CLEVEL, BI_MAXCLEVEL, BI_MAXDEPTH};
use crate::state::BorgState;

/// One check of a think (Track O, O2): it acts and ends the think (true),
/// or passes to the next check (false). Its name is stable, for traces and
/// tests. A think is an ordered table of checks.
pub(crate) struct Check {
    // Read by traces and tests, not by play.
    #[allow(dead_code)]
    pub name: &'static str,
    pub run: Run,
}

/// A check's function: `Draws` for a check that draws from the generator
/// (Track O, O8), which it is given; `Shows` for one that acts on the
/// screen (O7), which it is given; `Plain` for one that does neither.
#[derive(Clone, Copy)]
pub(crate) enum Run {
    /// A check that only reads the state (O11): it decides, and acts only
    /// through the executor, which takes `&BorgState`
    Reads(fn(&BorgState) -> bool),
    /// A reading check that shows something on the screen
    ReadsShows(fn(&BorgState, &mut dyn crate::screen::Screen) -> bool),
    /// A reading check that decides goal changes; the table applies them
    /// the moment it returns, before the next check runs (O11)
    Decides(fn(&BorgState) -> crate::borg_decision::Decision),
    /// A reading check that draws from the generator (O18)
    ReadsDraws(fn(&BorgState, &mut dyn crate::rng::Draw) -> bool),
    Plain(fn(&mut BorgState) -> bool),
    Draws(fn(&mut BorgState, &mut dyn crate::rng::Draw) -> bool),
    Shows(fn(&mut BorgState, &mut dyn crate::screen::Screen) -> bool),
    /// The store think, whose checks may do either
    Both(fn(&mut BorgState, &mut dyn crate::rng::Draw, &mut dyn crate::screen::Screen) -> bool),
}

impl Run {
    pub(crate) fn call(self, st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {
        let acted = match self {
            Run::Reads(f) => f(st),
            Run::ReadsShows(f) => f(st, screen),
            Run::Decides(f) => f(st).apply(&mut st.borg, &mut st.think),
            Run::ReadsDraws(f) => f(st, rng),
            Run::Plain(f) => f(st),
            Run::Draws(f) => f(st, rng),
            Run::Shows(f) => f(st, screen),
            Run::Both(f) => f(st, rng, screen),
        };
        // The records of the check's actions are written before the next
        // check reads the state (O13b): the donor wrote them at the call
        // site.
        crate::borg_execute::apply_records(st);
        acted
    }
}

/// `BORG_TIME_MAX` (borg.h: `INT32_MAX`)
const BORG_TIME_MAX: BorgTime = i32::MAX;

/// Size of the game's `savefile` buffer and of `svSavefile`.
pub const SAVEFILE_LEN: usize = 1024;

/// The globals of borg-think.c.
pub struct ThinkState {
    /// `shop_num`: the current shop index, or -1.
    pub shop_num: i16,
    /// `borg_do_spell`: acquire the spell info at the next `borg_think`.
    pub do_spell: bool,
    /// `svSavefile` (static in `borg_check_save`): the game's `savefile`
    /// kept while the scum file is written (`SAVEFILE_LEN` bytes).
    pub sv_savefile: Vec<u8>,
    /// `justSaved` (static in `borg_check_save`)
    pub just_saved: bool,
    pub town_action: Option<crate::borg_town_shadow::TownAction>,
    pub town_live: crate::borg_town_live::LiveState,
}

impl Default for ThinkState {
    fn default() -> Self {
        ThinkState {
            shop_num: -1,
            do_spell: true,
            sv_savefile: vec![0; SAVEFILE_LEN],
            just_saved: false,
            town_action: None,
            town_live: crate::borg_town_live::LiveState::default(),
        }
    }
}

/// Abort the Borg, noting the reason (`borg_oops`).
pub fn borg_oops(st: &mut BorgState, what: &str) {
    /* Stop processing */
    st.borg.status.active = false;

    /* Give a warning */
    borg_note(&st.log, &format!("# Aborting ({what})."));

    /* Forget borg keys */
    borg_flush(st);
}

/// Attempt to save the game (`borg_save_game`). Always true.
fn borg_save_game(cmds: &crate::borg_execute::CommandLog) -> bool {
    /* Cancel everything */
    borg_execute(&cmds, Command::Escape);
    borg_execute(&cmds, Command::Escape);

    /* Save the game */
    borg_execute(&cmds, Command::SaveGame);

    /* Cancel everything */
    borg_execute(&cmds, Command::Escape);
    borg_execute(&cmds, Command::Escape);

    /* Success */
    true
}

/// Check if the Borg should save the game and do so if necessary
/// (`borg_check_save`).
fn borg_check_save(st: &mut BorgState) -> bool {
    /* save now */
    if st.borg.status.save && borg_save_game(&st.cmds) {
        /* Log */
        borg_note(&st.log, "# Auto Save!");

        st.borg.status.save = false;

        /* Create a scum file */
        if st.borg.tr(BI_CLEVEL) >= st.cfg(BORG_DUMP_LEVEL)
            || st.game.died_from.windows(10).any(|w| w == b"starvation")
        {
            st.think.sv_savefile.copy_from_slice(&engine::savefile());

            /* Process the player name (`svSavefile2`) */
            let mut name: Vec<u8> = Vec::new();
            for mut c in st.game.full_name.clone() {
                /* No control characters */
                if c_iscntrl(c) {
                    /* Illegal characters (`%02X` of the signed char) */
                    engine::quit(
                        format!(
                            "Illegal control char (0x{:02X}) in player name",
                            i32::from(c as i8)
                        )
                        .as_bytes(),
                    );
                }

                /* Convert all non-alphanumeric symbols */
                if !c_isalpha(c) && !c_isdigit(c) {
                    c = b'_';
                }

                /* Build "file_name" */
                name.push(c);
            }

            engine::savefile_path_build_archive(&name);

            st.think.just_saved = true;
        }
        return true;
    }
    if st.think.just_saved {
        let sv: &[u8; SAVEFILE_LEN] = st.think.sv_savefile[..].try_into().expect("svSavefile size");
        engine::set_savefile(sv);
        borg_save_game(&st.cmds);
        st.think.just_saved = false;
        return true;
    }

    false
}

/// The bytes of a C string buffer up to its NUL.
fn cstr(buf: &[u8]) -> &[u8] {
    let n = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    &buf[..n]
}

/// Think about the world and perform an action (`borg_think`).
///
/// Check inventory/equipment/spells/panel once per "turn"; process the
/// store and the dungeon when necessary.
pub fn borg_think(st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {
    for check in THINK_CHECKS {
        if check.run.call(st, rng, screen) {
            return true;
        }
    }
    /* Do something */
    crate::borg_think_dungeon::borg_think_dungeon(st, rng, screen)
}

/// The top-level think's checks, in the donor's order (`borg_think`); after them the dungeon think runs. The store check returns the store think's result, which is always true.
pub(crate) const THINK_CHECKS: &[Check] = &[
    Check { name: "find_items", run: Run::Plain(think_find_items) },
    Check { name: "log_acquisitions", run: Run::Reads(think_log_acquisitions) },
    Check { name: "dump_town_state", run: Run::Reads(think_dump_town_state) },
    Check { name: "save", run: Run::Plain(think_save) },
    Check { name: "cheat_spells", run: Run::Plain(think_cheat_spells) },
    Check { name: "revert_shape", run: Run::Reads(think_revert_shape) },
    Check { name: "notice", run: Run::Plain(think_notice) },
    Check { name: "update", run: Run::Draws(think_update) },
    Check { name: "observe_town", run: Run::Plain(think_observe_town) },
    Check { name: "power", run: Run::Plain(think_power) },
    Check { name: "store", run: Run::Both(think_store) },
    Check { name: "check_spells_later", run: Run::Decides(think_check_spells_later) },
    Check { name: "track_maxima", run: Run::Decides(think_track_maxima) },
    Check { name: "clock", run: Run::Plain(think_clock) },
    Check { name: "antibounce", run: Run::Decides(think_antibounce) },
    Check { name: "cancel", run: Run::Reads(think_cancel) },
];

fn think_find_items(st: &mut BorgState) -> bool {
    /* find all items currently in use */
    crate::borg_item::borg_find_all_items(st);
    false
}

fn think_log_acquisitions(st: &BorgState) -> bool {
    /* The session object log: what appeared in the pack since the last
     * look. */
    crate::borg_object_log::log_acquisitions(&st.borg, &st.items);
    false
}

fn think_dump_town_state(st: &BorgState) -> bool {
    /* Record the state, if the state file is on and the character is in
     * town. A human-in-the-loop session needs this: the human's choices
     * come from the game's messages, and the states they were made in come
     * from here. */
    crate::borg_town_dump::dump_town_state(st);
    false
}

fn think_save(st: &mut BorgState) -> bool {
    /* check to see if we should save */
    if borg_check_save(st) {
        return true;
    }
    false
}

fn think_cheat_spells(st: &mut BorgState) -> bool {
    /*** Process books/spells ***/
    if st.think.do_spell {
        crate::borg_magic::borg_cheat_spells(st);
        st.think.do_spell = false;
    }
    false
}

fn think_revert_shape(st: &BorgState) -> bool {
    /* Always revert shapechanged players to normal form. */
    if st.game.shapechanged() {
        /* it looks like throw is a good command that checks */
        /* your form without a prerequisite check */
        borg_execute(&st.cmds, Command::RevertShape);
        return true;
    }
    false
}

fn think_notice(st: &mut BorgState) -> bool {
    /* Examine the equipment/inventory */
    crate::borg_trait::borg_notice(st, true);
    false
}

fn think_update(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Examine the screen */
    crate::borg_update::borg_update(st, rng);
    false
}

fn think_observe_town(st: &mut BorgState) -> bool {
    // Remember learning opportunities only while actually in town. The
    // dungeon decision must not inspect freshly restocked hidden shop data.
    crate::borg_trip::observe_town(st);
    false
}

fn think_power(st: &mut BorgState) -> bool {
    /* Evaluate the current world */
    st.borg.power = crate::borg_power::borg_power(st);
    false
}

fn think_store(st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {
    let mut t_a: u8 = 0;
    let mut buf = [0u8; 128];

    /*** Handle stores ***/

    /* Check for being in a store */
    // (the screen is read after the notes made so far are shown)
    crate::borg_io::flush_notes(st);
    if 0 == borg_what_text(loc { x: 1, y: 3 }, 4, &mut t_a, &mut buf) && matches!(cstr(&buf), b"Stor" | b"Home") {
        // borg_think_store returns true on every path, so the think ends
        // here as in the donor.
        return crate::borg_think_store::borg_think_store(st, rng, screen);
    }
    false
}

fn think_check_spells_later(_st: &BorgState) -> Decision {
    /* Check spells again later */
    Decision::change(Change::CheckSpells)
}

fn think_track_maxima(st: &BorgState) -> Decision {
    /*** Analyze status ***/
    let mut changes = Vec::new();

    /* Track best level */
    if st.borg.tr(BI_CLEVEL) > st.borg.tr(BI_MAXCLEVEL) {
        changes.push(Change::Trait(BI_MAXCLEVEL, st.borg.tr(BI_CLEVEL)));
    }
    if st.borg.tr(BI_CDEPTH) > st.borg.tr(BI_MAXDEPTH) {
        changes.push(Change::Trait(BI_MAXDEPTH, st.borg.tr(BI_CDEPTH)));
    }
    Decision::changes(changes)
}

fn think_clock(st: &mut BorgState) -> bool {
    /* Increment the clock */
    st.borg.time.now += 1;

    /* If the clock overflowed, fix that (C bug 50: never reached in play) */
    if st.borg.time.now > BORG_TIME_MAX - 100 {
        st.borg.time.now = 1;
        /* `msg` may wait for a key: it lends the state (engine::msg) */
        borg_warning(st, "*****WARNING***** Borg Clock Overflow");
    }
    false
}

fn think_antibounce(_st: &BorgState) -> Decision {
    /* Increment our anti-bounce count to avoid loops */
    Decision::change(Change::CountBounce)
}

fn think_cancel(st: &BorgState) -> bool {
    /* Allow user abort */
    if st.borg.status.cancel {
        return true;
    }
    false
}

