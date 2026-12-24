//! Port of `borg-flow.c`: the basic things used to flow (move) around.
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
//! The flow data (`borg_data_flow/cost/hard/know/icky`), the circular flow
//! queue (`borg_flow_x/y`, `flow_head`, `flow_tail`), the temporary grid
//! list (`borg_temp_*`) and the step/door tracks live in `FlowState`.
//! C bugs kept are listed in `docs/c-bugs.md` (section 31).

use crate::borg_danger::Means;
use crate::borg_types::Dir;
use std::cell::{Ref, RefCell};
use std::ffi::CStr;

use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_danger::borg_danger;
use crate::borg_flow_stairs::StairTrack;
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_io::{borg_note, borg_note_bytes, borg_queue_direction};
use crate::borg_item_use::{borg_activate_item, borg_activate_ring, borg_equips_item, borg_equips_ring};
use crate::borg_magic::{borg_spell, borg_spell_okay, borg_spell_okay_fail};
use crate::borg_projection::borg_target;
use crate::borg_headers::borg_h::BORG_CHEST_FAIL_TOLERANCE;
use crate::borg_headers::borg_magic_h::{
    DISABLE_TRAPS_DESTROY_DOORS, ORB_OF_DRAINING, SHATTER_STONE, TURN_STONE_TO_MUD,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CRSFEAR, BI_CURHP, BI_CURSP, BI_DEV, BI_DIG, BI_DISM, BI_DISP,
    BI_FOOD, BI_IFIRE, BI_ISAFRAID, BI_ISBLIND, BI_ISCONFUSED, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT,
    BI_MAXCLEVEL, BI_MAXSP,
};
use crate::headers::list_mon_race_flags_h::RF_UNIQUE;
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_LAVA, FEAT_LESS, FEAT_NONE, FEAT_OPEN, FEAT_PASS_RUBBLE,
    FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_RUBBLE, FEAT_SECRET,
};
use crate::headers::list_tvals_h::{TV_DIGGING, TV_SHOT, TV_STAFF};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::{borg_flow_glyph, borg_flow_kill, borg_flow_misc, borg_flow_stairs, borg_flow_take};

/// Size of the circular flow queue (`AUTO_FLOW_MAX`).
pub const AUTO_FLOW_MAX: i32 = 1536;

/// Size of the temporary grid list (`AUTO_TEMP_MAX`).
pub const AUTO_TEMP_MAX: usize = 9000;

/// Digging ability needed for rubble/magma, quartz and granite/doors.
const BORG_DIG: i32 = 10;
const BORG_DIG_MOD: i32 = 20;
const BORG_DIG_HARD: i32 = 40;

/// `GOAL_DARK` / `GOAL_DIGGING` (borg-flow.h).
const GOAL_DARK: i32 = 4;
const GOAL_DIGGING: i32 = 10;

/// Size of the step/door tracks (`borg_init_flow()`).
const TRACK_SIZE: i16 = 100;

/// One `borg_data` grid map: `AUTO_MAX_Y` rows of `AUTO_MAX_X` bytes,
/// indexed `[y][x]`. Empty = not allocated (C `NULL`).
pub type BorgData = Vec<[u8; AUTO_MAX_X as usize]>;

/// ghijk  The borg will use the following ddx and ddy to search
/// d827a  for a suitable grid in an open room.
/// e4@3b
/// f615c
/// lmnop  24 grids
pub const BORG_DDX_DDD: [i16; 24] =
    [0, 0, 1, -1, 1, -1, 1, -1, 2, 2, 2, -2, -2, -2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2];
/// See `BORG_DDX_DDD`.
pub const BORG_DDY_DDD: [i16; 24] =
    [1, -1, 0, 0, 1, 1, -1, -1, -1, 0, 1, -1, 0, 1, -2, -2, -2, -2, -2, 2, 2, 2, 2, 2];

/// `(borg_ddx_ddd[i], borg_ddy_ddd[i])`; panics past the 24 offsets.
pub fn borg_ddxy_ddd(i: usize) -> (i32, i32) {
    (i32::from(BORG_DDX_DDD[i]), i32::from(BORG_DDY_DDD[i]))
}

/// borg-flow.c globals.
pub struct FlowState {
    /// `borg_flow_n` (never read, in C either)
    #[allow(dead_code)]
    pub n: i16,
    /// `borg_data_flow`: current "flow" data
    pub data_flow: BorgData,
    /// `borg_data_hard`: constant "hard" data (all 255)
    pub data_hard: BorgData,
    /// `track_step`: the Borg's steps
    pub track_step: StairTrack,
    /// `track_door`: doors the Borg closed
    pub track_door: StairTrack,
    /// `track_closed`: doors that started closed
    pub track_closed: StairTrack,
}

impl Default for FlowState {
    /// The C statics: zeroed fixed arrays, `NULL` grid maps, empty tracks.
    fn default() -> Self {
        FlowState {
            n: 0,
            data_flow: Vec::new(),
            data_hard: Vec::new(),
            track_step: StairTrack::default(),
            track_door: StairTrack::default(),
            track_closed: StairTrack::default(),
        }
    }
}

/// The flow's work (Track O3, O17): the buffers and caches a flow is built
/// with, which the donor kept in its flow globals. They are not what the
/// Borg believes or intends (that is the committed flow, `st.flow.data_flow`,
/// and the goal), but later code reads some of them, so they persist:
/// - the danger caches of the grids a flow has looked at (`borg_data_know`,
///   `borg_data_icky`), and the request to wipe them (`borg_danger_wipe`),
///   which the next [`borg_flow_clear`] serves;
/// - the latest flow map ([`FlowMap`]) and the queue's first entry
///   (`borg_flow_y[0]`, `borg_flow_x[0]`), read after a flow as its goal
///   grid (by `borg_flow_old`, the digging and the attack code);
/// - the temporary grid list (`borg_temp_*`) the selectors fill and the
///   flows and the attack code read.
///
/// The state holds it in a [`WorkSlot`]. A function that builds a flow takes
/// `&BorgState` and `&mut FlowWork`, so its signature says that it changes
/// the flow's work and nothing else; a caller that holds `&mut BorgState`
/// lends the work with [`with_work`].
pub struct FlowWork {
    /// `(borg_flow_y[0], borg_flow_x[0])`: the first entry of the flow
    /// queue as the last flow that wrote it left it. The queue and the cost
    /// map are a flow's own ([`FlowMap`], Track O O5); this entry is read
    /// after the flow (as the flow's goal grid, by `borg_flow_old`, the
    /// digging and the attack code), so it is kept here.
    pub queue_first: (u8, u8),
    /// The latest flow map (see [`FlowMap`]).
    pub latest: std::rc::Rc<std::cell::RefCell<MapData>>,
    /// `borg_data_know`: current "know" flags
    pub data_know: BorgData,
    /// `borg_data_icky`: current "icky" flags
    pub data_icky: BorgData,
    /// `borg_danger_wipe`: wipe the know and icky flags at the next flow
    pub wipe: bool,
    /// `borg_temp_n`: entries in use in the temporary grid list
    pub temp_n: i16,
    /// `borg_temp_x` (`AUTO_TEMP_MAX` entries)
    pub temp_x: Vec<u8>,
    /// `borg_temp_y`
    pub temp_y: Vec<u8>,
}

