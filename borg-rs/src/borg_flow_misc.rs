//! Port of `borg-flow-misc.c`: misc movement (flow) routines.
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
//! The store door locations (`track_shop_x/y`), the mineral veins with
//! treasure (`track_vein`) and the spastic search target (`spastic_x/y`)
//! live in `FlowMiscState`. The flow core is `borg_flow`.
//! C bugs kept are listed in `docs/c-bugs.md` (section 39).

use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::AUTO_LIGHT_MAX;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_danger::{borg_danger, borg_danger_one_kill};
use crate::borg_escape::{borg_allow_teleport, borg_safe_to_phase, borg_shadow_shift};
use crate::borg_flow::{
    borg_can_dig, borg_flow_clear, borg_flow_commit, borg_flow_enqueue_grid, borg_flow_old,
    borg_flow_spread, flow_commit,
};
use crate::borg_flow_stairs::{borg_flow_cost_stair, StairTrack};
use crate::borg_io::{borg_keypress, borg_note, KC_ENTER};
use crate::borg_item_use::{borg_activate_item, borg_read_scroll};
use crate::borg_magic::{borg_primarily_caster, borg_spell_fail};
use crate::borg_projection::{borg_distance, borg_los};
use crate::borg_update::Detect;
use crate::borg_headers::borg_magic_h::{PHASE_DOOR, PORTAL};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_GOLD, BI_IFIRE, BI_ISAFRAID, BI_ISCUT,
    BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISSTUN, BI_ISWEAK, BI_LIGHT, BI_MAXHP, BI_MAXSP,
};
use crate::headers::list_mon_race_flags_h::{RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_MOVE, RF_PASS_WALL};
use crate::headers::list_player_flags_h::PF_COMBAT_REGEN;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_GRANITE, FEAT_LAVA, FEAT_LESS, FEAT_MAGMA, FEAT_MAGMA_K,
    FEAT_MORE, FEAT_NONE, FEAT_OPEN, FEAT_PASS_RUBBLE, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE, FEAT_SECRET,
};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::floor_items::Check as FloorCheck;
use crate::track_r::recovery_flow::{Cell as RecoveryCell, Check as RecoveryCheck, Shapes};
use crate::track_r::rest_safety::Check as RestCheck;
use crate::track_r::local_navigation::{DirectionInput, Directions, ShopEntry};
use crate::track_r::twitchy::{Cell as TwitchyCell, Draw as TwitchyDraw, Method as TwitchyMethod, Methods as TwitchyMethods, Move as TwitchyMove};
use crate::track_r::secret_door_flow::{
    Check as SecretCheck, Evidence as SecretEvidence, Grid as SecretGrid, SearchScore,
};
use crate::track_r::terrain_flow::{Check as TerrainCheck, Plan as TerrainPlan, Route as TerrainRoute};
use crate::track_r::navigation::{ExplorationLeash, RouteLeash};
use crate::engine;

/// Goals (borg-flow.h).
const GOAL_TAKE: i32 = 2;
const GOAL_MISC: i32 = 3;
const GOAL_XTRA: i32 = 5;
const GOAL_VAULT: i32 = 8;
const GOAL_RECOVER: i32 = 9;

/// `BORG_GLOW` (borg-cave.h grid info bit).
const BORG_GLOW: u16 = 0x02;

/// Number of store doors tracked (`borg_init_flow_misc()`).
const TRACK_SHOP_SIZE: usize = 9;

/// `track_vein` allocation size (`borg_init_flow_misc()`).
const TRACK_VEIN_SIZE: i16 = 100;

