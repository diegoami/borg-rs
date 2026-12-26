//! Port of `borg-cave-light.c`: handle lighted squares in the cave.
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

use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_headers::borg_trait_h::{BI_CLASS, BI_CLEVEL, BI_LIGHT};
#[cfg(feature = "vanilla-angband")]
use crate::borg_cave_util::borg_cave_floor_bold;
#[cfg(feature = "vanilla-angband")]
use crate::borg_cave_view::BORG_VIEW;
#[cfg(not(feature = "vanilla-angband"))]
use crate::borg_projection::borg_los;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// Maximum number of grids tracked for personal light or a flow to permanent light.
pub const AUTO_LIGHT_MAX: usize = 1536;

/// Necromancer class index in the Borg's class table.
const CLASS_NECROMANCER: i32 = 4;

/// Grid info flag: the grid is lit by the player's light (`BORG_LIGHT`,
/// borg-cave.h).
pub const BORG_LIGHT: u16 = 0x10;

/// The sets of grids marked as `BORG_LIGHT` (`borg_light_n`,
/// `borg_light_x`, `borg_light_y`). The player grid is always entry 0 of the light set
/// after `borg_update_light()` when the player has a light.
pub struct LightState {
    pub mapped_unlight: Option<i32>,
    /// `borg_light_n`
    pub light_n: i16,
    /// `borg_light_x`
    pub light_x: Vec<u8>,
    /// `borg_light_y`
    pub light_y: Vec<u8>,
}

impl Default for LightState {
    fn default() -> Self {
        LightState {
            mapped_unlight: None,
            light_n: 0,
            light_x: vec![0; AUTO_LIGHT_MAX],
            light_y: vec![0; AUTO_LIGHT_MAX],
        }
    }
}