impl Default for FlowWork {
    /// The C statics: zeroed fixed arrays, `NULL` grid maps.
    fn default() -> Self {
        FlowWork {
            queue_first: (0, 0),
            latest: Default::default(),
            data_know: Vec::new(),
            data_icky: Vec::new(),
            wipe: false,
            temp_n: 0,
            temp_x: vec![0; AUTO_TEMP_MAX],
            temp_y: vec![0; AUTO_TEMP_MAX],
        }
    }
}

/// Scratch storage. Reading through the slot during an exclusive loan
/// panics, so a builder must use the work it was lent.
#[derive(Default)]
pub struct WorkSlot(RefCell<FlowWork>);

impl WorkSlot {
    /// The flow's work, when it is not lent.
    pub fn get(&self) -> Ref<'_, FlowWork> {
        self.0.try_borrow().expect("the flow work is lent (with_work)")
    }

    /// The flow's work, mutably, when it is not lent.
    pub fn get_mut(&mut self) -> &mut FlowWork {
        self.0.get_mut()
    }
}

/// Lend the flow's scratch work exclusively while the builder reads the
/// state. Later loans see the work as the builder left it.
///
/// A nested loan or a read through the slot during the loan panics.
/// The Borg's own builds abort on panic. The Cargo test harness unwinds.
pub fn with_work<R>(st: &BorgState, f: impl FnOnce(&BorgState, &mut FlowWork) -> R) -> R {
    let mut work = st.work.0.try_borrow_mut().expect("the flow work is already borrowed");
    f(st, &mut work)
}

/// One flow's cost map and queue (`borg_data_cost`, `borg_flow_x/y`,
/// `flow_head/tail`): made by [`borg_flow_clear`], filled by
/// [`borg_flow_enqueue_grid`] and [`borg_flow_spread`], read by the code
/// that follows and committed by [`borg_flow_commit`] (Track O, O5). The
/// state keeps a reference to the latest map for the one reader that does
/// not make its own: the vault flow ([`FlowMap::resume`], C bug 39), and
/// for the map wipe of `borg_forget_map`.
pub struct FlowMap {
    data: std::rc::Rc<std::cell::RefCell<MapData>>,
}

/// The data of a [`FlowMap`].
pub struct MapData {
    /// `borg_data_cost`
    pub cost: BorgData,
    /// `flow_head`: next free slot of the queue
    head: i32,
    /// `flow_tail`: next entry to dequeue
    tail: i32,
    /// `borg_flow_x`: the queue (`AUTO_FLOW_MAX` entries)
    flow_x: Vec<u8>,
    /// `borg_flow_y`
    flow_y: Vec<u8>,
}

impl Default for MapData {
    fn default() -> Self {
        MapData {
            cost: Vec::new(),
            head: 0,
            tail: 0,
            flow_x: vec![0; AUTO_FLOW_MAX as usize],
            flow_y: vec![0; AUTO_FLOW_MAX as usize],
        }
    }
}

impl FlowMap {
    /// The map the last flow left, for a flow that does not clear its own
    /// (the vault flow, C bug 39).
    pub fn resume(w: &FlowWork) -> FlowMap {
        FlowMap { data: w.latest.clone() }
    }

    /// `borg_data_cost->data[y][x]`.
    pub fn cost_at(&self, at: loc) -> u8 {
        let (y, x) = (at.y, at.x);
        self.data.borrow().cost[y as usize][x as usize]
    }

    /// `borg_data_cost->data[y][x] = v`.
    pub fn set_cost(&mut self, at: loc, v: u8) {
        let (y, x) = (at.y, at.x);
        self.data.borrow_mut().cost[y as usize][x as usize] = v;
    }
}

impl MapData {
    /// Enqueue (x, y) at the head of the circular queue (overflow drops the
    /// entry, as in C). Writes `first` when the entry goes to slot 0.
    fn enqueue(&mut self, first: &mut (u8, u8), at: loc) {
        let (y, x) = (at.y, at.x);
        /* Enqueue that entry */
        self.flow_x[self.head as usize] = x as u8;
        self.flow_y[self.head as usize] = y as u8;
        if self.head == 0 {
            *first = (y as u8, x as u8);
        }

        /* Circular queue -- memorize head */
        let old_head = self.head;

        /* Circular queue -- insert with wrap */
        self.head += 1;
        if self.head == AUTO_FLOW_MAX {
            self.head = 0;
        }

        /* Circular queue -- handle overflow (badly) */
        if self.head == self.tail {
            self.head = old_head;
        }
    }
}

impl FlowWork {
    /// `(borg_flow_y[0], borg_flow_x[0])`: the first grid enqueued by the
    /// last flow.
    pub fn first(&self) -> (i32, i32) {
        (i32::from(self.queue_first.0), i32::from(self.queue_first.1))
    }

    /// `borg_temp_x[borg_temp_n] = x; borg_temp_y[borg_temp_n] = y;
    /// borg_temp_n++;` (panics past `AUTO_TEMP_MAX`, where C overruns).
    pub fn temp_push(&mut self, at: loc) {
        let (y, x) = (at.y, at.x);
        let n = self.temp_n as usize;
        self.temp_x[n] = x as u8;
        self.temp_y[n] = y as u8;
        self.temp_n += 1;
    }

    /// `(borg_temp_y[i], borg_temp_x[i])`.
    pub fn temp_at(&self, i: usize) -> (i32, i32) {
        (i32::from(self.temp_y[i]), i32::from(self.temp_x[i]))
    }
}

/// `memcpy(dst, src, sizeof(borg_data))` (both must be allocated).
pub fn copy_data(dst: &mut BorgData, src: &BorgData) {
    assert!(!dst.is_empty() && !src.is_empty(), "borg_data not allocated");
    dst.copy_from_slice(src);
}

/// `memset(d, 0, sizeof(borg_data))` (must be allocated).
pub fn zero_data(d: &mut BorgData) {
    assert!(!d.is_empty(), "borg_data not allocated");
    for row in d.iter_mut() {
        row.fill(0);
    }
}

fn new_data(v: u8) -> BorgData {
    vec![[v; AUTO_MAX_X as usize]; AUTO_MAX_Y as usize]
}

