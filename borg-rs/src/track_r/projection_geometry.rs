//! Integer line of sight and projection stepping.
//!
//! The LOS adapter supplies `borg_cave_sight_bold`. The patched-v19 profile
//! blocks passable rubble on intermediate tiles, and the other profiles use
//! the floor predicate directly.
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

/// `borg_los` with the origin check (`square_in_bounds_fully`) and the
/// floor test (`borg_cave_sight_bold(y, x)`) passed in.
pub(crate) fn los_with(
    y1: i32,
    x1: i32,
    y2: i32,
    x2: i32,
    origin_ok: impl FnOnce() -> bool,
    floor: impl Fn(i32, i32) -> bool,
) -> bool {
    /* Extract the offset */
    let dy = y2 - y1;
    let dx = x2 - x1;

    /* Extract the absolute offset */
    let ay = dy.abs();
    let ax = dx.abs();

    /* Handle adjacent (or identical) grids */
    if ax < 2 && ay < 2 {
        return true;
    }

    /* Paranoia -- require "safe" origin */
    if !origin_ok() {
        return false;
    }

    /* Directly South/North */
    if dx == 0 {
        if dy > 0 {
            /* South -- check for walls */
            let mut ty = y1 + 1;
            while ty < y2 {
                if !floor(ty, x1) {
                    return false;
                }
                ty += 1;
            }
        } else {
            /* North -- check for walls */
            let mut ty = y1 - 1;
            while ty > y2 {
                if !floor(ty, x1) {
                    return false;
                }
                ty -= 1;
            }
        }

        /* Assume los */
        return true;
    }

    /* Directly East/West */
    if dy == 0 {
        if dx > 0 {
            /* East -- check for walls */
            let mut tx = x1 + 1;
            while tx < x2 {
                if !floor(y1, tx) {
                    return false;
                }
                tx += 1;
            }
        } else {
            /* West -- check for walls */
            let mut tx = x1 - 1;
            while tx > x2 {
                if !floor(y1, tx) {
                    return false;
                }
                tx -= 1;
            }
        }

        /* Assume los */
        return true;
    }

    /* Extract some signs */
    let sx = if dx < 0 { -1 } else { 1 };
    let sy = if dy < 0 { -1 } else { 1 };

    if ax == 1 {
        /* Vertical "knights" */
        if ay == 2 && floor(y1 + sy, x1) {
            return true;
        }
    } else if ay == 1 {
        /* Horizontal "knights" */
        if ax == 2 && floor(y1, x1 + sx) {
            return true;
        }
    }

    /* Calculate scale factor div 2 */
    let f2 = ax * ay;

    /* Calculate scale factor */
    let f1 = f2 << 1;

    if ax >= ay {
        /* Travel horizontally */

        /* Let m = dy / dx * 2 * (dy * dx) = 2 * dy * dy */
        let mut qy = ay * ay;
        let m = qy << 1;

        let mut tx = x1 + sx;
        let mut ty;

        /* Consider the special case where slope == 1. */
        if qy == f2 {
            ty = y1 + sy;
            qy -= f1;
        } else {
            ty = y1;
        }

        /* Note (below) the case (qy == f2), where */
        /* the LOS exactly meets the corner of a tile. */
        while x2 - tx != 0 {
            if !floor(ty, tx) {
                return false;
            }

            qy += m;

            if qy < f2 {
                tx += sx;
            } else if qy > f2 {
                ty += sy;
                if !floor(ty, tx) {
                    return false;
                }
                qy -= f1;
                tx += sx;
            } else {
                ty += sy;
                qy -= f1;
                tx += sx;
            }
        }
    } else {
        /* Travel vertically */

        /* Let m = dx / dy * 2 * (dx * dy) = 2 * dx * dx */
        let mut qx = ax * ax;
        let m = qx << 1;

        let mut ty = y1 + sy;
        let mut tx;

        if qx == f2 {
            tx = x1 + sx;
            qx -= f1;
        } else {
            tx = x1;
        }

        /* Note (below) the case (qx == f2), where */
        /* the LOS exactly meets the corner of a tile. */
        while y2 - ty != 0 {
            if !floor(ty, tx) {
                return false;
            }

            qx += m;

            if qx < f2 {
                ty += sy;
            } else if qx > f2 {
                tx += sx;
                if !floor(ty, tx) {
                    return false;
                }
                qx -= f1;
                ty += sy;
            } else {
                tx += sx;
                qx -= f1;
                ty += sy;
            }
        }
    }

    /* Assume los */
    true
}

