//! Port of `borg-flow-kill.c`: flow (move) toward a kill (monster), and
//! the monster tracking list (`borg_kills`).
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
//! Integer semantics follow C: `int` arithmetic, stores into the narrow
//! fields of `borg_kill` truncate (`as`). C bugs kept are listed in
//! `docs/c-bugs.md` (section 18).

use std::ffi::CStr;

use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y, DUNGEON_HGT, DUNGEON_WID};
use crate::borg_cave_util::{
    borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid,
};
use crate::borg_cave_light::BORG_LIGHT;
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_danger::{borg_danger, borg_danger_one_kill};
use crate::borg_fight_attack::{borg_attack_aux_launch, borg_attack_aux_spell_bolt};
use crate::borg_io::borg_note_bytes;
use crate::borg_magic::{borg_primarily_caster, borg_spell_okay};
use crate::borg_projection::{borg_distance, borg_los, borg_projectable};
use crate::borg_update::Detect;
use crate::borg_util::{borg_sort, TextWhat};
use crate::cctype::c_toupper;
use crate::engine::{self, MonsterView};
use crate::borg_headers::borg_fight_attack_h::{BORG_ATTACK_MISSILE, BORG_ATTACK_NETHER};
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_VERBOSE};
use crate::borg_headers::borg_magic_h::{
    MAGIC_MISSILE, NETHER_BOLT, ORB_OF_DRAINING, SHATTER_STONE, TURN_STONE_TO_MUD,
};
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_APHASE, BI_CDEPTH, BI_CLASS, BI_CLEVEL, BI_CRSFEAR, BI_CURSP, BI_ESP,
    BI_FOOD, BI_INFRA, BI_ISAFRAID, BI_ISCONFUSED, BI_ISHUNGRY, BI_ISIMAGE, BI_ISWEAK, BI_LIGHT,
    BI_MAXCLEVEL, BI_SINV, BI_SPEED,
};
use crate::headers::list_mon_race_flags_h::{
    RF_ATTR_CLEAR, RF_ATTR_MULTI, RF_CHAR_CLEAR, RF_COLD_BLOOD, RF_EMPTY_MIND,
    RF_GROUP_AI, RF_INVISIBLE, RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_MOVE, RF_PASS_WALL,
    RF_UNIQUE, RF_WEIRD_MIND,
};
use crate::headers::list_mon_spells_h::{RSF_MAX, RSF_NONE};
use crate::headers::list_mon_timed_h::{MON_TMD_CONF, MON_TMD_FEAR, MON_TMD_STUN};
use crate::headers::list_terrain_h::{
    FEAT_FLOOR, FEAT_GRANITE, FEAT_MAGMA, FEAT_MORE, FEAT_NONE, FEAT_PERM, FEAT_QUARTZ_K,
};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::{self, effects::{Effect, OrderedPairs}};
use crate::track_r::shoot_scoot::Check as ShootScootCheck;
use crate::track_r::monster_pursuit::{Check, HallCheck, HallState, HallStep};
use crate::track_r::observations::{
    can_observe_new_monster, clear_regional_fear_after_new_monster, MonsterAppearance,
    MonsterMatchPass, ScreenGlyph,
};
use crate::track_r::monster_aim::{Check as AimCheck, Source as AimSource};
use crate::track_r::monster_dig::{
    Check as DigCheck, Direction, DistanceRank, Route,
    Source as DigSource,
};
use crate::{borg_flow, borg_flow_misc};

/// `GOAL_KILL`, `GOAL_DIGGING` (borg-flow.h)
const GOAL_KILL: i16 = 1;
const GOAL_DIGGING: i32 = 10;

/// `CLASS_*` (list-class.h order)
const CLASS_MAGE: i32 = 1;
const CLASS_NECROMANCER: i32 = 4;

/// `BORG_GLOW`, `BORG_OKAY` (borg-cave.h grid info bits)
const BORG_GLOW: u16 = 0x02;
const BORG_OKAY: u16 = 0x08;

/// `MON_TMD_SLEEP`
const MON_TMD_SLEEP: usize = 0;

/// `SHRT_MAX`
const SHRT_MAX: i16 = i16::MAX;

/// Number of tracked monster slots (`borg_kills` is allocated with 256).
pub const KILLS_MAX: usize = 256;

/// One tracked monster (`borg_kill`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorgKill {
    /// Race index
    pub r_idx: u16,
    /// Verified race
    pub known: bool,
    /// Probably awake
    pub awake: bool,
    /// Probably confused
    pub confused: bool,
    /// Probably afraid
    pub afraid: bool,
    /// Probably quivering
    pub quiver: bool,
    pub stunned: bool,
    /// Probably poisoned
    pub poisoned: bool,
    /// Assigned motion
    pub seen: bool,
    /// Assigned message
    pub used: bool,
    /// Location
    pub pos: loc,
    /// Old location
    pub ox: u8,
    pub oy: u8,
    /// Estimated speed
    pub speed: u8,
    /// Estimates moves
    pub moves: u8,
    /// qty of ranged attacks
    pub ranged_attack: u8,
    /// spell flag for monster spells
    pub spell: [u8; RSF_MAX as usize],
    /// Estimated hit-points
    pub power: i16,
    /// Percent wounded
    pub injury: i16,
    /// Estimated something
    pub other: i16,
    /// Monsters Level
    pub level: i16,
    /// Monster race spell flags preloaded
    pub spell_flags: [u32; 85],
    /// When last seen
    pub when: BorgTime,
    /// Game's index
    pub m_idx: i16,
}

impl BorgKill {
    /// An all-zero record (`memset(kill, 0, sizeof(borg_kill))`).
    pub const BLANK: BorgKill = BorgKill {
        r_idx: 0,
        known: false,
        awake: false,
        confused: false,
        afraid: false,
        quiver: false,
        stunned: false,
        poisoned: false,
        seen: false,
        used: false,
        pos: loc { x: 0, y: 0 },
        ox: 0,
        oy: 0,
        speed: 0,
        moves: 0,
        ranged_attack: 0,
        spell: [0; RSF_MAX as usize],
        power: 0,
        injury: 0,
        other: 0,
        level: 0,
        spell_flags: [0; 85],
        when: 0,
        m_idx: 0,
    };
}

impl Default for BorgKill {
    fn default() -> Self {
        Self::BLANK
    }
}

/// borg-flow-kill.c globals.
#[derive(Clone)]
pub struct KillState {
    /// `borg_kills`: the monster list (256 entries, empty = NULL). Only
    /// `borg_init_flow_kill` / `borg_free_flow_kill` (re)allocate it.
    pub kills: Vec<BorgKill>,
    /// `borg_kills_cnt`
    pub cnt: i16,
    /// `borg_kills_nxt`
    pub nxt: i16,
    /// `borg_race_count`: racial appearances per level (`r_max` entries)
    pub race_count: Vec<i16>,
    /// `borg_race_death`: racial kills (`r_max` entries)
    pub race_death: Vec<i16>,
    /// `borg_unique_text` / `borg_unique_what` (sorted; `borg_unique_size`
    /// is the length). Each name is the C string without its NUL.
    pub unique_text: Vec<Vec<u8>>,
    pub unique_what: Vec<u32>,
    /// `borg_normal_text` / `borg_normal_what` (sorted, plurals included)
    pub normal_text: Vec<Vec<u8>>,
    pub normal_what: Vec<u32>,
    /// `borg_nasties_num`: current size of the list
    pub nasties_num: u8,
    /// `borg_nasties_count`
    pub nasties_count: [u8; 7],
    /// `borg_nasties`: order of nastiness (hounds < demons < wyrms)
    pub nasties: [u8; 7],
    /// `borg_nasties_limit`
    pub nasties_limit: [u8; 7],
}

impl Default for KillState {
    fn default() -> Self {
        KillState {
            kills: Vec::new(),
            cnt: 0,
            nxt: 0,
            race_count: Vec::new(),
            race_death: Vec::new(),
            unique_text: Vec::new(),
            unique_what: Vec::new(),
            normal_text: Vec::new(),
            normal_what: Vec::new(),
            nasties_num: 7,
            nasties_count: [0; 7],
            nasties: *b"ZAVULWD",
            nasties_limit: [20, 20, 10, 10, 10, 10, 10],
        }
    }
}

// ---------------------------------------------------------------------------
// Small helpers

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> i32 {
    st.borg.time.now.wrapping_sub(t)
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf_has(r_idx: impl Into<u32>, flag: u32) -> bool {
    engine::race_flag_has(r_idx.into() as usize, flag)
}

/// `rsf_has(r_info[r_idx].spell_flags, flag)`
fn rsf_has(r_idx: impl Into<u32>, flag: u32) -> bool {
    let r = engine::race(r_idx.into() as usize);
    engine::flag_has(&r.spell_flags, flag as i32)
}

/// `borg_note(...)` from byte pieces (race names are raw bytes).
fn note(st: &mut BorgState, parts: &[&[u8]]) {
    let msg: Vec<u8> = parts.concat();
    borg_note_bytes(st, &msg);
}

/// `prefix(s, t)` (z-util.c)
fn prefix(s: &[u8], t: &[u8]) -> bool {
    s.starts_with(t)
}

/// `suffix(s, t)` (z-util.c)
fn suffix(s: &[u8], t: &[u8]) -> bool {
    s.ends_with(t)
}

/// `prefix_i(s, t)` (z-util.c): `t` is a prefix of `s`, ignoring case.
fn prefix_i(s: &[u8], t: &[u8]) -> bool {
    for (k, &tc) in t.iter().enumerate() {
        let sc = s.get(k).copied().unwrap_or(0);
        if c_toupper(tc) != c_toupper(sc) {
            return false;
        }
    }
    true
}

/// `my_strnicmp(a, b, n) == 0` (z-util.c)
fn strnieq(a: &[u8], b: &[u8], n: usize) -> bool {
    for k in 0..n {
        let z1 = c_toupper(a.get(k).copied().unwrap_or(0));
        let z2 = c_toupper(b.get(k).copied().unwrap_or(0));
        if z1 != z2 {
            return false;
        }
        if z1 == 0 {
            return true;
        }
    }
    true
}

/// `my_stristr(string, pattern) != NULL` (z-util.c), for a non-empty
/// pattern.
fn stristr(string: &[u8], pattern: &[u8]) -> bool {
    let up = |c: u8| c_toupper(c);
    (0..string.len()).any(|start| {
        string.len() - start >= pattern.len()
            && string[start..start + pattern.len()]
                .iter()
                .zip(pattern)
                .all(|(&a, &b)| up(a) == up(b))
    })
}

/// The Morgoth panel offset for one axis (`j` in the update functions).
fn morgoth_panel(pos: i32, panel: i32, dungeon: i32, screen: i32) -> i32 {
    let mut j = ((pos - panel / 2) / panel) * panel;
    if j < 0 {
        j = 0;
    }
    if j > dungeon - screen {
        j = dungeon - screen;
    }
    j
}

/// `SCREEN_HGT`, `SCREEN_WID` (ui-term.h)
fn screen_hgt_wid() -> (i32, i32) {
    let t = engine::term_geometry();
    (
        (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height,
        (t.wid - t.col_map - 1) / t.tile_width,
    )
}

/// The race name to show (`borg_race_name`): adds safeguards against
/// player ghosts or dead monsters.
pub fn borg_race_name(r_idx: i32) -> &'static CStr {
    // Paranoia
    if r_idx == 0 {
        return c"dead monster";
    }

    // "player ghosts"
    if r_idx >= i32::from(engine::z_info().r_max) - 1 {
        return c"player ghost";
    }

    engine::race_name_cstr(r_idx as usize)
}

/// `borg_race_name(r_idx)` as bytes.
fn race_name(r_idx: impl Into<i32>) -> &'static [u8] {
    borg_race_name(r_idx.into()).to_bytes()
}

// ---------------------------------------------------------------------------
// Updating monster records

/// The parts shared by `borg_update_kill_new` and `borg_update_kill_old`
/// after the hit points.
fn set_timed_flags(kill: &mut BorgKill, m: &MonsterView) {
    // Is it sleeping
    kill.awake = m.m_timed[MON_TMD_SLEEP] == 0;

    // Is it afraid
    kill.afraid = m.m_timed[MON_TMD_FEAR as usize] != 0;

    // Is it confused
    kill.confused = m.m_timed[MON_TMD_CONF as usize] != 0;

    // Is it stunned
    kill.stunned = m.m_timed[MON_TMD_STUN as usize] != 0;
}

/// Observe the same haste and slow adjustments the engine uses for energy.
fn observed_speed(m: &MonsterView) -> u8 {
    use crate::headers::list_mon_timed_h::{MON_TMD_FAST, MON_TMD_SLOW};
    if !crate::track_r::PATCHED_V19 {
        return m.mspeed;
    }
    let mut speed = i32::from(m.mspeed);
    if m.m_timed[MON_TMD_FAST as usize] != 0 {
        speed += 10;
    }
    if m.m_timed[MON_TMD_SLOW as usize] != 0 {
        speed -= 2 * engine::monster_slow_level(m);
    }
    speed.clamp(0, i32::from(u8::MAX)) as u8
}

/// Estimate health using the same ten segments as the game's health bar.
fn set_health(kill: &mut BorgKill, m: &MonsterView) {
    let pct = if m.maxhp == 0 {
        100
    } else {
        let pct = 100 * i32::from(m.hp) / i32::from(m.maxhp.max(1));
        if cfg!(feature = "vanilla-angband") {
            pct
        } else {
            (pct.clamp(0, 90) / 10 + 1) * 10
        }
    };

    // Compute estimated HP based on number of * in monster health bar
    kill.power = (i32::from(m.maxhp) * pct / 100) as i16;
    kill.injury = (100 - pct) as i16;
}

/// Preload the spells from the race into this individual monster.
fn load_spells(kill: &mut BorgKill) {
    let r = engine::race(usize::from(kill.r_idx));
    kill.spell_flags[0] = u32::from(r.spell_flags[0]);
    kill.spell_flags[1] = u32::from(r.spell_flags[1]);
    kill.spell_flags[2] = u32::from(r.spell_flags[2]);

    // Extract the spells
    let mut num = 0usize;
    for k in (RSF_NONE + 1)..RSF_MAX {
        if engine::flag_has(&r.spell_flags, k as i32) {
            kill.spell[num] = k as u8;
            num += 1;
        }
    }

    // Store the number of ranged attacks
    kill.ranged_attack = num as u8;
}