/// `strstr(hay, needle) != NULL` on C strings.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// Check if the borg can dig.
///   check_fail = check if the spell failure rate is too high
///   feat = the type of terrain to dig
pub fn borg_can_dig(m: &Means, check_fail: bool, feat: u8) -> bool {
    let feat = u32::from(feat);

    /* No digging when hungry */
    if m.borg.tr(BI_ISHUNGRY) != 0 {
        return false;
    }

    /* some features can't be dug out */
    if feat == FEAT_PERM || feat == FEAT_LAVA || (feat < FEAT_SECRET && feat != FEAT_CLOSED) {
        return false;
    }

    let mut dig_check = if feat == FEAT_GRANITE || feat == FEAT_CLOSED || feat == FEAT_SECRET {
        BORG_DIG_HARD
    } else if feat == FEAT_QUARTZ || feat == FEAT_QUARTZ_K {
        BORG_DIG_MOD
    } else {
        BORG_DIG
    };

    /*
     * try digging even if it is hard when out of moves - without twitching,
     * the check is twenty over the threshold so this still prevents trying
     * the impossible
     */
    let twitch = i32::from(m.borg.times_twitch);
    if twitch > 10 {
        dig_check -= (twitch - 10).min(19);
    }

    let weapon_swap = m.trait_swap.weapon_swap;
    if (weapon_swap != 0
        && m.borg.tr(BI_DIG) >= dig_check
        && u32::from(m.items.items[(weapon_swap - 1) as usize].tval) == TV_DIGGING)
        || m.borg.tr(BI_DIG) >= dig_check + 20
    {
        return true;
    }

    if (feat == FEAT_RUBBLE || feat == FEAT_PASS_RUBBLE) && m.borg.tr(BI_ISWEAK) == 0 {
        return true;
    }

    if check_fail {
        if borg_spell_okay_fail(m, TURN_STONE_TO_MUD, 40)
            || borg_spell_okay_fail(m, SHATTER_STONE, 40)
            || borg_equips_item(m, m.act.stone_to_mud, true)
            || borg_equips_ring(m, m.item_val.sv_ring_digging)
        {
            return true;
        }
    } else if borg_spell_okay(m, TURN_STONE_TO_MUD)
        || borg_spell_okay(m, SHATTER_STONE)
        || borg_equips_item(m, m.act.stone_to_mud, false)
        || borg_equips_ring(m, m.item_val.sv_ring_digging)
    {
        return true;
    }

    false
}

/// Clear the "flow" information: a new flow's map.
pub fn borg_flow_clear(flow: &FlowState, w: &mut FlowWork) -> FlowMap {
    /* Reset the "cost" fields */
    assert!(!flow.data_hard.is_empty(), "borg_data not allocated");
    let data = MapData { cost: flow.data_hard.clone(), ..MapData::default() };
    let map = FlowMap { data: std::rc::Rc::new(std::cell::RefCell::new(data)) };
    w.latest = map.data.clone();

    /* Wipe costs and danger */
    if w.wipe {
        /* Wipe the "know" flags */
        zero_data(&mut w.data_know);

        /* Wipe the "icky" flags */
        zero_data(&mut w.data_icky);

        /* Wipe complete */
        w.wipe = false;
    }

    /* Start over (a new map's queue is empty) */
    map
}

/// The "Increase bravery" chain: how much danger a grid may have before it
/// is marked "icky".
fn flow_fear(borg: &crate::borg::Borg) -> i32 {
    let b = &borg;
    let avoidance = i32::from(b.avoidance);
    let mut fear = 0;

    /* Increase bravery */
    if b.tr(BI_MAXCLEVEL) == 50 {
        fear = avoidance * 5 / 10;
    }
    if b.tr(BI_MAXCLEVEL) != 50 {
        fear = avoidance * 3 / 10;
    }
    if b.mon.scary {
        fear = avoidance * 2;
    }
    if b.mon.unique != 0 && b.status.vault && b.tr(BI_MAXCLEVEL) == 50 {
        fear = avoidance * 3;
    }
    if b.mon.scary && b.tr(BI_CLEVEL) <= 5 {
        fear = avoidance * 3;
    }
    if b.goal.ignoring {
        fear = avoidance * 5;
    }
    if b.time.now - b.time.level > 5000 {
        fear = avoidance * 25;
    }
    if b.tr(BI_FOOD) == 0 {
        fear = avoidance * 100;
    }

    /* Normal in town */
    if b.tr(BI_CLEVEL) == 0 {
        fear = avoidance * 3 / 10;
    }

    fear
}

/// Is any in-bounds neighbour of (x, y) holding a monster?
fn monster_adjacent(cave: &crate::borg_cave::CaveState, game: &crate::game_view::LiveGame, at: loc) -> bool {
    let (x, y) = (at.x, at.y);
    /* Scan the neighbors */
    for ii in 0..8 {
        /* Neighbor grid */
        let xx = x + i32::from(crate::knowledge::ddx_ddd(ii));
        let yy = y + i32::from(crate::knowledge::ddy_ddd(ii));

        /* only on legal grids */
        if !game.in_bounds_fully(loc { x: xx, y: yy }) {
            continue;
        }

        /* Make sure no monster is on this grid, which is
         * adjacent to the grid on which, I am thinking about
         * stepping.
         */
        if cave.grid(loc { x: xx, y: yy }).kill != 0 {
            return true;
        }
    }
    false
}

/// The grid tests of `borg_flow_spread()` before the icky/know/danger
/// checks: `true` if the flow may not enter `ag` at (x, y).
fn spread_blocked(
    borg: &crate::borg::Borg,
    ag: &BorgGrid,
    at: loc,
    avoid: bool,
    tunneling: bool,
    twitchy: bool,
) -> bool {
    let (x, y) = (at.x, at.y);
    let b = &borg;
    let feat = u32::from(ag.feat);

    /* Avoid "wall" grids (not doors) unless tunneling*/
    /* HACK depends on FEAT order, kinda evil */
    if !tunneling && (feat >= FEAT_SECRET && feat != FEAT_PASS_RUBBLE && feat != FEAT_LAVA) {
        return true;
    }

    /* Avoid "perma-wall" grids */
    if feat == FEAT_PERM {
        return true;
    }

    /* Avoid "Lava" grids (for now) */
    if feat == FEAT_LAVA && b.tr(BI_IFIRE) == 0 {
        return true;
    }

    /* Avoid unknown grids (if requested or retreating)
     * unless twitchy.  In which case, explore it
     */
    if (avoid || b.status.desperate) && feat == FEAT_NONE && !twitchy {
        return true;
    }

    /* flowing into monsters */
    if ag.kill != 0 {
        /* Avoid if Desperate */
        if b.status.desperate {
            return true;
        }

        /* Avoid if afraid */
        if b.tr(BI_ISAFRAID) != 0 {
            return true;
        }

        /* Avoid if low level, unless twitchy */
        if !twitchy && b.tr(BI_FOOD) >= 2 && b.tr(BI_MAXCLEVEL) < 5 {
            return true;
        }
    }

    /* Avoid shop entry points if I am not heading to that shop */
    let avoid_shop = if cfg!(feature = "vanilla-angband") {
        y != b.c.y && x != b.c.x
    } else {
        y != b.c.y || x != b.c.x
    };
    if b.goal.shop.is_some()
        && crate::knowledge::feat_is_shop(i32::from(ag.feat))
        && i32::from(ag.store) != i32::from(b.goal.shop_raw())
        && avoid_shop
    {
        return true;
    }

    /* Avoid Traps if low level-- unless brave */
    if ag.trap && !ag.glyph && !twitchy {
        /* Do not disarm when you could end up dead */
        if b.tr(BI_CURHP) < 60 {
            return true;
        }

        /* Do not disarm when clumsy */
        /* since traps can be physical or magical, gotta check both */
        if b.tr(BI_DISP) < 30 && b.tr(BI_CLEVEL) < 20 {
            return true;
        }
        if b.tr(BI_DISP) < 45 && b.tr(BI_CLEVEL) < 10 {
            return true;
        }
        if b.tr(BI_DISM) < 30 && b.tr(BI_CLEVEL) < 20 {
            return true;
        }
        if b.tr(BI_DISM) < 45 && b.tr(BI_CLEVEL) < 10 {
            return true;
        }

        /* NOTE:  Traps are tough to deal with as a low
         * level character.  If any modifications are made above,
         * then the same changes must be made to borg_flow_direct()
         * and borg_flow_interesting()
         */
    }

    false
}

