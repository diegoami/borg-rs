//! Port of `borg-flow-dark.c`: flow (move) toward interesting (dark) grids.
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
//! No module state. The flow arrays (`borg_data_cost/know/icky`) and
//! `track_door` of borg-flow.c (`st.flow`) are read through the small
//! accessors below; the stair distance tests are in `borg_flow_misc`.
//! C bugs kept are listed in `docs/c-bugs.md` (section 29).


use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_util::borg_cave_floor_grid;
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_danger::borg_danger;
use crate::{borg_flow_misc, engine};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_DISM, BI_DISP, BI_FOOD, BI_GOLD, BI_IFIRE, BI_ISCONFUSED,
    BI_ISWEAK, BI_LIGHT, BI_MAXCLEVEL,
};
use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_LAVA, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_NONE, FEAT_PERM,
    FEAT_QUARTZ, FEAT_QUARTZ_K, FEAT_RUBBLE,
};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::dark_flow::{Check, Extent, Method, Methods, Target};
use crate::track_r::navigation::{DirectGrid, DirectPath, FlowRisk};


/// One of the flow arrays of borg-flow.c (`st.flow`).
#[derive(Clone, Copy)]
enum FlowData {
    /// `borg_data_cost`
    Cost,
    /// `borg_data_know`
    Know,
    /// `borg_data_icky`
    Icky,
}

/// `borg_data_<which>->data[y][x]`.
fn borg_data_at(st: &BorgState, which: FlowData, y: i32, x: i32) -> u8 {
    let f = &st.flow;
    let d = match which {
        FlowData::Cost => &f.data_cost,
        FlowData::Know => &f.data_know,
        FlowData::Icky => &f.data_icky,
    };
    assert!(!d.is_empty(), "flow array not allocated");
    d[y as usize][x as usize]
}

/// `borg_data_<which>->data[y][x] = v`.
fn set_borg_data(st: &mut BorgState, which: FlowData, y: i32, x: i32, v: u8) {
    let f = &mut st.flow;
    let d = match which {
        FlowData::Cost => &mut f.data_cost,
        FlowData::Know => &mut f.data_know,
        FlowData::Icky => &mut f.data_icky,
    };
    assert!(!d.is_empty(), "flow array not allocated");
    d[y as usize][x as usize] = v;
}

/// `(track_door.y[i], track_door.x[i])`, for `i < track_door.size`.
fn track_door_at(st: &BorgState, i: usize) -> (i32, i32) {
    let t = &st.flow.track_door;
    assert!(i < t.size.max(0) as usize, "track_door index past the list");
    (t.y[i], t.x[i])
}

/// `GOAL_DARK` (borg-flow.h)
const GOAL_DARK: i32 = 4;

/// `AUTO_TEMP_MAX` (borg-flow.h): size of the `borg_temp_*` arrays.
const AUTO_TEMP_MAX: i32 = 9000;

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// Determine if a grid is "interesting" (and should be explored)
///
/// A grid is "interesting" if it is a closed door, rubble, hidden treasure,
/// or an "unknown" grid.
/// or a non-perma-wall adjacent to a perma-wall. (GCV)
fn observed_target(feat: u32) -> Target {
    let native = || if feat == FEAT_NONE {
        Target::Unknown
    } else if feat == FEAT_MAGMA_K || feat == FEAT_QUARTZ_K {
        Target::Vein
    } else if feat == FEAT_GRANITE || feat == FEAT_MAGMA || feat == FEAT_QUARTZ {
        Target::VaultWall
    } else if feat == FEAT_RUBBLE {
        Target::Rubble
    } else if feat == FEAT_CLOSED {
        Target::Door
    } else {
        Target::Ignore
    };
    track_r::dark_target(feat, native)
}

