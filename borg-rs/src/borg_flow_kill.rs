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
use crate::borg_fight_attack::{
    borg_attack_aux_launch_score,
    borg_attack_aux_spell_bolt_score, FightScratch,
};
use crate::borg_io::borg_note_bytes;
use crate::borg_magic::{borg_primarily_caster, borg_spell_okay};
use crate::borg_projection::{borg_distance, borg_los, borg_projectable};
use crate::borg_update::Detect;
use crate::borg_util::{borg_sort, TextWhat};
use crate::cctype::c_toupper;
use crate::engine;
use crate::borg_headers::borg_fight_attack_h::{BORG_ATTACK_MISSILE, BORG_ATTACK_NETHER};
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_VERBOSE};
use crate::borg_headers::borg_magic_h::{
    MAGIC_MISSILE, NETHER_BOLT, ORB_OF_DRAINING, SHATTER_STONE, TURN_STONE_TO_MUD,
};
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_APHASE, BI_CDEPTH, BI_CLASS, BI_CLEVEL, BI_CRSFEAR, BI_CURSP, BI_ESP,
    BI_FOOD, BI_INFRA, BI_ISAFRAID, BI_ISCONFUSED, BI_ISHUNGRY, BI_ISIMAGE, BI_ISWEAK, BI_LIGHT,
    BI_MAXCLEVEL, BI_RPOIS, BI_SINV, BI_SPEED, BI_SRBLIND, BI_SRCONF, BI_SRDARK, BI_SRKAOS,
    BI_SRLITE, BI_SRNTHR,
};
use crate::headers::list_mon_race_flags_h::{
    RF_ATTR_CLEAR, RF_ATTR_MULTI, RF_CHAR_CLEAR, RF_COLD_BLOOD, RF_EMPTY_MIND, RF_EVIL,
    RF_GROUP_AI, RF_INVISIBLE, RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_MOVE, RF_PASS_WALL,
    RF_QUESTOR, RF_UNIQUE, RF_WEIRD_MIND,
};
use crate::headers::list_mon_spells_h::{
    RSF_BR_CHAO, RSF_MAX, RSF_NONE, RSF_S_AINU, RSF_S_ANIMAL, RSF_S_DEMON, RSF_S_DRAGON,
    RSF_S_HI_DEMON, RSF_S_HI_DRAGON, RSF_S_HI_UNDEAD, RSF_S_HOUND, RSF_S_HYDRA, RSF_S_KIN,
    RSF_S_MONSTER, RSF_S_MONSTERS, RSF_S_SPIDER, RSF_S_UNDEAD, RSF_S_UNIQUE, RSF_S_WRAITH,
};
use crate::headers::list_mon_timed_h::{MON_TMD_CONF, MON_TMD_FEAR, MON_TMD_STUN};
use crate::headers::list_terrain_h::{
    FEAT_FLOOR, FEAT_GRANITE, FEAT_MAGMA, FEAT_MORE, FEAT_NONE, FEAT_PERM, FEAT_QUARTZ_K,
};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::{borg_flow, borg_flow_misc};

/// `GOAL_KILL`, `GOAL_DIGGING` (borg-flow.h)
const GOAL_KILL: i16 = 1;
const GOAL_DIGGING: i32 = 10;

/// `CLASS_*` (list-class.h order)
const CLASS_MAGE: i32 = 1;
const CLASS_PRIEST: i32 = 3;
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
    pub r_idx: crate::borg_types::RaceIdx,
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
    pub m_idx: crate::borg_types::MonIdx,
}