/// Spread a "flow" from the "destination" grids outwards
///
/// We fill in the "cost" field of every grid that the player can
/// "reach" with the number of steps needed to reach that grid,
/// if the grid is "reachable", and otherwise, with "255", which
/// is the largest possible value that can be stored in a byte.
///
/// Thus, certain grids which are actually "reachable" but only by
/// a path which is at least 255 steps in length will thus appear
/// to be "unreachable", but this is not a major concern.
///
/// We use the "flow" array as a "circular queue", and thus we must
/// be careful not to allow the "queue" to "overflow".  This could
/// only happen with a large number of distinct destination points,
/// each several units away from every other destination point, and
/// in a dungeon with no walls and no dangerous monsters.  But this
/// is technically possible, so we must check for it just in case.
///
/// We do not need a "priority queue" because the cost from grid to
/// grid is always "one" and we process them in order.  If we did
/// use a priority queue, this function might become unusably slow,
/// unless we reactivated the "room building" code.
///
/// We handle both "walls" and "danger" by marking every grid which
/// is "impassible", due to either walls, or danger, as "ICKY", and
/// marking every grid which has been "checked" as "KNOW", allowing
/// us to only check the wall/danger status of any grid once.  This
/// provides some important optimization, since many "flows" can be
/// done before the "ICKY" and "KNOW" flags must be reset.
///
/// Note that the "borg_enqueue_grid()" function should refuse to
/// enqueue "dangerous" destination grids, but does not need to set
/// the "KNOW" or "ICKY" flags, since having a "cost" field of zero
/// means that these grids will never be queued again.  In fact,
/// the "borg_enqueue_grid()" function can be used to enqueue grids
/// which are "walls", such as "doors" or "rubble".
///
/// This function is extremely expensive, and is a major bottleneck
/// in the code, due more to internal processing than to the use of
/// the "borg_danger()" function, especially now that the use of the
/// "borg_danger()" function has been optimized several times.
///
/// The "optimize" flag allows this function to stop as soon as it
/// finds any path which reaches the player, since in general we are
/// looking for paths to destination grids which the player can take,
/// and we can stop this function as soon as we find any usable path,
/// since it will always be as short a path as possible.
///
/// We queue the "children" in reverse order, to allow any "diagonal"
/// neighbors to be processed first, since this may boost efficiency.
///
/// Note that we should recalculate "danger", and reset all "flows"
/// if we notice that a wall has disappeared, and if one appears, we
/// must give it a maximal cost, and mark it as "icky", in case it
/// was currently included in any flow.
///
/// If a "depth" is given, then the flow will only be spread to that
/// depth, note that the maximum legal value of "depth" is 250.
///
/// "Avoid" flag means the borg will not move onto unknown grids,
/// nor to Monster grids if borg_desperate is set.
///
/// "Sneak" will have the borg avoid grids which are adjacent to a monster.
pub fn borg_flow_spread(
    st: &BorgState,
    w: &mut FlowWork,
    map: &mut FlowMap,
    depth: i32,
    mut optimize: bool,
    avoid: bool,
    tunneling: bool,
    stair_idx: Option<crate::borg_types::StairIdx>,
    sneak: bool,
) {
    let data = map.data.clone();
    let mut m = data.borrow_mut();
    let mut o = 0;

    /* Default starting points */
    let mut origin_y = st.borg.c.y;
    let mut origin_x = st.borg.c.x;

    /* Is the borg moving under boosted bravery? */
    let twitchy = i32::from(st.borg.avoidance) > st.borg.tr(BI_CURHP);

    /* Use the closest stair for calculation distance (cost) from the stair to
     * the goal */
    if let Some(stair) = stair_idx.filter(|_| st.borg.tr(BI_CLEVEL) < 15) {
        origin_y = st.stairs.less.y[stair.ix()];
        origin_x = st.stairs.less.x[stair.ix()];
        optimize = false;
    }

    /* Now process the queue */
    while m.head != m.tail {
        /* Extract the next entry */
        let x1 = i32::from(m.flow_x[m.tail as usize]);
        let y1 = i32::from(m.flow_y[m.tail as usize]);

        /* Circular queue -- dequeue the next entry */
        m.tail += 1;
        if m.tail == AUTO_FLOW_MAX {
            m.tail = 0;
        }

        /* Cost (one per movement grid) */
        let n = i32::from(m.cost[y1 as usize][x1 as usize]) + 1;

        /* New depth */
        if n > o {
            /* Optimize (if requested) */
            if optimize && n > i32::from(m.cost[origin_y as usize][origin_x as usize]) {
                break;
            }

            /* Limit depth */
            if n > depth {
                break;
            }

            /* Save */
            o = n;
        }

        /* Queue the "children" */
        for i in 0..8 {
            /* Neighbor grid */
            let x = x1 + i32::from(crate::knowledge::ddx_ddd(i));
            let y = y1 + i32::from(crate::knowledge::ddy_ddd(i));

            /* only on legal grids */
            if !st.game.in_bounds_fully(loc { x: x, y: y }) {
                continue;
            }

            /* Skip "reached" grids */
            if i32::from(m.cost[y as usize][x as usize]) <= n {
                continue;
            }

            /* Access the grid */
            let ag = *st.cave.grid(loc { x: x, y: y });

            /* The grid I am thinking about is adjacent to a monster */
            if sneak && !st.borg.status.desperate && !twitchy && monster_adjacent(&st.cave, &st.game, loc { x: x, y: y }) {
                continue;
            }

            if spread_blocked(&st.borg, &ag, loc { x: x, y: y }, avoid, tunneling, twitchy) {
                continue;
            }

            /* Ignore "icky" grids */
            if w.data_icky[y as usize][x as usize] != 0 {
                continue;
            }

            /* Analyze every grid once (unless this mode skips the danger
             * check) */
            let ignores_danger = borg_flow_ignores_danger(&st.borg);
            if w.data_know[y as usize][x as usize] == 0
                && (cfg!(feature = "vanilla-angband") || !ignores_danger)
            {
                /* Mark as known */
                w.data_know[y as usize][x as usize] = 1;

                if !ignores_danger {
                    /* Get the danger */
                    let p = borg_danger(st, loc { y: y, x: x }, 1, true, false);

                    /* Increase bravery */
                    let fear = flow_fear(&st.borg);

                    /* Dangerous grid */
                    if p > fear {
                        /* Mark as icky */
                        w.data_icky[y as usize][x as usize] = 1;

                        /* Ignore this grid */
                        continue;
                    }
                }
            }

            /* Save the flow cost */
            m.cost[y as usize][x as usize] = n as u8;

            /* Enqueue that entry */
            m.enqueue(&mut w.queue_first, loc { y: y, x: x });
        }
    }

    /* Forget the flow info */
    m.head = 0;
    m.tail = 0;
}