/// Remember Morgoth's panel, and force the monster's grid to floor (or to
/// granite for wall passers). The tail of both update functions.
fn update_kill_tail(st: &mut BorgState, i: usize) {
    let kill = st.kills.kills[i];

    // We want to remember Morgy's panel
    if u32::from(kill.r_idx) == st.borg.id.morgoth {
        let (screen_hgt, screen_wid) = screen_hgt_wid();
        st.borg.mon.morgoth_panel.y =
            morgoth_panel(kill.pos.y, borg_panel_hgt(), DUNGEON_HGT, screen_hgt);
        st.borg.mon.morgoth_panel.x =
            morgoth_panel(kill.pos.x, borg_panel_wid(), DUNGEON_WID, screen_wid);
    }

    // Force the monster to be sitting on a floor
    // grid unless that monster can pass through walls
    let pass_wall = rf_has(kill.r_idx, RF_PASS_WALL);
    let g = st.cave.grid_mut(kill.pos.x, kill.pos.y);
    if !pass_wall {
        g.feat = FEAT_FLOOR as u8;
    }

    // Force the ghostly monster to be in a wall
    // grid until the grid is proven to be something else
    if u32::from(g.feat) != FEAT_FLOOR && pass_wall {
        g.feat = FEAT_GRANITE as u8;
    }
}

/// The game monster on the kill's grid (`square_monster(cave, kill->pos)`).
/// C dereferences it without a check, so a missing monster is fatal.
fn monster_at(pos: loc) -> MonsterView {
    engine::square_monster(pos.x, pos.y).expect("no monster under a tracked kill (C NULL dereference)")
}

/// Update a "new" monster (`borg_update_kill_new`)
fn borg_update_kill_new(st: &mut BorgState, i: usize) {
    let mut kill = st.kills.kills[i];

    let m = engine::cave_monster(i32::from(kill.m_idx));
    let r_idx = usize::from(kill.r_idx);

    // Extract the monster speed
    kill.speed = observed_speed(&m);

    // Extract max hitpoints (a cheat, see the C comment: the Borg reads
    // the real hit points instead of the health bar)
    set_health(&mut kill, &m);

    // Extract the Level
    kill.level = engine::race(r_idx).level as i16;

    // Some monsters never move
    if rf_has(kill.r_idx, RF_NEVER_MOVE) {
        kill.awake = true;
    }

    // Cheat in the game's index of the monster. Used in tracking monsters
    kill.m_idx = monster_at(kill.pos).midx as i16;

    set_timed_flags(&mut kill, &m);

    load_spells(&mut kill);

    st.kills.kills[i] = kill;
    update_kill_tail(st, i);
}

/// Update a "old" monster (`borg_update_kill_old`)
///
/// We round the player speed down, and the monster speed up,
/// and we assume maximum racial speed for each monster.
fn borg_update_kill_old(st: &mut BorgState, i: usize) {
    let mut kill = st.kills.kills[i];

    let m = monster_at(kill.pos);

    // Extract actual Hitpoints, this is a cheat.
    set_health(&mut kill, &m);

    set_timed_flags(&mut kill, &m);

    // Cheat in the game's index of the monster. Used in tracking monsters
    kill.m_idx = monster_at(kill.pos).midx as i16;

    // Extract the monster speed
    kill.speed = observed_speed(&m);

    // Player energy per game turn
    let mut e = i32::from(engine::extract_energy(st.borg.tr(BI_SPEED) as usize));

    // Game turns per player move
    let t = (100 + (e - 1)) / e;

    // Monster energy per game turn
    e = i32::from(engine::extract_energy(usize::from(kill.speed)));

    // Monster moves (times ten)
    kill.moves = (t * e / 10) as u8;

    load_spells(&mut kill);

    st.kills.kills[i] = kill;

    // Special check on uniques, sometimes the death
    // is not caught so he thinks they are still running
    // around (patch 0122: index the death by the race,
    // not by the kill record)
    let r = engine::race(usize::from(kill.r_idx));
    if rf_has(kill.r_idx, RF_UNIQUE) && r.max_num == 0 {
        st.kills.race_death[kill.r_idx as usize] = 1;
    }

    update_kill_tail(st, i);
}

/// Delete an old "kill" record (`borg_delete_kill`)
pub fn borg_delete_kill(st: &mut BorgState, i: i32) {
    let i = i as usize;
    let kill = st.kills.kills[i];

    // Paranoia -- Already wiped
    if kill.r_idx == 0 {
        return;
    }

    // Note
    note(
        st,
        &[
            b"# Forgetting a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
        ],
    );

    // Clear goals if I am flowing to this monster.
    let (fy, fx) = st.flow.first();
    if st.borg.goal.type_0 == GOAL_KILL && fy == kill.pos.y && fx == kill.pos.x {
        st.borg.goal.type_0 = 0;
    }

    // Update the grids
    st.cave.grid_mut(kill.pos.x, kill.pos.y).kill = 0;

    // save a time stamp of when the last multiplier was killed
    if rf_has(kill.r_idx, RF_MULTIPLY) {
        st.borg.time.last_kill_mult = st.borg.time.now;
    }

    // Kill the monster
    st.kills.kills[i] = BorgKill::BLANK;

    // One less monster
    st.kills.cnt = st.kills.cnt.wrapping_sub(1);

    // Recalculate danger
    st.danger.wipe = true;
}

/// Force sleep onto a "kill" record (`borg_sleep_kill`)
pub fn borg_sleep_kill(st: &mut BorgState, i: i32) {
    let i = i as usize;
    let kill = st.kills.kills[i];

    // Paranoia -- Already wiped
    if kill.r_idx == 0 {
        return;
    }

    // Note
    note(
        st,
        &[
            b"# Noting sleep on a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
        ],
    );

    // note sleep
    st.kills.kills[i].awake = false;

    // Wipe flow goals
    st.borg.goal.type_0 = 0;

    // Recalculate danger
    st.danger.wipe = true;
}

/// Determine if a monster should be "viewable" (`borg_follow_kill_aux`)
fn borg_follow_kill_aux(st: &BorgState, i: usize, y: i32, x: i32) -> bool {
    follow_visibility_with(
        st, i, loc { x, y },
        engine::distance,
        || i32::from(engine::z_info().max_sight),
        |pos| st.cave.grid(pos.x, pos.y).info,
        |race, flag| rf_has(race, flag),
    )
}

fn follow_visibility_with(
    st: &BorgState,
    i: usize,
    target: loc,
    distance: impl FnOnce(loc, loc) -> i32,
    sight_limit: impl FnOnce() -> i32,
    grid_info: impl FnOnce(loc) -> u16,
    race_flag: impl FnMut(u16, u32) -> bool,
) -> bool {
    use crate::track_r::monster_pursuit::follow::{self, Grid, RaceFlag};

    let race = st.kills.kills[i].r_idx;
    let mut race_flag = race_flag;
    follow::visible(
        distance(st.borg.c, target), sight_limit(),
        || {
            let info = grid_info(target);
            Grid {
                on_panel: info & BORG_OKAY != 0,
                in_view: info & BORG_VIEW != 0,
                lit: info & (BORG_LIGHT | BORG_GLOW) != 0,
            }
        },
        || st.borg.tr(BI_SINV) != 0 || st.borg.see_inv != 0,
        || st.borg.tr(BI_INFRA),
        || st.borg.tr(BI_ESP) != 0,
        |flag| race_flag(race, match flag {
            RaceFlag::Invisible => RF_INVISIBLE,
            RaceFlag::ColdBlooded => RF_COLD_BLOOD,
            RaceFlag::EmptyMind => RF_EMPTY_MIND,
            RaceFlag::WeirdMind => RF_WEIRD_MIND,
        }),
    )
}

/// Clear the goal after a tracked monster moved: kill goals aimed at its
/// new grid (without ESP).
fn clear_goal_after_move(st: &mut BorgState, pos: loc) {
    let (fy, fx) = st.flow.first();
    if st.borg.tr(BI_ESP) == 0
        && st.borg.goal.type_0 == GOAL_KILL
        && (fy == pos.y && fx == pos.x)
    {
        st.borg.goal.type_0 = 0;
    }
}

#[cfg(feature = "test-monster-follow")]
std::thread_local! {
    static FOLLOW_SCAN: std::cell::Cell<Option<(loc, loc)>> = const { std::cell::Cell::new(None) };
}

fn follow_destination(st: &BorgState, i: usize, old: loc) -> loc {
    use crate::track_r::monster_pursuit::follow::{self, CandidateGrid};

    let offsets = (0..8).map(|j| (i32::from(engine::ddx_ddd(j)), i32::from(engine::ddy_ddd(j))));
    let (x, y) = follow::destination(
        (old.x, old.y),
        offsets,
        |(x, y)| {
            if !engine::square_in_bounds_fully(x, y) {
                return None;
            }
            let grid = st.cave.grid(x, y);
            Some(CandidateGrid { floor: borg_cave_floor_grid(grid), occupant: grid.kill })
        },
        |(x, y)| borg_follow_kill_aux(st, i, y, x),
    );
    let destination = loc { x, y };
    #[cfg(feature = "test-monster-follow")]
    FOLLOW_SCAN.set(Some((old, destination)));
    destination
}

/// Attempt to "follow" a missing monster (`borg_follow_kill`)
///
/// This routine is not called when the player is blind or hallucinating.
///
/// Currently this function is a total hack, but handles the case of only
/// one possible location (taking it), two adjacent possible locations
/// (taking the diagonal one), and three adjacent locations with the
/// central one being a diagonal (taking the diagonal one).
///
/// C bug 24: every path that gets past the checks deletes the monster
/// (the "did not really move" test compares the unchanged position), so
/// the tail that moves it is dead code. Kept.
pub fn borg_follow_kill(st: &mut BorgState, i: i32) {
    use crate::track_r::monster_pursuit::follow::{self, Decision};

    let iu = i as usize;
    let kill = st.kills.kills[iu];
    let ox = kill.pos.x;
    let oy = kill.pos.y;
    let underfoot = ox == st.borg.c.x && oy == st.borg.c.y;

    match follow::before_note(kill.r_idx != 0, underfoot, crate::track_r::PATCHED_V19,
        || borg_follow_kill_aux(st, iu, oy, ox))
    {
        Decision::Keep => return,
        Decision::Delete => {
            borg_delete_kill(st, i);
            return;
        }
        Decision::Continue => {}
    }

    // Note
    note(
        st,
        &[
            b"# There was a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", oy, ox).as_bytes(),
        ],
    );

    match follow::after_note(
        || borg_cave_floor_bold(st, oy, ox),
        engine::randint0,
        || rf_has(kill.r_idx, RF_NEVER_MOVE),
        kill.awake,
        ox == st.borg.c.x && oy == st.borg.c.y,
    ) {
        Decision::Keep => return,
        Decision::Delete => {
            borg_delete_kill(st, i);
            return;
        }
        Decision::Continue => {}
    }

    let pos = follow_destination(st, iu, kill.pos);
    let grid = st.cave.grid(pos.x, pos.y);
    let destination = follow::CandidateGrid { floor: borg_cave_floor_grid(grid), occupant: grid.kill };
    if !follow::can_relocate(destination, i, (ox, oy), (kill.pos.x, kill.pos.y)) {
        borg_delete_kill(st, i);
        return;
    }

    // Update the grids
    st.cave.grid_mut(kill.pos.x, kill.pos.y).kill = 0;

    let k = &mut st.kills.kills[iu];

    // Save the old Location
    k.ox = ox as u8;
    k.oy = oy as u8;

    // Save the Location
    k.pos = pos;

    // Update the grids
    st.cave.grid_mut(pos.x, pos.y).kill = i as u8;

    // Note
    note(
        st,
        &[
            b"# Following a monster '",
            race_name(kill.r_idx),
            format!("' to ({},{}) from ({},{})", pos.y, pos.x, oy, ox).as_bytes(),
        ],
    );

    // Recalculate danger
    st.danger.wipe = true;

    // Clear goals
    clear_goal_after_move(st, pos);
}

/// Obtain a new "kill" index (`borg_new_kill`); -1 when the game has no
/// monster at the grid.
fn borg_new_kill(st: &mut BorgState, r_idx: u32, y: i32, x: i32) -> i32 {
    let mut n: i32 = -1;

    // Look for a "dead" monster
    let mut i = 1;
    while n < 0 && i < i32::from(st.kills.nxt) {
        // Skip real entries
        if st.kills.kills[i as usize].r_idx == 0 {
            n = i;
        }
        i += 1;
    }

    // Allocate a new monster
    if n < 0 && st.kills.nxt < 255 {
        // Acquire the entry, advance
        n = i32::from(st.kills.nxt);
        st.kills.nxt += 1;
    }

    // Steal an old monster
    if n < 0 {
        // Note
        note(st, &[b"# Too many monsters"]);

        // The tracking scans visit active slots 1..nxt.
        n = engine::randint0((st.kills.nxt - 1) as u32) + 1;

        // Kill it
        borg_delete_kill(st, n);
    }

    // it might be that it can't be found
    let Some(m) = engine::square_monster(x, y) else {
        return -1;
    };

    // Count the monsters
    st.kills.cnt = st.kills.cnt.wrapping_add(1);

    let nu = n as usize;
    #[cfg(feature = "vanilla-angband")]
    let previous_race = st.kills.kills[nu].r_idx;

    {
        let kill = &mut st.kills.kills[nu];

        // Save the race
        kill.r_idx = r_idx as u16;

        // Location
        kill.pos.x = x;
        kill.ox = x as u8;
        kill.pos.y = y;
        kill.oy = y as u8;

        // Games Index of the monster
        kill.m_idx = m.midx as i16;
    }

    // Update the grids
    st.cave.grid_mut(x, y).kill = n as u8;

    // Timestamp
    st.kills.kills[nu].when = st.borg.time.now;

    // Mark the Morgoth time stamp if needed
    if u32::from(st.kills.kills[nu].r_idx) == st.borg.id.morgoth {
        st.borg.time.morgoth = st.borg.time.now;
    }

    // Update the monster
    borg_update_kill_new(st, nu);

    // Update the monster
    borg_update_kill_old(st, nu);

    let kill = st.kills.kills[nu];

    // Note
    note(
        st,
        &[
            b"# Creating a monster '",
            race_name(kill.r_idx),
            format!(
                "' at ({},{}), HP: {}, Index: {}",
                kill.pos.y, kill.pos.x, kill.power, kill.r_idx
            )
            .as_bytes(),
        ],
    );

    // Recalculate danger
    st.danger.wipe = true;

    // Remove Regional Fear which may have been induced from a non-LOS
    // monster. We assume this newly created monster is the one which
    // induced our Regional Fear.
    if clear_regional_fear_after_new_monster(borg_timer(st, st.borg.need_see_invis)) {
        let y0 = st.borg.c.y / 11;
        let x0 = st.borg.c.x / 11;

        // Nearby regions
        let y1 = if y0 > 0 { y0 - 1 } else { 0 };
        let x1 = if x0 > 0 { x0 - 1 } else { 0 };
        let y2 = if y0 < 5 { y0 + 1 } else { 5 };
        let x2 = if x0 < 17 { x0 + 1 } else { 17 };

        // Remove "fear", spread around
        for (ry, rx) in [
            (y0, x0),
            (y0, x1),
            (y0, x2),
            (y1, x0),
            (y2, x0),
            (y1, x1),
            (y1, x2),
            (y2, x1),
            (y2, x2),
        ] {
            st.danger.fear_region[ry as usize][rx as usize] = 0;
        }
        note(
            st,
            &[
                format!("# Removing Regional Fear ({},{}) because of a LOS ", y, x).as_bytes(),
                race_name(kill.r_idx),
            ],
        );
    }

    // Wipe goals only if I have some light source
    if st.borg.tr(BI_LIGHT) != 0 && borg_los(st, kill.pos.y, kill.pos.x, st.borg.c.y, st.borg.c.x)
    {
        st.borg.goal.type_0 = 0;
    }

    #[cfg(feature = "vanilla-angband")]
    {
        // Upstream uses the race from the slot before assigning the new race.
        st.cave.grid_mut(x, y).feat = if rf_has(previous_race, RF_PASS_WALL) {
            FEAT_GRANITE as u8
        } else {
            FEAT_FLOOR as u8
        };
    }

    // Count up out list of Nasties
    let d_char = engine::race(usize::from(kill.r_idx)).d_char;
    for k in 0..usize::from(st.kills.nasties_num) {
        // Count them up
        if d_char == i32::from(st.kills.nasties[k]) {
            st.kills.nasties_count[k] = st.kills.nasties_count[k].wrapping_add(1);
        }
    }

    // Return the monster
    n
}

