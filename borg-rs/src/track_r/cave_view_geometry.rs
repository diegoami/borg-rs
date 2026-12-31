//! Ordered cave view rays and octant strips.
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

pub(crate) struct ViewTile {
    pub transparent: bool,
    pub viewed: bool,
    pub easy: bool,
}

pub(crate) trait ViewMap {
    fn in_bounds_fully(&self, y: i32, x: i32) -> bool;
    fn tile(&self, y: i32, x: i32) -> ViewTile;
    fn line_of_sight(&self, y: i32, x: i32) -> bool;
    fn mark(&mut self, y: i32, x: i32, easy: bool);
}

/// Consider a strip tile using two neighbours already processed by the scan.
/// Walls can enter the view, but still stop the current strip.
fn update_view_aux(
    map: &mut impl ViewMap,
    y: i32,
    x: i32,
    y1: i32,
    x1: i32,
    y2: i32,
    x2: i32,
) -> bool {
    let primary = map.tile(y1, x1);
    let secondary = map.tile(y2, x2);
    let primary_visible = primary.transparent && primary.viewed;
    let secondary_visible = secondary.transparent && secondary.viewed;
    if !primary_visible && !secondary_visible {
        return true;
    }

    let wall = !map.tile(y, x).transparent;
    // The donor's vis1/vis2 denote the easy primary/secondary neighbours.
    // Two easy neighbours set the easy mark. An easy primary, two visible
    // neighbours, or a wall can mark the target without a LOS check.
    let primary_easy = primary_visible && primary.easy;
    let secondary_easy = secondary_visible && secondary.easy;
    if primary_easy || (primary_visible && secondary_visible) || wall || map.line_of_sight(y, x) {
        map.mark(y, x, primary_easy && secondary_easy);
        return wall;
    }

    true
}

/// Steps 2 and 3: scan from (x, y) in direction (dx, dy) for `d` in
/// `1..=limit`, marking grids as easily viewable until a wall. Grids not
/// fully in bounds are skipped (not a stop). Returns the final `d`.
fn scan_ray(map: &mut impl ViewMap, y: i32, x: i32, dy: i32, dx: i32, limit: i32) -> i32 {
    let mut d = 1;
    while d <= limit {
        let gx = x + dx * d;
        let gy = y + dy * d;

        /* Caution */
        if map.in_bounds_fully(gy, gx) {
            map.mark(gy, gx, true);
            if !map.tile(gy, gx).transparent {
                break;
            }
        }
        d += 1;
    }
    d
}

/// Step 4: scan grid `d` (1..=m) of strip `n`, noticing "blockage".
/// `aux(d)` gives the `borg_update_view_aux` arguments. Returns the new
/// limit for the next strip (`k + 1`).
fn scan_strip(
    map: &mut impl ViewMap,
    n: i32,
    m: i32,
    limit: i32,
    aux: impl Fn(i32) -> (i32, i32, i32, i32, i32, i32),
) -> i32 {
    let mut k = n;
    let mut d = 1;
    while d <= m {
        let (y, x, y1, x1, y2, x2) = aux(d);

        /* Check grid "d" in strip "n", notice "blockage" */
        if update_view_aux(map, y, x, y1, x1, y2, x2) {
            if n + d >= limit {
                break;
            }
        }
        /* Track most distant "non-blockage" */
        else {
            k = n + d;
        }
        d += 1;
    }

    /* Limit the next strip */
    k + 1
}