/// Do the flows of the current mode skip the danger check
/// (`borg_flow_ignores_danger`)?
///
/// Retreating flows and digging flows deliberately go
/// through grids whatever their danger. A grid they pass has therefore not
/// been checked, and must not be remembered as checked: a later flow in the
/// normal mode would otherwise accept it without ever assessing its danger.
fn borg_flow_ignores_danger(borg: &crate::borg::Borg) -> bool {
    borg.status.desperate || borg.status.digging
}

/// Enqueue a fresh (legal) starting grid, if it is safe.
pub fn borg_flow_enqueue_grid(st: &BorgState, w: &mut FlowWork, map: &mut FlowMap, at: loc) {
    let (y, x) = (at.y, at.x);
    let data = map.data.clone();
    let mut m = data.borrow_mut();
    /* Avoid icky grids */
    if w.data_icky[y as usize][x as usize] != 0 {
        return;
    }

    /* Unknown */
    let ignores_danger = borg_flow_ignores_danger(&st.borg);
    if w.data_know[y as usize][x as usize] == 0
        && (cfg!(feature = "vanilla-angband") || !ignores_danger)
    {
        /* Mark as known */
        w.data_know[y as usize][x as usize] = 1;

        /* Mark dangerous grids as icky */

        /* Get the danger */
        let p = borg_danger(st, loc { y: y, x: x }, 1, true, false);

        /* Increase bravery */
        let fear = flow_fear(&st.borg);

        /* Dangerous grid */
        if p > fear && !ignores_danger {
            /* Icky */
            w.data_icky[y as usize][x as usize] = 1;

            /* Avoid */
            return;
        }
    }

    /* Only enqueue a grid once */
    if m.cost[y as usize][x as usize] == 0 {
        return;
    }

    /* Save the flow cost (zero) */
    m.cost[y as usize][x as usize] = 0;

    /* Enqueue that entry */
    m.enqueue(&mut w.queue_first, loc { y: y, x: x });
}

/// Commit the current "flow".
pub fn borg_flow_commit(st: &mut BorgState, map: &FlowMap, who: &CStr, why: i32) -> bool {
    flow_commit(st, map, Some(who.to_bytes()), why)
}

/// `borg_flow_commit(who, why)` with `who` possibly `NULL` (no note).
pub fn flow_commit(st: &mut BorgState, map: &FlowMap, who: Option<&[u8]>, why: i32) -> bool {
    if !note_flow_commit(&st.log, map.cost_at(st.borg.c), who) {
        return false;
    }

    copy_data(&mut st.flow.data_flow, &map.data.borrow().cost);
    st.borg.goal.flow(why as i16);
    true
}

/// A reachable flow logs its commit before the first step is attempted.
fn note_flow_commit(log: &crate::borg_io::NoteLog, cost: u8, who: Option<&[u8]>) -> bool {
    if cost >= 250 {
        return false;
    }

    if let Some(who) = who {
        let mut msg = b"# Flowing toward ".to_vec();
        msg.extend_from_slice(who);
        msg.extend_from_slice(format!(" at cost {cost}").as_bytes());
        borg_note_bytes(log, &msg);
    }
    true
}

/// `borg_init_flow()`: allocate the grid maps (`borg_data_hard` all 255)
/// and the tracks, then the stair, glyph and misc flow data.
pub fn borg_init_flow(st: &mut BorgState) {
    borg_free_flow(st);

    /*** Grid data ***/
    st.flow.data_flow = new_data(0);
    let w = st.work.get_mut();
    w.latest = std::rc::Rc::new(std::cell::RefCell::new(MapData { cost: new_data(0), ..MapData::default() }));

    /* Prepare "borg_data_hard" */
    st.flow.data_hard = new_data(255);
    let w = st.work.get_mut();
    w.data_know = new_data(0);
    w.data_icky = new_data(0);

    /* Track Steps */
    st.flow.track_step.init(TRACK_SIZE);

    /* Track doors closed by borg */
    st.flow.track_door.init(TRACK_SIZE);

    /* Track closed doors on map */
    st.flow.track_closed.init(TRACK_SIZE);

    borg_flow_stairs::borg_init_flow_stairs(st);
    borg_flow_glyph::borg_init_flow_glyph(st);
    borg_flow_misc::borg_init_flow_misc(st);
}