fn borg_flow_dark_interesting(st: &mut BorgState, y: i32, x: i32) -> bool {
    let ag = *st.cave.grid(x, y);
    let kind = observed_target(u32::from(ag.feat));
    let tail = match kind {
        Target::Unknown => return true,
        Target::Vein => {
            let confused = st.borg.tr(BI_ISCONFUSED) != 0;
            let gold = if confused { 0 } else { st.borg.tr(BI_GOLD) };
            let lit = !confused && gold < 100_000 && st.borg.tr(BI_LIGHT) != 0;
            return track_r::dark_check(
                Check::Vein { confused, gold, lit },
                || !(confused || gold >= 100_000 || !lit),
            ) && crate::borg_flow::borg_can_dig(st, false, ag.feat);
        }
        Target::VaultWall => {
            let confused = st.borg.tr(BI_ISCONFUSED) != 0;
            let vault = !confused && st.borg.status.vault;
            if !track_r::dark_check(Check::VaultWall { confused, vault }, || !confused && vault)
                || !crate::borg_flow::borg_can_dig(st, false, ag.feat)
            {
                return false;
            }

            if track_r::dark_check(
                Check::VaultEdge { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
                || x < AUTO_MAX_X - 1 && y < AUTO_MAX_Y - 1 && x > 1 && y > 1,
            ) {
                for ox in -1..=1 {
                    for oy in -1..=1 {
                        if u32::from(st.cave.grid(ox + x, oy + y).feat) == FEAT_PERM {
                            return true;
                        }
                    }
                }
            }

            // A dig-capability query can change observed state, so reread the grid.
            observed_target(u32::from(st.cave.grid(x, y).feat))
        }
        other => other,
    };

    match tail {
        Target::Rubble => {
            let weak = st.borg.tr(BI_ISWEAK) != 0;
            track_r::dark_check(Check::Rubble { weak }, || !weak)
        }
        Target::Door => {
            let breeder = st.borg.near.breeder;
            let closed_by_borg = breeder && (0..i32::from(st.flow.track_door.num))
                .any(|i| track_door_at(st, i as usize) == (y, x));
            track_r::dark_check(Check::Door { breeder, closed_by_borg }, || !closed_by_borg)
        }
        _ => false,
    }
}

fn clumsy(st: &BorgState) -> bool {
    let b = &st.borg;
    let physical = b.tr(BI_DISP);
    let magical = b.tr(BI_DISM);
    let level = b.tr(BI_CLEVEL);
    let native = || (physical < 30 && level < 20)
        || (physical < 45 && level < 10)
        || (magical < 30 && level < 20)
        || (magical < 45 && level < 10);
    track_r::dark_clumsy(physical, magical, level, native)
}

fn borg_flow_dark_reachable(st: &BorgState, y: i32, x: i32) -> bool {
    (0..8).any(|j| {
        let y2 = y + i32::from(engine::ddy_ddd(j));
        let x2 = x + i32::from(engine::ddx_ddd(j));
        let ag = st.cave.grid(x2, y2);
        let known = u32::from(ag.feat) != FEAT_NONE;
        let floor = known && borg_cave_floor_grid(ag);
        track_r::dark_check(Check::Reachable { known, floor }, || known && floor)
    })
}

/// The "Increase bravery" fear threshold of `borg_flow_direct()` (the same
/// sequence of overriding assignments as C).
fn direct_fear(st: &BorgState) -> i32 {
    let b = &st.borg;
    let input = FlowRisk {
        avoidance: i32::from(b.avoidance),
        level: b.tr(BI_CLEVEL),
        max_level: b.tr(BI_MAXCLEVEL),
        scary: b.mon.scary,
        unique: b.mon.unique != 0,
        vault: b.status.vault,
        ignoring: b.goal.ignoring,
        elapsed: borg_timer(st, b.time.level),
        food: b.tr(BI_FOOD),
        direct: true,
    };
    track_r::flow_risk(input, native_direct_fear)
}

fn native_direct_fear(input: FlowRisk) -> i32 {
    let avoidance = input.avoidance;
    let mut fear = 0;

    /* Increase bravery */
    if input.max_level == 50 {
        fear = avoidance * 5 / 10;
    }
    if input.max_level != 50 {
        fear = avoidance * 3 / 10;
    }
    if input.scary {
        fear = avoidance * 2;
    }
    if input.unique && input.vault && input.max_level == 50 {
        fear = avoidance * 3;
    }
    if input.scary && input.level <= 5 {
        fear = avoidance * 3;
    }
    if input.ignoring {
        fear = avoidance * 5;
    }
    if input.elapsed > 5000 {
        fear = avoidance * 25;
    }
    if input.food == 0 {
        fear = avoidance * 100;
    }

    /* Normal in town */
    if input.level == 0 {
        fear = avoidance / 10;
    }
    fear
}

/// The "Analyze every grid once" step of `borg_flow_direct()`: on the first
/// visit of a grid, mark it known and, if it is too dangerous, icky.
/// Returns false when the grid is (now) icky and the path must stop.
fn analyze_once(st: &mut BorgState, y: i32, x: i32) -> bool {
    if borg_data_at(st, FlowData::Know, y, x) == 0 {
        /* Mark as known */
        set_borg_data(st, FlowData::Know, y, x, 1);

        /* Get the danger */
        let p = borg_danger(st, y, x, 1, true, false);

        let fear = direct_fear(st);

        /* Avoid dangerous grids (forever) */
        if !track_r::dark_check(Check::DirectRisk { danger: p, fear }, || p <= fear) {
            /* Mark as icky */
            set_borg_data(st, FlowData::Icky, y, x, 1);

            /* Abort */
            return false;
        }
    }
    true
}

fn native_direct_grid(path: DirectPath, n: i32) -> DirectGrid {
    let (x1, y1) = (path.start.x, path.start.y);
    let (x2, y2) = (path.end.x, path.end.y);
    let ay = if y2 < y1 { y1 - y2 } else { y2 - y1 };
    let ax = if x2 < x1 { x1 - x2 } else { x2 - x1 };
    if ay == 0 && ax == 0 {
        return path.start;
    }
    if ay > ax {
        let shift = (n * ax + (ay - 1) / 2) / ay;
        DirectGrid {
            x: if x2 < x1 { x1 - shift } else { x1 + shift },
            y: if y2 < y1 { y1 - n } else { y1 + n },
        }
    } else {
        let shift = (n * ay + (ax - 1) / 2) / ax;
        DirectGrid {
            x: if x2 < x1 { x1 - n } else { x1 + n },
            y: if y2 < y1 { y1 - shift } else { y1 + shift },
        }
    }
}

/// Place a "direct path" into the flow array, checking danger
///
/// Modify the "cost" array in such a way that from any point on
/// one "direct" path from the player to the given grid, as long
/// as the rest of the path is "safe" and "clear", the Borg will
/// walk along the path to the given grid.
///
/// This function is used by "borg_flow_dark_1()" to provide an
/// optimized "flow" during the initial exploration of a level.
/// It is also used by "borg_flow_dark_2()" in a similar fashion.
fn borg_flow_direct(st: &mut BorgState, mut y: i32, mut x: i32) {
    let mut n: i32 = 0;

    /* Avoid icky grids */
    if borg_data_at(st, FlowData::Icky, y, x) != 0 {
        return;
    }

    /* Unknown: mark as known, dangerous grids as icky */
    if !analyze_once(st, y, x) {
        return;
    }

    /* Save the flow cost (zero) */
    set_borg_data(st, FlowData::Cost, y, x, 0);

    let path = DirectPath {
        start: DirectGrid { x, y },
        end: DirectGrid { x: st.borg.c.x, y: st.borg.c.y },
    };

    loop {
        if x == path.end.x && y == path.end.y {
            return;
        }

        n += 1;
        let grid = track_r::direct_grid(path, n, native_direct_grid);
        x = grid.x;
        y = grid.y;

        /* Stay on the map */
        if !(x >= 0 && y >= 0 && x < AUTO_MAX_X && y < AUTO_MAX_Y) {
            return;
        }

        /* Access the grid */
        let ag = *st.cave.grid(x, y);

        let floor = borg_cave_floor_grid(&ag);
        let lava = floor && u32::from(ag.feat) == FEAT_LAVA;
        let fire_immune = lava && st.borg.tr(BI_IFIRE) != 0;
        if !track_r::dark_check(
            Check::Terrain { floor, lava, fire_immune },
            || floor && (!lava || fire_immune),
        ) {
            return;
        }

        let trap = ag.trap;
        let avoidance = i32::from(st.borg.avoidance);
        let hp = if trap { st.borg.tr(BI_CURHP) } else { 0 };
        let scary = trap && avoidance <= hp && st.borg.mon.scary;
        if track_r::dark_check(
            Check::CheckTrap { trap, avoidance, hp, scary },
            || trap && avoidance <= hp && !scary,
        ) {
            let hp = st.borg.tr(BI_CURHP);
            let clumsy = hp >= 60 && clumsy(st);
            if !track_r::dark_check(Check::Trap { hp, clumsy }, || hp >= 60 && !clumsy) {
                return;
            }
        }

        /* Abort at "icky" grids */
        if borg_data_at(st, FlowData::Icky, y, x) != 0 {
            return;
        }

        /* Analyze every grid once */
        if !analyze_once(st, y, x) {
            return;
        }

        /* Abort "pointless" paths if possible */
        let current = i32::from(borg_data_at(st, FlowData::Cost, y, x));
        if !track_r::dark_check(Check::DirectCost { current, step: n }, || current > n) {
            break;
        }

        /* Save the new flow cost (uint8_t, truncated as in C) */
        set_borg_data(st, FlowData::Cost, y, x, n as u8);
    }
}

/// Mark off the edges of a rectangle as "avoid" or "clear"
fn borg_flow_border(st: &mut BorgState, y1: i32, x1: i32, y2: i32, x2: i32, stop: bool) {
    let v = u8::from(stop);

    /* Scan west/east edges */
    for y in y1..=y2 {
        /* Avoid/Clear west edge */
        set_borg_data(st, FlowData::Know, y, x1, v);
        set_borg_data(st, FlowData::Icky, y, x1, v);

        /* Avoid/Clear east edge */
        set_borg_data(st, FlowData::Know, y, x2, v);
        set_borg_data(st, FlowData::Icky, y, x2, v);
    }

    /* Scan north/south edges */
    for x in x1..=x2 {
        /* Avoid/Clear north edge */
        set_borg_data(st, FlowData::Know, y1, x, v);
        set_borg_data(st, FlowData::Icky, y1, x, v);

        /* Avoid/Clear south edge */
        set_borg_data(st, FlowData::Know, y2, x, v);
        set_borg_data(st, FlowData::Icky, y2, x, v);
    }
}

/// "Wipe icky codes from grids if needed", then "Clear the flow codes"
/// (the common start of every method once grids were found).
fn wipe_and_clear(st: &mut BorgState) {
    /* Wipe icky codes from grids if needed */
    if st.borg.goal.ignoring || st.borg.mon.scary {
        st.danger.wipe = true;
    }

    /* Clear the flow codes */
    crate::borg_flow::borg_flow_clear(st);
}

/// Enqueue every grid of the `borg_temp_*` list, in list order.
fn enqueue_temp(st: &mut BorgState) {
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);

        /* Enqueue the grid */
        crate::borg_flow::borg_flow_enqueue_grid(st, y, x);
        i += 1;
    }
}