/// Attempt to guess what type of monster is at the given location
/// (`borg_guess_race`). This is a cheat: it reads the game's monster.
fn borg_guess_race(y: i32, x: i32) -> u32 {
    match engine::square_monster(x, y) {
        // Actual monsters
        Some(m) => m.ridx.expect("a live monster has a race"),
        None => 0,
    }
}

/// Attempt to notice a changing "kill" (`observe_kill_diff`)
pub fn observe_kill_diff(st: &mut BorgState, y: i32, x: i32) -> bool {
    // Guess the race
    let r_idx = borg_guess_race(y, x);

    if !can_observe_new_monster(r_idx, || st.borg.tr(BI_ISIMAGE) != 0) {
        return false;
    }

    // Create a new monster (never -1 here: the game has a monster there)
    let i = borg_new_kill(st, r_idx, y, x);

    // Get the object (C indexes with -1 unchecked)
    let now = st.borg.time.now;
    let morgoth = st.borg.id.morgoth;
    let kill = &mut st.kills.kills[usize::try_from(i).expect("C indexes borg_kills[-1]")];

    // Timestamp
    kill.when = now;

    // Mark the Morgoth time stamp if needed
    if u32::from(kill.r_idx) == morgoth {
        st.borg.time.morgoth = now;
    }

    // Done
    true
}

/// Attempt to "track" a "kill" at the given location
/// (`observe_kill_move`). Assume that the monster moved at most 'd'
/// grids. If "flag" is true, allow monster "conversion".
pub(crate) fn observe_kill_move(
    st: &mut BorgState,
    y: i32,
    x: i32,
    mut pass: MonsterMatchPass,
    glyph: ScreenGlyph,
) -> bool {
    let mut flicker = false;

    // Look at the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let iu = i as usize;
        let kill = st.kills.kills[iu];

        // Skip dead monsters
        if kill.r_idx == 0 {
            continue;
        }

        // Skip assigned monsters
        if kill.seen {
            continue;
        }

        // Old location
        let ox = kill.pos.x;
        let oy = kill.pos.y;

        // Calculate distance
        let z = borg_distance(oy, ox, y, x);

        // Access the monster race
        let r = engine::race(usize::from(kill.r_idx));

        if !pass.within_radius(z, rf_has(kill.r_idx, RF_UNIQUE)) {
            continue;
        }

        // Verify that we are looking at the right one
        if i32::from(kill.m_idx) != monster_at(loc { x, y }).midx {
            continue;
        }

        if !pass.motion_matches(z, kill.moves) {
            continue;
        }

        let appearance = pass.appearance(
            glyph,
            ScreenGlyph { attr: r.d_attr, ch: r.d_char },
            kill.known,
            || st.borg.tr(BI_ISIMAGE) != 0,
            || rf_has(kill.r_idx, RF_ATTR_MULTI),
            || rf_has(kill.r_idx, RF_ATTR_CLEAR),
        );
        if appearance == MonsterAppearance::Reject {
            continue;
        }
        if appearance == MonsterAppearance::Reidentify {
            // Find a multi-hued monster
            let r_idx = borg_guess_race(y, x);

            // Handle failure
            if r_idx == 0 {
                continue;
            }

            // Note
            note(
                st,
                &[
                    b"# Flickering monster '",
                    engine::race_name(r_idx as usize),
                    format!("' at ({},{})", y, x).as_bytes(),
                ],
            );

            // Note
            note(
                st,
                &[
                    b"# Converting a monster '",
                    race_name(kill.r_idx),
                    format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
                ],
            );

            // Change the race
            st.kills.kills[iu].r_idx = r_idx as u16;

            // Monster flickers
            flicker = true;

            // Recalculate danger
            st.danger.wipe = true;

            // Clear monster flow goals
            st.borg.goal.type_0 = 0;
        }

        // Actual movement
        if z != 0 {
            // Update the grids
            st.cave.grid_mut(kill.pos.x, kill.pos.y).kill = 0;

            let k = &mut st.kills.kills[iu];

            // Save the old Location
            k.ox = k.pos.x as u8;
            k.oy = k.pos.y as u8;

            // Save the Location
            k.pos.x = x;
            k.pos.y = y;
            let r_now = k.r_idx;

            // Update the grids
            st.cave.grid_mut(x, y).kill = i as u8;

            // Note
            note(
                st,
                &[
                    b"# Tracking a monster '",
                    race_name(r_now),
                    format!("' at ({},{}) from ({},{})", y, x, oy, ox).as_bytes(),
                ],
            );

            // Recalculate danger
            st.danger.wipe = true;

            // Clear goals
            clear_goal_after_move(st, loc { x, y });
        }

        // Note when last seen
        st.kills.kills[iu].when = st.borg.time.now;

        // Mark the Morgoth time stamp if needed
        if u32::from(st.kills.kills[iu].r_idx) == st.borg.id.morgoth {
            st.borg.time.morgoth = st.borg.time.now;
        }

        // Monster flickered
        if flicker {
            // Update the monster
            borg_update_kill_new(st, iu);
        }

        // Update the monster
        borg_update_kill_old(st, iu);

        // Mark as seen
        st.kills.kills[iu].seen = true;

        // Done
        return true;
    }

    // Oops
    false
}

/// Binary search for the last entry `<= who` (C's search loop): returns
/// `m` (0 for an empty table, as in C).
fn search_last_le(text: &[Vec<u8>], who: &[u8]) -> usize {
    let mut m: i32 = 0;
    let mut n: i32 = text.len() as i32;
    while m < n - 1 {
        // Pick a "middle" entry
        let i = (m + n) / 2;

        // Search to the right (or here); strcmp is a byte comparison
        if text[i as usize].as_slice() <= who {
            m = i;
        }
        // Search to the left
        else {
            n = i;
        }
    }
    m as usize
}

/// Attempt to convert a monster name into a race index
/// (`borg_guess_race_name`).
///
/// First we check for all possible "unique" monsters, including ones we
/// have killed, and even if the monster name is "prefixed" (as in "The
/// Tarrasque" and "The Lernean Hydra"). Otherwise, if the monster is NOT
/// named "The xxx", we assume it must be a "player ghost". Then we search
/// the "normal" names (the search finds the last matching entry, and we
/// scan backwards over the matches). Finally, we assume a "player ghost".
fn borg_guess_race_name(st: &mut BorgState, who: &[u8]) -> u32 {
    let ghost = u32::from(engine::z_info().r_max) - 1;
    let cdepth = st.borg.tr(BI_CDEPTH);
    let score = |i: u32| 1000 - (engine::race(i as usize).level - cdepth).abs();
    let lookup_group = |subject: &[u8]| {
        if !crate::track_r::PATCHED_V19 {
            return None;
        }
        let digits = subject.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let name = &subject[digits..];
        let name = name.strip_prefix(b" ").unwrap_or(name);
        let mut best = None;
        for idx in 1..ghost {
            let race = engine::race(idx as usize);
            if race.name.is_null() || rf_has(idx, RF_UNIQUE) {
                continue;
            }
            let matches = match engine::race_plural(idx as usize) {
                // The donor copies the explicit plural into a char[80].
                Some(plural) => &plural[..plural.len().min(79)] == name,
                None => engine::plural_monster_name(engine::race_name(idx as usize)) == name,
            };
            if matches && best.is_none_or(|prior| score(idx) > score(prior)) {
                best = Some(idx);
            }
        }
        best
    };
    let (r_idx, notes) = guess_race_name(&st.kills, who, ghost, &score, lookup_group);
    for n in notes {
        borg_note_bytes(st, &n);
    }
    r_idx
}

/// The search of `borg_guess_race_name`, without side effects: returns the
/// race and the notes to show. `ghost` is the player ghost race
/// (`r_max - 1`); `score(i)` is `1000 - ABS(r_info[i].level - depth)`.
fn guess_race_name(
    kills: &KillState,
    who_in: &[u8],
    ghost: u32,
    score: &dyn Fn(u32) -> i32,
    lookup_group: impl FnOnce(&[u8]) -> Option<u32>,
) -> (u32, Vec<Vec<u8>>) {
    let mut notes = Vec::new();
    let mut who: &[u8] = who_in;
    let len = who.len();
    let partial: Vec<u8>;

    // Binary search over the uniques (C reads entry 0 of an empty table)
    let m = search_last_le(&kills.unique_text, who);

    // Check for equality
    if kills.unique_text.get(m).is_some_and(|name| who == name.as_slice()) {
        // Use this monster
        return (kills.unique_what[m], notes);
    }

    // Handle "offscreen"
    if suffix(who, b" (offscreen)") {
        // Remove the suffix (my_strcpy into char[160], then cut)
        let mut p = who[..len.min(159)].to_vec();
        p.truncate(len - 12);
        partial = p;
        who = &partial;

        // Message
        notes.push([b"# Handling offscreen monster (", who, b")"].concat());
    }

    if who.first().is_some_and(u8::is_ascii_digit) {
        if let Some(race) = lookup_group(who) {
            return (race, notes);
        }
    }

    // Assume player ghost
    if !prefix(who, b"The ") && !prefix(who, b"the ") {
        // Message
        notes.push([b"# Assuming player ghost (", who, b") (a)"].concat());

        // Oops
        return (ghost, notes);
    }

    // Skip the prefix
    let who = &who[4..];

    // Binary search over the normal names
    let m = search_last_le(&kills.normal_text, who);

    let mut b_i: i32 = 0;
    let mut b_s: i32 = 0;

    // Scan possibilities
    for k in (0..=m).rev() {
        // Stop when done
        if who != kills.normal_text[k].as_slice() {
            break;
        }

        // Extract the monster
        let i = kills.normal_what[k] as i32;

        // Basic score, penalize "depth miss"
        let s = score(i as u32);

        // Track best
        if b_i != 0 && s < b_s {
            continue;
        }

        // Track it
        b_i = i;
        b_s = s;
    }

    // Success
    if b_i != 0 {
        return (b_i as u32, notes);
    }

    // No match found
    notes.push([b"# Assuming player ghost (", who, b")(b)"].concat());

    // Oops
    (ghost, notes)
}

fn is_invisible_group(who: &[u8]) -> bool {
    who.first().is_some_and(u8::is_ascii_digit)
        && who.windows(b" monsters".len()).any(|part| part == b" monsters")
}