/// borg-flow-misc.c globals and file statics.
#[derive(Default)]
pub struct FlowMiscState {
    /// `track_shop_x`: the store doors (9 entries, empty = NULL)
    pub track_shop_x: Vec<i32>,
    /// `track_shop_y`
    pub track_shop_y: Vec<i32>,
    /// `track_vein`: the mineral veins with treasure (the same
    /// `struct borg_track` as the stair lists; C `num`/`size` semantics)
    pub track_vein: StairTrack,
    /// `spastic_x`: the grid the Borg flows to, to search (0 = none)
    pub spastic_x: u8,
    /// `spastic_y`
    pub spastic_y: u8,
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `SCREEN_HGT`, `SCREEN_WID` (ui-term.h)
fn screen_hgt_wid() -> (i32, i32) {
    let t = engine::term_geometry();
    (
        (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height,
        (t.wid - t.col_map - 1) / t.tile_width,
    )
}

/// `I2D(dir)`: the key of a direction.
fn i2d(dir: i32) -> keycode_t {
    (dir + i32::from(b'0')) as keycode_t
}

fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// The index of the farthest up staircase in `track_less` (the first of
/// equally far ones), or -1 (the "Check distance away from stairs" loop).
fn farthest_up_stair(st: &BorgState) -> i32 {
    let mut b_j = -1;
    let mut b_stair = -1;

    /* Check for an existing "up stairs" */
    let mut i = 0;
    while i < i32::from(st.stairs.less.num) {
        let x = st.stairs.less.x[i as usize];
        let y = st.stairs.less.y[i as usize];

        /* How far is the nearest up stairs */
        let j = engine::distance(st.borg.c, loc { x, y });

        /* skip the closer ones */
        if !track_r::terrain_flow_check(TerrainCheck::FarthestStair { best: b_j, distance: j }, b_j < j) {
            i += 1;
            continue;
        }

        /* track it */
        b_j = j;
        b_stair = i;
        i += 1;
    }
    b_stair
}

/// Commit the flow, then take a step only when the commit succeeds.
fn finish_flow(st: &mut BorgState, who: &std::ffi::CStr, why: i32) -> (bool, bool) {
    let committed = borg_flow_commit(st, who, why);
    let moved = committed && borg_flow_old(st, why);
    (committed, moved)
}

fn finish_terrain_flow(
    st: &mut BorgState, route: TerrainRoute, native: TerrainPlan, viewable: bool, goal: i32,
) -> bool {
    let plan = track_r::terrain_flow_plan(route, native.range, viewable, native);
    borg_flow_spread(st, plan.range, true, plan.avoid_unknown, false, -1, false);
    let label = match route {
        TerrainRoute::Vein => c"vein",
        TerrainRoute::Light => c"a lighted area",
        TerrainRoute::Vault => c"vault excavation",
    };
    let (committed, moved) = finish_flow(st, label, goal);
    track_r::observe(Effect::TerrainFlow { route, committed, moved });
    moved
}

/// Enqueue the `borg_temp_*` grids in list order.
fn enqueue_temp(st: &mut BorgState) {
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        /* Enqueue the grid */
        let (y, x) = st.flow.temp_at(i as usize);
        borg_flow_enqueue_grid(st, y, x);
        i += 1;
    }
}

/// Do a "reverse" flow from the player outwards
pub fn borg_flow_reverse(
    st: &mut BorgState,
    depth: i32,
    optimize: bool,
    avoid: bool,
    tunneling: bool,
    stair_idx: i32,
    sneak: bool,
) {
    /* Clear the flow codes */
    borg_flow_clear(st);

    /* Enqueue the player's grid */
    borg_flow_enqueue_grid(st, st.borg.c.y, st.borg.c.x);

    /* Spread, but do NOT optimize */
    borg_flow_spread(st, depth, optimize, avoid, tunneling, stair_idx, sneak);
}

/// Get the borgs "leash"
/// This is the distance from the stairs the borg can explore before
/// returning to the stairs and trying to explore in anohter direction.
/// The leash is different for exploring vs trying to get something.
pub fn borg_get_leash(st: &BorgState, pick_up: bool) -> i32 {
    let level = st.borg.tr(BI_CLEVEL);
    let depth = if pick_up { 0 } else { st.borg.tr(BI_CDEPTH) };
    let twitch = i32::from(st.borg.times_twitch);
    let mut native = 250;
    if (pick_up && level < 20) || (!pick_up && depth >= level - 5) {
        native = level * 3 + 9;
    }
    if twitch > 21 {
        native += twitch;
    }
    track_r::exploration_leash(ExplorationLeash { pickup: pick_up, level, depth, twitch }, native)
}

/// Check a floor grid for "happy" status
///
/// These grids are floor grids which contain stairs, or which
/// are non-corners in corridors, or which are directly adjacent
/// to pillars, or grids which we have stepped on before.
///  Stairs are good because they can be used to leave
/// the level.  Corridors are good because you can back into them
/// to avoid groups of monsters and because they can be used for
/// escaping.  Pillars are good because while standing next to a
/// pillar, you can walk "around" it in two different directions,
/// allowing you to retreat from a single normal monster forever.
/// Stepped on grids are good because they likely stem from an area
/// which has been cleared of monsters.
pub fn borg_happy_grid_bold(st: &BorgState, y: i32, x: i32) -> bool {
    if !track_r::recovery_flow_check(
        RecoveryCheck::Bounds { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
        || !(y >= AUTO_MAX_Y - 2 || y <= 2 || x >= AUTO_MAX_X - 2 || x <= 2),
    ) {
        return false;
    }

    let ag = st.cave.grid(x, y);
    let feat = u32::from(ag.feat);
    let stairs = feat == FEAT_LESS || feat == FEAT_MORE;
    let glyph = ag.glyph;
    if track_r::recovery_flow_check(RecoveryCheck::Anchor { stairs, glyph }, || stairs || glyph) {
        return true;
    }

    let lava = feat == FEAT_LAVA;
    let immune = lava && st.borg.tr(BI_IFIRE) != 0;
    let weak = (!lava || immune) && st.borg.tr(BI_ISWEAK) != 0;
    let lit = (!lava || immune) && !weak && st.borg.tr(BI_LIGHT) != 0;
    let elapsed = if lit { borg_timer(st, st.borg.time.level) } else { 0 };
    if !track_r::recovery_flow_check(
        RecoveryCheck::Mood { lava, immune, weak, lit, elapsed },
        || (!lava || immune) && !weak && lit && elapsed < 2_000,
    ) {
        return false;
    }

    use RecoveryCell::{Floor as F, Wall as W};
    const NATIVE_SHAPES: Shapes = Shapes(&[
        &[F(-1, 0), F(1, 0), W(0, -1), W(0, 1), W(1, -1), W(1, 1), W(-1, -1), W(-1, 1)],
        &[F(0, -1), F(0, 1), W(-1, 0), W(1, 0), W(1, -1), W(1, 1), W(-1, -1), W(-1, 1)],
        &[F(-1, 0), F(1, 0), W(0, -1), W(0, 1)],
        &[F(0, -1), F(0, 1), W(-1, 0), W(1, 0)],
        &[W(-1, 0), F(-1, -1), F(-1, 1), F(-2, 0)],
        &[W(1, 0), F(1, -1), F(1, 1), F(2, 0)],
        &[W(0, 1), F(-1, 1), F(1, 1), F(0, 2)],
        &[W(0, -1), F(-1, -1), F(1, -1), F(0, -2)],
    ]);
    if track_r::recovery_flow_shapes(|| NATIVE_SHAPES).0.iter().any(|shape| {
        shape.iter().all(|cell| match *cell {
            F(dy, dx) => borg_cave_floor_bold(st, y + dy, x + dx),
            W(dy, dx) => !borg_cave_floor_bold(st, y + dy, x + dx),
        })
    }) {
        return true;
    }

    let t = &st.flow.track_step;
    (0..i32::from(t.num)).any(|index| {
        t.y[index as usize] == y && t.x[index as usize] == x
            && track_r::recovery_flow_check(RecoveryCheck::RecentStep { index }, || index < 25)
    })
}

fn needs_recovery_flow(st: &BorgState) -> bool {
    let b = &st.borg;
    let bounce = i32::from(b.antibounce_count);
    let level = if bounce <= 500 { b.tr(BI_CLEVEL) } else { 0 };
    if !track_r::recovery_flow_check(
        RecoveryCheck::Recovery { bounce, level }, || bounce <= 500 && level > 5,
    ) {
        return false;
    }

    let caster = borg_primarily_caster();
    let hp = b.tr(BI_CURHP);
    let max_hp = b.tr(BI_MAXHP);
    let healthy_hp = hp > max_hp / 3;
    let mana = (caster && healthy_hp).then(|| (b.tr(BI_CURSP), b.tr(BI_MAXSP)));
    let healthy_mana = mana.is_none_or(|(current, maximum)| current > maximum / 4 || maximum == 0);
    let ailments = healthy_hp && healthy_mana
        && (b.tr(BI_ISCUT) != 0 || b.tr(BI_ISSTUN) != 0 || b.tr(BI_ISHEAVYSTUN) != 0 || b.tr(BI_ISAFRAID) != 0);
    if !track_r::recovery_flow_check(
        RecoveryCheck::Need { hp, max_hp, mana, ailments },
        || !(healthy_hp && healthy_mana && !ailments),
    ) {
        return false;
    }

    let fleeing = b.goal.fleeing;
    let hungry = !fleeing && b.tr(BI_ISHUNGRY) != 0;
    track_r::recovery_flow_check(RecoveryCheck::Ready { fleeing, hungry }, || !fleeing && !hungry)
}

/// Flow to a safe grid in order to rest properly.
pub fn borg_flow_recover(st: &mut BorgState, dist: i32) -> bool {
    if !needs_recovery_flow(st) {
        return false;
    }
    st.flow.temp_n = 0;
    let radius = track_r::recovery_flow_radius(|| 25);
    let mut y = st.borg.c.y - radius;
    while y < st.borg.c.y + radius {
        let mut x = st.borg.c.x - radius;
        while x < st.borg.c.x + radius {
            if recover_grid_ok(st, y, x) {
                st.flow.temp_push(y, x);
            }
            x += 1;
        }
        y += 1;
    }

    let count = st.flow.temp_n;
    if count == 0 {
        return false;
    }
    borg_flow_clear(st);
    enqueue_temp(st);
    borg_flow_spread(st, dist, false, true, false, -1, false);
    let (committed, moved) = finish_flow(st, c"Recover Grid", GOAL_RECOVER);
    track_r::observe(Effect::RecoveryFlow { count, committed, moved });
    moved
}

fn recover_grid_ok(st: &mut BorgState, y: i32, x: i32) -> bool {
    if !engine::square_in_bounds(x, y) || (y == st.borg.c.y && x == st.borg.c.x) {
        return false;
    }
    let distance = engine::distance(st.borg.c, loc { x, y });
    if !track_r::recovery_flow_check(RecoveryCheck::RecoveryDistance { distance }, || distance >= 7)
        || !borg_happy_grid_bold(st, y, x)
    {
        return false;
    }

    let feat = u32::from(st.cave.grid(x, y).feat);
    let wall = feat >= FEAT_SECRET;
    let passable_rubble = feat == FEAT_PASS_RUBBLE;
    track_r::recovery_flow_check(
        RecoveryCheck::RestSurface { wall, passable_rubble }, || !wall || passable_rubble,
    ) && borg_check_rest(st, y, x)
}

/// Prepare to "flow" towards mineral veins with treasure
pub fn borg_flow_vein(st: &mut BorgState, viewable: bool, nearness: i32) -> bool {
    let leash = borg_get_leash(st, true);

    let known = st.flow_misc.track_vein.num != 0;
    let gold = if known { st.borg.tr(BI_GOLD) } else { 0 };
    if !track_r::terrain_flow_check(TerrainCheck::Vein { known, gold }, known && gold < 100_000) {
        return false;
    }

    let twitch = i32::from(st.borg.times_twitch);
    let native = if twitch > 21 { FEAT_MAGMA_K } else { FEAT_QUARTZ_K };
    let min_feat = track_r::terrain_flow_rock(twitch, native as u8);
    if !borg_can_dig(st, true, min_feat) {
        return false;
    }

    /* Nothing yet */
    st.flow.temp_n = 0;

    /* Check distance away from stairs, used later */
    let b_stair = farthest_up_stair(st);

    /* Scan the vein list */
    let mut i = 0;
    while i < i32::from(st.flow_misc.track_vein.num) {
        /* Access the location */
        let x = st.flow_misc.track_vein.x[i as usize];
        let y = st.flow_misc.track_vein.y[i as usize];
        i += 1;

        /* Get the grid */
        let ag = *st.cave.grid(x, y);

        let visible = ag.info & BORG_VIEW != 0;
        if !track_r::floor_item_check(FloorCheck::View { requested: viewable, visible }, || !viewable || visible) {
            continue;
        }

        borg_flow_clear(st);
        let level = if nearness > 5 { st.borg.tr(BI_CLEVEL) } else { 0 };
        if track_r::route_leash(RouteLeash::PickupProbe { nearness, level }, || nearness > 5 && level < 20) {
            let cost = borg_flow_cost_stair(st, y, x, b_stair);
            if !track_r::route_leash(RouteLeash::InRange { cost, limit: leash }, || cost <= leash) {
                continue;
            }
        }
        /* Careful -- Remember it */
        st.flow.temp_push(y, x);
    }

    /* Nothing to mine */
    if st.flow.temp_n == 0 {
        return false;
    }

    /* Clear the flow codes */
    borg_flow_clear(st);

    /* Look for something to take */
    enqueue_temp(st);

    finish_terrain_flow(st, TerrainRoute::Vein, TerrainPlan { range: nearness, avoid_unknown: !viewable }, viewable, GOAL_TAKE)
}

fn native_secret_evidence(nb: &[BorgGrid; 8]) -> SecretEvidence {
    if !nb[..4].iter().any(|grid| u32::from(grid.feat) >= FEAT_GRANITE) {
        return SecretEvidence::Reject;
    }
    let mut cardinal = 0;
    for grid in &nb[..4] {
        let f = u32::from(grid.feat);
        if f == FEAT_RUBBLE {
            continue;
        }
        if (FEAT_SECRET..=FEAT_GRANITE).contains(&f) || f == FEAT_OPEN || f == FEAT_BROKEN || f == FEAT_CLOSED {
            cardinal += 1;
        }
    }
    let mut diagonal = 0;
    for grid in &nb[4..] {
        let f = u32::from(grid.feat);
        if f != FEAT_RUBBLE && f >= FEAT_SECRET {
            diagonal += 1;
        }
    }
    if diagonal < 2 || nb.iter().any(|grid| grid.kill != 0) {
        return SecretEvidence::Reject;
    }
    SecretEvidence::Support { cardinal, diagonal }
}

fn spastic_value(st: &BorgState, nb: &[BorgGrid; 8], xtra: u8, cost: i32, bored: bool) -> Option<i32> {
    let observed = nb.map(|grid| SecretGrid { feature: u32::from(grid.feat), occupied: grid.kill != 0 });
    let SecretEvidence::Support { cardinal, diagonal } =
        track_r::secret_door_evidence(observed, native_secret_evidence(nb))
    else {
        return None;
    };
    let elapsed = borg_timer(st, st.borg.time.level);
    let level = st.borg.tr(BI_CLEVEL);
    let v = (cardinal * 500) + (diagonal * 100) - (i32::from(xtra) * 40) - (cost * 2) - elapsed
        - (50 - level) * 5;
    let native = if v <= 0 || (!bored && v < 1500) { -1 } else { v };
    let value = track_r::secret_door_value(
        SearchScore { cardinal, diagonal, searches: xtra, cost, elapsed, level, bored },
        native,
    );
    (value > 0).then_some(value)
}

/// Search carefully for secret doors and such
pub fn borg_flow_spastic(st: &mut BorgState, bored: bool) -> bool {
    let mut b_x = st.borg.c.x;
    let mut b_y = st.borg.c.y;
    let mut b_v = -1;

    let depth = st.borg.tr(BI_CDEPTH);
    let weak = depth != 0 && st.borg.tr(BI_ISWEAK) != 0;
    let elapsed = if depth != 0 && !weak { borg_timer(st, st.borg.time.level) } else { 0 };
    let safe = elapsed > 3000 && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP);
    if !track_r::secret_door_check(
        SecretCheck::Start { depth, weak, elapsed, safe },
        depth != 0 && !weak && !(elapsed > 3000 && safe),
    ) {
        return false;
    }

    let danger = if bored { 0 } else { borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false) };
    let avoidance = i32::from(st.borg.avoidance);
    if !track_r::secret_door_check(
        SecretCheck::Risk { bored, danger, avoidance },
        bored || danger <= avoidance / 4,
    ) {
        return false;
    }