/// Calculate "incremental motion" (`borg_inc_motion`). Used by project()
/// and shoot(). Assumes that (*y,*x) lies on the path from (y1,x1) to
/// (y2,x2).
///
/// changing this to be more like project_path
/// note that this is much slower but much more accurate
pub fn borg_inc_motion(py: &mut i32, px: &mut i32, y1: i32, x1: i32, y2: i32, x2: i32) {
    /* Extract the distance travelled */
    /* Analyze "dy" */
    let (dy, sy) = if y2 < y1 { (y1 - y2, -1) } else { (y2 - y1, 1) };

    /* Analyze "dx" */
    let (dx, sx) = if x2 < x1 { (x1 - x2, -1) } else { (x2 - x1, 1) };

    /* Paranoia -- no motion */
    if dy == 0 && dx == 0 {
        return;
    }

    /* Number of "units" in one "half" grid */
    let half = dy * dx;

    /* Number of "units" in one "full" grid */
    let full = half << 1;

    /* First step is fixed */
    if *px == x1 && *py == y1 {
        if dy > dx {
            *py += sy;
        } else if dx > dy {
            *px += sx;
        } else {
            *px += sx;
            *py += sy;
        }
        return;
    }

    if dy > dx {
        /* Move mostly vertically */
        let mut k = dy;

        /* Start at tile edge */
        let mut frac = dx * dx;

        /* Let m = ((dx/dy) * full) = (dx * dx * 2) = (frac * 2) */
        let m = frac << 1;

        /* Start */
        let mut y = y1 + sy;
        let mut x = x1;

        /* Create the projection path */
        loop {
            if x == *px && y == *py {
                k = 1;
            }

            /* Slant */
            if m != 0 {
                /* Advance (X) part 1 */
                frac += m;

                /* Horizontal change */
                if frac >= half {
                    /* Advance (X) part 2 */
                    x += sx;

                    /* Advance (X) part 3 */
                    frac -= full;
                }
            }

            /* Advance (Y) */
            y += sy;

            /* Track distance */
            k -= 1;

            if k == 0 {
                *px = x;
                *py = y;
                return;
            }
        }
    } else if dx > dy {
        /* Move mostly horizontally */

        /* Start at tile edge */
        let mut frac = dy * dy;

        /* Let m = ((dy/dx) * full) = (dy * dy * 2) = (frac * 2) */
        let m = frac << 1;

        /* Start */
        let mut y = y1;
        let mut x = x1 + sx;
        let mut k = dx;

        /* Create the projection path */
        loop {
            if x == *px && y == *py {
                k = 1;
            }

            /* Slant */
            if m != 0 {
                /* Advance (Y) part 1 */
                frac += m;

                /* Vertical change */
                if frac >= half {
                    /* Advance (Y) part 2 */
                    y += sy;

                    /* Advance (Y) part 3 */
                    frac -= full;
                }
            }

            /* Advance (X) */
            x += sx;

            /* Track distance */
            k -= 1;

            if k == 0 {
                *px = x;
                *py = y;
                return;
            }
        }
    } else {
        /* Diagonal */

        /* Start */
        let mut k = dy;
        let mut y = y1 + sy;
        let mut x = x1 + sx;

        /* Create the projection path */
        loop {
            if x == *px && y == *py {
                k = 1;
            }

            /* Advance (Y) */
            y += sy;

            /* Advance (X) */
            x += sx;

            /* Track distance */
            k -= 1;

            if k == 0 {
                *px = x;
                *py = y;
                return;
            }
        }
    }
}

pub(crate) enum ProjectionMode<'a> {
    Ordinary { unknown_limit: &'a dyn Fn() -> i32 },
    Offset,
    Pure { block_origin_monster: bool },
    Dark,
}

pub(crate) struct ProjectionTile {
    pub unknown: bool,
    pub floor: bool,
    pub rubble: bool,
    pub monster: bool,
}