/// `borg_free_flow()`.
pub fn borg_free_flow(st: &mut BorgState) {
    borg_flow_misc::borg_free_flow_misc(st);
    borg_flow_glyph::borg_free_flow_glyph(st);
    borg_flow_stairs::borg_free_flow_stairs(st);

    st.flow.track_closed.free();
    st.flow.track_door.free();
    st.flow.track_step.free();

    st.flow.data_flow = Vec::new();
    let w = st.work.get_mut();
    w.latest = Default::default();
    w.data_icky = Vec::new();
    w.data_know = Vec::new();
    st.flow.data_hard = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_flow_misc::GOAL_RECOVER;

    const RECOVERY_KIND: i16 = GOAL_RECOVER as i16;

    /// What continuing a flow left, for [`continue_both_ways`].
    #[derive(Debug, PartialEq)]
    struct Continued {
        acted: bool,
        kind: i16,
        aimed: (i32, i32),
        antisummon: crate::borg::BorgTime,
        in_shop: bool,
        takes: i16,
        take_east: u8,
        notes: Vec<String>,
        cmds: Vec<crate::borg_execute::Command>,
    }

    /// `flow_continue` and the executor leave the answer, the state, the
    /// Borg's notes (the message log's order) and the commands
    /// `borg_flow_old` leaves (Track O3, O21b).
    fn continue_both_ways(why: i32, setup: impl Fn(&mut BorgState)) -> Continued {
        let run = |records: bool| {
            let mut st = crate::test_state::warrior_in_a_room();
            setup(&mut st);
            /* only the notes this flow writes */
            let before = st.log.pending().len();
            let mut rng = crate::rng::QuickRng { value: 7 };
            let acted = if records { flow_continue(&st, why, &mut rng) } else { borg_flow_old(&mut st, why, &mut rng) };
            /* the step's own records, and (continued) the rest */
            crate::borg_execute::apply_records(&mut st);
            let g = st.borg.goal.g;
            Continued {
                acted: acted,
                kind: st.borg.goal.type_0,
                aimed: (g.x, g.y),
                antisummon: st.borg.time.antisummon,
                in_shop: st.borg.in_shop,
                takes: st.takes.cnt,
                take_east: st.cave.grid(loc { x: 51, y: 30 }).take,
                notes: st.log.pending()[before..].to_vec(),
                cmds: st.cmds.recorded(),
            }
        };
        let old = run(false);
        assert_eq!(old, run(true));
        old
    }

    /// The flow leads east, from the Borg's grid (50,30) to (51,30).
    fn flow_east(st: &mut BorgState) {
        for row in st.flow.data_flow.iter_mut() {
            row.fill(9);
        }
        st.flow.data_flow[30][50] = 5;
        st.flow.data_flow[30][51] = 1;
    }

    #[test]
    fn a_continued_flow_records_what_borg_flow_old_writes() {
        /* another flow's goal: nothing happens */
        assert!(!continue_both_ways(GOAL_DIGGING, |st| st.borg.goal.flow(GOAL_DARK as i16)).acted);

        /* no step at all (the map around the Borg is unknown), on the grid
         * dug to: the anti-summon mark, then the goal is cancelled */
        let c = continue_both_ways(GOAL_DIGGING, |st| {
            st.borg.goal.flow(GOAL_DIGGING as i16);
            st.borg.time.now = 123;
            st.work.get_mut().queue_first = (30, 50);
        });
        assert_eq!((c.acted, c.kind, c.antisummon), (false, 0, 123));

        /* a step south-east into a wall the Borg cannot dig, on the grid
         * dug to (diagonal: a digging flow takes no straight step next to
         * it): the step forgets the goal, so the mark is not set (#560
         * review, S1) */
        let c = continue_both_ways(GOAL_DIGGING, |st| {
            st.borg.goal.flow(GOAL_DIGGING as i16);
            st.borg.time.now = 123;
            st.work.get_mut().queue_first = (30, 50);
            for row in st.flow.data_flow.iter_mut() {
                row.fill(9);
            }
            st.flow.data_flow[30][50] = 5;
            st.flow.data_flow[31][51] = 1;
            st.cave.grid_mut(loc { x: 51, y: 31 }).feat = crate::headers::list_terrain_h::FEAT_GRANITE as u8;
        });
        assert_eq!((c.acted, c.kind, c.aimed, c.antisummon, c.cmds.len()), (false, 0, (51, 31), 0, 0));

        /* a step down the flow onto the floor east */
        let c = continue_both_ways(GOAL_DIGGING, |st| {
            st.borg.goal.flow(GOAL_DIGGING as i16);
            st.borg.in_shop = true;
            flow_east(st);
        });
        assert_eq!((c.acted, c.aimed, c.in_shop, c.cmds.len()), (true, (51, 30), false, 1));

        /* a step onto an object east: both notes, in order, the take goal
         * wiped and the object forgotten (#560 review, S1) */
        let c = continue_both_ways(crate::borg_flow_take::GOAL_TAKE.into(), |st| {
            st.core.cfg[crate::borg_headers::borg_h::BORG_VERBOSE as usize] = 1;
            st.borg.goal.flow(crate::borg_flow_take::GOAL_TAKE);
            flow_east(st);
            st.takes.takes[1] = crate::borg_flow_take::BorgTake { kidx: crate::borg_types::KindIdx(1), x: 51, y: 30, ..Default::default() };
            st.takes.cnt = 1;
            st.takes.nxt = 2;
            st.cave.grid_mut(loc { x: 51, y: 30 }).take = 1;
        });
        assert_eq!((c.acted, c.kind, c.takes, c.take_east, c.cmds.len()), (true, 0, 0, 0, 1));
        assert_eq!(c.notes.len(), 2, "{:?}", c.notes);
        assert!(c.notes[0].starts_with("# Walking onto and deleting a '") && c.notes[1].starts_with("# Forgetting an object '"), "{:?}", c.notes);
    }

    /// A continued flow's records come in the donor's order: the aim
    /// first, then the step's own writes (#564 review).
    #[test]
    fn a_continued_flow_records_the_aim_before_the_steps_writes() {
        use crate::borg_execute::Record;
        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.goal.flow(GOAL_DIGGING as i16);
        flow_east(&mut st);
        let east = loc { x: 51, y: 30 };
        st.cave.grid_mut(east).trap = true;
        let mut rng = crate::rng::QuickRng { value: 7 };
        assert!(flow_continue(&st, GOAL_DIGGING, &mut rng));
        assert_eq!(st.cmds.records(), vec![
            Record::Goal(crate::borg_goal::GoalChange::Aim(east)),
            Record::QueueDirection(crate::borg_types::Dir(6)),
            Record::TrapGone(east),
        ]);
    }

    #[test]
    fn an_unreachable_recovery_flow_leaves_the_previous_flow_in_place() {
        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.goal.flow(GOAL_DARK as i16);
        let previous_costs = st.flow.data_flow.clone();
        let map = with_work(&st, |st, work| borg_flow_clear(&st.flow, work));
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(!flow_start(&st, &map, b"Recover Grid", GOAL_RECOVER, &mut rng));
        assert!(st.cmds.records().is_empty());
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(st.log.pending().len(), before);
        crate::borg_execute::apply_records(&mut st);
        assert_eq!(st.borg.goal.type_0, GOAL_DARK as i16);
        assert!(st.flow.data_flow == previous_costs);
    }

    #[test]
    fn a_recovery_flow_records_the_commit_before_its_first_step() {
        use crate::borg_goal::GoalChange;

        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        st.borg.goal.flow(GOAL_DARK as i16);
        let previous_cost = st.flow.data_flow[30][50];
        let east = loc { x: 51, y: 30 };
        let west = loc { x: 49, y: 30 };
        let mut map = with_work(&st, |st, work| borg_flow_clear(&st.flow, work));
        map.set_cost(st.borg.c, 2);
        map.set_cost(east, 1);
        map.set_cost(west, 1);
        st.cave.grid_mut(east).trap = true;
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(flow_start(&st, &map, b"Recover Grid", GOAL_RECOVER, &mut rng));
        // The donor draws once for the second equal-cost town step.
        // Seed 7 rolls 1 from randint0(2), keeping the east step.
        assert_eq!(rng.value, 0xcc6c_5534);
        assert_eq!(st.borg.goal.type_0, GOAL_DARK as i16);
        assert_eq!(st.flow.data_flow[30][50], previous_cost);
        assert!(st.cave.grid(east).trap);
        let records = st.cmds.records();
        assert!(matches!(&records[0], Record::FlowCommit { costs, kind: RECOVERY_KIND } if costs[30][50] == 2 && costs[30][51] == 1));
        assert_eq!(records[1..], [
            Record::Goal(GoalChange::Aim(east)),
            Record::QueueDirection(Dir(6)),
            Record::TrapGone(east),
        ]);
        assert_eq!(st.cmds.recorded(), [Command::Disarm]);
        assert_eq!(&st.log.pending()[before..], ["# Flowing toward Recover Grid at cost 2", "# Disarming a trap"]);

        map.set_cost(east, 250);
        crate::borg_execute::apply_records(&mut st);
        assert_eq!(st.flow.data_flow[30][51], 1);
        assert_eq!(st.borg.goal.type_0, RECOVERY_KIND);
        assert_eq!(st.borg.goal.g, east);
        assert!(!st.cave.grid(east).trap);
    }

    #[test]
    fn a_recovery_flow_keeps_its_committed_map_when_the_step_fails() {
        use crate::borg_goal::GoalChange;

        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.goal.flow(GOAL_DARK as i16);
        st.borg.trait_[BI_DIG as usize] = 0;
        let east = loc { x: 51, y: 30 };
        let mut map = with_work(&st, |st, work| borg_flow_clear(&st.flow, work));
        map.set_cost(st.borg.c, 2);
        map.set_cost(east, 1);
        st.cave.grid_mut(east).feat = FEAT_GRANITE as u8;
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(!flow_start(&st, &map, b"Recover Grid", GOAL_RECOVER, &mut rng));
        let records = st.cmds.records();
        assert!(matches!(&records[0], Record::FlowCommit { kind: RECOVERY_KIND, .. }));
        // A recovery step considers digging and forgets the goal when it
        // cannot dig. A dark step skips that check and only forgets on exit.
        assert_eq!(records[1..], [
            Record::Goal(GoalChange::Aim(east)),
            Record::Goal(GoalChange::Forget),
            Record::Goal(GoalChange::Forget),
        ]);
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(&st.log.pending()[before..], ["# Flowing toward Recover Grid at cost 2"]);

        crate::borg_execute::apply_records(&mut st);
        assert_eq!(st.flow.data_flow[30][51], 1);
        assert_eq!(st.borg.goal.g, east);
        assert_eq!(st.borg.goal.type_0, 0);
    }

    #[test]
    fn ddd_tables_match_c() {
        let c_x: [i16; 24] =
            [0, 0, 1, -1, 1, -1, 1, -1, 2, 2, 2, -2, -2, -2, -2, -1, 0, 1, 2, -2, -1, 0, 1, 2];
        let c_y: [i16; 24] =
            [1, -1, 0, 0, 1, 1, -1, -1, -1, 0, 1, -1, 0, 1, -2, -2, -2, -2, -2, 2, 2, 2, 2, 2];
        assert_eq!(BORG_DDX_DDD, c_x);
        assert_eq!(BORG_DDY_DDD, c_y);
    }

    #[test]
    fn queue_wraps_and_drops_on_overflow() {
        let f = FlowWork::default();
        assert_eq!(f.temp_x.len(), 9000);
        let mut m = MapData::default();
        let mut first = (0, 0);
        assert_eq!(m.flow_x.len(), 1536);
        for i in 0..AUTO_FLOW_MAX + 10 {
            m.enqueue(&mut first, loc { y: i % 60, x: i % 190 });
        }
        /* The last slot before the tail is never used */
        assert_eq!(m.head, AUTO_FLOW_MAX - 1);
        /* Slot 0 is the first grid enqueued */
        assert_eq!(first, (0, 0));
        m.tail = 5;
        m.head = AUTO_FLOW_MAX - 1;
        m.enqueue(&mut first, loc { y: 7, x: 8 });
        assert_eq!(m.head, 0);
        assert_eq!((m.flow_y[AUTO_FLOW_MAX as usize - 1], m.flow_x[AUTO_FLOW_MAX as usize - 1]), (7, 8));
        /* A wrap writes slot 0 again: the queue's first entry follows it */
        m.tail = 3;
        m.enqueue(&mut first, loc { y: 9, x: 10 });
        assert_eq!(first, (9, 10));
    }

    #[test]
    fn temp_list_truncates_like_c() {
        let mut f = FlowWork::default();
        f.temp_push(loc { y: 65, x: 300 });
        assert_eq!((f.temp_n, f.temp_at(0)), (1, (65, 44)));
    }

    #[test]
    fn data_helpers() {
        let mut a = new_data(255);
        let mut b = new_data(0);
        b[3][4] = 7;
        copy_data(&mut a, &b);
        assert_eq!((a[3][4], a[0][0], a.len()), (7, 0, 66));
        zero_data(&mut a);
        assert!(a.iter().all(|r| r.iter().all(|&v| v == 0)));
    }

    #[test]
    fn contains_is_strstr() {
        assert!(contains(b"Small wooden chest", b"chest"));
        assert!(!contains(b"Ruined chest", b"chests"));
        assert!(contains(b"abc", b""));
    }
}