/// Attempt to locate a monster which could explain a message involving
/// the given monster name, near the given location, up to the given
/// distance from the given location (`borg_locate_kill`).
///
/// First, we attempt to convert "similar" objects into the desired
/// monster, then we attempt to convert "similar" monsters into the desired
/// monster, then we attempt to match an existing monster, and finally, we
/// give up.
pub fn borg_locate_kill(st: &mut BorgState, who: &[u8], mut c: loc, r: i32) -> i32 {
    // Handle invisible monsters
    if strnieq(who, b"Something", 9) || strnieq(who, b"It", 3)
        || (crate::track_r::PATCHED_V19 && is_invisible_group(who))
    {
        // Note
        note(st, &[b"# Invisible monster nearby."]);
        // if I can, cast detect inviso--time stamp it
        if borg_timer(st, st.borg.need_see_invis) > 50 {
            st.borg.need_see_invis = st.borg.time.now;
        }

        // Ignore
        return 0;
    }

    // Handle offsreen monsters
    if suffix(who, b" (offscreen)") {
        // Note
        note(st, &[b"# Offscreen monster nearby"]);

        // Shift the panel
        st.borg.need_shift_panel = true;

        // Ignore
        return 0;
    }

    // Guess the monster race
    let r_idx = borg_guess_race_name(st, who);

    // Access the monster race
    let rr = engine::race(r_idx as usize);

    // Note
    if st.cfg(BORG_VERBOSE) != 0 {
        note(
            st,
            &[
                b"# There is a monster '",
                race_name(r_idx as i32),
                format!("' within {} grids of {},{}", r, c.y, c.x).as_bytes(),
            ],
        );
    }

    // Count racial appearances
    if st.kills.race_count[r_idx as usize] < SHRT_MAX {
        st.kills.race_count[r_idx as usize] += 1;
    }

    // Handle trappers and lurkers and mimics
    if rf_has(r_idx, RF_CHAR_CLEAR) {
        // Note
        note(st, &[b"# Bizarre monster nearby"]);
    }

    let attr_free = rf_has(r_idx, RF_ATTR_MULTI) || rf_has(r_idx, RF_ATTR_CLEAR);

    use track_r::monster_pursuit::locate::{conversion_match, Appearance, ConversionCandidate};

    let target = Appearance { glyph: rr.d_char, attr: rr.d_attr };
    if let Some(b_i) = conversion_match(
        i32::from(st.takes.nxt),
        r,
        target,
        attr_free,
        |slot| {
            let take = st.takes.takes[slot as usize];
            if take.kidx == 0 {
                return None;
            }
            let kind = engine::kind(take.kidx as usize);
            Some(ConversionCandidate {
                appearance: Appearance { glyph: kind.d_char, attr: kind.d_attr },
                position: loc { x: i32::from(take.x), y: i32::from(take.y) },
                flavored: !kind.flavor.is_null(),
            })
        },
        |position| engine::distance(position, c),
    ) {
        let take = st.takes.takes[b_i as usize];

        // Note
        note(
            st,
            &[
                b"# Converting an object '",
                engine::kind_name(take.kidx as usize),
                format!("' at ({},{})", take.y, take.x).as_bytes(),
            ],
        );

        // Save location
        c.x = i32::from(take.x);
        c.y = i32::from(take.y);

        // Delete the object
        crate::borg_flow_take::borg_delete_take(st, b_i);

        // Make a new monster
        let b_i = borg_new_kill(st, r_idx, c.y, c.x);
        if b_i < 0 {
            return b_i;
        }

        // Get the monster
        let now = st.borg.time.now;
        let kill = &mut st.kills.kills[b_i as usize];

        // Timestamp
        kill.when = now;

        // Mark the Morgoth time stamp if needed
        if u32::from(kill.r_idx) == st.borg.id.morgoth {
            st.borg.time.morgoth = now;
        }

        // Known identity
        if r == 0 {
            st.kills.kills[b_i as usize].known = true;
        }

        // Return the index
        return b_i;
    }

    if let Some(b_i) = conversion_match(
        i32::from(st.kills.nxt),
        r,
        target,
        attr_free,
        |slot| {
            let kill = st.kills.kills[slot as usize];
            if kill.r_idx == 0 || u32::from(kill.r_idx) == r_idx {
                return None;
            }
            let monster = engine::cave_monster(i32::from(kill.m_idx));
            if monster.grid.x != kill.pos.x || monster.grid.y != kill.pos.y {
                return None;
            }
            let race = engine::race(usize::from(kill.r_idx));
            Some(ConversionCandidate {
                appearance: Appearance { glyph: race.d_char, attr: race.d_attr },
                position: kill.pos,
                flavored: false,
            })
        },
        |position| engine::distance(position, c),
    ) {
        let bu = b_i as usize;
        let kill = st.kills.kills[bu];

        // Note
        note(
            st,
            &[
                b"# Converting a monster '",
                race_name(kill.r_idx),
                format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
            ],
        );

        // Change the race
        st.kills.kills[bu].r_idx = r_idx as u16;

        // Update the monster
        borg_update_kill_new(st, bu);

        // Update the monster
        borg_update_kill_old(st, bu);

        // Known identity
        if r == 0 {
            st.kills.kills[bu].known = true;
        }

        // Recalculate danger
        st.danger.wipe = true;

        // Clear goals
        st.borg.goal.type_0 = 0;

        // Index
        return b_i;
    }

    let end = i32::from(st.kills.nxt);
    if let Some(b_i) = track_r::monster_pursuit::locate::existing_match(
        st,
        end,
        r_idx,
        r,
        |st, slot| {
            let kill = st.kills.kills[slot as usize];
            (u32::from(kill.r_idx), kill.pos)
        },
        |pos| engine::distance(pos, c),
        |st, pos| borg_projectable(st, pos.y, pos.x, c.y, c.x),
    ) {
        let kill = st.kills.kills[b_i as usize];

        // Note
        if st.cfg(BORG_VERBOSE) != 0 {
            note(
                st,
                &[
                    b"# Matched a monster '",
                    race_name(kill.r_idx),
                    format!("' at ({},{}) for the parsed msg.", kill.pos.y, kill.pos.x).as_bytes(),
                ],
            );
        }

        // Known identity
        if r == 0 {
            st.kills.kills[b_i as usize].known = true;
        }

        // Index
        return b_i;
    }

    // *** Oops ***

    // Note
    if st.cfg(BORG_VERBOSE) != 0 {
        note(
            st,
            &[
                b"# Unable to locate monster '",
                race_name(r_idx as i32),
                format!("' near ({},{}), which generated the msg (", c.y, c.x).as_bytes(),
                who,
                b").",
            ],
        );
    }

    // Oops: this is the case where we know the name of the monster but
    // cannot locate it on the monster list.
    -1
}

/// Notice the "death" of a monster (`borg_count_death`)
pub fn borg_count_death(st: &mut BorgState, i: i32) {
    let kill = st.kills.kills[i as usize];

    if kill.r_idx != 0 {
        let r = usize::from(kill.r_idx);

        // Count racial deaths
        if st.kills.race_death[r] < SHRT_MAX {
            st.kills.race_death[r] += 1;
        }

        // if it was a unique then remove the borg.mon.unique flag
        if rf_has(kill.r_idx, RF_UNIQUE) {
            st.borg.mon.unique = 0;
        }
    }
}

/// Is the grid a wall for the "in a hall" counts (glyph or MAGMA..PERM)?
fn hall_wall(st: &BorgState, x: i32, y: i32) -> bool {
    let ag = st.cave.grid(x, y);
    let f = u32::from(ag.feat);
    ag.glyph || (FEAT_MAGMA..=FEAT_PERM).contains(&f)
}

fn pursuit_allowed(st: &BorgState) -> bool {
    if st.kills.cnt == 0 {
        return false;
    }

    let depth = st.borg.tr(BI_CDEPTH);
    let level = if depth == 0 { st.borg.tr(BI_CLEVEL) } else { 0 };
    let scum_amount = if depth == 0 && level < 20 { st.cfg(BORG_MONEY_SCUM_AMOUNT) } else { 0 };
    if !track_r::monster_pursuit_check(
        Check::Town { depth, level, scum_amount },
    ) {
        return false;
    }

    let class = st.borg.tr(BI_CLASS);
    let fragile = class == CLASS_MAGE || class == CLASS_NECROMANCER;
    let (level, depth) = if fragile { (st.borg.tr(BI_CLEVEL), st.borg.tr(BI_CDEPTH)) } else { (0, 0) };
    if !track_r::monster_pursuit_check(
        Check::Caster { fragile, depth, level },
    ) {
        return false;
    }

    let hungry = st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = !hungry && st.borg.tr(BI_ISWEAK) != 0;
    let food = if hungry || weak { 0 } else { st.borg.tr(BI_FOOD) };
    let rune_sea = !hungry && !weak && food != 0 && st.borg.morgoth_position;
    track_r::monster_pursuit_check(
        Check::Travel { hungry, weak, food, rune_sea },
    )
}

fn pursuit_target(st: &mut BorgState, kill: BorgKill, distance: i32, viewable: bool) -> bool {
    let afraid = distance == 1 && st.borg.tr(BI_ISAFRAID) != 0;
    let curse_fear = distance == 1 && !afraid && st.borg.tr(BI_CRSFEAR) != 0;
    if !track_r::monster_pursuit_check(
        Check::Adjacent { distance, afraid, curse_fear },
    ) {
        return false;
    }

    let ignoring = st.borg.goal.ignoring;
    let afraid = ignoring && st.borg.tr(BI_ISAFRAID) != 0;
    let multiplies = ignoring && !afraid && rf_has(kill.r_idx, RF_MULTIPLY);
    if !track_r::monster_pursuit_check(
        Check::IgnoreBreeder { ignoring, afraid, multiplies },
    ) {
        return false;
    }

    let maximum_level = st.borg.tr(BI_MAXCLEVEL);
    let never_moves = maximum_level < 10 && rf_has(kill.r_idx, RF_NEVER_MOVE);
    let scary = st.borg.mon.scary;
    if !track_r::monster_pursuit_check(
        Check::Immobile { maximum_level, never_moves },
    ) || !track_r::monster_pursuit_check(Check::Scary { present: scary })
    {
        return false;
    }

    let level = st.borg.tr(BI_CLEVEL);
    let multiplies = level < 10 && rf_has(kill.r_idx, RF_MULTIPLY);
    if !track_r::monster_pursuit_check(Check::Breeder { level, multiplies }) {
        return false;
    }

    let unique = rf_has(kill.r_idx, RF_UNIQUE);
    let depth = if unique { st.borg.tr(BI_CDEPTH) } else { 0 };
    let level = if unique && depth == 0 { st.borg.tr(BI_CLEVEL) } else { 0 };
    if !track_r::monster_pursuit_check(
        Check::EarlyUnique { unique, depth, level },
    ) {
        return false;
    }

    let (x, y) = (kill.pos.x, kill.pos.y);
    let visible = viewable && st.cave.grid(x, y).info & BORG_VIEW != 0;
    if !track_r::monster_pursuit_check(
        Check::View { requested: viewable, visible },
    ) {
        return false;
    }

    let danger = borg_danger(st, y, x, 1, true, false);
    let level = st.borg.tr(BI_CLEVEL);
    let unique = level > 25 && rf_has(kill.r_idx, RF_UNIQUE);
    let avoidance = i32::from(st.borg.avoidance);
    track_r::monster_pursuit_check(
        Check::Danger { level, unique, danger, avoidance },
    )
}

fn pursuit_stair_leash(st: &BorgState, stair: i32, player: i32, y: i32, x: i32) -> bool {
    let present = stair != -1;
    let level = if present { st.borg.tr(BI_CLEVEL) } else { 0 };
    if !track_r::monster_pursuit_check(
        Check::StairProbe { present, level },
    ) {
        return true;
    }
    let (sy, sx) = st.stairs.less.at(stair as usize);
    let target = borg_distance(sy, sx, y, x);
    track_r::monster_pursuit_check(
        Check::StairDistance { player, target, level },
    )
}

fn hallway_step(state: HallState, step: HallStep) -> HallState {
    track_r::monster_pursuit_hall_step(state, step)
}

fn pursuit_hallway(st: &BorgState, mut hall: HallState, kill: BorgKill, in_hall: bool, distance: i32) -> HallState {
    let group_ai = in_hall && rf_has(kill.r_idx, RF_GROUP_AI);
    if track_r::monster_pursuit_hall_check(
        HallCheck::Group { in_hall, group_ai },
    ) {
        let vanilla = cfg!(feature = "vanilla-angband");
        hall = hallway_step(hall, HallStep::StartGroup { vanilla });
        for dx in -1..=1 {
            for dy in -1..=1 {
                let x = kill.pos.x + dx;
                let y = kill.pos.y + dy;
                if !engine::square_in_bounds_fully(x, y) {
                    continue;
                }
                hall = hallway_step(hall, HallStep::GroupGrid { wall: hall_wall(st, x, y), vanilla });
            }
        }
        hall = hallway_step(hall, HallStep::EndGroup);
    }

    let ranged = kill.ranged_attack != 0;
    let never_moves = distance == 2 && !ranged && rf_has(kill.r_idx, RF_NEVER_MOVE);
    hallway_step(hall, HallStep::Space { distance, ranged, never_moves })
}

/// Flow toward eligible monsters. The adapter observes geometry and executes the flow.
pub fn borg_flow_kill(st: &mut BorgState, viewable: bool, nearness: i32) -> bool {
    if !pursuit_allowed(st) {
        return false;
    }
    st.flow.temp_n = 0;

    let mut hall = HallState::default();
    for dx in -1..=1 {
        for dy in -1..=1 {
            hall.walls += i32::from(hall_wall(st, st.borg.c.x + dx, st.borg.c.y + dy));
        }
    }
    let in_hall = track_r::monster_pursuit_hall_check(HallCheck::Player { walls: hall.walls });

    let (mut closest, mut stair) = (-1, -1);
    for i in 0..i32::from(st.stairs.less.num) {
        let (y, x) = st.stairs.less.at(i as usize);
        let distance = engine::distance(st.borg.c, loc { x, y });
        if track_r::monster_pursuit_stair(closest, distance) {
            closest = distance;
            stair = i;
        }
    }

    let vanilla = cfg!(feature = "vanilla-angband");
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];
        hall = hallway_step(hall, HallStep::NewCandidate { vanilla });
        if kill.r_idx == 0 {
            continue;
        }

        let (x, y) = (kill.pos.x, kill.pos.y);
        let distance = (x - st.borg.c.x).abs().max((y - st.borg.c.y).abs());
        if !pursuit_target(st, kill, distance, viewable) || !pursuit_stair_leash(st, stair, closest, y, x) {
            continue;
        }
        hall = pursuit_hallway(st, hall, kill, in_hall, distance);
        if hall.skip || borg_flow_misc::borg_flow_far_from_stairs(st, x, y, stair) {
            continue;
        }
        st.flow.temp_push(y, x);
    }

    let count = st.flow.temp_n;
    if count == 0 {
        return false;
    }
    borg_flow::borg_flow_clear(st);
    for i in 0..usize::from(count as u16) {
        let (y, x) = st.flow.temp_at(i);
        borg_flow::borg_flow_enqueue_grid(st, y, x);
    }
    borg_flow::borg_flow_spread(st, nearness, true, !viewable, false, -1, false);
    let committed = borg_flow::borg_flow_commit(st, c"kill", i32::from(GOAL_KILL));
    let moved = committed && borg_flow::borg_flow_old(st, i32::from(GOAL_KILL));
    track_r::observe(Effect::MonsterPursuit { count, committed, moved });
    moved
}

/// Test the available ranged attacks in the donor's order.
fn borg_has_distance_attack(st: &mut BorgState) -> bool {
    let max_range = i32::from(engine::z_info().max_range);
    track_r::monster_aim_sources().0.into_iter().any(|source| {
        let score = match source {
            AimSource::MagicMissile => borg_attack_aux_spell_bolt(
                st, MAGIC_MISSILE, 0, 10, BORG_ATTACK_MISSILE as i32, max_range, false,
            ),
            AimSource::NetherBolt => borg_attack_aux_spell_bolt(
                st, NETHER_BOLT, 0, 10, BORG_ATTACK_NETHER as i32, max_range, false,
            ),
            AimSource::Launcher => borg_attack_aux_launch(st),
        };
        track_r::monster_aim_check(AimCheck::Worthwhile { score })
    })
}