    /* Check distance away from stairs, used later */
    let b_stair = farthest_up_stair(st);

    /* We have arrived */
    if i32::from(st.flow_misc.spastic_x) == st.borg.c.x
        && i32::from(st.flow_misc.spastic_y) == st.borg.c.y
    {
        /* Cancel */
        st.flow_misc.spastic_x = 0;
        st.flow_misc.spastic_y = 0;

        let (cx, cy) = (st.borg.c.x, st.borg.c.y);
        let xtra = st.cave.grid(cx, cy).xtra;

        /* Take note */
        borg_note(st, &format!("# Spastic Searching at ({cx},{cy})...value:{xtra}"));

        let mut valid = true;
        for i in 0..9 {
            let xx = cx + i32::from(engine::ddx_ddd(i));
            let yy = cy + i32::from(engine::ddy_ddd(i));
            let ag = st.cave.grid_mut(xx, yy);
            let previous = ag.xtra;
            let native = if previous < 100 { previous + 5 } else { previous };
            ag.xtra = track_r::secret_door_count(previous, native);
            valid &= ag.xtra == native;
        }
        track_r::observe(Effect::SecretDoorSearch { valid });
        return false;
    }

    /* Reverse flow, not optimized: it starts at the borg's own grid (cost 0)
     * and an optimized spread stops before reaching any other grid. */
    borg_flow_reverse(st, 250, cfg!(feature = "vanilla-angband"), false, false, -1, false);