#[cfg(test)]
mod engine_free_tests {
    //! Flows on the test state (Track O2, O15): a lit 11 x 7 room (floor
    //! x 45..=55, y 27..=33) with the Borg at (50, 30), a level 10 warrior
    //! on dungeon level 5. Every step costs one, diagonals included, so a
    //! flow's cost in an open room is the Chebyshev distance to its goal.
    use super::{borg_flow_clear, borg_flow_enqueue_grid, borg_flow_spread, flow_commit, FlowMap};
    use crate::borg_execute::Command;
    use crate::state::BorgState;
    use crate::test_state::{add_monster, warrior_in_a_room};
    use crate::test_tables::FLOATING_EYE;
    use crate::headers::z_type_h::loc;

    const GOAL_MISC: i32 = 3;

    fn chebyshev(at: loc, gat: loc) -> i32 {
        let (x, y) = (at.x, at.y);
        let (gx, gy) = (gat.x, gat.y);
        (x - gx).abs().max((y - gy).abs())
    }

    /// A flow spread from (gx, gy) over the whole map, as the flows to a
    /// grid spread one (depth 250, not optimized, unknown grids allowed).
    fn flow_to(st: &mut BorgState, gat: loc) -> FlowMap {
        let (gx, gy) = (gat.x, gat.y);
        let mut map = crate::borg_flow::with_work(st, |st, w| borg_flow_clear(&st.flow, w));
        crate::borg_flow::with_work(st, |st, w| borg_flow_enqueue_grid(st, w, &mut map, crate::headers::z_type_h::loc { y: gy, x: gx }));
        crate::borg_flow::with_work(st, |st, w| borg_flow_spread(st, w, &mut map, 250, false, false, false, None, false));
        map
    }