fn can_look_for_aim(st: &BorgState) -> bool {
    let monsters = st.kills.cnt != 0;
    let bounce = i32::from(st.borg.antibounce_count);
    let hungry = monsters && bounce <= 500 && st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = monsters && bounce <= 500 && !hungry && st.borg.tr(BI_ISWEAK) != 0;
    let food = if monsters && bounce <= 500 && !hungry && !weak { st.borg.tr(BI_FOOD) } else { 0 };
    track_r::monster_aim_check(
        AimCheck::Ready { monsters, bounce, hungry, weak, food },
    )
}

/// Take a couple of steps to line up a shot.
pub fn borg_flow_kill_aim(st: &mut BorgState, viewable: bool) -> bool {
    let saved = st.borg.c;
    if !can_look_for_aim(st) || borg_has_distance_attack(st) {
        return false;
    }

    for (dx, dy) in track_r::monster_aim_offsets().0 {
        let (x, y) = (saved.x + dx, saved.y + dy);
        st.borg.c.x = x;
        st.borg.c.y = y;
        if !track_r::monster_aim_check(
            AimCheck::Position { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
        ) {
            continue;
        }

        // Include slot zero and dead entries in the adjacency test.
        let adjacent_monster = (0..i32::from(st.kills.nxt)).any(|i| {
            engine::distance(st.borg.c, st.kills.kills[i as usize].pos) == 1
        });
        if !track_r::monster_aim_check(AimCheck::Clear { adjacent_monster })
            || !borg_has_distance_attack(st)
        {
            continue;
        }

        borg_flow::borg_flow_clear(st);
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        borg_flow::borg_flow_enqueue_grid(st, cy, cx);
        st.borg.c = saved;
        let restored = st.borg.c.x == saved.x && st.borg.c.y == saved.y;
        borg_flow::borg_flow_spread(st, 5, true, !viewable, false, -1, false);
        let committed = borg_flow::borg_flow_commit(st, c"targetable position", i32::from(GOAL_KILL));
        let moved = committed && borg_flow::borg_flow_old(st, i32::from(GOAL_KILL));
        track_r::observe(Effect::MonsterAim { restored, found: true, committed, moved });
        return moved;
    }

    st.borg.c = saved;
    let restored = st.borg.c.x == saved.x && st.borg.c.y == saved.y;
    track_r::observe(Effect::MonsterAim { restored, found: false, committed: false, moved: false });
    false
}

/// One anti-summon corridor pattern: which of the 25 grids must be wall
/// (0) or may be anything "good" (1), and their offsets.
struct Pattern {
    array: [i32; 25],
    dy: [i32; 25],
    dx: [i32; 25],
}

const NORTH: Pattern = Pattern {
    array: [1, 0, 0, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 1, 1, 1, 1, 1],
    dy: [-4, -4, -4, -4, -4, -3, -3, -3, -3, -3, -2, -2, -2, -2, -2, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0],
    dx: [-2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2],
};

const SOUTH: Pattern = Pattern {
    array: [1, 1, 1, 1, 1, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 0, 0, 1],
    dy: [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4],
    dx: [-2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2],
};

const EAST: Pattern = Pattern {
    array: [1, 0, 0, 1, 1, 1, 0, 1, 0, 0, 1, 1, 0, 1, 0, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1],
    dy: [-2, -2, -2, -2, -2, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2],
    dx: [0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4],
};

const WEST: Pattern = Pattern {
    array: [1, 1, 0, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 0, 1, 0, 1, 1, 1, 0, 0, 1],
    dy: [-2, -2, -2, -2, -2, -1, -1, -1, -1, -1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2],
    dx: [-4, -3, -2, -1, 0, -4, -3, -2, -1, 0, -4, -3, -2, -1, 0, -4, -3, -2, -1, 0, -4, -3, -2, -1, 0],
};

/// Count the grids of a pattern placed at the Borg plus (o_x, o_y) that
/// fit it (25 = a good spot). Out-of-bounds grids do not count.
fn pattern_score(st: &BorgState, p: &Pattern, o_x: i32, o_y: i32) -> i32 {
    let mut walls = 0;
    for i in 0..25 {
        // Check grids near borg
        let m_y = st.borg.c.y + o_y + p.dy[i];
        let m_x = st.borg.c.x + o_x + p.dx[i];

        // avoid screen edges
        if !engine::square_in_bounds_fully(m_x, m_y) {
            continue;
        }

        let f = u32::from(st.cave.grid(m_x, m_y).feat);
        let wall_like = (FEAT_MAGMA..=FEAT_QUARTZ_K).contains(&f) || f == FEAT_GRANITE;

        let needs_wall = p.array[i] == 0;
        let unseen = f == FEAT_NONE;
        let floor = f <= FEAT_MORE;

        if track_r::monster_dig_check(
            DigCheck::PatternCell { needs_wall, unseen, wall: wall_like, floor },
        ) {
            walls += 1;
        }
    }
    walls
}

fn corridor_ready(st: &BorgState) -> bool {
    let monsters = st.kills.cnt != 0;
    let summoner = monsters && st.borg.near.summoner_idx != -1;
    let hungry = summoner && st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = summoner && !hungry && st.borg.tr(BI_ISWEAK) != 0;
    let bounce = i32::from(st.borg.antibounce_count);
    let awake_enough = summoner && !hungry && !weak && bounce <= 500;
    let confused = awake_enough && st.borg.tr(BI_ISCONFUSED) != 0;
    let lit = awake_enough && !confused && st.borg.tr(BI_LIGHT) != 0;
    let rune_sea = lit && st.borg.morgoth_position;
    let active = lit && !rune_sea && st.borg.status.anti_summon;
    track_r::monster_dig_check(
        DigCheck::Corridor { monsters, summoner, hungry, weak, bounce, confused, lit, rune_sea, active },
    )
}

fn can_lure(st: &mut BorgState, kill: BorgKill) -> bool {
    if borg_los(st, kill.pos.y, kill.pos.x, st.borg.c.y, st.borg.c.x) {
        return true;
    }

    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();
    let mapped = st.update.detect(Detect::Wall, q_y, q_x)
        && st.update.detect(Detect::Wall, q_y, q_x + 1)
        && st.update.detect(Detect::Wall, q_y + 1, q_x)
        && st.update.detect(Detect::Wall, q_y + 1, q_x + 1);
    let route = Route::SummonerPath;
    let range = track_r::monster_dig_range(route);
    borg_flow::borg_flow_clear(st);
    st.borg.status.digging = true;
    borg_flow::borg_flow_enqueue_grid(st, kill.pos.y, kill.pos.x);
    borg_flow::borg_flow_spread(st, range, true, !mapped, false, -1, false);
    let committed = borg_flow::borg_flow_commit(st, c"Monster Path", i32::from(GOAL_KILL));
    track_r::observe(Effect::MonsterDig { route, committed, moved: false });
    committed
}

fn trace_dig(st: &mut BorgState, route: Route, target: loc, depth: i32, label: &CStr, reassert: bool) -> bool {
    borg_flow::borg_flow_clear(st);
    let corridor = matches!(route, Route::Corridor(_));
    if corridor {
        st.borg.status.digging = true;
    }
    borg_flow::borg_flow_enqueue_grid(st, target.y, target.x);
    if reassert {
        st.borg.status.digging = true;
    }
    borg_flow::borg_flow_spread(st, depth, true, false, true, -1, false);
    let committed = borg_flow::borg_flow_commit(st, label, GOAL_DIGGING);
    let moved = committed && borg_flow::borg_flow_old(st, GOAL_DIGGING);
    track_r::observe(Effect::MonsterDig { route, committed, moved });
    moved
}

fn read_hide_distance(player: loc, target: loc, direction: Direction) -> i32 {
    match direction {
        Direction::North => engine::distance(player, target),
        _ => borg_distance(player.y, player.x, target.y, target.x),
    }
}

/// Dig a matched anti-summon corridor to approach a nearby summoner.
pub fn borg_flow_kill_corridor(st: &mut BorgState) -> bool {
    st.borg.status.digging = false;
    if !corridor_ready(st) {
        return false;
    }

    let kill = st.kills.kills[st.borg.near.summoner_idx as usize];
    let stationary = rf_has(kill.r_idx, RF_NEVER_MOVE);
    let passes_walls = !stationary && rf_has(kill.r_idx, RF_PASS_WALL);
    let destroys_walls = !stationary && !passes_walls && rf_has(kill.r_idx, RF_KILL_WALL);
    let awake = kill.awake;
    if !track_r::monster_dig_check(
        DigCheck::Summoner { stationary, passes_walls, destroys_walls, awake },
    ) {
        return false;
    }

    let can_dig = track_r::monster_dig_sources().0.into_iter().any(|source| match source {
        DigSource::StoneToMud => borg_spell_okay(st, TURN_STONE_TO_MUD),
        DigSource::ShatterStone => borg_spell_okay(st, SHATTER_STONE),
        DigSource::Ring => crate::borg_item_use::borg_equips_ring(st, st.item_val.sv_ring_digging),
        DigSource::Activation => crate::borg_item_use::borg_equips_item(st, st.act.stone_to_mud, true),
    });
    if !can_dig || !can_lure(st, kill) {
        return false;
    }

    let mut best = None;
    let mut best_distance = 99;
    for placement in track_r::monster_dig_placements().0 {
        let pattern = match placement.direction {
            Direction::North => &NORTH,
            Direction::South => &SOUTH,
            Direction::East => &EAST,
            Direction::West => &WEST,
        };
        for shift in placement.first_offset..placement.first_offset + 3 {
            let (dx, dy) = placement.offset(shift);
            let score = pattern_score(st, pattern, dx, dy);
            if !track_r::monster_dig_check(DigCheck::Fits { score }) {
                continue;
            }

            let player = st.borg.c;
            let target = loc { x: player.x + dx + pattern.dx[placement.anchor], y: player.y + dy + pattern.dy[placement.anchor] };
            let distance = read_hide_distance(player, target, placement.direction);
            if track_r::monster_dig_rank(
                DistanceRank::Corridor { best: best_distance, candidate: distance },
            ) {
                best = Some((placement, target));
                best_distance = read_hide_distance(player, target, placement.direction);
            }
        }
    }

    let Some((placement, target)) = best else {
        return false;
    };
    let label = match placement.direction {
        Direction::North => c"anti-summon corridor north type 1",
        Direction::South => c"anti-summon corridor south type 1",
        Direction::East => c"anti-summon corridor east type 1",
        Direction::West => c"anti-summon corridor west type 1",
    };
    let route = Route::Corridor(placement.direction);
    let range = track_r::monster_dig_range(route);
    trace_dig(st, route, target, range, label, placement.reassert_digging)
}

fn direct_dig_ready(st: &BorgState, twitchy: bool) -> bool {
    let hungry = !twitchy && st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = !twitchy && !hungry && st.borg.tr(BI_ISWEAK) != 0;
    let food = if twitchy || hungry || weak { 0 } else { st.borg.tr(BI_FOOD) };
    let elapsed = if !twitchy && !hungry && !weak && food != 0 { borg_timer(st, st.borg.time.level) } else { 0 };
    let twitch = i32::from(st.borg.times_twitch);
    let ready = twitchy || (!hungry && !weak && food != 0 && (elapsed >= 3000 || twitch >= 5));
    let confused = ready && st.borg.tr(BI_ISCONFUSED) != 0;
    let lit = ready && !confused && st.borg.tr(BI_LIGHT) != 0;
    track_r::monster_dig_check(
        DigCheck::Direct { twitchy, hungry, weak, food, elapsed, twitch, confused, lit },
    )
}

/// Dig a straight tunnel to a close monster or to the center of the map.
pub fn borg_flow_kill_direct(st: &mut BorgState, twitchy: bool) -> bool {
    let mut selected = None;
    let mut best = i32::from(engine::z_info().max_sight);
    if !borg_flow::borg_can_dig(st, false, FEAT_GRANITE as u8) || !direct_dig_ready(st, twitchy) {
        return false;
    }

    if st.kills.cnt != 0 {
        for i in 1..i32::from(st.kills.nxt) {
            let kill = st.kills.kills[i as usize];
            if kill.r_idx == 0 {
                continue;
            }
            let candidate = engine::distance(kill.pos, st.borg.c);
            if track_r::monster_dig_rank(DistanceRank::Direct { best, candidate }) {
                best = candidate;
                selected = Some(i as usize);
            }
        }
    }

    let (route, target, label) = match selected {
        Some(i) => (Route::Monster, st.kills.kills[i].pos, c"kill direct"),
        None => (Route::Center, loc { x: AUTO_MAX_X / 2, y: AUTO_MAX_Y / 2 }, c"center direct"),
    };
    let range = track_r::monster_dig_range(route);
    trace_dig(st, route, target, range, label, false)
}

/// Scan the monster lists for certain types of monster that we should be
/// concerned over (`borg_near_monster_type`). This only works for monsters
/// we know about. Special consideration is given to Morgoth.
pub fn borg_near_monster_type(st: &mut BorgState, dist: i32) {
    use crate::track_r::monster_pursuit::{near, threat};

    let breeder_count = i32::from(st.borg.mon.breeders);

    // reset the borg flags
    st.borg.near.summoner = false;
    st.borg.near.unique = 0;
    st.borg.near.evil_unique = false;
    st.borg.near.summoner_idx = -1;

    // Scan the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip dead monsters
        if kill.r_idx == 0 {
            continue;
        }

        // "player ghosts"
        if i32::from(kill.r_idx) >= i32::from(engine::z_info().r_max) - 1 {
            continue;
        }

        let r_idx = kill.r_idx;
        let ridx = engine::race(usize::from(r_idx)).ridx;
        let b = &st.borg;
        // Threats apply across the level, before nearby classification.
        if threat::scary(
            ridx,
            &b.id,
            b.tr(BI_CLEVEL),
            breeder_count,
            |key| b.tr(key as u32),
            || prefix_i(engine::race_base_name(usize::from(r_idx)), b"ancient dragon"),
            |flag| rsf_has(r_idx, flag),
        ) {
            st.borg.mon.scary = true;
        }

        let Some(distance) = near::nearby_distance(
            (st.borg.c.x, st.borg.c.y),
            (kill.pos.x, kill.pos.y),
            dist,
            || st.borg.tr(BI_CDEPTH),
        ) else {
            continue;
        };

        if let Some(unique) = near::unique(|flag| rf_has(r_idx, flag as u32)) {
            st.borg.mon.unique = u32::from(r_idx);
            st.borg.near.unique = st.borg.near.unique.wrapping_add(unique.count);
            st.borg.near.evil_unique |= unique.evil;
        }

        let summoner = near::summoner(distance, |spell| rsf_has(r_idx, spell as u32));
        match summoner {
            near::Summoner::None => {}
            near::Summoner::Present => st.borg.near.summoner = true,
            near::Summoner::Close => {
                st.borg.near.summoner = true;
                st.borg.near.summoner_idx = i as i16;
            }
        }
    }
}

