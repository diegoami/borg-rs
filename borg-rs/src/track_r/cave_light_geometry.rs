//! Ordered collection of cave tiles lit by the player.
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

#[cfg(any(test, not(feature = "vanilla-angband")))]
pub(crate) fn collect_radius_light<S>(
    state: &mut S,
    (cy, cx): (i32, i32),
    (height, width): (i32, i32),
    radius: i32,
    mut remaining: usize,
    visible: impl Fn(&S, i32, i32) -> bool,
    mut emit: impl FnMut(&mut S, i32, i32),
) {
    for y in (cy - radius).max(0)..=(cy + radius).min(height - 1) {
        for x in (cx - radius).max(0)..=(cx + radius).min(width - 1) {
            if (y, x) == (cy, cx) || !visible(state, y, x) {
                continue;
            }

            if remaining == 0 {
                return;
            }
            emit(state, y, x);
            remaining -= 1;
        }
    }
}

/// Keep upstream's grid order, including duplicate west-corner entries.
#[cfg(any(test, feature = "vanilla-angband"))]
pub(crate) fn collect_vanilla_light<S>(
    state: &mut S,
    (cy, cx): (i32, i32),
    (height, width): (i32, i32),
    light: i32,
    floor: impl Fn(&S, i32, i32) -> bool,
    in_view: impl Fn(&S, i32, i32) -> bool,
    mut emit: impl FnMut(&mut S, i32, i32),
) {
    /* Radius 1 -- torch radius */
    if light >= 1 {
        /* Adjacent grid */
        emit(state, cy + 1, cx);
        emit(state, cy - 1, cx);
        emit(state, cy, cx + 1);
        emit(state, cy, cx - 1);

        /* Diagonal grids */
        emit(state, cy + 1, cx + 1);
        emit(state, cy + 1, cx - 1);
        emit(state, cy - 1, cx + 1);
        emit(state, cy - 1, cx - 1);
    }

    /* Radius 2 -- lantern radius */
    if light >= 2 && cy + 2 < height && cy - 2 > 0 && cx + 2 < width && cx - 2 > 0 {
        /* South of the player */
        if floor(state, cy + 2, cx) {
            emit(state, cy + 2, cx);
            emit(state, cy + 2, cx + 2);
            emit(state, cy + 2, cx - 2);
        }

        /* North of the player */
        if floor(state, cy - 2, cx) {
            emit(state, cy - 2, cx);
            emit(state, cy - 2, cx + 2);
            emit(state, cy - 2, cx - 2);
        }

        /* East of the player */
        if floor(state, cy, cx + 2) {
            emit(state, cy, cx + 2);
            emit(state, cy + 1, cx + 2);
            emit(state, cy - 1, cx + 2);
        }

        /* West of the player */
        if floor(state, cy, cx - 2) {
            emit(state, cy, cx - 2);
            /* C bug (kept): should be y+1 / y-1 like "East"; see c-bugs.md */
            emit(state, cy + 2, cx - 2);
            emit(state, cy - 2, cx - 2);
        }
    }

    /* Radius 3+ -- artifact radius */
    if light >= 3 && cy + 3 < height && cy - 3 > 0 && cx + 3 < width && cx - 3 > 0 {
        /* Maximal radius */
        /* Paranoia -- see "LITE_MAX" */
        let p = light.min(5);

        /* South-East of the player */
        if floor(state, cy + 3, cx + 3) {
            emit(state, cy + 3, cx + 3);
        }

        /* South-West of the player */
        if floor(state, cy + 3, cx - 3) {
            emit(state, cy + 3, cx - 3);
        }

        /* North-East of the player */
        if floor(state, cy - 3, cx + 3) {
            emit(state, cy - 3, cx + 3);
        }

        /* North-West of the player */
        if floor(state, cy - 3, cx - 3) {
            emit(state, cy - 3, cx - 3);
        }

        /* Maximal north */
        let min_y = (cy - p).max(0);

        /* Maximal south */
        let max_y = (cy + p).min(height - 1);

        /* Maximal west */
        let min_x = (cx - p).max(0);

        /* Maximal east */
        let max_x = (cx + p).min(width - 1);

        /* Scan the maximal box */
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dy = (cy - y).abs();
                let dx = (cx - x).abs();

                /* Skip the "central" grids (above) */
                if dy <= 2 && dx <= 2 {
                    continue;
                }

                /* Approximate the distance "as the bird flies" (straight-line).
                 * Ignores obstacles and does not follow walkable paths like
                 * pathfinding code elsewhere.
                 */
                let d = if dy > dx { dy + (dx >> 1) } else { dx + (dy >> 1) };

                /* Skip distant grids */
                if d > p {
                    continue;
                }

                /* Viewable, nearby, grids get "torch lit" */
                if in_view(state, y, x) {
                    /* This grid is "torch lit" */
                    emit(state, y, x);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn radius_light_clips_and_stops_at_capacity_in_row_order() {
        let checked = RefCell::new(Vec::new());
        let mut lit = Vec::new();
        collect_radius_light(
            &mut lit,
            (0, 1),
            (2, 4),
            1,
            2,
            |_, y, x| {
                checked.borrow_mut().push((y, x));
                (y, x) != (0, 0)
            },
            |lit, y, x| lit.push((y, x)),
        );
        assert_eq!(lit, [(0, 2), (1, 0)]);
        assert_eq!(checked.into_inner(), [(0, 0), (0, 2), (1, 0), (1, 1)]);
    }

    #[test]
    fn vanilla_light_keeps_torch_order_and_duplicate_west_corners() {
        let mut lit = Vec::new();
        collect_vanilla_light(
            &mut lit,
            (5, 5),
            (12, 12),
            2,
            |_, _, _| true,
            |_, _, _| panic!("the view scan starts at radius three"),
            |lit, y, x| lit.push((y, x)),
        );
        assert_eq!(lit, [
            (6, 5), (4, 5), (5, 6), (5, 4),
            (6, 6), (6, 4), (4, 6), (4, 4),
            (7, 5), (7, 7), (7, 3),
            (3, 5), (3, 7), (3, 3),
            (5, 7), (6, 7), (4, 7),
            (5, 3), (7, 3), (3, 3),
        ]);
    }

    #[test]
    fn vanilla_outer_scan_filters_by_view_clips_and_caps_radius() {
        let mut lit = Vec::new();
        collect_vanilla_light(
            &mut lit,
            (7, 7),
            (12, 12),
            9,
            |_, y, x| (y, x) == (10, 10),
            |_, y, x| matches!((y, x), (2, 7) | (6, 7) | (7, 11) | (11, 11) | (7, 12)),
            |lit, y, x| lit.push((y, x)),
        );
        assert_eq!(&lit[8..], [(10, 10), (2, 7), (7, 11)]);
    }

    #[test]
    fn vanilla_light_skips_larger_rings_at_the_strict_edge() {
        let mut lit = Vec::new();
        collect_vanilla_light(
            &mut lit,
            (2, 2),
            (12, 12),
            5,
            |_, _, _| panic!("the origin is too close to the map edge"),
            |_, _, _| panic!("the origin is too close to the map edge"),
            |lit, y, x| lit.push((y, x)),
        );
        assert_eq!(lit.len(), 8);
    }
}
