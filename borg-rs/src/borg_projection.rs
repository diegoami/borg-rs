//! Port of `borg-projection.c`: used to determine paths between two points.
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

pub use crate::track_r::projection_geometry::borg_inc_motion;
use crate::track_r::projection_geometry::los_with;

use crate::borg_cave::BorgGrid;
use crate::borg_cave_util::{borg_cave_sight_bold, borg_cave_floor_grid};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes};
use crate::borg_headers::borg_trait_h::{BI_CURHP, BI_MAXHP};
use crate::headers::list_mon_race_flags_h::RF_PASS_WALL;
use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_NONE, FEAT_PASS_RUBBLE};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::engine;

/// The module's globals.
#[derive(Default)]
pub struct ProjectionState {
    /// `borg_target_loc`: current targetted location
    pub target_loc: loc,
}

fn feat_is(g: &BorgGrid, feat: u32) -> bool {
    u32::from(g.feat) == feat
}

/// A simple, fast, integer-based line-of-sight algorithm (`borg_los`).
///
/// See "los()" in "cave-view.c" for complete documentation
pub fn borg_los(st: &BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> bool {
    los_with(
        y1,
        x1,
        y2,
        x2,
        || engine::square_in_bounds_fully(x1, y1),
        |y, x| borg_cave_sight_bold(st, y, x),
    )
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_los(st: &mut BorgState) {
    let terrain = [(18, 12), (19, 12), (20, 12), (21, 12), (18, 0), (19, 0), (20, 0), (21, 0)];
    let original = terrain.map(|(x, y)| st.cave.grid(x, y).feat);
    for (x, y) in terrain {
        st.cave.grid_mut(x, y).feat = FEAT_FLOOR as u8;
    }

    assert!(borg_los(st, 12, 18, 12, 22));
    st.cave.grid_mut(20, 12).feat = FEAT_GRANITE as u8;
    assert!(!borg_los(st, 12, 18, 12, 22));
    st.cave.grid_mut(20, 12).feat = FEAT_PASS_RUBBLE as u8;
    assert!(!borg_los(st, 12, 18, 12, 22));
    assert!(!borg_los(st, 0, 18, 0, 22));

    for ((x, y), feat) in terrain.into_iter().zip(original) {
        st.cave.grid_mut(x, y).feat = feat;
    }
}

/// `z_info->max_range`
fn max_range() -> i32 {
    i32::from(engine::z_info().max_range)
}

/// `borg_fear_region[borg.c.y / 11][borg.c.x / 11] >= borg.avoidance / 20`
fn fear_region_scary(st: &mut BorgState) -> bool {
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    i32::from(st.danger.fear_region[(cy / 11) as usize][(cx / 11) as usize]) >= i32::from(st.borg.avoidance) / 20
}

/// Check the projection from (x1,y1) to (x2,y2) (`borg_projectable`).
/// Assume that there is no monster in the way.
/// HACK: We refuse to assume that unknown grids are floors
/// Adapted from "projectable()" in "spells1.c".
pub fn borg_projectable(st: &mut BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> bool {
    /* Start at the initial location */
    let mut y = y1;
    let mut x = x1;

    /* Simulate the spell/missile path */
    let mut dist = 0;
    while dist <= max_range() {
        /* Get the grid */
        let ag = *st.cave.grid(x, y);

        if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 3
            || st.borg.morgoth_position
            || st.borg.mon.scary
        {
            /* Assume all unknown grids more than distance 20 from you
             * are walls--when I am wounded. This will make me more fearful
             * of the grids that are up to 19 spaces away.  I treat them as
             * regular floor grids.  Which means monsters are assumed to have
             * LOS on me.  I am also more likely to shoot into the dark grids.
             */
            if dist > 20 && feat_is(&ag, FEAT_NONE) {
                break;
            }
        } else if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
            /* Assume all unknow grids more than distance 10 from you
             * are walls--when I am wounded. This will make me more fearful
             * of the grids that are up to 9 spaces away.  I treat them as
             * regular floor grids.
             */
            if dist > 10 && feat_is(&ag, FEAT_NONE) {
                break;
            }
        } else if fear_region_scary(st) {
            /* If a non-LOS monster is attacking me, then it is probably has
             * LOS to me, so do not place walls on unknown grids.  This will
             * allow me the chance to attack monsters.
             *
             * This does not work if the non-LOS monster is invisible.
             * This helps in a case like this:
             *####################          1.  Player has ESP and can sense the
             *                                  priest.
             *......@......      p          2.  Priest has cast a spell at the
             *                                  player.
             *#############                 3.  Unknown grids are between player
             *                                  and priest
             *                              4.  Borg has created regional fear
             *                                  from non-LOS priest.
             */
            if dist > max_range() && feat_is(&ag, FEAT_NONE) {
                break;
            }
        } else {
            /* Assume all unknow grids more than distance 3 from you
             * are walls.  This makes me brave and chancey.
             */
            if dist > 2 && feat_is(&ag, FEAT_NONE) {
                break;
            }
        }
        /* Never pass through walls/doors */
        if dist != 0 && !borg_cave_floor_grid(&ag) {
            break;
        }

        /* Check for arrival at "final target" */
        if x == x2 && y == y2 {
            return true;
        }

        if crate::track_r::PATCHED_V19 && dist != 0 && feat_is(&ag, FEAT_PASS_RUBBLE) {
            break;
        }

        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
        dist += 1;
    }

    /* Assume obstruction */
    false
}

/// Check the projection from (x1,y1) to (x2,y2)
/// (`borg_offset_projectable`).
/// Assume that there is no monster in the way.
/// We refuse to assume that unknown grids are floors
/// Adapted from "projectable()" in "spells1.c".
/// This is used by borg_offset()
pub fn borg_offset_projectable(st: &BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> bool {
    /* Start at the initial location */
    let mut y = y1;
    let mut x = x1;

    /* Simulate the spell/missile path */
    let mut dist = 0;
    while dist <= max_range() {
        /* Get the grid */
        let ag = st.cave.grid(x, y);

        /* Assume all unknown grids are walls. */
        if dist != 0 && feat_is(ag, FEAT_NONE) {
            break;
        }

        /* Never pass through rubble */
        if feat_is(ag, FEAT_PASS_RUBBLE) {
            break;
        }

        /* Never pass through walls/doors */
        if dist != 0 && !borg_cave_floor_grid(ag) {
            break;
        }

        /* Check for arrival at "final target" */
        if x == x2 && y == y2 {
            return true;
        }

        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
        dist += 1;
    }

    /* Assume obstruction */
    false
}

/// Check the projection from (x1,y1) to (x2,y2) (`borg_projectable_pure`).
/// Assume that monsters in the way will stop the projection
/// We refuse to assume that unknown grids are floors
/// In fact, we assume they are walls.
/// Adapted from "projectable()" in "spells1.c".
pub fn borg_projectable_pure(st: &BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> bool {
    /* Start at the initial location */
    let mut y = y1;
    let mut x = x1;

    /* Simulate the spell/missile path */
    let mut dist = 0;
    while dist <= max_range() {
        /* Get the grid */
        let ag = st.cave.grid(x, y);

        /* Assume unknown grids are walls */
        if dist != 0 && feat_is(ag, FEAT_NONE) {
            break;
        }

        /* Never pass through walls/doors */
        if dist != 0 && !borg_cave_floor_grid(ag) {
            break;
        }

        /* Check for arrival at "final target" */
        if x == x2 && y == y2 {
            return true;
        }

        if crate::track_r::PATCHED_V19 && dist != 0 && feat_is(ag, FEAT_PASS_RUBBLE) {
            break;
        }

        /* Stop at monsters (not the caster's own grid) */
        if (cfg!(feature = "vanilla-angband") || dist != 0) && ag.kill != 0 {
            break;
        }

        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
        dist += 1;
    }

    /* Assume obstruction */
    false
}

/// Check the projection from (x1,y1) to (x2,y2) (`borg_projectable_dark`).
/// Assume that monsters in the way will stop the projection.
/// Assume that an unknown grid is a floor grid.
/// We want at least one unknown grid.
///
/// This routine is used mainly aiming beams of light and
/// shooting into darkness, testing the projection path.
pub fn borg_projectable_dark(st: &BorgState, y1: i32, x1: i32, y2: i32, x2: i32) -> bool {
    let mut unknown = 0;

    /* Start at the initial location */
    let mut y = y1;
    let mut x = x1;

    /* Simulate the spell/missile path */
    let mut dist = 0;
    while dist <= max_range() {
        /* Get the grid */
        let ag = st.cave.grid(x, y);

        /* We want at least 1 unknown grid */
        if dist != 0 && feat_is(ag, FEAT_NONE) {
            unknown += 1;
        }

        /* Never pass through walls/doors */
        if dist != 0 && !borg_cave_floor_grid(ag) {
            break;
        }

        /* Check for arrival at "final target" */
        if x == x2 && y == y2 && unknown >= 1 {
            return true;
        }

        if crate::track_r::PATCHED_V19 && dist != 0 && feat_is(ag, FEAT_PASS_RUBBLE) {
            break;
        }

        /* Stop at monsters */
        if ag.kill != 0 {
            break;
        }

        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
        dist += 1;
    }

    /* Assume obstruction */
    false
}

/// Helper to change the old y/x/y2/x2 to loc/loc (`borg_distance`).
pub fn borg_distance(y: i32, x: i32, y2: i32, x2: i32) -> i32 {
    engine::distance(loc { x, y }, loc { x: x2, y: y2 })
}

/// Target a location (`borg_target`). Can be used alone or at
/// "Direction?" prompt.
///
/// Warning -- This will only work for locations on the current panel
pub fn borg_target(st: &mut BorgState, t: loc, require_monster: bool) -> bool {
    let kill_idx = st.cave.grid(t.x, t.y).kill;

    /* Log */
    /* Report a little bit */
    if kill_idx != 0 {
        let kill = st.kills.kills[usize::from(kill_idx)];
        let mut msg = b"# Targeting ".to_vec();
        msg.extend_from_slice(crate::borg_flow_kill::borg_race_name(i32::from(kill.r_idx)).to_bytes());
        msg.extend_from_slice(
            format!(" who has {} Hit Points ({},{}).", kill.power, t.y, t.x).as_bytes(),
        );
        borg_note_bytes(st, &msg);
    } else {
        borg_note(st, &format!("# Targeting location ({},{})", t.y, t.x));
    }

    /* Target mode */
    borg_keypress(st, u32::from(b'*'));

    /* Target a location */
    borg_keypress(st, u32::from(b'p'));

    /* Determine "path" */
    let mut x1 = st.borg.c.x;
    let mut y1 = st.borg.c.y;
    let x2 = t.x;
    let y2 = t.y;

    /* Move to the location (diagonals) */
    while y1 < y2 && x1 < x2 {
        borg_keypress(st, u32::from(b'3'));
        y1 += 1;
        x1 += 1;
    }
    while y1 < y2 && x1 > x2 {
        borg_keypress(st, u32::from(b'1'));
        y1 += 1;
        x1 -= 1;
    }
    while y1 > y2 && x1 < x2 {
        borg_keypress(st, u32::from(b'9'));
        y1 -= 1;
        x1 += 1;
    }
    while y1 > y2 && x1 > x2 {
        borg_keypress(st, u32::from(b'7'));
        y1 -= 1;
        x1 -= 1;
    }

    /* Move to the location */
    while y1 < y2 {
        borg_keypress(st, u32::from(b'2'));
        y1 += 1;
    }
    while y1 > y2 {
        borg_keypress(st, u32::from(b'8'));
        y1 -= 1;
    }
    while x1 < x2 {
        borg_keypress(st, u32::from(b'6'));
        x1 += 1;
    }
    while x1 > x2 {
        borg_keypress(st, u32::from(b'4'));
        x1 -= 1;
    }

    if require_monster {
        borg_keypress(st, u32::from(b'm'));
    }

    /* Select the target */
    borg_keypress(st, u32::from(b'5'));

    /* Carry these variables to be used on reporting spell
     * pathway
     */
    st.projection.target_loc.y = t.y;
    st.projection.target_loc.x = t.x;

    /* Success */
    true
}

/// `borg_grids[y][x].feat == FEAT_FLOOR`
fn is_floor(st: &BorgState, x: i32, y: i32) -> bool {
    feat_is(st.cave.grid(x, y), FEAT_FLOOR)
}

/// Mark spot along the target path a wall (`borg_target_unknown_wall`).
/// This will mark the unknown squares as a wall.  This might not be
/// the wall we ran into but also might be.
///
/// Warning -- This will only work for locations on the current panel
pub fn borg_target_unknown_wall(st: &mut BorgState, y: i32, x: i32) -> bool {
    let mut y_hall = false;
    let mut x_hall = false;

    borg_note(st, &format!("# Perhaps wall near targetted location ({},{})", y, x));

    /* Determine "path" */
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let mut n_x = cx;
    let mut n_y = cy;

    /* check for 'in a hall' x axis */
    /* This check is for this: */
    /*
     *      x        x
     *    ..@.  or  .@..
     *      x        x
     *
     * 'x' being 'not a floor' and '.' being a floor.
     *
     * We would like to know if in a hall so we can place
     * the suspect wall off the hallway path.
     * like this:######x  P
     * ........@....
     * ##################
     * The shot may miss and we want the borg to guess the
     * wall to be at the X instead of first unkown grid which
     * is 3 west and 1 south of the X.
     */

    if (is_floor(st, cx, cy + 1)
        && is_floor(st, cx, cy - 1)
        && (is_floor(st, cx, cy + 2) || is_floor(st, cx, cy - 2)))
        && (!is_floor(st, cx + 1, cy) && !is_floor(st, cx - 1, cy))
    {
        x_hall = true;
    }

    /* check for 'in a hall' y axis.
     * Again, we want to place the suspected wall off our
     * hallway.
     */
    if (is_floor(st, cx + 1, cy)
        && is_floor(st, cx - 1, cy)
        && (is_floor(st, cx + 2, cy) || is_floor(st, cx - 2, cy)))
        && (!is_floor(st, cx, cy + 1) && !is_floor(st, cx, cy - 1))
    {
        y_hall = true;
    }

    loop {
        let kill_idx = st.cave.grid(n_x, n_y).kill;
        let kill = st.kills.kills[usize::from(kill_idx)];

        if engine::race_flag_has(usize::from(kill.r_idx), RF_PASS_WALL) {
            borg_note(
                st,
                &format!(
                    "# Guessing wall ({},{}) under ghostly target ({},{})",
                    n_y, n_x, n_y, n_x
                ),
            );
            st.cave.grid_mut(n_x, n_y).feat = FEAT_GRANITE as u8;
            return true; /* not sure... should we return here? */
        }

        if feat_is(st.cave.grid(n_x, n_y), FEAT_NONE)
            && (n_y != st.borg.c.y || !y_hall)
            && (n_x != st.borg.c.x || !x_hall)
        {
            borg_note(
                st,
                &format!("# Guessing wall ({},{}) near target ({},{})", n_y, n_x, y, x),
            );
            st.cave.grid_mut(n_x, n_y).feat = FEAT_GRANITE as u8;
            return true; /* not sure... should we return here?
                          maybe should mark ALL unknowns in path... */
        }

        /* Pathway found the target. */
        if n_x == x && n_y == y {
            /* end of the pathway */
            let (cy, cx) = (st.borg.c.y, st.borg.c.x);
            borg_inc_motion(&mut n_y, &mut n_x, y, x, cy, cx);
            borg_note(
                st,
                &format!("# Guessing wall ({},{}) near target ({},{})", n_y, n_x, y, x),
            );
            st.cave.grid_mut(n_x, n_y).feat = FEAT_GRANITE as u8;
            return true;
        }

        /* Calculate the new location */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        borg_inc_motion(&mut n_y, &mut n_x, cy, cx, y, x);
    }
}