/// Help determine if PHASE_DOOR with Shoot N Scoot seems like a good idea
/// (`borg_shoot_scoot_safe`).
///
/// The emergency is the number of dangerous grids out of 100 that we
/// tolerate. The pattern of ShootN'Scoot: shoot a far monster as it walks
/// closer; when it gets within 1 grid of the borg, phase away; repeat.
///
pub fn borg_shoot_scoot_safe(st: &mut BorgState, emergency: i32, turns: i32, b_p: i32) -> bool {
    let dis = 10;
    let level = st.borg.tr(BI_CLEVEL);
    let depth = st.borg.tr(BI_CDEPTH);
    let phase = st.borg.tr(BI_APHASE);
    let light = st.borg.tr(BI_LIGHT);
    if !track_r::shoot_scoot_check(
        ShootScootCheck::Available { level, depth, phase, light },
    ) {
        return false;
    }

    // Phase door can throw us out of the vault.
    if engine::square_isvault(st.borg.c.x, st.borg.c.y) {
        return false;
    }

    let caster = borg_primarily_caster();
    let mana = st.borg.tr(BI_CURSP);
    let missiles = st.borg.tr(BI_AMISSILES);
    if !track_r::shoot_scoot_check(
        ShootScootCheck::Supplies { level, mana, missiles, caster },
    ) {
        return false;
    }

    // Not if I am in a safe spot for killing special monsters
    let morgoth = st.borg.morgoth_position;
    let anti_summon = st.borg.status.anti_summon;
    if !track_r::shoot_scoot_check(
        ShootScootCheck::Position { morgoth, anti_summon },
    ) {
        return false;
    }

    let mut adjacent_monster = false;

    // scan the adjacent grids for an awake monster
    for i in 0..8 {
        // Grid in that direction
        let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));

        // Access the grid, obtain the monster
        let ag_kill = st.cave.grid(x, y).kill;
        let kill = st.kills.kills[usize::from(ag_kill)];
        let r = usize::from(kill.r_idx);

        let awake = ag_kill != 0 && kill.awake;
        let mobile = awake
            && !rf_has(kill.r_idx, RF_NEVER_MOVE)
            && !rf_has(kill.r_idx, RF_PASS_WALL)
            && !rf_has(kill.r_idx, RF_KILL_WALL);
        let power = i32::from(kill.power);
        if track_r::shoot_scoot_check(
            ShootScootCheck::Target { awake, mobile, power, level },
        ) {
            // Spell casters shoot at everything.
            // All other borgs need to make sure he would shoot. The
            // criteria are exactly the same as the list in
            // borg_launch_damage_one().
            if borg_spell_okay(st, MAGIC_MISSILE)
                || borg_spell_okay(st, ORB_OF_DRAINING)
                || borg_spell_okay(st, NETHER_BOLT)
                || {
                    let danger = borg_danger_one_kill(
                        st,
                        kill.pos.y,
                        kill.pos.x,
                        1,
                        i32::from(ag_kill),
                        true,
                        false,
                    );
                    let avoidance = i32::from(st.borg.avoidance);
                    track_r::shoot_scoot_check(
                        ShootScootCheck::Threat { danger, avoidance },
                    )
                }
                || ((!engine::race(r).friends.is_null()
                    || !engine::race(r).friends_base.is_null()) // monster has friends
                    && i32::from(kill.level) >= st.borg.tr(BI_CLEVEL) - 5) // close levels
                || kill.ranged_attack != 0 // monster has a ranged attack
                || rf_has(kill.r_idx, RF_UNIQUE)
                || rf_has(kill.r_idx, RF_MULTIPLY)
                || st.borg.tr(BI_CLEVEL) <= 5
            // still very weak
            {
                adjacent_monster = true;
            }
        }
    }

    // if No Adjacent_monster no need for it
    if !adjacent_monster {
        return false;
    }

    // Simulate 100 attempts
    let mut draws = track_r::observing().then(OrderedPairs::new);
    let mut n = 0;
    for _k in 0..100 {
        let mut x = 0;
        let mut y = 0;

        // Pick a location
        let mut i = 0;
        while i < 100 {
            // Pick a (possibly illegal) location
            loop {
                y = st.borg.c.y + engine::randint0((1 + dis + dis) as u32) - dis;
                x = st.borg.c.x + engine::randint0((1 + dis + dis) as u32) - dis;
                if let Some(draws) = &mut draws {
                    draws.record(y, x);
                }
                let distance = engine::distance(st.borg.c, loc { x, y });
                if track_r::shoot_scoot_check(
                    ShootScootCheck::LandsInRange { distance },
                ) {
                    break;
                }
            }

            // Ignore illegal locations
            if !track_r::shoot_scoot_check(
                ShootScootCheck::InsideMap { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
            ) {
                i += 1;
                continue;
            }

            let known = u32::from(st.cave.grid(x, y).feat) != FEAT_NONE;
            let floor = known && borg_cave_floor_bold(st, y, x);
            let empty = floor && st.cave.grid(x, y).kill == 0;
            if !track_r::shoot_scoot_check(
                ShootScootCheck::Floor { known, floor, empty },
            ) {
                i += 1;
                continue;
            }

            // Stop looking.
            break;
        }

        // No location: assume that there are unknown spots that you would
        // be able to go but we define it as dangerous.
        if i >= 100 {
            n += 1;
            continue;
        }

        // Examine danger of that grid
        let danger = borg_danger(st, y, x, turns, true, false);

        // if more scary than my current one, do not allow jumps at all
        if !track_r::shoot_scoot_check(
            ShootScootCheck::LandingDanger { danger, current_danger: b_p },
        ) {
            n += 1;
            continue;
        }

        // Should not land next to a monster either.
        for u in 0..8 {
            // Access the grid, obtain the monster
            let ag_kill = st
                .cave
                .grid(x + i32::from(engine::ddx_ddd(u)), y + i32::from(engine::ddy_ddd(u)))
                .kill;
            let kill = &st.kills.kills[usize::from(ag_kill)];

            // If monster adjacent to that grid...
            if ag_kill != 0 && kill.awake {
                n += 1;
            }
        }
    }

    if let Some(draws) = draws {
        track_r::observe(Effect::ShootScootDraws { draws, scary: n });
    }
    let safe = track_r::shoot_scoot_check(
        ShootScootCheck::Safe { scary: n, tolerance: emergency },
    );
    let result = if safe { "# Safe to Shoot'N'Scoot." } else { "# No Shoot'N'Scoot." };
    note(st, &[format!("{result} scary squares: {n}/100").as_bytes()]);
    safe
}

/// Create a kill at the given location (`borg_create_kill`)
pub fn borg_create_kill(st: &mut BorgState, who: &[u8], c: loc) -> i32 {
    let r_idx = borg_guess_race_name(st, who);
    borg_new_kill(st, r_idx, c.y, c.x)
}

/// Sort a name table with the Borg's quicksort (strcmp, then index).
fn sort_names(text: Vec<Vec<u8>>, what: Vec<i16>) -> (Vec<Vec<u8>>, Vec<u32>) {
    let names: Vec<std::ffi::CString> = text
        .into_iter()
        .map(|t| std::ffi::CString::new(t).expect("no NUL inside a name"))
        .collect();
    let mut refs: Vec<&CStr> = names.iter().map(|c| c.as_c_str()).collect();
    let mut what = what;
    let size = refs.len() as i32;
    borg_sort(&mut TextWhat { text: &mut refs, what: &mut what }, size);
    let text = refs.iter().map(|c| c.to_bytes().to_vec()).collect();
    // (unsigned int)what[i]: an int16_t widened
    let what = what.iter().map(|&w| i32::from(w) as u32).collect();
    (text, what)
}

/// `borg_massage_special_chars(name)` as the C string (up to its NUL).
fn massage(name: &[u8]) -> Vec<u8> {
    let mut v = crate::borg_io::borg_massage_special_chars(name);
    let n = v.iter().position(|&b| b == 0).unwrap_or(v.len());
    v.truncate(n);
    v
}

/// The C name buffers are `char *text[1024]`.
const NAMES_MAX: usize = 1024;

/// Record the race indexes the Borg code refers to by name (each test
/// sets its own field, so the C order does not matter).
fn note_monster_id(st: &mut BorgState, name: &[u8], ridx: u32) {
    let id = &mut st.borg.id;
    if name == b"Morgoth, Lord of Darkness" {
        id.morgoth = ridx;
    }
    if name == b"Sauron, the Sorcerer" {
        id.sauron = ridx;
    }
    if name == b"The Tarrasque" {
        id.tarrasque = ridx;
    }
    if name == b"squint-eyed rogue" {
        id.squint_eyed_rogue = ridx;
    }
    if prefix(name, b"Grip") {
        id.grip = ridx;
    }
    if prefix(name, b"Fang") {
        id.fang = ridx;
    }
    let exact: [(&[u8], &mut u32); 30] = [
        (b"small kobold", &mut id.small_kobold),
        (b"soldier", &mut id.soldier),
        (b"cutpurse", &mut id.cutpurse),
        (b"acolyte", &mut id.acolyte),
        (b"apprentice", &mut id.apprentice),
        (b"kobold", &mut id.kobold),
        (b"shrieker mushroom patch", &mut id.shrieker_mushroom_patch),
        (b"Farmer Maggot", &mut id.maggot),
        (b"filthy street urchin", &mut id.filthy_street_urchin),
        (b"battle-scarred veteran", &mut id.battle_scarred_veteran),
        (b"mean-looking mercenary", &mut id.mean_looking_mercenary),
        (b"Bullroarer the Hobbit", &mut id.bullroarer),
        (b"giant white mouse", &mut id.giant_white_mouse),
        (b"white worm mass", &mut id.white_worm_mass),
        (b"green worm mass", &mut id.green_worm_mass),
        (b"cave spider", &mut id.cave_spider),
        (b"red naga", &mut id.red_naga),
        (b"giant red frog", &mut id.giant_red_frog),
        (b"radiation eye", &mut id.radiation_eye),
        (b"yellow worm mass", &mut id.yellow_worm_mass),
        (b"gravity hound", &mut id.gravity_hound),
        (b"inertia hound", &mut id.inertia_hound),
        (b"dread", &mut id.dread),
        (b"Beorn, the Shape-Changer", &mut id.beorn),
        (b"dracolich", &mut id.dracolich),
        (b"dracolisk", &mut id.dracolisk),
        (b"light hound", &mut id.light_hound),
        (b"dark hound", &mut id.dark_hound),
        (b"night mare", &mut id.night_mare),
        (b"pukelman", &mut id.pukelman),
    ];
    for (want, slot) in exact {
        if name == want {
            *slot = ridx;
        }
    }
    if stristr(name, b"Herald of Ulmo") {
        id.osse = ridx;
    }
    if name == b"drolem" {
        id.drolem = ridx;
    }
}

/// Build the sorted unique and normal name tables
/// (`borg_init_monster_names`), and note the race ids used in the code.
fn borg_init_monster_names(st: &mut BorgState) {
    let r_max = u32::from(engine::z_info().r_max.wrapping_sub(1));

    // *** Parse "unique" monster names ***
    let mut text: Vec<Vec<u8>> = Vec::new();
    let mut what: Vec<i16> = Vec::new();

    // Collect "unique" monsters
    for i in 1..r_max {
        let r = engine::race(i as usize);

        // Skip non-monsters
        if r.name.is_null() {
            continue;
        }

        // mark off any monster ids that are used in the code
        note_monster_id(st, engine::race_name(i as usize), r.ridx);

        // Skip non-unique monsters
        if !rf_has(i, RF_UNIQUE) {
            continue;
        }

        assert!(text.len() < NAMES_MAX, "C overflows text[1024]");
        text.push(massage(engine::race_name(i as usize)));
        what.push(i as i16);
    }

    // Sort, save
    let (t, w) = sort_names(text, what);
    st.kills.unique_text = t;
    st.kills.unique_what = w;

    // *** Parse "normal" monster names ***
    let mut text: Vec<Vec<u8>> = Vec::new();
    let mut what: Vec<i16> = Vec::new();

    // Collect "normal" monsters
    for i in 1..r_max {
        let r = engine::race(i as usize);

        // Skip non-monsters
        if r.name.is_null() {
            continue;
        }

        // Skip unique monsters
        if rf_has(i, RF_UNIQUE) {
            continue;
        }

        assert!(text.len() < NAMES_MAX, "C overflows text[1024]");
        text.push(massage(engine::race_name(i as usize)));
        what.push(i as i16);
        if let Some(plural) = engine::race_plural(i as usize) {
            assert!(text.len() < NAMES_MAX, "C overflows text[1024]");
            text.push(massage(plural));
            what.push(i as i16);
        }
    }

    // Sort, save
    let (t, w) = sort_names(text, what);
    st.kills.normal_text = t;
    st.kills.normal_what = w;
}

/// Free the name tables (`borg_free_monster_names`).
fn borg_free_monster_names(st: &mut BorgState) {
    st.kills.normal_what = Vec::new();
    st.kills.normal_text = Vec::new();
    st.kills.unique_what = Vec::new();
    st.kills.unique_text = Vec::new();
}

/// Set up monster tracking (`borg_init_flow_kill`).
pub fn borg_init_flow_kill(st: &mut BorgState) {
    borg_free_flow_kill(st);

    // *** Monster tracking ***

    // No monsters yet
    st.kills.cnt = 0;
    st.kills.nxt = 1;

    // Array of monsters
    st.kills.kills = vec![BorgKill::BLANK; KILLS_MAX];

    let r_max = usize::from(engine::z_info().r_max);

    // Count racial appearances
    st.kills.race_count = vec![0; r_max];

    // Count racial deaths
    st.kills.race_death = vec![0; r_max];

    // *** XXX XXX XXX Hack -- Cheat ***

    // Extract dead uniques (patch 0121: the test was inverted, which
    // marked non-uniques with max_num 0; it now seeds the dead-unique
    // table with the uniques)
    for i in 1..(r_max as i32 - 1) {
        let r = engine::race(i as usize);

        // Skip non-monsters
        if r.name.is_null() {
            continue;
        }

        // Skip non-uniques
        if !rf_has(i as u32, RF_UNIQUE) {
            continue;
        }

        // Mega-Hack -- Access "dead unique" list
        if r.max_num == 0 {
            st.kills.race_death[i as usize] = 1;
        }
    }

    borg_init_monster_names(st);
}