    let panel_hgt = borg_panel_hgt();
    let panel_wid = borg_panel_wid();
    let clevel = st.borg.tr(BI_CLEVEL);

    /* Scan the entire map */
    for y in 1..AUTO_MAX_Y - 1 {
        for x in 1..AUTO_MAX_X - 1 {
            /* Acquire the grid */
            let ag = *st.cave.grid(x, y);

            let known = u32::from(ag.feat) != FEAT_NONE;
            let trap = ag.trap;
            let floor = known && !trap && borg_cave_floor_grid(&ag);
            if !track_r::secret_door_check(
                SecretCheck::Surface { known, trap, floor }, known && !trap && floor,
            ) {
                continue;
            }

            let cost = i32::from(st.flow.cost_at(y, x));
            let searches = ag.xtra;
            let native = !(cost >= 250 || (cost >= 25 && clevel < 30) || cost >= 50
                || searches >= 50 || i32::from(searches) >= clevel || (!bored && searches > 5));
            if !track_r::secret_door_check(SecretCheck::Target { cost, level: clevel, searches, bored }, native)
                || st.update.detect(Detect::Door, y / panel_hgt, x / panel_wid)
            {
                continue;
            }

            let has_stair = b_stair != -1;
            let safe = has_stair && clevel < 15 && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP);
            if track_r::secret_door_check(
                SecretCheck::LeashProbe { has_stair, level: clevel, safe },
                has_stair && clevel < 15 && safe,
            ) {
                let (sy, sx) = (st.stairs.less.y[b_stair as usize], st.stairs.less.x[b_stair as usize]);
                let target = borg_distance(sy, sx, y, x);
                let player = borg_distance(st.borg.c.y, st.borg.c.x, sy, sx);
                let native = !((player <= clevel * 3 + 9 && target >= clevel * 3 + 9)
                    || (clevel <= 3 && player <= clevel + 9 && target >= clevel + 9)
                    || (clevel <= 3 && target >= clevel + 5)
                    || (clevel <= 10 && target >= clevel + 9));
                if !track_r::secret_door_check(SecretCheck::Leash { level: clevel, player, target }, native) {
                    continue;
                }
            }

            /* Extract adjacent locations */
            let mut nb = [BorgGrid::default(); 8];
            for (i, g) in nb.iter_mut().enumerate() {
                /* Extract the location */
                let xx = x + i32::from(engine::ddx_ddd(i));
                let yy = y + i32::from(engine::ddy_ddd(i));

                /* Get the grid contents */
                *g = *st.cave.grid(xx, yy);
            }

            let Some(v) = spastic_value(st, &nb, ag.xtra, cost, bored) else {
                continue;
            };

            /* Track "best" grid */
            if !track_r::secret_door_check(SecretCheck::Prefer { best: b_v, value: v }, !(b_v >= 0 && v < b_v)) {
                continue;
            }

            /* Save the data */
            b_v = v;
            b_x = x;
            b_y = y;
        }
    }

    /* Clear the flow codes */
    borg_flow_clear(st);

    /* Nothing found */
    if b_v < 0 {
        return false;
    }

    /* Memorize */
    st.flow_misc.spastic_x = b_x as u8;
    st.flow_misc.spastic_y = b_y as u8;

    /* Enqueue the grid */
    borg_flow_enqueue_grid(st, b_y, b_x);

    /* Spread the flow */
    borg_flow_spread(st, 250, true, false, false, -1, false);

    let (committed, moved) = finish_flow(st, c"spastic", GOAL_XTRA);
    track_r::observe(Effect::SecretDoorFlow { committed, moved });
    moved
}