/// Add a grid to the "lite" array (the `borg_cave_light_hack` macro).
///
/// Called once per in-bounds grid, while the array has capacity.
fn borg_cave_light_hack(st: &mut BorgState, at: loc) {
    let (y, x) = (at.y, at.x);
    st.cave.grid_mut(loc { x: x, y: y }).info |= BORG_LIGHT;
    let n = st.light.light_n as usize;
    st.light.light_y[n] = y as u8;
    st.light.light_x[n] = x as u8;
    st.light.light_n += 1;
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`, the light slot of `borg_items`).
fn inven_light() -> usize {
    usize::from(crate::knowledge::z_info().pack_size) + 5
}

pub fn uses_unlight(borg: &crate::borg::Borg, traits: &crate::borg_trait::TraitState) -> bool {
    !cfg!(feature = "vanilla-angband")
        && borg.tr(BI_CLASS) == CLASS_NECROMANCER
        && traits.equipment_light <= 1
}

/// The radius of the actual light or the Necromancer's unlight.
pub fn sight_radius(borg: &crate::borg::Borg, traits: &crate::borg_trait::TraitState) -> i32 {
    if uses_unlight(borg, traits) {
        (1 + borg.tr(BI_CLEVEL) / 6 - traits.equipment_light)
            .min(i32::from(crate::knowledge::z_info().max_sight))
    } else {
        (borg.tr(BI_LIGHT) - 1).max(0)
    }
}

/// Update the set of grids "illuminated" by the player's lite
/// (`borg_update_light`).
///
/// See "update_LIGHT" in "cave.c" for complete documentation
///
/// It is very important that the "player grid" be the first grid in the
/// array of "BORG_LIGHT" grids, since this is assumed in several places.
pub fn borg_update_light(st: &mut BorgState) {
    /*** Clear old grids ***/

    /* Clear them all */
    for i in 0..i32::from(st.light.light_n) {
        let y = i32::from(st.light.light_y[i as usize]);
        let x = i32::from(st.light.light_x[i as usize]);

        /* Mark the grid as not "lite" */
        st.cave.grid_mut(loc { x: x, y: y }).info &= !BORG_LIGHT;
    }

    /* None left */
    st.light.light_n = 0;

    /* Player has no lite */
    if st.items.items[inven_light()].iqty == 0 && !uses_unlight(&st.borg, &st.traits) {
        return;
    }

    /*** Collect the new "lite" grids ***/

    let cy = st.borg.c.y;
    let cx = st.borg.c.x;
    let light = if cfg!(feature = "vanilla-angband") { st.borg.tr(BI_LIGHT) } else { sight_radius(&st.borg, &st.traits) };

    /* Player grid */
    borg_cave_light_hack(st, loc { y: cy, x: cx });

    collect_light(st, loc { y: cy, x: cx }, light);
}

#[cfg(not(feature = "vanilla-angband"))]
fn collect_light(st: &mut BorgState, c: loc, radius: i32) {
    let (cy, cx) = (c.y, c.x);
    let radius = radius.min(i32::from(crate::knowledge::z_info().max_sight));

    for y in (cy - radius).max(0)..=(cy + radius).min(AUTO_MAX_Y - 1) {
        for x in (cx - radius).max(0)..=(cx + radius).min(AUTO_MAX_X - 1) {
            if (x == cx && y == cy)
                || crate::knowledge::distance(st.borg.c, loc { x, y }) > radius
                || !borg_los(&st.cave, &st.game, loc { y: cy, x: cx }, loc { y: y, x: x })
            {
                continue;
            }

            if st.light.light_n as usize >= AUTO_LIGHT_MAX {
                return;
            }
            borg_cave_light_hack(st, loc { y: y, x: x });
        }
    }
}

/// Keep upstream's grid order, including duplicate west-corner entries.
#[cfg(feature = "vanilla-angband")]
fn collect_light(st: &mut BorgState, c: loc, light: i32) {
    let (cy, cx) = (c.y, c.x);
    /* Radius 1 -- torch radius */
    if light >= 1 {
        /* Adjacent grid */
        borg_cave_light_hack(st, loc { y: cy + 1, x: cx });
        borg_cave_light_hack(st, loc { y: cy - 1, x: cx });
        borg_cave_light_hack(st, loc { y: cy, x: cx + 1 });
        borg_cave_light_hack(st, loc { y: cy, x: cx - 1 });

        /* Diagonal grids */
        borg_cave_light_hack(st, loc { y: cy + 1, x: cx + 1 });
        borg_cave_light_hack(st, loc { y: cy + 1, x: cx - 1 });
        borg_cave_light_hack(st, loc { y: cy - 1, x: cx + 1 });
        borg_cave_light_hack(st, loc { y: cy - 1, x: cx - 1 });
    }

    /* Radius 2 -- lantern radius */
    if light >= 2 && cy + 2 < AUTO_MAX_Y && cy - 2 > 0 && cx + 2 < AUTO_MAX_X && cx - 2 > 0 {
        /* South of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy + 2, x: cx }) {
            borg_cave_light_hack(st, loc { y: cy + 2, x: cx });
            borg_cave_light_hack(st, loc { y: cy + 2, x: cx + 2 });
            borg_cave_light_hack(st, loc { y: cy + 2, x: cx - 2 });
        }

        /* North of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy - 2, x: cx }) {
            borg_cave_light_hack(st, loc { y: cy - 2, x: cx });
            borg_cave_light_hack(st, loc { y: cy - 2, x: cx + 2 });
            borg_cave_light_hack(st, loc { y: cy - 2, x: cx - 2 });
        }

        /* East of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy, x: cx + 2 }) {
            borg_cave_light_hack(st, loc { y: cy, x: cx + 2 });
            borg_cave_light_hack(st, loc { y: cy + 1, x: cx + 2 });
            borg_cave_light_hack(st, loc { y: cy - 1, x: cx + 2 });
        }

        /* West of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy, x: cx - 2 }) {
            borg_cave_light_hack(st, loc { y: cy, x: cx - 2 });
            /* C bug (kept): should be y+1 / y-1 like "East"; see c-bugs.md */
            borg_cave_light_hack(st, loc { y: cy + 2, x: cx - 2 });
            borg_cave_light_hack(st, loc { y: cy - 2, x: cx - 2 });
        }
    }

    /* Radius 3+ -- artifact radius */
    if light >= 3 && cy + 3 < AUTO_MAX_Y && cy - 3 > 0 && cx + 3 < AUTO_MAX_X && cx - 3 > 0 {
        /* Maximal radius */
        /* Paranoia -- see "LITE_MAX" */
        let p = light.min(5);

        /* South-East of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy + 3, x: cx + 3 }) {
            borg_cave_light_hack(st, loc { y: cy + 3, x: cx + 3 });
        }

        /* South-West of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy + 3, x: cx - 3 }) {
            borg_cave_light_hack(st, loc { y: cy + 3, x: cx - 3 });
        }

        /* North-East of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy - 3, x: cx + 3 }) {
            borg_cave_light_hack(st, loc { y: cy - 3, x: cx + 3 });
        }

        /* North-West of the player */
        if borg_cave_floor_bold(&st.cave, &st.game, loc { y: cy - 3, x: cx - 3 }) {
            borg_cave_light_hack(st, loc { y: cy - 3, x: cx - 3 });
        }

        /* Maximal north */
        let min_y = (cy - p).max(0);

        /* Maximal south */
        let max_y = (cy + p).min(AUTO_MAX_Y - 1);

        /* Maximal west */
        let min_x = (cx - p).max(0);

        /* Maximal east */
        let max_x = (cx + p).min(AUTO_MAX_X - 1);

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
                if st.cave.grid(loc { x: x, y: y }).info & BORG_VIEW != 0 {
                    /* This grid is "torch lit" */
                    borg_cave_light_hack(st, loc { y: y, x: x });
                }
            }
        }
    }
}

/// The Borg's light map against the engine's personal light, on recorded
/// game facts without the engine (Track O, O9): the test room
/// (`test_state`), the Borg at its centre (50, 30), floor x 45..=55 and y
/// 27..=33.
#[cfg(test)]
mod engine_free_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_CLASS;
    use crate::test_state::warrior_in_a_room;

    /// The engine's distance (`distance()`): the longer axis plus half the
    /// shorter.
    fn engine_distance(dx: i32, dy: i32) -> i32 {
        let (dx, dy) = (dx.abs(), dy.abs());
        if dy > dx { dy + dx / 2 } else { dx + dy / 2 }
    }

    fn lit(st: &BorgState, x: i32, y: i32) -> bool {
        st.cave.grid(loc { x, y }).info & BORG_LIGHT != 0
    }

    /// The Borg's light of strength `light` in the open room: the floor
    /// grids it marks lit that the engine's light would not, and the
    /// engine's it misses. The engine lights a floor grid in view within
    /// the distance `light - 1` (`calc_lighting`); every floor grid of the
    /// open room is in view.
    fn compare(light: i32) -> (usize, usize) {
        let mut st = warrior_in_a_room();
        st.borg.trait_[BI_LIGHT as usize] = light;
        borg_update_light(&mut st);
        let (mut extra, mut missed) = (0, 0);
        for y in 27..=33 {
            for x in 45..=55 {
                let engine = engine_distance(x - 50, y - 30) <= light - 1;
                match (lit(&st, x, y), engine) {
                    (true, false) => extra += 1,
                    (false, true) => missed += 1,
                    _ => {}
                }
            }
        }
        (extra, missed)
    }

    /// Patched carry 0150 (patched-borg-c; neo-angband-tracker#644, #660,
    /// official 6872): the Borg's light map is the engine's, so an awake
    /// monster that steps from the light into a grid the Borg wrongly
    /// counted as lit is not forgotten. The observation is the count of
    /// known floor grids that differ from the engine's personal light:
    /// (lit by the Borg only, lit by the engine only).
    #[test]
    fn the_light_map_matches_the_engines() {
        // torch (strength 2), lantern (3), bright light (7)
        let seen: Vec<(usize, usize)> = [2, 3, 7].iter().map(|&l| compare(l)).collect();
        if cfg!(feature = "vanilla-angband") {
            // The stock map reads the strength as the radius and keeps the
            // old lantern shape
            assert!(seen.iter().all(|&(extra, missed)| extra + missed > 0), "{seen:?}");
        } else {
            assert_eq!(seen, vec![(0, 0), (0, 0), (0, 0)]);
        }
    }

    /// A wall in the light's way keeps the grid behind it dark: with a
    /// pillar next to the Borg at (51, 30) and a lantern (strength 3), the
    /// grid behind it, (52, 30), is not lit. The old map lit it, whatever
    /// stood between.
    #[test]
    fn a_wall_keeps_the_grid_behind_it_dark() {
        let mut st = warrior_in_a_room();
        st.cave.grid_mut(loc { x: 51, y: 30 }).feat = crate::headers::list_terrain_h::FEAT_GRANITE as u8;
        crate::borg_cave_view::borg_update_view(&mut st);
        st.borg.trait_[BI_LIGHT as usize] = 3;
        borg_update_light(&mut st);
        assert_eq!(lit(&st, 52, 30), cfg!(feature = "vanilla-angband"));
        // controls: the grid on the other side, and one off the pillar's
        // line, are lit either way
        assert!(lit(&st, 48, 30));
        assert!(lit(&st, 50, 32));
    }

    /// The patched Necromancer's unlight grows with level and dims with
    /// equipped light. Stock still maps the radius from BI_LIGHT.
    #[test]
    fn a_necromancers_unlight_keeps_its_radius() {
        let ring = |class, level, trait_light, equipment_light| {
            let mut st = warrior_in_a_room();
            st.borg.trait_[BI_CLASS as usize] = class;
            st.borg.trait_[BI_CLEVEL as usize] = level;
            st.borg.trait_[BI_LIGHT as usize] = trait_light;
            st.traits.equipment_light = equipment_light;
            borg_update_light(&mut st);
            st.light.light_n
        };
        assert_eq!(ring(4, 1, 1, 0), 9);
        if cfg!(feature = "vanilla-angband") {
            assert_eq!(ring(4, 1, 0, 0), 1);
            assert_eq!(ring(4, 12, 1, 1), 9);
        } else {
            assert_eq!(ring(4, 1, 1, 1), 1);
            assert_eq!(ring(4, 12, 1, 1), 21);
            assert_eq!(ring(0, 12, 1, 1), 1);
        }
    }
}