/// Traverse the donor ray using the terrain and obstruction rules for the shot.
pub(crate) fn projectable_with(
    (y1, x1): (i32, i32),
    (y2, x2): (i32, i32),
    max_range: impl Fn() -> i32,
    mode: ProjectionMode<'_>,
    rubble_blocks: bool,
    tile_at: impl Fn(i32, i32) -> ProjectionTile,
) -> bool {
    let needs_unknown = matches!(mode, ProjectionMode::Dark);
    let offset = matches!(mode, ProjectionMode::Offset);
    let (mut y, mut x) = (y1, x1);
    let mut saw_unknown = false;

    let mut distance = 0;
    while distance <= max_range() {
        let tile = tile_at(y, x);
        let unknown_limit = match mode {
            ProjectionMode::Ordinary { unknown_limit } => unknown_limit(),
            _ => 0,
        };
        if (tile.unknown && !needs_unknown && distance > unknown_limit)
            || (offset && tile.rubble)
            || (distance != 0 && !tile.floor)
        {
            break;
        }
        saw_unknown |= distance != 0 && tile.unknown;

        // A valid target can contain a monster. Offset shots also check
        // rubble before arrival, while the other shots check it afterward.
        if (y, x) == (y2, x2) && (!needs_unknown || saw_unknown) {
            return true;
        }

        let monster_blocks = match mode {
            ProjectionMode::Pure { block_origin_monster } => distance != 0 || block_origin_monster,
            ProjectionMode::Dark => true,
            ProjectionMode::Ordinary { .. } | ProjectionMode::Offset => false,
        };
        if (distance != 0 && rubble_blocks && tile.rubble) || (monster_blocks && tile.monster) {
            break;
        }

        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
        distance += 1;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Follow `borg_inc_motion` from (y1, x1) for `n` steps.
    fn path(y1: i32, x1: i32, y2: i32, x2: i32, n: usize) -> Vec<(i32, i32)> {
        let (mut y, mut x) = (y1, x1);
        let mut out = Vec::new();
        for _ in 0..n {
            borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);
            out.push((y, x));
        }
        out
    }

    #[test]
    fn inc_motion_straight_and_diagonal() {
        assert_eq!(path(5, 5, 5, 8, 3), vec![(5, 6), (5, 7), (5, 8)]);
        assert_eq!(path(5, 5, 2, 5, 3), vec![(4, 5), (3, 5), (2, 5)]);
        assert_eq!(path(5, 5, 8, 2, 3), vec![(6, 4), (7, 3), (8, 2)]);
        /* No motion */
        assert_eq!(path(5, 5, 5, 5, 1), vec![(5, 5)]);
    }

    #[test]
    fn inc_motion_slopes() {
        /* dx = 4, dy = 1: half = 4, frac starts 1, m = 2 */
        assert_eq!(
            path(10, 10, 11, 14, 4),
            vec![(10, 11), (10, 12), (11, 13), (11, 14)]
        );
        /* dy = 5, dx = 2: half = 10, frac starts 4, m = 8 */
        assert_eq!(
            path(10, 10, 5, 12, 5),
            vec![(9, 10), (8, 11), (7, 11), (6, 11), (5, 12)]
        );
        /* One step past the target the replay runs out of steps and the
         * position stays put (as in C) */
        assert_eq!(path(0, 0, 0, 2, 4), vec![(0, 1), (0, 2), (0, 3), (0, 3)]);
    }

    /// A hand-made map: '#' is a wall, anything else a floor.
    fn map_floor(rows: &'static [&'static str]) -> impl Fn(i32, i32) -> bool {
        move |y, x| {
            y >= 0
                && x >= 0
                && rows
                    .get(y as usize)
                    .and_then(|r| r.as_bytes().get(x as usize))
                    .is_some_and(|&c| c != b'#')
        }
    }

    const MAP: &[&str] = &[
        "##########", //
        "#........#", //
        "#..#.....#", //
        "#........#", //
        "#.....#..#", //
        "##########",
    ];

    #[test]
    fn los_on_hand_made_map() {
        let f = map_floor(MAP);
        let los = |y1, x1, y2, x2| los_with(y1, x1, y2, x2, || true, &f);
        /* Adjacent, even into walls */
        assert!(los(1, 1, 0, 0));
        /* Straight lines */
        assert!(los(1, 1, 1, 8));
        assert!(!los(2, 1, 2, 8));
        assert!(los(1, 3, 3, 3) == f(2, 3));
        assert!(!los(1, 3, 4, 3));
        assert!(!los(2, 8, 2, 1));
        assert!(!los(4, 3, 1, 3));
        /* Knight moves: open via the straight neighbour or blocked by it */
        assert!(los(1, 2, 3, 3));
        assert!(!los(1, 3, 3, 2));
        assert!(!los(4, 5, 3, 7));
        /* Shallow: open, blocked by (2,3), blocked by (4,6) after the
         * exact-corner case qy == f2 */
        assert!(los(1, 4, 3, 9));
        assert!(!los(1, 1, 4, 8));
        assert!(!los(3, 1, 4, 8));
        /* Steep: open through the corner case, blocked by (2,3) */
        assert!(los(1, 1, 4, 2));
        assert!(!los(1, 4, 4, 2));
        /* Slope == 1 */
        assert!(!los(1, 2, 3, 4));
        assert!(!los(1, 4, 4, 1));
        assert!(los(1, 5, 4, 2));
        /* Bad origin (adjacent grids never ask) */
        assert!(!los_with(1, 4, 3, 9, || false, &f));
        assert!(los_with(1, 1, 2, 2, || false, &f));
    }

    fn project_row(row: &str, target: i32, range: i32, mode: ProjectionMode<'_>, rubble_blocks: bool) -> bool {
        projectable_with((7, 0), (7, target), || range, mode, rubble_blocks, |y, x| {
            assert_eq!(y, 7);
            let tile = row.as_bytes()[x as usize];
            ProjectionTile {
                unknown: tile == b'?',
                floor: tile != b'#',
                rubble: tile == b':',
                monster: tile == b'M',
            }
        })
    }

    #[test]
    fn ordinary_projection_uses_the_supplied_unknown_limit() {
        let ordinary = |row, target, unknown_limit, rubble_blocks| {
            project_row(
                row, target, target, ProjectionMode::Ordinary { unknown_limit: &|| unknown_limit },
                rubble_blocks,
            )
        };
        assert!(ordinary("?M?", 2, 2, true));
        assert!(ordinary(":..", 2, 2, true));
        assert!(!ordinary("...?", 3, 2, false));
        assert!(ordinary("...?", 3, 3, false));
        assert!(!ordinary("...#", 3, 3, false));
        assert!(ordinary("...:", 3, 3, true));
        assert!(!ordinary(".:", 3, 3, true));
        assert!(ordinary(".:..", 3, 3, false));
    }

    #[test]
    fn offset_projection_rejects_rubble_at_the_origin_and_target() {
        let offset = |row, target, rubble_blocks| {
            project_row(row, target, target, ProjectionMode::Offset, rubble_blocks)
        };
        assert!(offset("?MM", 2, false));
        assert!(offset("?", 0, false));
        assert!(!offset(":", 0, false));
        assert!(!offset(":..", 2, false));
        assert!(!offset(".:", 2, false));
        assert!(!offset("..:", 2, false));
        assert!(!offset("..:", 2, true));
        assert!(!offset("..?", 2, false));
        assert!(!offset("..#", 2, false));
    }

    #[test]
    fn pure_projection_checks_terrain_before_arrival_and_obstructions_afterward() {
        let pure = |row, target, range, rubble_blocks| {
            project_row(row, target, range, ProjectionMode::Pure { block_origin_monster: false }, rubble_blocks)
        };
        assert!(pure("#..M", 3, 3, true));
        assert!(pure(":..", 2, 3, true));
        assert!(pure("...:", 3, 3, true));
        assert!(!pure("...#", 3, 3, false));
        assert!(!pure("...?", 3, 3, false));
        assert!(!pure(".M", 3, 3, false));
        assert!(!pure(".?", 3, 3, false));
        assert!(!pure(".:", 3, 3, true));
        assert!(pure(".:..", 3, 3, false));
        assert!(!pure("...", 3, 2, false));
    }

    #[test]
    fn dark_projection_requires_unknown_terrain_beyond_the_origin() {
        let dark = |row, target, rubble_blocks| {
            project_row(row, target, target, ProjectionMode::Dark, rubble_blocks)
        };
        assert!(!dark("?...", 3, false));
        assert!(dark("...?", 3, true));
        assert!(dark(":.?", 2, true));
        assert!(dark(".?.M", 3, true));
        assert!(dark(".?.:", 3, true));
        assert!(!dark(".?.#", 3, false));
        assert!(!dark(".?M", 3, false));
        assert!(!dark(".?:", 3, true));
        assert!(dark(".?:.", 3, false));
    }

    #[test]
    fn projection_preserves_the_origin_monster_rule() {
        let patched = ProjectionMode::Pure { block_origin_monster: false };
        let vanilla = ProjectionMode::Pure { block_origin_monster: true };
        assert!(project_row("M...", 3, 3, patched, true));
        assert!(!project_row("M", 3, 3, vanilla, false));
        assert!(!project_row("M", 3, 3, ProjectionMode::Dark, false));
        assert!(project_row("M", 0, 0, ProjectionMode::Pure { block_origin_monster: true }, false));
    }

    #[test]
    fn line_of_sight_checks_intermediate_tiles_in_order() {
        let probes = std::cell::RefCell::new(Vec::new());
        assert!(!los_with(
            1,
            1,
            1,
            6,
            || true,
            |y, x| {
                probes.borrow_mut().push((y, x));
                x != 4
            }
        ));
        assert_eq!(*probes.borrow(), [(1, 2), (1, 3), (1, 4)]);

        probes.borrow_mut().clear();
        assert!(los_with(
            1,
            6,
            1,
            2,
            || true,
            |y, x| {
                probes.borrow_mut().push((y, x));
                true
            }
        ));
        assert_eq!(*probes.borrow(), [(1, 5), (1, 4), (1, 3)]);
    }
}