/// Prepare to "flow" towards a specific shop entry
pub fn borg_flow_shop_entry(st: &mut BorgState, i: i32) -> bool {
    /* Must be in town */
    if st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    /* Obtain the location */
    let x = st.flow_misc.track_shop_x[i as usize];
    let y = st.flow_misc.track_shop_y[i as usize];

    let native = if x == 0 || y == 0 {
        ShopEntry::Ignore
    } else if x == st.borg.c.x && y == st.borg.c.y {
        ShopEntry::Reenter
    } else {
        ShopEntry::Approach
    };
    match track_r::local_shop_entry(x, y, st.borg.c.x, st.borg.c.y, native) {
        ShopEntry::Ignore => return false,
        ShopEntry::Reenter => {
            borg_note(st, "# Re-entering a shop");
            let start = track_r::observing().then(|| st.io.queued_position());
            borg_keypress(st, key(b'5'));
            if let Some(start) = start {
                track_r::observe(Effect::ShopReentry { queue_matches: st.io.queued_since(start).eq([key(b'5')]) });
            }
            return true;
        }
        ShopEntry::Approach => {}
    }

    /* Clear the flow codes */
    borg_flow_clear(st);

    /* Enqueue the grid */
    borg_flow_enqueue_grid(st, y, x);

    /* Spread the flow */
    borg_flow_spread(st, 250, true, false, false, -1, false);

    /* Attempt to Commit the flow (as the store's feature name) */
    let name = engine::store_feat_name(i as usize);
    if !flow_commit(st, Some(&name), GOAL_MISC) {
        return false;
    }

    /* Take one step */
    if !borg_flow_old(st, GOAL_MISC) {
        return false;
    }

    /* Success */
    true
}

/// Prepare to flow towards light
pub fn borg_flow_light(st: &mut BorgState, why: i32) -> bool {
    let (screen_hgt, screen_wid) = screen_hgt_wid();
    let (w_x, w_y) = (st.core.w_x, st.core.w_y);

    /* reset counters */
    st.light.glow_n = 0;

    /* build the glow array */
    /* Scan map (a large terminal can show more than the map) */
    for y in w_y..(w_y + screen_hgt).min(AUTO_MAX_Y) {
        for x in w_x..(w_x + screen_wid).min(AUTO_MAX_X) {
            let glowing = st.cave.grid(x, y).info & BORG_GLOW != 0;
            let count = st.light.glow_n as usize;
            if !track_r::terrain_flow_check(
                TerrainCheck::Glow { glowing, count, capacity: AUTO_LIGHT_MAX },
                glowing && count < AUTO_LIGHT_MAX,
            ) {
                continue;
            }

            /* keep count */
            let l = &mut st.light;
            let n = l.glow_n as usize;
            l.glow_y[n] = y as u8;
            l.glow_x[n] = x as u8;
            l.glow_n += 1;
        }
    }
    /* None to flow to */
    if st.light.glow_n == 0 {
        return false;
    }

    /* Clear the flow codes */
    borg_flow_clear(st);

    /* Enqueue useful grids */
    let mut i = 0;
    while i < i32::from(st.light.glow_n) {
        /* Enqueue the grid */
        let y = i32::from(st.light.glow_y[i as usize]);
        let x = i32::from(st.light.glow_x[i as usize]);
        borg_flow_enqueue_grid(st, y, x);
        i += 1;
    }

    finish_terrain_flow(st, TerrainRoute::Light, TerrainPlan { range: 250, avoid_unknown: false }, false, why)
}

/// Prepare to flow towards a vault grid which can be excavated
pub fn borg_flow_vault(st: &mut BorgState, nearness: i32) -> bool {
    /* reset counters */
    st.flow.temp_n = 0;

    /* no need if no vault on level */
    if !st.borg.status.vault {
        return false;
    }

    /* no need if we can't dig at least quartz */
    if !borg_can_dig(st, false, FEAT_QUARTZ as u8) {
        return false;
    }

    let can_dig_hard = borg_can_dig(st, false, FEAT_GRANITE as u8);

    let (screen_hgt, screen_wid) = screen_hgt_wid();
    let (w_x, w_y) = (st.core.w_x, st.core.w_y);

    /* build the array -- Scan screen (a large terminal can show more than
     * the map) */
    for y in w_y..(w_y + screen_hgt).min(AUTO_MAX_Y) {
        for x in w_x..(w_x + screen_wid).min(AUTO_MAX_X) {
            let distance = engine::distance(st.borg.c, loc { x, y });
            if !track_r::terrain_flow_check(TerrainCheck::VaultRange { distance, nearness }, distance <= nearness) {
                continue;
            }

            let feat = u32::from(st.cave.grid(x, y).feat);
            let native = feat == FEAT_RUBBLE || feat == FEAT_QUARTZ || feat == FEAT_MAGMA
                || feat == FEAT_QUARTZ_K || feat == FEAT_MAGMA_K || (can_dig_hard && feat == FEAT_GRANITE);
            if !track_r::terrain_flow_check(
                TerrainCheck::VaultWall { feature: feat, dig_granite: can_dig_hard },
                native,
            ) {
                continue;
            }

            /* Examine grids adjacent to this grid to see if there is a perma
             * wall adjacent (C bug 39: the grid is listed once per wall) */
            for i in 0..8 {
                let b_x = x + i32::from(engine::ddx_ddd(i));
                let b_y = y + i32::from(engine::ddy_ddd(i));

                /* Bounds check */
                if !engine::square_in_bounds_fully(b_x, b_y) {
                    continue;
                }

                /* Not a perma, and not our spot. */
                if u32::from(st.cave.grid(b_x, b_y).feat) != FEAT_PERM {
                    continue;
                }

                /* keep count */
                st.flow.temp_push(y, x);
            }
        }
    }

    /* None to flow to */
    if st.flow.temp_n == 0 {
        return false;
    }

    /* Examine each ones (C bug 39: the flow is not cleared first) */
    enqueue_temp(st);

    finish_terrain_flow(st, TerrainRoute::Vault, TerrainPlan { range: 250, avoid_unknown: false }, false, GOAL_VAULT)
}

