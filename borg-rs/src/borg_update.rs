//! Port of `borg-update.c`: update the Borg's knowledge from the current
//! frame.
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
//! `borg_update` runs once per Borg turn. It expires old monsters and
//! objects, reads the queued messages (detection, kills, hits, spells),
//! handles a new level, reads the map panel from the game, tracks the
//! monsters and objects it sees, and spreads the monster fear. Every step
//! keeps C's order: the monster and object passes decide which entries of
//! the kill and take lists are reused, and several callees draw from the
//! RNG.

use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::{borg_update_light, sight_radius, uses_unlight, BORG_LIGHT};
use crate::borg_cave_util::{borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_cave_view::{borg_forget_view, borg_update_view, BORG_VIEW};
use crate::borg_danger::borg_danger;
use crate::borg_flow::{borg_can_dig, borg_ddxy_ddd, copy_data, zero_data};
use crate::borg_flow_kill::{
    borg_count_death, borg_create_kill, borg_delete_kill, borg_follow_kill, borg_locate_kill,
    borg_race_name, borg_sleep_kill, observe_kill_diff, observe_kill_move, BorgKill,
};
use crate::borg_flow_stairs::StairTrack;
use crate::borg_flow_take::{
    borg_delete_take, borg_follow_take, observe_take_diff, observe_take_move, BorgTake,
};
use crate::borg_io::{borg_note, borg_note_bytes};
use crate::borg_projection::{borg_los, borg_target_unknown_wall};
use crate::engine;
use crate::headers::__stddef_wchar_t_h::wchar_t;
use crate::borg_headers::borg_h::BORG_AUTOSAVE;
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_HLIFE, BI_IACID, BI_ICOLD, BI_IELEC, BI_IFIRE,
    BI_IPOIS, BI_ISAFRAID, BI_ISBLIND, BI_ISCONFUSED, BI_ISCUT, BI_ISHEAVYSTUN, BI_ISIMAGE,
    BI_ISPOISONED, BI_ISSTUN, BI_ISWEAK, BI_KING, BI_LIGHT, BI_MAXSP, BI_RBLIND, BI_RCONF,
    BI_RDARK, BI_RDIS, BI_RKAOS, BI_RLITE, BI_RNTHR, BI_RNXUS, BI_RPOIS, BI_RSHRD, BI_RSND,
};
use crate::headers::list_mon_race_flags_h::{
    RF_MULTIPLY, RF_NEVER_MOVE, RF_PASS_WALL, RF_QUESTOR, RF_SEASONAL, RF_UNIQUE,
};
use crate::headers::list_mon_spells_h::*;
use crate::headers::list_mon_timed_h::MON_TMD_SLEEP;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_FLOOR, FEAT_GRANITE, FEAT_LAVA, FEAT_LESS, FEAT_MAGMA,
    FEAT_MAGMA_K, FEAT_MORE, FEAT_NONE, FEAT_OPEN, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE,
};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// `AUTO_VIEW_MAX`: size of the monster/object tracking list.
pub const AUTO_VIEW_MAX: i32 = 9000;

/// `BORG_MARK` (borg-cave.h grid info bit): observed.
const BORG_MARK: u16 = 0x01;
/// `BORG_GLOW`: probably perma-lit.
const BORG_GLOW: u16 = 0x02;
/// `BORG_DARK`: probably not perma-lit.
const BORG_DARK: u16 = 0x04;
/// `BORG_OKAY`: on the current panel.
const BORG_OKAY: u16 = 0x08;
/// `BORG_IGNORE_MAP`: ignore the map (stone to mud was cast here).
const BORG_IGNORE_MAP: u16 = 0x100;
/// `BORG_HOME` (borg-store.h): the store number of the home.
const BORG_HOME: u8 = 7;