/// Create a direct path to every grid of the `borg_temp_*` list, in list
/// order.
fn direct_temp(st: &mut BorgState) {
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);

        /* Create a path */
        borg_flow_direct(st, y, x);
        i += 1;
    }
}

/// Commit the flow and take one step (the common end of every method).
fn commit_and_step(st: &mut BorgState, method: Method) -> bool {
    let label = match method {
        Method::Torch => c"dark-1",
        Method::TorchEdge => c"dark-2",
        Method::Local => c"dark-3",
        Method::Panel => c"dark-4",
        Method::Level => c"dark-5",
    };
    let committed = crate::borg_flow::borg_flow_commit(st, label, GOAL_DARK);
    let moved = committed && crate::borg_flow::borg_flow_old(st, GOAL_DARK);
    track_r::observe(Effect::DarkFlow { method, committed, moved });
    moved
}

fn can_explore_dungeon(st: &BorgState, panel: bool) -> bool {
    let depth = st.borg.tr(BI_CDEPTH);
    let vault = depth != 0 && panel && st.borg.status.vault;
    track_r::dark_check(Check::Dungeon { depth, panel, vault }, || depth != 0 && !vault)
}

/// The local region `borg.c +- r`, restricted to "legal" grids:
/// `(y1, x1, y2, x2)`.
fn local_region(st: &BorgState, r: i32) -> (i32, i32, i32, i32) {
    let mut y1 = st.borg.c.y - r;
    let mut x1 = st.borg.c.x - r;
    let mut y2 = st.borg.c.y + r;
    let mut x2 = st.borg.c.x + r;

    /* Restrict to "legal" grids */
    if y1 < 1 {
        y1 = 1;
    }
    if x1 < 1 {
        x1 = 1;
    }
    if y2 > AUTO_MAX_Y - 2 {
        y2 = AUTO_MAX_Y - 2;
    }
    if x2 > AUTO_MAX_X - 2 {
        x2 = AUTO_MAX_X - 2;
    }
    (y1, x1, y2, x2)
}