/// Is the grid a wall the Borg must not twitch into (`FEAT_SECRET` to
/// `FEAT_PERM`)?
fn is_wall(g: &BorgGrid) -> bool {
    (FEAT_SECRET..=FEAT_PERM).contains(&u32::from(g.feat))
}

const NATIVE_TWITCHY_METHODS: TwitchyMethods = TwitchyMethods([
    TwitchyMethod::PhaseDoor, TwitchyMethod::Portal, TwitchyMethod::ShadowShift,
    TwitchyMethod::PhaseActivation, TwitchyMethod::LongActivation, TwitchyMethod::Scroll,
]);

fn twitchy_step_allowed(st: &BorgState, grid: BorgGrid, fallback: bool) -> bool {
    let wall = is_wall(&grid);
    let permanent = u32::from(grid.feat) == FEAT_PERM;
    let occupied = grid.kill != 0;
    let afraid_of_wall = fallback && wall && st.borg.tr(BI_ISAFRAID) != 0;
    let wall_allows = !wall || (afraid_of_wall && !permanent);
    let afraid_of_monster = wall_allows && occupied && st.borg.tr(BI_ISAFRAID) != 0;
    track_r::twitchy_cell(
        TwitchyCell { fallback, wall, permanent, occupied, afraid_of_wall, afraid_of_monster },
        wall_allows && !(occupied && afraid_of_monster),
    )
}

fn twitchy_keys(st: &mut BorgState, direction: i32, boxed: bool) {
    let afraid = !boxed && st.borg.tr(BI_ISAFRAID) != 0;
    let native = if boxed {
        TwitchyMove::Rest
    } else {
        TwitchyMove::Direction { direction, dig_first: afraid }
    };
    let action = track_r::twitchy_move(direction, afraid, boxed, native);
    let mut keys = [0; 5];
    let count = match action {
        TwitchyMove::Rest => {
            keys = [key(b'R'), key(b'1'), key(b'0'), key(b'0'), KC_ENTER];
            5
        }
        TwitchyMove::Direction { direction, dig_first: true } => {
            keys[0] = key(b'+');
            keys[1] = i2d(direction);
            2
        }
        TwitchyMove::Direction { direction, dig_first: false } => {
            keys[0] = i2d(direction);
            1
        }
    };
    let start = track_r::observing().then(|| st.io.queued_position());
    for &press in &keys[..count] {
        borg_keypress(st, press);
    }
    if let Some(start) = start {
        track_r::observe(Effect::TwitchyKeys {
            action, queue_matches: st.io.queued_since(start).eq(keys[..count].iter().copied()),
        });
    }
}

/// Try a short escape, then choose a step or wait if boxed in.
pub fn borg_twitchy(st: &mut BorgState) -> bool {
    borg_note(st, "# Twitchy!");
    let methods = track_r::twitchy_methods(NATIVE_TWITCHY_METHODS);
    if borg_allow_teleport(st) && borg_safe_to_phase(st, 15, 2)
        && methods.0.into_iter().any(|method| match method {
            TwitchyMethod::PhaseDoor => borg_spell_fail(st, PHASE_DOOR, 40),
            TwitchyMethod::Portal => borg_spell_fail(st, PORTAL, 40),
            TwitchyMethod::ShadowShift => borg_shadow_shift(st, 40),
            TwitchyMethod::PhaseActivation => borg_activate_item(st, st.act.tele_phase),
            TwitchyMethod::LongActivation => borg_activate_item(st, st.act.tele_long),
            TwitchyMethod::Scroll => borg_read_scroll(st, st.item_val.sv_scroll_phase_door),
        })
    {
        return true;
    }

    let mut count = crate::track_r::twitchy::VALID_DRAW_BUDGET;
    let mut dir = loop {
        let direction = engine::randint0(10);
        let native = if direction == 5 || direction == 0 {
            TwitchyDraw::Ignore
        } else if count == 0 {
            TwitchyDraw::Exhausted
        } else {
            TwitchyDraw::Candidate
        };
        let decision = track_r::twitchy_draw(direction, count, native);
        track_r::observe(Effect::TwitchyDirection { direction, remaining: count });
        match decision {
            TwitchyDraw::Ignore => continue,
            TwitchyDraw::Exhausted => break direction,
            TwitchyDraw::Candidate => count -= 1,
        }

        st.borg.goal.g.x = st.borg.c.x + i32::from(engine::ddx(direction as usize));
        st.borg.goal.g.y = st.borg.c.y + i32::from(engine::ddy(direction as usize));
        let (x, y) = (st.borg.goal.g.x, st.borg.goal.g.y);
        if engine::square_in_bounds_fully(x, y) && twitchy_step_allowed(st, *st.cave.grid(x, y), false) {
            break direction;
        }
    };

    // The donor runs the fallback even after a passable twentieth candidate.
    if count == 0 {
        let deterministic = (1..10).filter(|&direction| direction != 5).find(|&direction| {
            let x = st.borg.c.x + i32::from(engine::ddx(direction as usize));
            let y = st.borg.c.y + i32::from(engine::ddy(direction as usize));
            engine::square_in_bounds_fully(x, y) && twitchy_step_allowed(st, *st.cave.grid(x, y), true)
        });
        if let Some(direction) = deterministic {
            dir = direction;
        } else {
            twitchy_keys(st, dir, true);
            return true;
        }
    }

    twitchy_keys(st, dir, false);
    true
}

/// Given a "source" and "target" locations, extract a "direction",
/// which will move one step from the "source" towards the "target".
///
/// Note that we use "diagonal" motion whenever possible.
///
/// We return "5" if no motion is needed.
pub fn borg_extract_dir(y1: i32, x1: i32, y2: i32, x2: i32) -> i32 {
    /* No movement required */
    if y1 == y2 && x1 == x2 {
        return 5;
    }

    /* South or North */
    if x1 == x2 {
        return if y1 < y2 { 2 } else { 8 };
    }

    /* East or West */
    if y1 == y2 {
        return if x1 < x2 { 6 } else { 4 };
    }

    /* South-east or South-west */
    if y1 < y2 {
        return if x1 < x2 { 3 } else { 1 };
    }

    /* North-east or North-west */
    if y1 > y2 {
        return if x1 < x2 { 9 } else { 7 };
    }

    /* Paranoia */
    5
}