impl BorgKill {
    /// An all-zero record (`memset(kill, 0, sizeof(borg_kill))`).
    pub const BLANK: BorgKill = BorgKill {
        r_idx: crate::borg_types::RaceIdx(0),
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
        m_idx: crate::borg_types::MonIdx(0),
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
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> i32 {
    borg.time.now.wrapping_sub(t)
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf_has(r_idx: crate::borg_types::RaceIdx, flag: u32) -> bool {
    crate::knowledge::race_flag_has(r_idx, flag)
}

/// `rsf_has(r_info[r_idx].spell_flags, flag)`
fn rsf_has(r_idx: crate::borg_types::RaceIdx, flag: u32) -> bool {
    let r = crate::knowledge::race(r_idx);
    crate::knowledge::flag_has(&r.spell_flags, flag as i32)
}

/// `borg_note(...)` from byte pieces (race names are raw bytes).
fn note(log: &crate::borg_io::NoteLog, parts: &[&[u8]]) {
    let msg: Vec<u8> = parts.concat();
    borg_note_bytes(&log, &msg);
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
fn screen_hgt_wid(game: &crate::game_view::GameView) -> (i32, i32) {
    let t = game.term();
    (
        (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height,
        (t.wid - t.col_map - 1) / t.tile_width,
    )
}

/// The race name to show (`borg_race_name`): adds safeguards against
/// player ghosts or dead monsters.
pub fn borg_race_name(r_idx: crate::borg_types::RaceIdx) -> &'static CStr {
    // Paranoia
    if r_idx == crate::borg_types::RaceIdx::default() {
        return c"dead monster";
    }

    // "player ghosts"
    if r_idx.ix() + 1 >= usize::from(crate::knowledge::z_info().r_max) {
        return c"player ghost";
    }

    crate::knowledge::race_name_cstr(r_idx)
}

/// `borg_race_name(r_idx)` as bytes.
fn race_name(r_idx: crate::borg_types::RaceIdx) -> &'static [u8] {
    borg_race_name(r_idx).to_bytes()
}

// ---------------------------------------------------------------------------
// Updating monster records

/// The parts shared by `borg_update_kill_new` and `borg_update_kill_old`
/// after the hit points.
fn set_timed_flags(kill: &mut BorgKill, m: &crate::game_view::MonsterView) {
    // Is it sleeping
    kill.awake = m.m_timed[MON_TMD_SLEEP] == 0;

    // Is it afraid
    kill.afraid = m.m_timed[MON_TMD_FEAR as usize] != 0;

    // Is it confused
    kill.confused = m.m_timed[MON_TMD_CONF as usize] != 0;

    // Is it stunned
    kill.stunned = m.m_timed[MON_TMD_STUN as usize] != 0;
}

/// Estimate health using the same ten segments as the game's health bar.
fn set_health(kill: &mut BorgKill, m: &crate::game_view::MonsterView) {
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
pub(crate) fn load_spells(kill: &mut BorgKill) {
    let r = crate::knowledge::race(kill.r_idx);
    kill.spell_flags[0] = u32::from(r.spell_flags[0]);
    kill.spell_flags[1] = u32::from(r.spell_flags[1]);
    kill.spell_flags[2] = u32::from(r.spell_flags[2]);

    // Extract the spells
    let mut num = 0usize;
    for k in (RSF_NONE + 1)..RSF_MAX {
        if crate::knowledge::flag_has(&r.spell_flags, k as i32) {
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
    if u32::from(kill.r_idx.0) == st.borg.id.morgoth {
        let (screen_hgt, screen_wid) = screen_hgt_wid(&st.game);
        st.borg.mon.morgoth_panel.y =
            morgoth_panel(kill.pos.y, borg_panel_hgt(&st.game), DUNGEON_HGT, screen_hgt);
        st.borg.mon.morgoth_panel.x =
            morgoth_panel(kill.pos.x, borg_panel_wid(&st.game), DUNGEON_WID, screen_wid);
    }

    // Force the monster to be sitting on a floor
    // grid unless that monster can pass through walls
    let pass_wall = rf_has(kill.r_idx, RF_PASS_WALL);
    let g = st.cave.grid_mut(kill.pos);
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
fn monster_at(pos: loc) -> crate::game_view::MonsterView {
    engine::square_monster(pos.x, pos.y).expect("no monster under a tracked kill (C NULL dereference)")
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

/// Create a kill at the given location (`borg_create_kill`)
pub fn borg_create_kill(st: &mut BorgState, who: &[u8], c: loc, rng: &mut dyn crate::rng::Draw) -> i32 {
    let r_idx = borg_guess_race_name(&st.borg, &st.kills, &st.log, who);
    borg_new_kill(st, crate::borg_types::RaceIdx(r_idx as u16), c, rng)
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
fn note_monster_id(st: &mut BorgState, name: &[u8], ridx: crate::borg_types::RaceIdx) {
    let id = &mut st.borg.id;
    if name == b"Morgoth, Lord of Darkness" {
        id.morgoth = u32::from(ridx.0);
    }
    if name == b"Sauron, the Sorcerer" {
        id.sauron = u32::from(ridx.0);
    }
    if name == b"The Tarrasque" {
        id.tarrasque = u32::from(ridx.0);
    }
    if name == b"squint-eyed rogue" {
        id.squint_eyed_rogue = u32::from(ridx.0);
    }
    if prefix(name, b"Grip") {
        id.grip = u32::from(ridx.0);
    }
    if prefix(name, b"Fang") {
        id.fang = u32::from(ridx.0);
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
            *slot = u32::from(ridx.0);
        }
    }
    if stristr(name, b"Herald of Ulmo") {
        id.osse = u32::from(ridx.0);
    }
    if name == b"drolem" {
        id.drolem = u32::from(ridx.0);
    }
}

/// Build the sorted unique and normal name tables
/// (`borg_init_monster_names`), and note the race ids used in the code.
fn borg_init_monster_names(st: &mut BorgState) {
    let r_max = u32::from(crate::knowledge::z_info().r_max.wrapping_sub(1));

    // *** Parse "unique" monster names ***
    let mut text: Vec<Vec<u8>> = Vec::new();
    let mut what: Vec<i16> = Vec::new();

    // Collect "unique" monsters
    for i in 1..r_max {
        let r = crate::knowledge::race(crate::borg_types::RaceIdx(i as u16));

        // Skip non-monsters
        if r.name.is_none() {
            continue;
        }

        // mark off any monster ids that are used in the code
        note_monster_id(st, crate::knowledge::race_name(crate::borg_types::RaceIdx(i as u16)), r.ridx);

        // Skip non-unique monsters
        if !rf_has(crate::borg_types::RaceIdx(i as u16), RF_UNIQUE) {
            continue;
        }

        assert!(text.len() < NAMES_MAX, "C overflows text[1024]");
        text.push(massage(crate::knowledge::race_name(crate::borg_types::RaceIdx(i as u16))));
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
        let r = crate::knowledge::race(crate::borg_types::RaceIdx(i as u16));

        // Skip non-monsters
        if r.name.is_none() {
            continue;
        }

        // Skip unique monsters
        if rf_has(crate::borg_types::RaceIdx(i as u16), RF_UNIQUE) {
            continue;
        }

        assert!(text.len() < NAMES_MAX, "C overflows text[1024]");
        text.push(massage(crate::knowledge::race_name(crate::borg_types::RaceIdx(i as u16))));
        what.push(i as i16);
        if let Some(plural) = crate::knowledge::race_plural(crate::borg_types::RaceIdx(i as u16)) {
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

    let r_max = usize::from(crate::knowledge::z_info().r_max);

    // Count racial appearances
    st.kills.race_count = vec![0; r_max];

    // Count racial deaths
    st.kills.race_death = vec![0; r_max];

    // *** XXX XXX XXX Hack -- Cheat ***

    // Extract dead uniques (patch 0121: the test was inverted, which
    // marked non-uniques with max_num 0; it now seeds the dead-unique
    // table with the uniques)
    for i in 1..(r_max as i32 - 1) {
        let r = crate::knowledge::race(crate::borg_types::RaceIdx(i as u16));

        // Skip non-monsters
        if r.name.is_none() {
            continue;
        }

        // Skip non-uniques
        /* (the stock Borg skips the uniques instead, 0121, #502) */
        if rf_has(crate::borg_types::RaceIdx(i as u16), RF_UNIQUE) == cfg!(feature = "vanilla-angband") {
            continue;
        }

        // Mega-Hack -- Access "dead unique" list
        if engine::race_max_num(i as usize) == 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracked_health_matches_reference() {
        let mut monster = crate::game_view::MonsterView {
            midx: crate::borg_types::MonIdx(1),
            grid: loc { x: 0, y: 0 },
            hp: 0,
            maxhp: 0,
            m_timed: [0; crate::headers::list_mon_timed_h::MON_TMD_MAX as usize],
            slow_level: 0,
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
            (1, 12, 1, 90),
            (9, 100, 10, 90),
            (10, 100, 20, 80),
            (89, 100, 90, 10),
            (90, 100, 100, 0),
            (101, 100, 100, 0),
        ];
        let vanilla = [(0, 0, 0, 0), (0, 9, 0, 100), (1, 13, 0, 93), (1, 12, 0, 92), (101, 100, 101, -1)];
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

// The parts of this module (Track O2, O14).
mod borg_flow_kill_records;
#[allow(unused_imports)]
pub use borg_flow_kill_records::*;
mod borg_flow_kill_locate;
#[allow(unused_imports)]
pub use borg_flow_kill_locate::*;
mod borg_flow_kill_flow;
#[allow(unused_imports)]
pub use borg_flow_kill_flow::*;
mod borg_flow_kill_near;
#[allow(unused_imports)]
pub use borg_flow_kill_near::*;