/// Prepare to "flow" towards "interesting" grids (method 1)
///
/// This function examines the torch-lit grids for "interesting" grids.
fn borg_flow_dark_1(st: &mut BorgState, b_stair: i32) -> bool {
    /* Not in town */
    if !can_explore_dungeon(st, false) {
        return false;
    }

    /* Reset */
    st.flow.temp_n = 0;

    /* Scan torch-lit grids */
    let mut i = 0;
    while i < i32::from(st.light.light_n) {
        let y = i32::from(st.light.light_y[i as usize]);
        let x = i32::from(st.light.light_x[i as usize]);
        i += 1;

        /* Skip "boring" grids (assume reachable) */
        if !borg_flow_dark_interesting(st, y, x) {
            continue;
        }

        /* don't go too far from the stairs */
        if borg_flow_misc::borg_flow_far_from_stairs(st, x, y, b_stair) {
            continue;
        }

        /* Careful -- Remember it */
        st.flow.temp_push(y, x);
    }

    /* Nothing */
    if st.flow.temp_n == 0 {
        return false;
    }

    wipe_and_clear(st);

    /* Create paths to useful grids */
    direct_temp(st);

    commit_and_step(st, Method::Torch)
}

/// Prepare to "flow" towards "interesting" grids (method 2)
///
/// This function is only used when the player is at least 4 grids away
/// from the outer dungeon wall, to prevent any nasty memory errors.
///
/// This function examines the grids just outside the torch-lit grids
/// for "unknown" grids, and flows directly towards them (one step).
fn borg_flow_dark_2(st: &mut BorgState, b_stair: i32) -> bool {
    /* Not in town */
    if !can_explore_dungeon(st, false) {
        return false;
    }

    /* Maximal radius */
    let light = st.borg.tr(BI_LIGHT);
    let r = track_r::dark_extent(Extent::TorchEdge { light }, || light + 1);

    /* Reset */
    st.flow.temp_n = 0;

    /* Four directions */
    for i in 0..4 {
        let y = st.borg.c.y + i32::from(engine::ddy_ddd(i)) * r;
        let x = st.borg.c.x + i32::from(engine::ddx_ddd(i)) * r;

        /* Check legality */
        if !track_r::dark_check(
            Check::RadiusPoint { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
            || !(y < 1 || x < 1 || y > AUTO_MAX_Y - 2 || x > AUTO_MAX_X - 2),
        ) {
            continue;
        }

        /* Acquire grid */
        let ag = *st.cave.grid(x, y);

        let unknown = u32::from(ag.feat) == FEAT_NONE;
        let visible = ag.info & BORG_VIEW != 0;
        if !track_r::dark_check(Check::RadiusTarget { unknown, visible }, || unknown && visible) {
            continue;
        }

        /* don't go too far from the stairs */
        if borg_flow_misc::borg_flow_far_from_stairs(st, x, y, b_stair) {
            continue;
        }

        /* Careful -- Remember it */
        st.flow.temp_push(y, x);
    }

    /* Nothing */
    if st.flow.temp_n == 0 {
        return false;
    }

    wipe_and_clear(st);

    /* Create paths to useful grids */
    direct_temp(st);

    commit_and_step(st, Method::TorchEdge)
}

/// How the region scans of methods 3-5 test the distance to the stairs.
#[derive(Clone, Copy)]
enum StairTest {
    /// `borg_flow_far_from_stairs(x, y, b_stair)`
    Leash,
    /// `borg_flow_far_from_stairs_dist(x, y, b_stair, leash)`
    Dist(i32),
}

/// Scan the region `(y1, x1)..=(y2, x2)` row by row for interesting,
/// reachable grids not too far from the stairs, into the `borg_temp_*`
/// list. With `stop_when_full`, stop once the list holds `AUTO_TEMP_MAX`
/// grids (method 5's paranoia check).
fn scan_region(
    st: &mut BorgState,
    (y1, x1, y2, x2): (i32, i32, i32, i32),
    b_stair: i32,
    test: StairTest,
    stop_when_full: bool,
) {
    for y in y1..=y2 {
        for x in x1..=x2 {
            /* Skip "boring" grids */
            if !borg_flow_dark_interesting(st, y, x) {
                continue;
            }

            /* Skip "unreachable" grids */
            if !borg_flow_dark_reachable(st, y, x) {
                continue;
            }

            /* don't go too far from the stairs */
            let far = match test {
                StairTest::Leash => borg_flow_misc::borg_flow_far_from_stairs(st, x, y, b_stair),
                StairTest::Dist(leash) => {
                    borg_flow_misc::borg_flow_far_from_stairs_dist(st, x, y, b_stair, leash)
                }
            };
            if far {
                continue;
            }

            /* Careful -- Remember it */
            st.flow.temp_push(y, x);

            /* Paranoia -- Check for overflow (double break) */
            if stop_when_full && i32::from(st.flow.temp_n) == AUTO_TEMP_MAX {
                return;
            }
        }
    }
}

/// Prepare to "flow" towards "interesting" grids (method 3)
///
/// Note the use of a limit on the "depth" of the flow, and of the flag
/// which avoids "unknown" grids when calculating the flow, both of which
/// help optimize this function to only handle "easily reachable" grids.
///
/// The "borg_temp" array is much larger than any "local region".
fn borg_flow_dark_3(st: &mut BorgState, b_stair: i32) -> bool {
    /* Not in town */
    if !can_explore_dungeon(st, false) {
        return false;
    }

    /* Local region */
    let region = local_region(st, track_r::dark_extent(Extent::LocalScan, || 4));

    /* Reset */
    st.flow.temp_n = 0;

    /* Examine the region */
    scan_region(st, region, b_stair, StairTest::Leash, false);

    /* Nothing interesting */
    if st.flow.temp_n == 0 {
        return false;
    }

    wipe_and_clear(st);

    /* Enqueue useful grids */
    enqueue_temp(st);

    /* Spread the flow (limit depth) */
    let range = track_r::dark_extent(Extent::LocalSpread, || 5);
    crate::borg_flow::borg_flow_spread(st, range, false, true, false, -1, false);

    commit_and_step(st, Method::Local)
}

/// Prepare to "flow" towards "interesting" grids (method 4)
///
/// Note that we avoid grids close to the edge of the panel, since they
/// induce panel scrolling, which is "expensive" in terms of CPU usage,
/// and because this allows us to "expand" the border by several grids
/// to lay down the "avoidance" border in known legal grids.
///
/// We avoid paths that would take us into different panels by setting
/// the "icky" flag for the "border" grids to prevent path construction,
/// and then clearing them when done, to prevent confusion elsewhere.
///
/// The "borg_temp" array is large enough to hold one panel full of grids.
fn borg_flow_dark_4(st: &mut BorgState, b_stair: i32) -> bool {
    let leash = borg_flow_misc::borg_get_leash(st, false);

    /* Not in town */
    if !can_explore_dungeon(st, true) {
        return false;
    }

    /* Local region */
    let (y1, x1, y2, x2) = local_region(st, track_r::dark_extent(Extent::PanelScan, || 11));

    /* Nothing yet */
    st.flow.temp_n = 0;

    /* Examine the panel */
    scan_region(st, (y1, x1, y2, x2), b_stair, StairTest::Dist(leash), false);

    /* Nothing useful */
    if st.flow.temp_n == 0 {
        return false;
    }

    wipe_and_clear(st);

    /* Enqueue useful grids */
    enqueue_temp(st);

    /* Expand borders */
    let (y1, x1, y2, x2) = (y1 - 1, x1 - 1, y2 + 1, x2 + 1);

    /* Avoid the edges */
    borg_flow_border(st, y1, x1, y2, x2, true);

    /* Spread the flow (limit depth Leash) */
    let level = st.borg.tr(BI_CLEVEL);
    let range = track_r::dark_extent(Extent::PanelSpread { level, leash }, || if level < 15 { leash } else { 250 });
    crate::borg_flow::borg_flow_spread(st, range, true, true, false, -1, false);

    /* Clear the edges (C bug 31: also forgets marks set before) */
    borg_flow_border(st, y1, x1, y2, x2, false);

    commit_and_step(st, Method::Panel)
}

/// Prepare to "flow" towards "interesting" grids (method 5)
fn borg_flow_dark_5(st: &mut BorgState, b_stair: i32) -> bool {
    let leash = borg_flow_misc::borg_get_leash(st, false);

    /* Not in town */
    if !can_explore_dungeon(st, false) {
        return false;
    }

    /* Nothing yet */
    st.flow.temp_n = 0;

    /* Examine every "legal" grid */
    let region = (1, 1, AUTO_MAX_Y - 2, AUTO_MAX_X - 2);
    scan_region(st, region, b_stair, StairTest::Dist(leash), true);

    /* Nothing useful */
    if st.flow.temp_n == 0 {
        return false;
    }

    wipe_and_clear(st);

    /* Enqueue useful grids */
    enqueue_temp(st);

    /* Spread the flow */
    /* (C has two identical "Short Leash" branches, for clevel <= 5 and
     * clevel <= 30; the tests have no side effects) */
    let brave = i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP);
    let level = st.borg.tr(BI_CLEVEL);
    let native = || if (level <= 5 && brave) || (level <= 30 && brave) { leash } else { 250 };
    let range = track_r::dark_extent(Extent::LevelSpread { level, brave, leash }, native);
    crate::borg_flow::borg_flow_spread(st, range, true, true, false, -1, false);

    commit_and_step(st, Method::Level)
}