/// Record the origin, the diagonal and axial rays, then the octant strips.
pub(crate) fn collect_view(
    map: &mut impl ViewMap,
    (y, x): (i32, i32),
    (height, width): (i32, i32),
    full: i32,
) {
    let over = full * 3 / 2;
    map.mark(y, x, true);

    /*** Step 2 -- Major Diagonals ***/

    /* Limit */
    let z = full * 2 / 3;

    /* Scan south-east */
    scan_ray(map, y, x, 1, 1, z);

    /* Scan south-west */
    scan_ray(map, y, x, 1, -1, z);

    /* Scan north-east */
    scan_ray(map, y, x, -1, 1, z);

    /* Scan north-west */
    scan_ray(map, y, x, -1, -1, z);

    /*** Step 3 -- major axes ***/

    /* Scan south */
    let d = scan_ray(map, y, x, 1, 0, full);

    /* Initialize the "south strips" */
    let mut se = d;
    let mut sw = d;

    /* Scan north */
    let d = scan_ray(map, y, x, -1, 0, full);

    /* Initialize the "north strips" */
    let mut ne = d;
    let mut nw = d;

    /* Scan east */
    let d = scan_ray(map, y, x, 0, 1, full);

    /* Initialize the "east strips" */
    let mut es = d;
    let mut en = d;

    /* Scan west */
    let d = scan_ray(map, y, x, 0, -1, full);

    /* Initialize the "west strips" */
    let mut ws = d;
    let mut wn = d;

    /*** Step 4 -- Divide each "octant" into "strips" ***/

    /* Now check each "diagonal" (in parallel) */
    let mut n = 1;
    while n <= over / 2 {
        /* Acquire the "bounds" of the maximal circle */
        let mut z = over - n - n;
        if z > full - n {
            z = full - n;
        }
        while (z + n + (n >> 1)) > full {
            z -= 1;
        }

        /* Access the four diagonal grids */
        let ypn = y + n;
        let ymn = y - n;
        let xpn = x + n;
        let xmn = x - n;

        /* South strip */
        if ypn < height - 1 {
            /* Maximum distance */
            let m = z.min((height - 1) - ypn);

            /* East side */
            if (xpn < width) && (n < se) {
                se = scan_strip(map, n, m, se, |d| {
                    (ypn + d, xpn, ypn + d - 1, xpn - 1, ypn + d - 1, xpn)
                });
            }

            /* West side */
            if (xmn >= 0) && (n < sw) {
                sw = scan_strip(map, n, m, sw, |d| {
                    (ypn + d, xmn, ypn + d - 1, xmn + 1, ypn + d - 1, xmn)
                });
            }
        }

        /* North strip */
        if ymn > 0 {
            /* Maximum distance */
            let m = z.min(ymn);

            /* East side */
            if (xpn < width) && (n < ne) {
                ne = scan_strip(map, n, m, ne, |d| {
                    (ymn - d, xpn, ymn - d + 1, xpn - 1, ymn - d + 1, xpn)
                });
            }

            /* West side */
            if (xmn >= 0) && (n < nw) {
                nw = scan_strip(map, n, m, nw, |d| {
                    (ymn - d, xmn, ymn - d + 1, xmn + 1, ymn - d + 1, xmn)
                });
            }
        }

        /* East strip */
        if xpn < width - 1 {
            /* Maximum distance */
            let m = z.min((width - 1) - xpn);

            /* South side */
            if (ypn < height) && (n < es) {
                es = scan_strip(map, n, m, es, |d| {
                    (ypn, xpn + d, ypn - 1, xpn + d - 1, ypn, xpn + d - 1)
                });
            }

            /* North side */
            if (ymn >= 0) && (n < en) {
                en = scan_strip(map, n, m, en, |d| {
                    (ymn, xpn + d, ymn + 1, xpn + d - 1, ymn, xpn + d - 1)
                });
            }
        }

        /* West strip */
        if xmn > 0 {
            /* Maximum distance */
            let m = z.min(xmn);

            /* South side */
            if (ypn < height) && (n < ws) {
                ws = scan_strip(map, n, m, ws, |d| {
                    (ypn, xmn - d, ypn - 1, xmn - d + 1, ypn, xmn - d + 1)
                });
            }

            /* North side */
            if (ymn >= 0) && (n < wn) {
                wn = scan_strip(map, n, m, wn, |d| {
                    (ymn, xmn - d, ymn + 1, xmn - d + 1, ymn, xmn - d + 1)
                });
            }
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const SIZE: i32 = 9;

    struct TestMap {
        tiles: [[ViewTile; SIZE as usize]; SIZE as usize],
        marked: Vec<(i32, i32, bool)>,
        los: bool,
        los_calls: Cell<usize>,
    }

    impl TestMap {
        fn open() -> Self {
            Self {
                tiles: std::array::from_fn(|_| std::array::from_fn(|_| ViewTile {
                    transparent: true,
                    viewed: false,
                    easy: false,
                })),
                marked: Vec::new(),
                los: false,
                los_calls: Cell::new(0),
            }
        }
    }

    impl ViewMap for TestMap {
        fn in_bounds_fully(&self, y: i32, x: i32) -> bool {
            (1..SIZE - 1).contains(&y) && (1..SIZE - 1).contains(&x)
        }

        fn tile(&self, y: i32, x: i32) -> ViewTile {
            let tile = &self.tiles[y as usize][x as usize];
            ViewTile { transparent: tile.transparent, viewed: tile.viewed, easy: tile.easy }
        }

        fn line_of_sight(&self, _: i32, _: i32) -> bool {
            self.los_calls.set(self.los_calls.get() + 1);
            self.los
        }

        fn mark(&mut self, y: i32, x: i32, easy: bool) {
            let tile = &mut self.tiles[y as usize][x as usize];
            assert!(!tile.viewed);
            tile.viewed = true;
            tile.easy |= easy;
            self.marked.push((y, x, easy));
        }
    }

    #[test]
    fn view_starts_with_origin_diagonals_and_axes_in_donor_order() {
        let mut map = TestMap::open();
        collect_view(&mut map, (4, 4), (SIZE, SIZE), 3);
        assert_eq!(&map.marked[..21], [
            (4, 4, true),
            (5, 5, true), (6, 6, true), (5, 3, true), (6, 2, true),
            (3, 5, true), (2, 6, true), (3, 3, true), (2, 2, true),
            (5, 4, true), (6, 4, true), (7, 4, true),
            (3, 4, true), (2, 4, true), (1, 4, true),
            (4, 5, true), (4, 6, true), (4, 7, true),
            (4, 3, true), (4, 2, true), (4, 1, true),
        ]);
        assert_eq!(map.marked.len(), 37);
    }

    #[test]
    fn ray_marks_the_blocking_wall_and_excludes_the_map_border() {
        let mut map = TestMap::open();
        map.tiles[4][5].transparent = false;
        assert_eq!(scan_ray(&mut map, 4, 4, 0, 1, 3), 1);
        assert_eq!(map.marked, [(4, 5, true)]);
        assert_eq!(scan_ray(&mut map, 4, 4, 0, -1, 5), 6);
        assert_eq!(&map.marked[1..], [(4, 3, true), (4, 2, true), (4, 1, true)]);
    }

    #[test]
    fn strip_requires_two_easy_neighbours_for_an_easy_mark() {
        let mut map = TestMap::open();
        map.tiles[3][3].viewed = true;
        map.tiles[3][3].easy = true;
        map.tiles[3][4].viewed = true;

        assert!(!update_view_aux(&mut map, 4, 4, 3, 3, 3, 4));
        assert_eq!(map.marked, [(4, 4, false)]);
        assert_eq!(map.los_calls.get(), 0);
    }

    #[test]
    fn strip_checks_neighbour_visibility_before_falling_back_to_los() {
        let mut map = TestMap::open();
        assert!(update_view_aux(&mut map, 4, 4, 3, 3, 3, 4));
        assert!(map.marked.is_empty());
        assert_eq!(map.los_calls.get(), 0);

        map.tiles[3][4].viewed = true;
        map.tiles[3][4].easy = true;
        assert!(update_view_aux(&mut map, 4, 4, 3, 3, 3, 4));
        assert!(map.marked.is_empty());
        assert_eq!(map.los_calls.get(), 1);
        map.los = true;
        assert!(!update_view_aux(&mut map, 4, 4, 3, 3, 3, 4));
        assert_eq!(map.marked, [(4, 4, false)]);
        assert_eq!(map.los_calls.get(), 2);

        map.tiles[3][3].viewed = true;
        map.tiles[3][3].easy = true;
        map.tiles[4][5].transparent = false;
        assert!(update_view_aux(&mut map, 4, 5, 3, 3, 3, 4));
        assert_eq!(map.marked[1], (4, 5, true));
        assert_eq!(map.los_calls.get(), 2);
    }
}