/// Given a "source" and "target" locations, travel in a "direction",
/// which will move one step from the "source" towards the "target".
///
/// We prefer "non-diagonal" motion, which allows us to save the
/// "diagonal" moves for avoiding pillars and other obstacles.
///
/// If no "obvious" path is available, we use "borg_extract_dir()".
///
/// We return "5" if no motion is needed.
fn native_direction_plan(input: DirectionInput) -> Directions {
    let DirectionInput { ax, ay, south, east, fallback } = input;
    let mut probes = [None; 6];
    if ax <= 1 && ay <= 1 {
        return Directions { fallback, probes };
    }
    if ay > ax {
        probes[0] = Some(if south { 2 } else { 8 });
    }
    if ay < ax {
        probes[0] = Some(if east { 6 } else { 4 });
    }
    probes[1] = Some(fallback);
    if ay <= ax {
        probes[2] = Some(if south { 2 } else { 8 });
    }
    if ay >= ax {
        probes[3] = Some(if east { 6 } else { 4 });
    }
    if ay == 0 {
        if east {
            probes[4] = Some(3);
            probes[5] = Some(9);
        } else {
            probes[4] = Some(1);
            probes[5] = Some(7);
        }
    }
    if ax == 0 {
        if south {
            probes[4] = Some(3);
            probes[5] = Some(1);
        } else {
            probes[4] = Some(9);
            probes[5] = Some(7);
        }
    }
    Directions { fallback, probes }
}

pub fn borg_goto_dir(st: &BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> i32 {
    let input = DirectionInput {
        ax: (x2 - x1).abs(),
        ay: (y2 - y1).abs(),
        south: y1 < y2,
        east: x1 < x2,
        fallback: borg_extract_dir(y1, x1, y2, x2),
    };
    let directions = track_r::local_direction(input, native_direction_plan(input));
    directions.probes.into_iter().flatten().find(|&direction| {
        borg_cave_floor_bold(
            st, y1 + i32::from(engine::ddy(direction as usize)),
            x1 + i32::from(engine::ddx(direction as usize)),
        )
    }).unwrap_or(directions.fallback)
}

/// check to make sure there are no monsters around that should prevent resting
pub fn borg_check_rest(st: &mut BorgState, y: i32, x: i32) -> bool {
    let hp = st.borg.tr(BI_CURHP);
    let max_hp = st.borg.tr(BI_MAXHP);
    let combat_regen = hp == max_hp && engine::player_has(PF_COMBAT_REGEN);
    if !track_r::rest_safety_check(
        RestCheck::CombatRegen { hp, max_hp, combat_regen },
        || !(hp == max_hp && combat_regen),
    ) {
        return false;
    }

    let elapsed = borg_timer(st, st.borg.time.last_kill_mult);
    let repeat = elapsed < 4 && borg_timer(st, st.borg.time.last_kill_mult) > 0;
    if !track_r::rest_safety_check(RestCheck::BreederCooldown { elapsed }, || !repeat) {
        return false;
    }

    let b = &st.borg;
    let t = &b.temp;
    let buffed = t.bless || t.hero || t.berserk || t.fastcast || t.regen || t.smite_evil;
    let (hp, max_hp) = if buffed { (b.tr(BI_CURHP), b.tr(BI_MAXHP)) } else { (0, 0) };
    let healthy = buffed && hp >= max_hp * 8 / 10;
    let (sp, max_sp) = if healthy { (b.tr(BI_CURSP), b.tr(BI_MAXSP)) } else { (0, 0) };
    if !track_r::rest_safety_check(
        RestCheck::ActiveBuff { buffed, hp, max_hp, sp, max_sp },
        || !(healthy && sp >= max_sp * 7 / 10),
    ) {
        return false;
    }

    // Keep the donor's two-by-two scan above and to the left of the player.
    let mut in_vault = false;
    if st.borg.status.vault {
        for dy in -1..1 {
            for dx in -1..1 {
                let (gx, gy) = (st.borg.c.x + dx, st.borg.c.y + dy);
                if engine::square_in_bounds_fully(gx, gy) && u32::from(st.cave.grid(gx, gy).feat) == FEAT_PERM {
                    in_vault = true;
                }
            }
        }
    }

    if !rest_grid_safe(st, y, x, in_vault) {
        return false;
    }

    let maximum = i32::from(engine::z_info().max_range);
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];
        if kill.r_idx == 0 {
            continue;
        }
        let r_idx = usize::from(kill.r_idx);
        let x9 = kill.pos.x;
        let y9 = kill.pos.y;
        let distance = (x9 - x).abs().max((y9 - y).abs());
        if !track_r::rest_safety_check(RestCheck::InRange { distance, maximum }, || distance <= maximum) {
            continue;
        }

        let stationary = distance < 2 && engine::race_flag_has(r_idx, RF_NEVER_MOVE);
        if !track_r::rest_safety_check(
            RestCheck::Spacing { distance, stationary },
            || !(distance < 2 && !stationary) && distance != 1,
        ) {
            return false;
        }
        let multiplies = distance < 10 && engine::race_flag_has(r_idx, RF_MULTIPLY);
        if !track_r::rest_safety_check(RestCheck::Breeder { distance, multiplies }, || !(distance < 10 && multiplies)) {
            return false;
        }

        if !track_r::rest_safety_check(
            RestCheck::ThreatProbe { awake: kill.awake, distance },
            || kill.awake || distance <= 8,
        ) {
            continue;
        }

        // Danger is projected at the monster's own grid, even in a vault.
        let danger = borg_danger_one_kill(st, y9, x9, 1, i, true, true);
        let avoidance = i32::from(st.borg.avoidance);
        if !track_r::rest_safety_check(
            RestCheck::Threat { in_vault, distance, danger, avoidance },
            || !(!in_vault && distance < 5 && danger > avoidance / 3),
        ) {
            return false;
        }

        let line_of_sight = borg_los(st, y9, x9, y, x);
        let ranged = kill.ranged_attack != 0;
        if !track_r::rest_safety_check(
            RestCheck::Ranged { line_of_sight, ranged }, || !(line_of_sight && ranged),
        ) {
            return false;
        }

        let passes_walls = engine::race_flag_has(r_idx, RF_PASS_WALL);
        if !track_r::rest_safety_check(
            RestCheck::Walls { in_vault, crosses_walls: passes_walls }, || !(passes_walls && !in_vault),
        ) {
            return false;
        }
        let destroys_walls = engine::race_flag_has(r_idx, RF_KILL_WALL);
        if !track_r::rest_safety_check(
            RestCheck::Walls { in_vault, crosses_walls: destroys_walls }, || !(destroys_walls && !in_vault),
        ) {
            return false;
        }
    }
    true
}