    #[test]
    fn in_an_open_room_the_cost_is_the_chebyshev_distance() {
        let mut st = warrior_in_a_room();
        let map = flow_to(&mut st, loc { x: 54, y: 28 });
        for y in 27..=33 {
            for x in 45..=55 {
                assert_eq!(i32::from(map.cost_at(crate::headers::z_type_h::loc { y: y, x: x })), chebyshev(loc { x: x, y: y }, loc { x: 54, y: 28 }), "at ({x}, {y})");
            }
        }
        // the granite walls are never entered: their cost stays 255
        for x in 44..=56 {
            assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: 26, x: x }), 255);
            assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: 34, x: x }), 255);
        }
    }

    #[test]
    fn a_shallow_flow_stops_at_its_depth() {
        let mut st = warrior_in_a_room();
        let map = crate::borg_flow::with_work(&mut st, |st, w| {
            let mut map = borg_flow_clear(&st.flow, w);
            borg_flow_enqueue_grid(st, w, &mut map, crate::headers::z_type_h::loc { y: 28, x: 54 });
            borg_flow_spread(st, w, &mut map, 2, false, false, false, None, false);
            map
        });
        for y in 27..=33 {
            for x in 45..=55 {
                let d = chebyshev(loc { x: x, y: y }, loc { x: 54, y: 28 });
                let want = if d <= 2 { d } else { 255 };
                assert_eq!(i32::from(map.cost_at(crate::headers::z_type_h::loc { y: y, x: x })), want, "at ({x}, {y})");
            }
        }
    }

    /// A flow from (45, 33) with a floating eye at (50, 32), by a Borg
    /// with `food` rations of food.
    fn flow_past_an_eye(food: i32) -> (BorgState, FlowMap) {
        let mut st = warrior_in_a_room();
        add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 50, 32, 11, true);
        st.borg.trait_[crate::borg_headers::borg_trait_h::BI_FOOD as usize] = food;
        let map = flow_to(&mut st, loc { x: 45, y: 33 });
        (st, map)
    }

    #[test]
    fn a_fed_borg_flows_around_a_floating_eye() {
        // The eye's paralysing gaze is 200 of danger on the grids next to
        // it, none farther (borg_danger's tests). A fed level 10
        // warrior's fear allows 3/10 of its avoidance (flow_fear), far
        // less than 200: those grids are marked icky and not entered. The
        // eye's grid and the one below it are never examined: each of their
        // neighbours is icky, the eye's or a wall.
        let (st, map) = flow_past_an_eye(5);
        assert!(i32::from(st.borg.avoidance) * 3 / 10 < 200);
        for y in 31..=33 {
            for x in 49..=51 {
                assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: y, x: x }), 255, "at ({x}, {y})");
                let hidden = x == 50 && y >= 32;
                assert_eq!(st.work.get().data_icky[y as usize][x as usize], u8::from(!hidden), "at ({x}, {y})");
                assert_eq!(st.work.get().data_know[y as usize][x as usize], u8::from(!hidden), "at ({x}, {y})");
            }
        }
        // The Borg's grid, two grids from the eye, keeps its distance (5):
        // the way west along row 30, then down to (45, 33), avoids them.
        assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: 30, x: 50 }), 5);
    }

    #[test]
    fn a_borg_without_food_braves_the_eye() {
        // With no food the fear is a hundred times the avoidance
        // (flow_fear: the Borg must reach food whatever the danger), more
        // than 200: nothing is icky and the costs are the open room's.
        let (st, map) = flow_past_an_eye(0);
        assert!(i32::from(st.borg.avoidance) * 100 > 200);
        for y in 27..=33 {
            for x in 45..=55 {
                assert_eq!(i32::from(map.cost_at(crate::headers::z_type_h::loc { y: y, x: x })), chebyshev(loc { x: x, y: y }, loc { x: 45, y: 33 }), "at ({x}, {y})");
                assert_eq!(st.work.get().data_icky[y as usize][x as usize], 0);
            }
        }
    }

    #[test]
    fn a_commit_takes_the_flow_and_its_goal() {
        let mut st = warrior_in_a_room();
        let map = flow_to(&mut st, loc { x: 54, y: 28 });
        assert!(flow_commit(&mut st, &map, Some(b"a test"), GOAL_MISC));
        assert_eq!(i32::from(st.borg.goal.type_0), GOAL_MISC);
        assert_eq!(st.flow.data_flow[30][50], 4);
        assert_eq!(st.log.pending(), vec!["# Flowing toward a test at cost 4".to_string()]);
    }

    #[test]
    fn no_commit_to_a_goal_out_of_reach() {
        // A goal in the unknown east of the room, with unknown grids
        // avoided: the flow enters no grid, the Borg's grid keeps cost
        // 255, and the commit fails. (A goal in a wall is enqueued all the
        // same, so that a flow can reach a door or rubble.)
        let mut st = warrior_in_a_room();
        let map = crate::borg_flow::with_work(&mut st, |st, w| {
            let mut map = borg_flow_clear(&st.flow, w);
            borg_flow_enqueue_grid(st, w, &mut map, crate::headers::z_type_h::loc { y: 30, x: 60 });
            borg_flow_spread(st, w, &mut map, 250, false, true, false, None, false);
            map
        });
        assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: 30, x: 50 }), 255);
        assert_eq!(map.cost_at(crate::headers::z_type_h::loc { y: 30, x: 60 }), 0);
        assert!(!flow_commit(&mut st, &map, None, GOAL_MISC));
        assert_eq!(st.borg.goal.type_0, 0);
    }

    /// The step the committed flow takes from the Borg's grid.
    fn step_to(gat: loc) -> Vec<Command> {
        let (gx, gy) = (gat.x, gat.y);
        let mut st = warrior_in_a_room();
        let map = flow_to(&mut st, loc { x: gx, y: gy });
        assert!(flow_commit(&mut st, &map, None, GOAL_MISC));
        let mut rng = crate::rng::QuickRng { value: 1 };
        assert!(crate::borg_flow::borg_flow_old(&mut st, GOAL_MISC, &mut rng));
        st.cmds.recorded()
    }

    #[test]
    fn the_step_goes_down_the_flow() {
        // (53, 27) is three east and three north: only the north-east
        // neighbour (51, 29) is at cost 2, the others at 3 or more.
        assert_eq!(step_to(loc { x: 53, y: 27 }), vec![Command::Move(crate::borg_types::Dir(9))]);
    }

    #[test]
    fn below_the_town_a_tie_takes_the_first_direction_of_the_scan() {
        // (54, 30) is due east: the neighbours east, north-east and
        // south-east are all at cost 3. In the dungeon the scan keeps the
        // first of equal grids, in the order south, north, east, west,
        // then the diagonals (ddd): east.
        assert_eq!(step_to(loc { x: 54, y: 30 }), vec![Command::Move(crate::borg_types::Dir(6))]);
    }
}

// The parts of this module (Track O2, O14).
mod borg_flow_step;
#[allow(unused_imports)]
pub use borg_flow_step::*;