/// Prepare to "flow" towards "interesting" grids
///
/// The "exploration" routines are broken into "near" and "far"
/// exploration, and each set is chosen via the flag below.
pub fn borg_flow_dark(st: &mut BorgState, neer: bool) -> bool {
    let mut b_j = -1;
    let mut b_stair = -1;

    /* Not if sitting in a sea of runes and we saw Morgoth recently */
    let rune_sea = st.borg.morgoth_position;
    let morgoth = rune_sea && st.borg.near.morgoth;
    if !track_r::dark_check(Check::Start { rune_sea, morgoth }, || !(rune_sea && morgoth)) {
        return false;
    }

    /* Paranoia */
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    if borg_flow_dark_interesting(st, cy, cx) {
        return false;
    }

    /* Check distance away from stairs, used later */
    /* Check for an existing "up stairs" (C bug 31: keeps the farthest) */
    let mut i = 0;
    while i < i32::from(st.stairs.less.num) {
        let (y, x) = st.stairs.less.at(i as usize);

        /* How far is the nearest up stairs */
        let j = engine::distance(st.borg.c, loc { x, y });

        /* skip the closer ones */
        if !track_r::dark_check(Check::FarthestStair { best: b_j, distance: j }, || b_j < j) {
            i += 1;
            continue;
        }

        /* track it */
        b_j = j;
        b_stair = i;
        i += 1;
    }

    let native = || if neer {
        Methods(&[Method::Torch, Method::TorchEdge, Method::Local])
    } else {
        Methods(&[Method::Panel, Method::Level])
    };
    track_r::dark_methods(neer, native).0.iter().any(|method| match method {
        Method::Torch => borg_flow_dark_1(st, b_stair),
        Method::TorchEdge => borg_flow_dark_2(st, b_stair),
        Method::Local => borg_flow_dark_3(st, b_stair),
        Method::Panel => borg_flow_dark_4(st, b_stair),
        Method::Level => borg_flow_dark_5(st, b_stair),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_direct_grid_matches_donor_in_every_octant() {
        let start = DirectGrid { x: 10, y: 10 };
        for dx in -8_i32..=8 {
            for dy in -8_i32..=8 {
                let distance = dx.abs().max(dy.abs());
                let end = DirectGrid { x: start.x + dx, y: start.y + dy };
                let path = DirectPath { start, end };
                for step in 0..=distance {
                    assert_eq!(native_direct_grid(path, step), path.grid(step));
                }
                assert_eq!(path.grid(distance), end);
            }
        }
    }
}