fn rest_grid_safe(st: &mut BorgState, y: i32, x: i32, in_vault: bool) -> bool {
    let b = &st.borg;
    let timer = b.no_rest_prep;
    let (sp, max_sp) = if timer >= 1 { (b.tr(BI_CURSP), b.tr(BI_MAXSP)) } else { (0, 0) };
    let depth = if timer >= 1 && sp > max_sp / 4 { b.tr(BI_CDEPTH) } else { 0 };
    if !track_r::rest_safety_check(
        RestCheck::Prepared { timer, sp, max_sp, depth },
        || !(timer >= 1 && sp > max_sp / 4 && depth < 85),
    ) {
        return false;
    }

    let lava = u32::from(st.cave.grid(x, y).feat) == FEAT_LAVA;
    let immune = lava && st.borg.tr(BI_IFIRE) != 0;
    if !track_r::rest_safety_check(RestCheck::Lava { lava, immune }, || !lava || immune) {
        return false;
    }
    if in_vault {
        return true;
    }

    let fear = i32::from(st.danger.fear_region[(y / 11) as usize][(x / 11) as usize]);
    let hp = st.borg.tr(BI_CURHP);
    let depth = if fear > hp / 20 { st.borg.tr(BI_CDEPTH) } else { 100 };
    if !track_r::rest_safety_check(
        RestCheck::Fear { fear, hp, depth, regional: true }, || !(fear > hp / 20 && depth != 100),
    ) {
        return false;
    }

    let fear = i32::from(st.danger.fear_monsters[y as usize][x as usize]);
    let hp = st.borg.tr(BI_CURHP);
    let depth = if fear > hp / 10 { st.borg.tr(BI_CDEPTH) } else { 100 };
    if !track_r::rest_safety_check(
        RestCheck::Fear { fear, hp, depth, regional: false }, || !(fear > hp / 10 && depth != 100),
    ) {
        return false;
    }

    let danger = borg_danger(st, y, x, 1, true, false);
    let hp = st.borg.tr(BI_CURHP);
    let depth = if danger > hp / 40 { st.borg.tr(BI_CDEPTH) } else { 0 };
    if !track_r::rest_safety_check(
        RestCheck::GridDanger { danger, hp, depth }, || !(danger > hp / 40 && depth >= 85),
    ) {
        return false;
    }

    let lit = st.borg.tr(BI_LIGHT) != 0;
    let weak = lit && st.borg.tr(BI_ISWEAK) != 0;
    let food = if lit && !weak { st.borg.tr(BI_FOOD) } else { 0 };
    track_r::rest_safety_check(RestCheck::Supplies { lit, weak, food }, || lit && !weak && food >= 2)
}

/// check if this spot is too far from the stairs
pub fn borg_flow_far_from_stairs(st: &mut BorgState, x: i32, y: i32, b_stair: i32) -> bool {
    let leash = borg_get_leash(st, false);
    borg_flow_far_from_stairs_dist(st, x, y, b_stair, leash)
}

/// check if this spot is too far from the stairs
pub fn borg_flow_far_from_stairs_dist(
    st: &mut BorgState,
    x: i32,
    y: i32,
    b_stair: i32,
    distance: i32,
) -> bool {
    let depth = st.borg.tr(BI_CDEPTH);
    let level = st.borg.tr(BI_CLEVEL);
    if !track_r::route_leash(
        RouteLeash::ExplorationProbe { depth, level },
        || depth >= level - 5 && level < 20,
    ) {
        return false;
    }
    let cost = borg_flow_cost_stair(st, y, x, b_stair);
    !track_r::route_leash(RouteLeash::InRange { cost, limit: distance }, || cost <= distance)
}

/// `borg_init_flow_misc()`.
pub fn borg_init_flow_misc(st: &mut BorgState) {
    let m = &mut st.flow_misc;

    /* Track the shop locations */
    m.track_shop_x = vec![0; TRACK_SHOP_SIZE];
    m.track_shop_y = vec![0; TRACK_SHOP_SIZE];

    /* Track mineral veins with treasure. */
    m.track_vein.init(TRACK_VEIN_SIZE);
}

/// `borg_free_flow_misc()`.
pub fn borg_free_flow_misc(st: &mut BorgState) {
    let m = &mut st.flow_misc;
    m.track_vein.free();
    m.track_shop_y = Vec::new();
    m.track_shop_x = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_dir_matches_c() {
        assert_eq!(borg_extract_dir(5, 5, 5, 5), 5);
        assert_eq!(borg_extract_dir(5, 5, 9, 5), 2);
        assert_eq!(borg_extract_dir(5, 5, 1, 5), 8);
        assert_eq!(borg_extract_dir(5, 5, 5, 9), 6);
        assert_eq!(borg_extract_dir(5, 5, 5, 1), 4);
        assert_eq!(borg_extract_dir(5, 5, 9, 9), 3);
        assert_eq!(borg_extract_dir(5, 5, 9, 1), 1);
        assert_eq!(borg_extract_dir(5, 5, 1, 9), 9);
        assert_eq!(borg_extract_dir(5, 5, 1, 1), 7);
    }

    #[test]
    fn leash() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; 300];
        st.borg.trait_[BI_CLEVEL as usize] = 10;
        st.borg.trait_[BI_CDEPTH as usize] = 2;
        assert_eq!(borg_get_leash(&st, true), 39);
        assert_eq!(borg_get_leash(&st, false), 250);
        st.borg.trait_[BI_CDEPTH as usize] = 5;
        assert_eq!(borg_get_leash(&st, false), 39);
        st.borg.times_twitch = 22;
        assert_eq!(borg_get_leash(&st, false), 61);
        st.borg.trait_[BI_CLEVEL as usize] = 20;
        assert_eq!(borg_get_leash(&st, true), 272);
    }

    #[test]
    fn init_free() {
        let mut st = BorgState::default();
        borg_init_flow_misc(&mut st);
        assert_eq!((st.flow_misc.track_shop_x.len(), st.flow_misc.track_vein.size), (9, 100));
        assert_eq!(st.flow_misc.track_vein.x.len(), 100);
        borg_free_flow_misc(&mut st);
        assert!(st.flow_misc.track_shop_x.is_empty() && st.flow_misc.track_vein.x.is_empty());
    }
}