/// Free monster tracking (`borg_free_flow_kill`).
pub fn borg_free_flow_kill(st: &mut BorgState) {
    borg_free_monster_names(st);
    st.kills.race_death = Vec::new();
    st.kills.race_count = Vec::new();
    st.kills.kills = Vec::new();
}

/// Exercise the follow adapter against the initialized native engine and cave.
#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_monster_follow(st: &mut BorgState) {
    const SLOT: usize = 1;
    let race = (1..engine::r_max() - 1)
        .map(|r| r as u16)
        .find(|&r| {
            !engine::race(r as usize).name.is_null()
                && ![RF_INVISIBLE, RF_COLD_BLOOD, RF_EMPTY_MIND, RF_WEIRD_MIND, RF_NEVER_MOVE]
                    .into_iter()
                    .any(|flag| rf_has(r, flag))
        })
        .expect("fixture requires a visible, warm, mobile race with a mind");
    st.kills.kills[SLOT].r_idx = race;
    st.borg.trait_[BI_ESP as usize] = 0;
    st.borg.trait_[BI_INFRA as usize] = 0;
    let here = st.borg.c;
    let sight = i32::from(engine::z_info().max_sight);
    for (d, expected) in [(sight, true), (sight + 1, false)] {
        let x = here.x + d;
        st.cave.grid_mut(x, here.y).info = BORG_OKAY | BORG_VIEW | BORG_GLOW;
        assert_eq!(borg_follow_kill_aux(st, SLOT, here.y, x), expected, "sight distance {d}");
    }

    let x = here.x + 4;
    st.cave.grid_mut(x, here.y).info = BORG_OKAY | BORG_GLOW;
    assert!(!borg_follow_kill_aux(st, SLOT, here.y, x), "glowing grid outside view");
    st.cave.grid_mut(x, here.y).info = BORG_OKAY | BORG_VIEW;
    for (range, expected) in [(3, false), (4, true)] {
        st.borg.trait_[BI_INFRA as usize] = range;
        assert_eq!(borg_follow_kill_aux(st, SLOT, here.y, x), expected, "infra range {range}");
    }
    st.cave.grid_mut(x, here.y).info = BORG_OKAY;
    st.borg.trait_[BI_ESP as usize] = 1;
    assert!(borg_follow_kill_aux(st, SLOT, here.y, x), "ESP without line of sight");
    st.borg.trait_[BI_ESP as usize] = 0;
    assert!(!borg_follow_kill_aux(st, SLOT, here.y, x), "ESP disabled");
    st.borg.trait_[BI_INFRA as usize] = 0;

    let old = loc { x: here.x + 5, y: here.y + 3 };
    for dy in -1..=1 {
        for dx in -1..=1 {
            let grid = st.cave.grid_mut(old.x + dx, old.y + dy);
            *grid = crate::borg_cave::BorgGrid::default();
            grid.info = BORG_OKAY;
            grid.feat = FEAT_GRANITE as u8;
        }
    }
    for (dx, dy) in [(1, 0), (1, -1), (-1, 0), (-1, 1)] {
        st.cave.grid_mut(old.x + dx, old.y + dy).feat = FEAT_FLOOR as u8;
    }
    st.cave.grid_mut(old.x - 1, old.y).info |= BORG_VIEW | BORG_GLOW;
    st.cave.grid_mut(old.x - 1, old.y + 1).kill = 2;
    let scan_origin = old;

    let saved_rng = engine::rand_state();
    let seed = 655;
    engine::set_rand_state(true, seed);
    engine::randint0(100);
    let after_one_draw = engine::rand_state();
    let mut follow = |label, pos: loc, tracked, awake, draws, remains| {
        // The transposed cell is out of view and not walkable.
        let other = st.cave.grid_mut(pos.y, pos.x);
        other.info = BORG_OKAY;
        other.feat = FEAT_GRANITE as u8;
        let old = st.cave.grid_mut(pos.x, pos.y);
        old.info = BORG_OKAY | BORG_VIEW | BORG_GLOW;
        old.feat = FEAT_FLOOR as u8;
        old.kill = SLOT as u8;
        st.kills.kills[SLOT] = BorgKill {
            r_idx: if tracked { race } else { 0 },
            pos,
            awake,
            ..BorgKill::BLANK
        };
        st.kills.cnt = 1;
        engine::set_rand_state(true, seed);
        borg_follow_kill(st, SLOT as i32);
        let expected_rng = if draws { after_one_draw } else { (true, seed) };
        assert_eq!(engine::rand_state(), expected_rng, "{label}: native RNG state");
        assert_eq!(st.kills.kills[SLOT].r_idx != 0, remains, "{label}: tracked race");
        st.cave.grid_mut(pos.x, pos.y).kill = 0;
    };

    let old = loc { x: here.x + 1, y: here.y };
    follow("untracked slot", old, false, false, false, false);
    follow("awake on visible floor", old, true, true, true, false);
    follow("asleep on visible floor", old, true, false, true, true);
    follow("asleep at transposed player grid", loc { x: here.y, y: here.x },
           true, false, true, true);
    follow("asleep in the player's column", loc { x: here.x, y: here.y + 1 },
           true, false, true, true);
    follow("patched-v19 underfoot", here, true, true, false, false);
    let check_scan = |st: &mut BorgState, label, expected: loc| {
        FOLLOW_SCAN.take();
        st.cave.grid_mut(scan_origin.x, scan_origin.y).feat = FEAT_FLOOR as u8;
        st.cave.grid_mut(scan_origin.x, scan_origin.y).info = BORG_OKAY | BORG_VIEW | BORG_GLOW;
        st.cave.grid_mut(scan_origin.x, scan_origin.y).kill = SLOT as u8;
        st.kills.kills[SLOT] = BorgKill {
            r_idx: race,
            pos: scan_origin,
            awake: true,
            ..BorgKill::BLANK
        };
        st.kills.cnt = 1;
        borg_follow_kill(st, SLOT as i32);
        let (origin, destination) = FOLLOW_SCAN.take().expect("follow must scan for a destination");
        assert_eq!((origin.x, origin.y), (scan_origin.x, scan_origin.y), "{label}: scan center");
        assert_eq!((destination.x, destination.y), (expected.x, expected.y), "{label}: destination");
        assert_eq!(st.kills.kills[SLOT].r_idx, 0, "{label}: unchanged-position guard");
    };
    check_scan(st, "clamp two eastward offsets", loc { x: scan_origin.x + 1, y: scan_origin.y - 1 });

    // The visible west neighbor is now the sole source of any x offset.
    // The north neighbor remains eligible and makes the expected destination
    // distinct from the scan center.
    for (dx, dy) in [(1, 0), (1, -1)] {
        st.cave.grid_mut(scan_origin.x + dx, scan_origin.y + dy).feat = FEAT_GRANITE as u8;
    }
    st.cave.grid_mut(scan_origin.x, scan_origin.y - 1).feat = FEAT_FLOOR as u8;
    // Use the production path again with the same center and a new grid.
    check_scan(st, "exclude visible west neighbor", loc { x: scan_origin.x, y: scan_origin.y - 1 });
    engine::set_rand_state(saved_rng.0, saved_rng.1);
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_near_monster_type(st: &mut BorgState) {
    let race_id = |name| {
        (1..engine::r_max() - 1)
            .find(|&r| !engine::race(r).name.is_null() && engine::race_name(r) == name)
            .expect("fixture race") as u16
    };
    let morgoth = race_id(b"Morgoth, Lord of Darkness".as_slice());
    let grip = race_id(b"Grip, Farmer Maggot's Dog".as_slice());
    let here = st.borg.c;
    st.borg.trait_[BI_CLEVEL as usize] = 50;
    st.kills.nxt = 3;
    st.kills.kills[1] = BorgKill {
        pos: loc { x: here.x + 7, y: here.y + 7 },
        r_idx: morgoth,
        ..BorgKill::BLANK
    };
    st.kills.kills[2] = BorgKill {
        pos: loc { x: here.x, y: here.y + 8 },
        r_idx: grip,
        ..BorgKill::BLANK
    };

    st.borg.trait_[BI_CDEPTH as usize] = 5;
    borg_near_monster_type(st, 7);
    assert_eq!(st.borg.near.unique, 11, "dungeon radius at the diagonal boundary");
    assert!(st.borg.near.evil_unique);
    assert!(st.borg.near.summoner);
    assert_eq!(st.borg.near.summoner_idx, 1);
    assert_eq!(st.borg.mon.unique, u32::from(morgoth));

    st.borg.trait_[BI_CDEPTH as usize] = 0;
    st.kills.kills[1].pos.x += 1;
    borg_near_monster_type(st, 7);
    assert_eq!(st.borg.near.unique, 12, "town scans beyond the radius");
    assert!(st.borg.near.evil_unique);
    assert!(st.borg.near.summoner);
    assert_eq!(st.borg.near.summoner_idx, -1, "an eight-grid summoner is outside corridor range");
    assert_eq!(st.borg.mon.unique, u32::from(grip));
    let shelob = race_id(b"Shelob, Spider of Darkness".as_slice());
    let priest = race_id(b"priest".as_slice());
    st.kills.kills[1].r_idx = shelob;
    st.kills.kills[2].r_idx = 0;
    borg_near_monster_type(st, 7);
    assert_eq!(st.borg.near.unique, 1, "evil unique without questor weight");
    assert!(st.borg.near.evil_unique);
    st.kills.kills[1].r_idx = priest;
    borg_near_monster_type(st, 7);
    assert!(st.borg.near.summoner, "priest has only the kin summon flag");

    st.borg.trait_[BI_CDEPTH as usize] = 5;
    st.borg.trait_[BI_CLEVEL as usize] = 5;
    st.borg.mon.scary = false;
    st.kills.kills[1].r_idx = 0;
    st.kills.kills[2].r_idx = grip;
    borg_near_monster_type(st, 7);
    assert!(st.borg.mon.scary, "scary monsters outside the radius still count");
    assert_eq!(st.borg.near.unique, 0);
    assert!(!st.borg.near.summoner);
    st.borg.trait_[BI_CLEVEL as usize] = 6;
    st.borg.mon.scary = false;
    borg_near_monster_type(st, 7);
    assert!(!st.borg.mon.scary, "Grip stops counting as scary above level five");

    st.kills.kills[2].r_idx = race_id(b"ancient white dragon".as_slice());
    for (level, expected) in [(44, true), (45, false)] {
        st.borg.trait_[BI_CLEVEL as usize] = level;
        st.borg.mon.scary = false;
        borg_near_monster_type(st, 7);
        assert_eq!(st.borg.mon.scary, expected, "ancient dragon at level {level}");
    }

    use crate::borg_headers::borg_trait_h::{BI_SRCONF, BI_SRKAOS};
    st.kills.kills[2].r_idx = race_id(b"chaos hound".as_slice());
    st.borg.trait_[BI_CLEVEL as usize] = 50;
    for (chaos, confusion, expected) in [(0, 0, true), (1, 0, false), (0, 1, false)] {
        st.borg.trait_[BI_SRKAOS as usize] = chaos;
        st.borg.trait_[BI_SRCONF as usize] = confusion;
        st.borg.mon.scary = false;
        borg_near_monster_type(st, 7);
        assert_eq!(st.borg.mon.scary, expected, "chaos hound with resistances {chaos}/{confusion}");
    }

    st.kills.kills[2].r_idx = race_id(b"white worm mass".as_slice());
    st.borg.trait_[BI_CLEVEL as usize] = 15;
    for (breeders, expected) in [(14, false), (15, true)] {
        st.borg.mon.breeders = breeders;
        st.borg.mon.scary = false;
        borg_near_monster_type(st, 7);
        assert_eq!(st.borg.mon.scary, expected, "white worm mass with {breeders} breeders");
    }
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_locate_existing_monster(st: &mut BorgState) {
    let name = b"Grip, Farmer Maggot's Dog";
    let race = borg_guess_race_name(st, name);
    assert_eq!(engine::race_name(race as usize), name);
    st.takes.nxt = 1;
    st.kills.nxt = 3;
    let origin = loc { x: 18, y: 12 };
    for x in origin.x..=origin.x + 3 {
        st.cave.grid_mut(x, origin.y).feat = FEAT_FLOOR as u8;
    }
    for y in origin.y..=origin.y + 3 {
        st.cave.grid_mut(origin.x, y).feat = FEAT_FLOOR as u8;
    }
    st.kills.kills[1] = BorgKill {
        pos: loc { x: origin.x, y: origin.y + 3 },
        r_idx: race as u16,
        ..BorgKill::BLANK
    };
    st.kills.kills[2] = BorgKill {
        pos: loc { x: origin.x + 3, y: origin.y },
        r_idx: race as u16,
        ..BorgKill::BLANK
    };
    assert_eq!(borg_locate_kill(st, name, origin, 1), 2, "radius one still matches");
    assert!(!st.kills.kills[2].known, "radius one leaves the identity unknown");
    assert_eq!(borg_locate_kill(st, name, origin, 0), 2, "later slot wins the tie");
    assert!(st.kills.kills[2].known);
    assert!(!st.kills.kills[1].known);

    st.cave.grid_mut(origin.x + 1, origin.y).feat = FEAT_GRANITE as u8;
    assert_eq!(borg_locate_kill(st, name, origin, 0), 1, "primary pass needs a clear path");

    st.kills.kills[1] = BorgKill::BLANK;
    st.kills.kills[2].pos.x = origin.x + 20;
    assert_eq!(borg_locate_kill(st, name, origin, 0), 2, "fallback accepts distance twenty");
    st.kills.kills[2].pos.x += 1;
    assert_eq!(borg_locate_kill(st, name, origin, 0), -1, "fallback stops at distance twenty");
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_monster_tracking(st: &mut BorgState) {
    let (x, y) = (26, 12);
    let native = engine::square_monster(x, y).expect("native monster");
    let race_id = native.ridx.expect("native monster race");
    let race = engine::race(race_id as usize);
    let glyph = ScreenGlyph {
        attr: race.d_attr,
        ch: race.d_char,
    };
    let mut created = st.borg.time.now;
    st.kills.nxt = 1;
    st.kills.cnt = 0;
    st.kills.kills[1] = BorgKill::BLANK;
    st.borg.trait_[BI_ISIMAGE as usize] = 1;
    assert!(!observe_kill_diff(st, y, x));
    assert_eq!(st.kills.nxt, 1);

    st.borg.trait_[BI_ISIMAGE as usize] = 0;
    assert!(observe_kill_diff(st, y, x));
    let kill = &mut st.kills.kills[1];
    assert_eq!(i32::from(kill.m_idx), native.midx);
    assert_eq!(u32::from(kill.r_idx), race_id);
    assert_eq!(kill.when, created);
    assert_eq!(st.cave.grid(x, y).kill, 1);

    let old_x = x - 1;
    kill.pos.x = old_x;
    kill.seen = false;
    st.cave.grid_mut(x, y).kill = 0;
    st.cave.grid_mut(old_x, y).kill = 1;
    created += 1;
    st.borg.time.now = created;
    let pass = MonsterMatchPass::new(1, false);
    assert!(!observe_kill_move(
        st,
        y,
        x,
        pass,
        ScreenGlyph {
            ch: glyph.ch + 1,
            ..glyph
        }
    ));
    assert!(!observe_kill_move(
        st,
        y,
        x,
        pass,
        ScreenGlyph {
            attr: glyph.attr ^ 1,
            ..glyph
        }
    ));
    assert_eq!(st.cave.grid(old_x, y).kill, 1);
    assert!(observe_kill_move(st, y, x, pass, glyph));
    let kill = st.kills.kills[1];
    assert_eq!(kill.pos, loc { x, y });
    assert_eq!(kill.ox, old_x as u8);
    assert_eq!(kill.when, created);
    assert!(kill.seen);
    assert_eq!(st.cave.grid(old_x, y).kill, 0);
    assert_eq!(st.cave.grid(x, y).kill, 1);
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_kill_eviction(st: &mut BorgState) {
    let (x, y) = (27, 12);
    let native = engine::square_monster(x, y).expect("native kobold");
    let race_id = native.ridx.expect("native monster race");
    st.kills.nxt = 255;
    st.kills.cnt = st.kills.nxt - 1;
    for slot in 1..st.kills.nxt {
        let pos = loc {
            x: i32::from(2 + slot % 20),
            y: i32::from(2 + slot / 20),
        };
        st.kills.kills[slot as usize] = BorgKill {
            r_idx: race_id as u16,
            pos,
            ..BorgKill::BLANK
        };
        st.cave.grid_mut(pos.x, pos.y).kill = slot as u8;
    }

    let saved_rng = engine::rand_state();
    let seed = 655;
    engine::set_rand_state(true, seed);
    let victim = engine::randint0((st.kills.nxt - 1) as u32) + 1;
    let after_one_draw = engine::rand_state();
    engine::set_rand_state(true, seed);
    let old = st.kills.kills[victim as usize].pos;

    assert!(observe_kill_diff(st, y, x));
    assert_eq!(engine::rand_state(), after_one_draw);
    assert_eq!(st.kills.cnt, 254);
    assert_eq!(st.cave.grid(old.x, old.y).kill, 0);
    assert_eq!(st.cave.grid(x, y).kill, victim as u8);
    assert_eq!(
        i32::from(st.kills.kills[victim as usize].m_idx),
        native.midx
    );
    engine::set_rand_state(saved_rng.0, saved_rng.1);
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_locate_conversion(st: &mut BorgState) {
    use crate::borg_flow_take::BorgTake;

    let origin = loc { x: 18, y: 12 };
    let kind_id = |name| {
        (1..usize::from(engine::z_info().k_max))
            .find(|&index| {
                !engine::kind(index).name.is_null() && engine::kind_name(index) == name
            })
            .expect("fixture object kind") as u32
    };
    let copper = kind_id(b"copper".as_slice());
    let silver = kind_id(b"silver".as_slice());
    st.kills.nxt = 1;
    st.kills.kills[1] = BorgKill::BLANK;
    st.takes.nxt = 4;
    st.takes.cnt = 3;
    for (slot, (kidx, x, y)) in [
        (silver, 18, 12),
        (copper, 20, 12),
        (copper, 18, 14),
    ].into_iter().enumerate() {
        let slot = slot + 1;
        st.takes.takes[slot] = BorgTake { kidx, x, y, ..BorgTake::default() };
        st.cave.grid_mut(i32::from(x), i32::from(y)).take = slot as u8;
    }

    let coins = b"the creeping copper coins";
    assert_eq!(borg_locate_kill(st, coins, origin, 1), -1);
    assert_eq!(st.takes.cnt, 3, "the wrong color and distant objects remain");
    assert_eq!(borg_locate_kill(st, coins, origin, 2), -1);
    // The slot is converted before discovering that the engine square has
    // no monster. The other objects show which candidate won the search.
    assert_eq!(st.takes.cnt, 2);
    assert_eq!(st.takes.takes[1].kidx, silver);
    assert_eq!(st.takes.takes[2].kidx, copper);
    assert_eq!(st.takes.takes[3].kidx, 0, "the later matching take wins the tie");

    st.takes.nxt = 1;
    let grip = b"Grip, Farmer Maggot's Dog";
    let fang = b"Fang, Farmer Maggot's Dog";
    let fang_id = borg_guess_race_name(st, fang);
    let native = engine::square_monster(22, 12).expect("native Grip");
    st.kills.nxt = 2;
    st.kills.kills[1] = BorgKill {
        pos: loc { x: 21, y: 12 },
        r_idx: fang_id as u16,
        m_idx: native.midx as i16,
        ..BorgKill::BLANK
    };
    assert_eq!(borg_locate_kill(st, grip, origin, 4), -1, "stale native position");
    assert_eq!(st.kills.kills[1].r_idx, fang_id as u16);

    st.kills.kills[1].pos = native.grid;
    assert_eq!(borg_locate_kill(st, grip, origin, 3), -1, "outside the conversion radius");
    assert_eq!(borg_locate_kill(st, grip, origin, 4), 1, "reidentify the matching monster");
    assert_eq!(engine::race_name(st.kills.kills[1].r_idx as usize), grip);
    assert!(!st.kills.kills[1].known);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_visibility_using_live_race_grid_and_senses() {
        use crate::borg_headers::borg_trait_h::BI_MAX;
        use std::cell::RefCell;

        let mut st = BorgState::default();
        st.borg.trait_.resize(BI_MAX as usize, 0);
        st.kills.kills = vec![BorgKill::default(); 2];
        st.kills.kills[1].r_idx = 52;
        st.borg.c = loc { x: 8, y: 9 };
        st.borg.trait_[BI_INFRA as usize] = 4;
        st.borg.trait_[BI_ESP as usize] = 1;
        let target = loc { x: 10, y: 12 };
        let observed = RefCell::new(Vec::new());
        let check = |st: &BorgState, dist, info| {
            follow_visibility_with(st, 1, target,
                |from, to| {
                    assert_eq!((from.x, from.y, to.x, to.y), (8, 9, 10, 12));
                    dist
                },
                || 20,
                |pos| { assert_eq!((pos.x, pos.y), (10, 12)); info },
                |race, flag| {
                    assert_eq!(race, 52);
                    observed.borrow_mut().push(flag);
                    flag == RF_INVISIBLE || flag == RF_COLD_BLOOD
                },
            )
        };
        assert!(!check(&st, 21, BORG_OKAY | BORG_VIEW | BORG_GLOW));
        assert!(observed.borrow().is_empty());
        assert!(!check(&st, 4, BORG_VIEW | BORG_GLOW));
        assert!(observed.borrow().is_empty());
        assert!(check(&st, 4, BORG_OKAY | BORG_VIEW | BORG_GLOW));
        assert_eq!(*observed.borrow(), [RF_INVISIBLE, RF_COLD_BLOOD, RF_EMPTY_MIND, RF_WEIRD_MIND]);
        observed.borrow_mut().clear();
        st.borg.see_inv = 1;
        assert!(check(&st, 4, BORG_OKAY | BORG_VIEW | BORG_LIGHT));
        assert!(observed.borrow().is_empty());
    }

    #[test]
    fn tracked_health_matches_reference() {
        let mut monster = MonsterView {
            midx: 1,
            grid: loc { x: 0, y: 0 },
            hp: 0,
            maxhp: 0,
            m_timed: [0; crate::headers::list_mon_timed_h::MON_TMD_MAX as usize],
            mspeed: 110,
            ridx: None,
            attr: 0,
            mimics: false,
        };
        let mut kill = BorgKill::default();
        let patched = [
            (0, 0, 0, 0),
            (0, 9, 0, 90),
            (1, 13, 1, 90),
            (9, 100, 10, 90),
            (10, 100, 20, 80),
            (89, 100, 90, 10),
            (90, 100, 100, 0),
            (101, 100, 100, 0),
        ];
        let vanilla = [(0, 0, 0, 0), (0, 9, 0, 100), (1, 13, 0, 93), (101, 100, 101, -1)];
        let cases: &[_] = if cfg!(feature = "vanilla-angband") { &vanilla } else { &patched };
        for &(hp, maxhp, power, injury) in cases {
            monster.hp = hp;
            monster.maxhp = maxhp;
            set_health(&mut kill, &monster);
            assert_eq!((kill.power, kill.injury), (power, injury), "{hp}/{maxhp} HP");
        }
    }

    #[test]
    fn string_helpers_match_z_util() {
        assert!(strnieq(b"something", b"Something", 9));
        assert!(strnieq(b"It", b"It", 2));
        assert!(strnieq(b"itangast", b"It", 2));
        assert!(!strnieq(b"I", b"It", 2));
        assert!(!strnieq(b"Some", b"Something", 9));
        assert!(prefix_i(b"Ancient dragons", b"ancient dragon"));
        assert!(!prefix_i(b"ancient drag", b"ancient dragon"));
        assert!(stristr(b"Osse, Herald of Ulmo", b"herald of ulmo"));
        assert!(stristr(b"hheralD OF ULMO", b"Herald of Ulmo"));
        assert!(!stristr(b"Herald of Ulm", b"Herald of Ulmo"));
        assert!(suffix(b"x (offscreen)", b" (offscreen)"));
        assert!(!suffix(b"(offscreen)", b" (offscreen)"));
    }

    #[test]
    fn search_finds_last_le() {
        let t: Vec<Vec<u8>> = ["a", "b", "b", "c"].iter().map(|s| s.as_bytes().to_vec()).collect();
        assert_eq!(search_last_le(&t, b"b"), 2);
        assert_eq!(search_last_le(&t, b"bb"), 2);
        assert_eq!(search_last_le(&t, b"0"), 0);
        assert_eq!(search_last_le(&t, b"z"), 3);
        assert_eq!(search_last_le(&[], b"z"), 0);
    }

    fn table(names: &[(&str, u32)]) -> (Vec<Vec<u8>>, Vec<u32>) {
        let text = names.iter().map(|(n, _)| n.as_bytes().to_vec()).collect();
        let what = names.iter().map(|&(_, w)| w).collect();
        (text, what)
    }

    #[test]
    fn guess_race_name_matches_c_search() {
        let mut k = KillState::default();
        (k.unique_text, k.unique_what) = table(&[("Fang, Farmer Maggot's Dog", 5), ("Grip", 4)]);
        // sorted as the Borg sorts them: by name, then race index
        (k.normal_text, k.normal_what) =
            table(&[("cave spider", 9), ("cave spiders", 9), ("kobold", 3), ("kobold", 7), ("kobolds", 3)]);
        let ghost = 99;
        // race 3 is level 2, race 7 level 10; depth 8
        let score = |i: u32| 1000 - (if i == 7 { 10 } else { 2 } - 8i32).abs();

        let guess = |who: &[u8], score: &dyn Fn(u32) -> i32| guess_race_name(&k, who, ghost, score, |_| None);

        assert_eq!(guess(b"Grip", &score), (4, vec![]));
        assert_eq!(guess(b"The kobold", &score).0, 7);
        assert_eq!(guess(b"the kobolds", &score).0, 3);
        assert_eq!(guess(b"The cave spiders", &score).0, 9);
        let (r, notes) = guess(b"kobold", &score);
        assert_eq!((r, notes), (99, vec![b"# Assuming player ghost (kobold) (a)".to_vec()]));
        let (r, notes) = guess(b"The kobold (offscreen)", &score);
        assert_eq!(r, 7);
        assert_eq!(notes, vec![b"# Handling offscreen monster (The kobold)".to_vec()]);
        let (r, notes) = guess(b"The orc", &score);
        assert_eq!((r, notes), (99, vec![b"# Assuming player ghost (orc)(b)".to_vec()]));
        // equal scores: the scan runs backwards, the earlier entry wins ties
        let flat = |_: u32| 1000;
        assert_eq!(guess(b"The kobold", &flat).0, 3);
    }

    #[test]
    fn group_lookup_follows_unique_lookup_and_offscreen_note() {
        let mut kills = KillState::default();
        (kills.unique_text, kills.unique_what) = table(&[("3 wolves", 4)]);
        let score = |_: u32| 1000;

        let unique = guess_race_name(&kills, b"3 wolves", 99, &score, |_| panic!("unique takes priority"));
        assert_eq!(unique, (4, vec![]));
        let offscreen = guess_race_name(&kills, b"3 wolves (offscreen)", 99, &score, |subject| {
            assert_eq!(subject, b"3 wolves");
            Some(7)
        });
        assert_eq!(offscreen, (7, vec![b"# Handling offscreen monster (3 wolves)".to_vec()]));
    }

    #[test]
    fn invisible_group_checks_the_whole_subject() {
        assert!(is_invisible_group(b"3 monsters (offscreen)"));
        assert!(is_invisible_group(b"3unknown monsters"));
        assert!(!is_invisible_group(b"The monsters"));
        assert!(!is_invisible_group(b"3 wolves"));
    }

    #[test]
    fn corridor_patterns_match_c() {
        let ones = |p: &Pattern| p.array.iter().sum::<i32>();
        assert_eq!((ones(&NORTH), ones(&SOUTH), ones(&EAST), ones(&WEST)), (13, 13, 13, 13));
        assert_eq!((NORTH.dy[7], NORTH.dx[7]), (-3, 0));
        assert_eq!((SOUTH.dy[17], SOUTH.dx[17]), (3, 0));
        assert_eq!((EAST.dy[13], EAST.dx[13]), (0, 3));
        assert_eq!((WEST.dy[11], WEST.dx[11]), (0, -3));
    }

}