/// A monster or object seen on the map panel (`borg_wank`).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BorgWank {
    pub x: u8,
    pub y: u8,
    /// Screen attribute
    pub t_a: u8,
    /// Screen character
    pub t_c: wchar_t,
    pub is_take: bool,
    pub is_kill: bool,
}

/// The panel detection arrays (`borg_detect_wall/trap/door/evil/obj`).
#[derive(Clone, Copy, Debug)]
pub enum Detect {
    Wall,
    Trap,
    Door,
    Evil,
    Obj,
}

/// The module's globals (borg-update.c).
///
/// The detection arrays have `old_panels.y + 1` rows of `old_panels.x + 1`
/// entries each (one more than the panels, as in C: "the code is sloppy
/// about current panel plus one"); empty = NULL.
pub struct UpdateState {
    /// `borg_wank_num`: entries of `wanks` in use
    pub wank_num: i32,
    /// `borg_wanks` (`AUTO_VIEW_MAX` entries; empty = NULL)
    pub wanks: Vec<BorgWank>,
    /// `borg_failure`: the last command failed (set by borg-messages.c)
    pub failure: bool,
    /// `borg_detect_wall`: panels where walls were detected
    pub detect_wall: Vec<Vec<bool>>,
    /// `borg_detect_trap`
    pub detect_trap: Vec<Vec<bool>>,
    /// `borg_detect_door`
    pub detect_door: Vec<Vec<bool>>,
    /// `borg_detect_evil`
    pub detect_evil: Vec<Vec<bool>>,
    /// `borg_detect_obj`
    pub detect_obj: Vec<Vec<bool>>,
    /// `old_panels`: the panel count the arrays were made for (-1 = none)
    pub old_panels: loc,
    /// `borg_do_update_view`: recalculate the view
    pub do_update_view: bool,
    /// `borg_do_update_lite`: recalculate the light
    pub do_update_lite: bool,
    /// `o_w_x`: the old panel
    pub o_w_x: i32,
    /// `o_w_y`
    pub o_w_y: i32,
    /// `old_c`: the old location
    pub old_c: loc,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            wank_num: 0,
            wanks: Vec::new(),
            failure: false,
            detect_wall: Vec::new(),
            detect_trap: Vec::new(),
            detect_door: Vec::new(),
            detect_evil: Vec::new(),
            detect_obj: Vec::new(),
            old_panels: loc { x: -1, y: -1 },
            do_update_view: false,
            do_update_lite: false,
            o_w_x: -1,
            o_w_y: -1,
            old_c: loc { x: -1, y: -1 },
        }
    }
}

/// An array index from a C `int`; a negative one panics (C would write
/// outside the array).
fn idx(i: i32) -> usize {
    usize::try_from(i).expect("negative index")
}

impl UpdateState {
    fn arr(&self, what: Detect) -> &Vec<Vec<bool>> {
        match what {
            Detect::Wall => &self.detect_wall,
            Detect::Trap => &self.detect_trap,
            Detect::Door => &self.detect_door,
            Detect::Evil => &self.detect_evil,
            Detect::Obj => &self.detect_obj,
        }
    }

    fn arr_mut(&mut self, what: Detect) -> &mut Vec<Vec<bool>> {
        match what {
            Detect::Wall => &mut self.detect_wall,
            Detect::Trap => &mut self.detect_trap,
            Detect::Door => &mut self.detect_door,
            Detect::Evil => &mut self.detect_evil,
            Detect::Obj => &mut self.detect_obj,
        }
    }

    /// `borg_detect_<what>[y][x]`. Panics when the arrays are not
    /// allocated or the panel is past them (C would read through NULL or
    /// out of bounds).
    pub fn detect(&self, what: Detect, at: loc) -> bool {
        let (y, x) = (at.y, at.x);
        let a = self.arr(what);
        assert!(!a.is_empty(), "borg_detect: arrays not allocated");
        a[idx(y)][idx(x)]
    }

    /// `borg_detect_<what>[y][x] = v` (panics as `detect`).
    fn set_detect(&mut self, what: Detect, at: loc, v: bool) {
        let (y, x) = (at.y, at.x);
        let a = self.arr_mut(what);
        assert!(!a.is_empty(), "borg_detect: arrays not allocated");
        a[idx(y)][idx(x)] = v;
    }

    /// Mark the four panels from (`q_y`, `q_x`) as detected.
    fn mark4(&mut self, what: Detect, q_at: loc, v: bool) {
        let (q_y, q_x) = (q_at.y, q_at.x);
        self.set_detect(what, loc { y: q_y, x: q_x }, v);
        self.set_detect(what, loc { y: q_y, x: q_x + 1 }, v);
        self.set_detect(what, loc { y: q_y + 1, x: q_x }, v);
        self.set_detect(what, loc { y: q_y + 1, x: q_x + 1 }, v);
    }
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `SCREEN_HGT` (ui-term.h), read from the term at each use.
fn screen_hgt(game: &crate::game_view::GameView) -> i32 {
    let t = game.term();
    (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height
}

/// `SCREEN_WID` (ui-term.h), read from the term at each use.
fn screen_wid(game: &crate::game_view::GameView) -> i32 {
    let t = game.term();
    (t.wid - t.col_map - 1) / t.tile_width
}

/// A `%s` argument as `format()` (z-form.c) prints it: at most 1023
/// bytes (it copies the argument into a 1024-byte buffer first).
fn pct_s(s: &[u8]) -> &[u8] {
    &s[..s.len().min(1023)]
}

/// `atoi(s)` (glibc: `(int) strtol(s, NULL, 10)`).
fn atoi(s: &[u8]) -> i32 {
    crate::borg_formulas::c_strtol(s).0 as i32
}

/// Handle DETECTION spells and "call lite" (`borg_handle_self`). Uses the
/// "old" player location and panel.
fn borg_handle_self(st: &mut BorgState, s: &[u8]) {
    // Extract panel.  The offsets are from the panel the Borg last saw:
    // a reaction queued before a level change can address panels outside
    // the detection arrays resized for the new cave, so drop the panel
    // marks of such stale reactions.
    let q_x = st.update.o_w_x / borg_panel_wid(&st.game);
    let q_y = st.update.o_w_y / borg_panel_hgt(&st.game);
    let range = format!("({},{} to {},{})", q_y, q_x, q_y + 1, q_x + 1);
    let ok = detect_panel_ok(&st.borg, loc { y: q_y, x: q_x });

    if st.update.failure {
        // Handle failure
        borg_note(&st.log, "# Something failed");
    } else if s.starts_with(b"lite") {
        // Handle "call lite"
        let note = format!(
            "# Called lite at ({},{})",
            st.update.old_c.y, st.update.old_c.x
        );
        borg_note(&st.log, &note);

        // If not holding a lite, then glow adjacent grids. The spells do
        // some goofy radius thing.
        if st.borg.tr(BI_LIGHT) == 0 {
            let mut y = st.borg.c.y - 1;
            while y <= st.borg.c.y + 1 {
                let mut x = st.borg.c.x - 1;
                while x <= st.borg.c.x + 1 {
                    let ag = st.cave.grid_mut(loc { x: x, y: y });

                    // Mark as perma-lit, not dark
                    ag.info |= BORG_GLOW;
                    ag.info &= !BORG_DARK;
                    x += 1;
                }
                y += 1;
            }
        }

        // Convert torch-lit grids to perma-lit grids
        for i in 0..usize::try_from(st.light.light_n).expect("light count") {
            let x = i32::from(st.light.light_x[i]);
            let y = i32::from(st.light.light_y[i]);
            let ag = st.cave.grid_mut(loc { x: x, y: y });

            // Mark as perma-lit, not dark
            ag.info |= BORG_GLOW;
            ag.info &= !BORG_DARK;
        }
    } else if ok && s.starts_with(b"wall") {
        // Handle "detect walls"
        borg_note(&st.log, &format!("# Detected walls {range}"));
        st.update.mark4(Detect::Wall, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"trap") {
        // Handle "detect traps"
        borg_note(&st.log, &format!("# Detected traps {range}"));
        st.update.mark4(Detect::Trap, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"door") {
        // Handle "detect doors"
        borg_note(&st.log, &format!("# Detected doors {range}"));
        st.update.mark4(Detect::Door, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"both") {
        // Handle "detect traps and doors"
        borg_note(&st.log, &format!("# Detected traps and doors {range}"));
        st.update.mark4(Detect::Trap, loc { y: q_y, x: q_x }, true);
        st.update.mark4(Detect::Door, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"TDE") {
        // Handle "detect traps and doors and evil"
        borg_note(&st.log, &format!("# Detected traps, doors & evil {range}"));
        st.update.mark4(Detect::Trap, loc { y: q_y, x: q_x }, true);
        st.update.mark4(Detect::Door, loc { y: q_y, x: q_x }, true);
        st.update.mark4(Detect::Evil, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"evil") {
        // Handle DETECT_EVIL
        borg_note(&st.log, &format!("# Detected evil {range}"));
        st.update.mark4(Detect::Evil, loc { y: q_y, x: q_x }, true);
    } else if ok && s.starts_with(b"obj") {
        // Handle "detect objects"
        borg_note(&st.log, &format!("# Detected objects {range}"));
        st.update.mark4(Detect::Obj, loc { y: q_y, x: q_x }, true);
    }
}

/// Whether the four panels from (`q_y`, `q_x`) lie inside the current
/// panel count, so a stale reaction cannot mark outside the arrays.
fn detect_panel_ok(borg: &crate::borg::Borg, q_at: loc) -> bool {
    let (q_y, q_x) = (q_at.y, q_at.x);
    q_x >= 0 && q_y >= 0 && q_x < borg.panels.x && q_y < borg.panels.y
}

/// Look at the screen and update the borg (`borg_update`).
///
/// Uses the "panel" info (`w_x`, `w_y`) cheated from the game. All the
/// "important" messages that occurred after the last action have been
/// queued in a usable form; they are used to update the knowledge about
/// the world, which may have changed in drastic ways. `borg_t` roughly
/// counts player turns and is not incremented until the Borg is about to
/// act, so nothing ever has a time-stamp of the current time.
pub fn borg_update(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) {
    let mut reset = false;
    let mut floor_grid = 0;
    let mut floor_glyphed = 0;

    // *** cheat the panel information ***
    let g = st.game.term();
    st.core.w_y = g.offset_y;
    st.core.w_x = g.offset_x;

    // get the current panel count
    let (width, height) = st.game.cave_size();
    st.borg.panels.x = 1;
    if width > borg_panel_wid(&st.game) {
        st.borg.panels.x = ((width - borg_panel_wid(&st.game)) * 2) / borg_panel_wid(&st.game) + 1;
    }
    st.borg.panels.y = 1;
    if height > borg_panel_hgt(&st.game) {
        st.borg.panels.y = ((height - borg_panel_hgt(&st.game)) * 2) / borg_panel_hgt(&st.game) + 1;
    }

    // if the old panel info is larger than the cave, reset it. This can
    // happen if the player changes levels while there are messages
    // waiting to be processed (stale panels left in range are dropped by
    // the queued-detection bounds checks)
    if st.update.o_w_x > width || st.update.o_w_y > height {
        st.update.o_w_y = 0;
        st.update.o_w_x = 0;
    }

    // allocate the detection arrays
    borg_alloc_detection(st);

    // *** Process objects/monsters ***
    expire_kills(st);
    expire_takes(st);

    // *** Handle messages ***
    let hit_dist = handle_messages(st, rng);

    // *** Handle new levels ***
    if i32::from(st.borg.status.old_depth) != st.borg.tr(BI_CDEPTH) {
        new_level(st);

        // Reset
        reset = true;

        // save once per level
        if st.core.cfg[BORG_AUTOSAVE as usize] != 0 {
            st.borg.status.save = true;
        }

        // Save new depth
        st.borg.status.old_depth = st.borg.tr(BI_CDEPTH) as i16;

        st.borg.times_twitch = 0;
        st.borg.escapes = 0;
    } else {
        // Handle old level
        old_level(st);
    }

    // *** Update the map ***

    // Track floors and items
    st.update.wank_num = 0;

    // Update the map
    borg_update_map(st);

    // Mark this grid as having been stepped on
    let step = &mut st.flow.track_step;
    step.x[idx(i32::from(step.num))] = st.borg.c.x;
    step.y[idx(i32::from(step.num))] = st.borg.c.y;
    step.num += 1;

    // Clean the steps every so often
    if step.num >= 75 {
        for i in 0..=75 {
            // Move each step down one position
            step.x[i] = step.x[i + 1];
            step.y[i] = step.y[i + 1];
        }
        // reset the count
        step.num = 75;
    }

    // Reset
    if reset {
        // Fake old panel
        st.update.o_w_x = st.core.w_x;
        st.update.o_w_y = st.core.w_y;

        // Fake old location
        st.update.old_c = st.borg.c;

        // Fake goal location
        st.borg.goal.aim(st.borg.c);
    }

    // Player moved
    if st.update.old_c.x != st.borg.c.x || st.update.old_c.y != st.borg.c.y {
        // Update view and lite
        st.update.do_update_view = true;
        st.update.do_update_lite = true;

        // Assume I can shoot here
        st.fight_attack.successful_target = 0;
    }

    // Update the view
    if st.update.do_update_view {
        borg_update_view(st);
        st.update.do_update_view = false;
        st.update.do_update_lite |= uses_unlight(&st.borg, &st.traits);
    }

    let unlight = uses_unlight(&st.borg, &st.traits).then(|| sight_radius(&st.borg, &st.traits));
    if st.update.do_update_lite || st.light.mapped_unlight != unlight {
        borg_update_light(st);
        st.light.mapped_unlight = unlight;
        st.update.do_update_lite = false;
    }

    // make sure features that have monsters on them that can't passwall
    // are marked FEAT_FLOOR
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[idx(i)];
        i += 1;

        // Skip dead monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Ignore monsters who can pass through walls
        if crate::knowledge::race_flag_has(kill.r_idx, RF_PASS_WALL) {
            continue;
        }

        // Make sure this grid keeps Floor grid
        st.cave.grid_mut(kill.pos).feat = FEAT_FLOOR as u8;
    }

    // Let me know if I am correctly positioned for special Morgoth
    // routines; sea of runes (the 24 grids around me hold glyphs)
    st.borg.morgoth_position = false;
    if st.borg.tr(BI_KING) == 0 && st.borg.near.morgoth {
        let c = st.borg.c;
        // Must be in a fairly central region
        if c.y >= 15 && c.y <= AUTO_MAX_Y - 15 && c.x >= 50 && c.x <= AUTO_MAX_X - 50 {
            // Scan neighbors
            for j in 0..24 {
                let (dx, dy) = borg_ddxy_ddd(j);
                if st.cave.grid(loc { x: c.x + dx, y: c.y + dy }).glyph {
                    floor_glyphed += 1;
                }
            }

            // Number of perfect grids
            if floor_glyphed == 24 {
                st.borg.morgoth_position = true;
            }
        }
    }

    // Check to see if I am in a correct anti-summon corridor (a tunnel
    // which limits the LOS of summoned monsters)
    for j in 0..24 {
        let (dx, dy) = borg_ddxy_ddd(j);
        let y = st.borg.c.y + dy;
        let x = st.borg.c.x + dx;

        // Stay in the bounds
        if !st.game.in_bounds(loc { x: x, y: y }) {
            floor_grid += 1;
            continue;
        }

        // Skip unknown grids (important to make sure next one in line is
        // not LOS floor)
        let feat = u32::from(st.cave.grid(loc { x: x, y: y }).feat);
        if j <= 7 && feat <= FEAT_MORE {
            floor_grid += 1;
        }
        if j >= 8 && feat <= FEAT_MORE && borg_los(&st.cave, &st.game, st.borg.c, loc { y: y, x: x }) {
            floor_grid += 1;
        }
    }

    // Number of perfect grids
    st.borg.status.anti_summon = floor_grid == 1;

    // Examine changing doors while shallow
    if st.borg.tr(BI_CLEVEL) <= 5 && st.borg.tr(BI_CDEPTH) != 0 && st.flow.track_closed.num != 0 {
        // Scan all known closed doors
        let mut i = 0;
        while i < i32::from(st.flow.track_closed.num) {
            let x = st.flow.track_closed.x[idx(i)];
            let y = st.flow.track_closed.y[idx(i)];
            i += 1;

            let feat = u32::from(st.cave.grid(loc { x: x, y: y }).feat);
            if feat == FEAT_OPEN || feat == FEAT_BROKEN {
                // This door was not opened by me
                borg_note(&st.log,
                    &format!("# Monster opened door at {y},{x}.  That's scary."),
                );
                st.borg.mon.scary = true;
            }
        }
    }

    // *** Track objects and monsters ***
    let y = |w: BorgWank| i32::from(w.y);
    let x = |w: BorgWank| i32::from(w.x);
    // Pass 1 -- stationary monsters
    track_wanks(st, true, |st, w| {
        observe_kill_move(st, loc { y: y(w), x: x(w) }, 0, w.t_a, w.t_c, false)
    });
    // Pass 2 -- stationary objects
    track_wanks(st, false, |st, w| {
        observe_take_move(st, loc { y: y(w), x: x(w) }, 0, w.t_a, w.t_c)
    });
    // Pass 3a -- moving monsters (distance 1)
    track_wanks(st, true, |st, w| {
        observe_kill_move(st, loc { y: y(w), x: x(w) }, 1, w.t_a, w.t_c, false)
    });
    // Pass 3b -- moving monsters (distance 2)
    track_wanks(st, true, |st, w| {
        observe_kill_move(st, loc { y: y(w), x: x(w) }, 2, w.t_a, w.t_c, false)
    });
    // Pass 3c -- moving monsters (distance 3)
    track_wanks(st, true, |st, w| {
        observe_kill_move(st, loc { y: y(w), x: x(w) }, 3, w.t_a, w.t_c, false)
    });
    // Pass 3d -- moving monsters (distance 7, allow changes)
    track_wanks(st, true, |st, w| {
        observe_kill_move(st, loc { y: y(w), x: x(w) }, 7, w.t_a, w.t_c, true)
    });
    // Pass 4 -- new objects
    track_wanks(st, false, |st, w| {
        observe_take_diff(st, loc { y: y(w), x: x(w) }, w.t_a, w.t_c, rng)
    });
    // Pass 5 -- new monsters (the screen attr/char are not used)
    track_wanks(st, true, |st, w| observe_kill_diff(st, loc { y: y(w), x: x(w) }, rng));

    // *** Handle messages ***
    handle_late_messages(st, hit_dist, rng);

    // *** Notice missing monsters ***
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[idx(i)];

        // Skip dead, seen, assigned monsters; blind or hallucinating
        if kill.r_idx != crate::borg_types::RaceIdx(0)
            && kill.when != st.borg.time.now
            && !kill.seen
            && st.borg.tr(BI_ISBLIND) == 0
            && st.borg.tr(BI_ISIMAGE) == 0
        {
            // Predict the monster
            borg_follow_kill(st, i, rng);
        }
        i += 1;
    }

    // Update the fear_grid_monsters[][] with the monsters' danger: a
    // 'regional' fear from the accumulated group of monsters (one Orc won't
    // be too dangerous, but 20 of them can be deadly); count up breeders
    spread_monster_fear(st);

    // *** Notice missing objects ***
    let mut i = 1;
    while i < i32::from(st.takes.nxt) {
        let take = st.takes.takes[idx(i)];

        // Skip dead and seen objects; blind or hallucinating
        if take.kidx != crate::borg_types::KindIdx(0)
            && borg_timer(&st.borg, take.when) > 2
            && st.borg.tr(BI_ISBLIND) == 0
            && st.borg.tr(BI_ISIMAGE) == 0
        {
            // Follow the object
            borg_follow_take(st, i);
        }
        i += 1;
    }

    // *** Various things ***

    // Forget goals while "impaired" in any way
    if st.borg.tr(BI_ISBLIND) != 0
        || st.borg.tr(BI_ISCONFUSED) != 0
        || st.borg.tr(BI_ISAFRAID) != 0
        || st.borg.tr(BI_ISIMAGE) != 0
    {
        st.borg.goal.forget();
    }

    // Forget goals while "bleeding" in any way
    if st.borg.tr(BI_ISWEAK) != 0
        || st.borg.tr(BI_ISPOISONED) != 0
        || st.borg.tr(BI_ISCUT) != 0
        || st.borg.tr(BI_ISSTUN) != 0
        || st.borg.tr(BI_ISHEAVYSTUN) != 0
    {
        st.borg.goal.forget();
    }

    // Save the hit points
    st.borg.oldchp = st.borg.tr(BI_CURHP) as i16;

    // Forget failure
    st.update.failure = false;

    // Forget the messages
    st.msgs.len = 0;
    st.msgs.num = 0;

    // *** Save old info ***

    // Save the old "location"
    st.update.old_c = st.borg.c;

    // Save the old "panel"
    st.update.o_w_x = st.core.w_x;
    st.update.o_w_y = st.core.w_y;

    // *** Defaults ***

    // Default "goal" location
    st.borg.goal.aim(st.borg.c);

    // The light on the Borg's own grid, as the stock Borg's spell fail rate
    // reads it from the map (#502)
    if cfg!(feature = "vanilla-angband") {
        st.borg.light_here = st.cave.grid(st.borg.c).info & BORG_LIGHT != 0;
    }
}

/// Scan the monsters: clear their flags and expire the ones not seen for
/// a long time (kept while hallucinating and afraid, so the Borg does not
/// get trapped by monsters it is afraid to attack).
fn expire_kills(st: &mut BorgState) {
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let k = idx(i);

        // Skip dead monsters
        if st.kills.kills[k].r_idx != crate::borg_types::RaceIdx(0) {
            // Clear flags
            st.kills.kills[k].seen = false;
            st.kills.kills[k].used = false;

            let kill = st.kills.kills[k];
            // Skip recently seen monsters (unless hallucinating and afraid)
            let recent = borg_timer(&st.borg, kill.when) < 2000
                && !(st.borg.tr(BI_ISIMAGE) != 0 && st.borg.tr(BI_ISAFRAID) != 0);
            if !recent {
                let mut note = b"# Expiring a monster '".to_vec();
                note.extend_from_slice(pct_s(borg_race_name(kill.r_idx).to_bytes()));
                note.extend_from_slice(
                    format!("' ({}) at ({},{})", kill.r_idx, kill.pos.y, kill.pos.x).as_bytes(),
                );
                borg_note_bytes(&st.log, &note);

                // Kill the monster
                borg_delete_kill(st, i);
            }
        }
        i += 1;
    }
}

/// Scan the objects: clear their flags, delete those under the Borg (now
/// or before) or all of them while hallucinating, and expire the ones not
/// seen for a long time.
fn expire_takes(st: &mut BorgState) {
    let mut i = 1;
    while i < i32::from(st.takes.nxt) {
        let k = idx(i);

        // Skip dead objects
        if st.takes.takes[k].kidx != crate::borg_types::KindIdx(0) {
            // Clear flags
            st.takes.takes[k].seen = false;

            let take = st.takes.takes[k];
            let (ty, tx) = (i32::from(take.y), i32::from(take.x));
            if (ty == st.borg.c.y && tx == st.borg.c.x)
                || (ty == st.update.old_c.y && tx == st.update.old_c.x)
                || st.borg.tr(BI_ISIMAGE) != 0
            {
                // delete them if they are under me or if I am
                // Hallucinating
                borg_delete_take(st, i);
            } else if borg_timer(&st.borg, take.when) >= 2000 {
                let kidx = take.kidx.ix();
                let mut note = b"# Expiring an object '".to_vec();
                note.extend_from_slice(pct_s(crate::knowledge::kind_name_or_empty(crate::borg_types::KindIdx(kidx as u16))));
                note.extend_from_slice(
                    format!("' ({}) at ({},{})", crate::knowledge::kind(crate::borg_types::KindIdx(kidx as u16)).kidx, ty, tx).as_bytes(),
                );
                borg_note_bytes(&st.log, &note);

                // Kill the object
                borg_delete_take(st, i);
            }
        }
        i += 1;
    }
}

/// Free the detection arrays (`borg_free_detection`). Nothing (not even
/// `old_panels`) changes when none is allocated.
pub fn borg_free_detection(st: &mut BorgState) {
    let u = &mut st.update;
    if u.detect_wall.is_empty()
        && u.detect_trap.is_empty()
        && u.detect_door.is_empty()
        && u.detect_evil.is_empty()
        && u.detect_obj.is_empty()
    {
        return;
    }

    u.detect_wall = Vec::new();
    u.detect_trap = Vec::new();
    u.detect_door = Vec::new();
    u.detect_evil = Vec::new();
    u.detect_obj = Vec::new();

    u.old_panels.x = -1;
    u.old_panels.y = -1;
}

/// (Re)allocate the detection arrays, cleared, when the number of panels
/// has changed (`borg_alloc_detection`). They are one larger than the
/// number of panels each way.
pub fn borg_alloc_detection(st: &mut BorgState) {
    let panels = st.borg.panels;
    let array_size_y = idx(panels.y + 1);
    let array_size_x = idx(panels.x + 1);

    // only reallocate the detection arrays if the number of panels has
    // changed
    if st.update.old_panels.x == panels.x && st.update.old_panels.y == panels.y {
        return;
    }

    borg_free_detection(st);

    let u = &mut st.update;
    let fresh = || vec![vec![false; array_size_x]; array_size_y];
    u.detect_wall = fresh();
    u.detect_trap = fresh();
    u.detect_door = fresh();
    u.detect_evil = fresh();
    u.detect_obj = fresh();

    u.old_panels = panels;
}

/// Allocate the tracking list and forget the map (`borg_init_update`).
pub fn borg_init_update(st: &mut BorgState) {
    borg_free_update(st);

    // Array of "wanks"
    st.update.wanks = vec![BorgWank::default(); idx(AUTO_VIEW_MAX)];

    // *** Reset the map ***
    borg_forget_map(st);
}

/// Free the tracking list (`borg_free_update`).
pub fn borg_free_update(st: &mut BorgState) {
    st.update.wanks = Vec::new();
}

// The parts of this module (Track O2, O14).
mod borg_update_map;
#[allow(unused_imports)]
pub use borg_update_map::*;
mod borg_update_fear;
#[allow(unused_imports)]
pub use borg_update_fear::*;
mod borg_update_messages;
#[allow(unused_imports)]
pub use borg_update_messages::*;
mod borg_update_level;
#[allow(unused_imports)]
pub use borg_update_level::*;
