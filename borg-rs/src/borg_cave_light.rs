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
use crate::engine;
#[cfg(not(feature = "vanilla-angband"))]
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// Size of the light/glow arrays (`AUTO_LIGHT_MAX`).
pub const AUTO_LIGHT_MAX: usize = 1536;

/// Necromancer class index in the Borg's class table.
const CLASS_NECROMANCER: i32 = 4;

/// Grid info flag: the grid is lit by the player's light (`BORG_LIGHT`,
/// borg-cave.h).
pub const BORG_LIGHT: u16 = 0x10;

/// The sets of grids marked as `BORG_LIGHT` (`borg_light_n`,
/// `borg_light_x`, `borg_light_y`) and as `BORG_GLOW` (`borg_glow_n`,
/// `borg_glow_x`, `borg_glow_y`; filled by `borg_flow_light()` in
/// borg-flow-misc.c). The player grid is always entry 0 of the light set
/// after `borg_update_light()` when the player has a light.
pub struct LightState {
    pub equipment_strength: i32,
    pub mapped_unlight: Option<i32>,
    /// `borg_light_n`
    pub light_n: i16,
    /// `borg_light_x`
    pub light_x: Vec<u8>,
    /// `borg_light_y`
    pub light_y: Vec<u8>,
    /// `borg_glow_n`
    pub glow_n: i16,
    /// `borg_glow_x`
    pub glow_x: Vec<u8>,
    /// `borg_glow_y`
    pub glow_y: Vec<u8>,
}

impl Default for LightState {
    fn default() -> Self {
        LightState {
            equipment_strength: 0,
            mapped_unlight: None,
            light_n: 0,
            light_x: vec![0; AUTO_LIGHT_MAX],
            light_y: vec![0; AUTO_LIGHT_MAX],
            glow_n: 0,
            glow_x: vec![0; AUTO_LIGHT_MAX],
            glow_y: vec![0; AUTO_LIGHT_MAX],
        }
    }
}

/// Add a grid to the "lite" array (the `borg_cave_light_hack` macro).
///
/// Called once per in-bounds grid, while the array has capacity.
fn borg_cave_light_hack(st: &mut BorgState, y: i32, x: i32) {
    st.cave.grid_mut(x, y).info |= BORG_LIGHT;
    let n = st.light.light_n as usize;
    st.light.light_y[n] = y as u8;
    st.light.light_x[n] = x as u8;
    st.light.light_n += 1;
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`, the light slot of `borg_items`).
fn inven_light() -> usize {
    usize::from(engine::z_info().pack_size) + 5
}

pub fn uses_unlight(st: &BorgState) -> bool {
    crate::track_r::PATCHED_V19 && st.borg.tr(BI_CLASS) == CLASS_NECROMANCER
        && st.light.equipment_strength <= 1
}

pub fn sight_radius(st: &BorgState) -> i32 {
    if uses_unlight(st) {
        (1 + st.borg.tr(BI_CLEVEL) / 6 - st.light.equipment_strength)
            .min(i32::from(engine::z_info().max_sight))
    } else {
        (st.borg.tr(BI_LIGHT) - 1).max(0)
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
        st.cave.grid_mut(x, y).info &= !BORG_LIGHT;
    }

    /* None left */
    st.light.light_n = 0;

    /* Player has no lite */
    if st.items.items[inven_light()].iqty == 0 && !uses_unlight(st) {
        return;
    }

    /*** Collect the new "lite" grids ***/

    let cy = st.borg.c.y;
    let cx = st.borg.c.x;
    let light = st.borg.tr(BI_LIGHT);

    /* Player grid */
    borg_cave_light_hack(st, cy, cx);

    collect_light(st, cy, cx, light);
}

#[cfg(not(feature = "vanilla-angband"))]
fn collect_light(st: &mut BorgState, cy: i32, cx: i32, light: i32) {
    // The engine lights through line of sight out to strength minus one.
    // Necromancers with little light can still see by unlight.
    let radius = if crate::track_r::PATCHED_V19 {
        sight_radius(st)
    } else if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER && light <= 1 {
        light
    } else {
        (light - 1).max(0)
    };
    let radius = radius.min(i32::from(engine::z_info().max_sight));

    let remaining = AUTO_LIGHT_MAX.saturating_sub(st.light.light_n as usize);
    crate::track_r::cave_light_geometry::collect_radius_light(
        st,
        (cy, cx),
        (AUTO_MAX_Y, AUTO_MAX_X),
        radius,
        remaining,
        |st, y, x| {
            engine::distance(st.borg.c, loc { x, y }) <= radius
                && borg_los(st, cy, cx, y, x)
        },
        borg_cave_light_hack,
    );
}

#[cfg(feature = "vanilla-angband")]
fn collect_light(st: &mut BorgState, cy: i32, cx: i32, light: i32) {
    crate::track_r::cave_light_geometry::collect_vanilla_light(
        st,
        (cy, cx),
        (AUTO_MAX_Y, AUTO_MAX_X),
        light,
        borg_cave_floor_bold,
        |st, y, x| st.cave.grid(x, y).info & BORG_VIEW != 0,
        borg_cave_light_hack,
    );
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_cave_light(st: &mut BorgState) {
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE};

    assert!(crate::track_r::PATCHED_V19);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let light_slot = inven_light();
    let original_qty = st.items.items[light_slot].iqty;
    let original_trait = st.borg.tr(BI_LIGHT);
    let original_light = std::mem::take(&mut st.light);
    let mut terrain = Vec::new();
    for y in cy - 2..=cy + 2 {
        for x in cx - 2..=cx + 2 {
            let grid = st.cave.grid_mut(x, y);
            terrain.push((y, x, *grid));
            grid.feat = FEAT_FLOOR as u8;
            grid.info &= !BORG_LIGHT;
        }
    }

    st.items.items[light_slot].iqty = 1;
    st.borg.trait_[BI_LIGHT as usize] = 2;
    borg_cave_light_hack(st, cy - 2, cx - 2);
    borg_update_light(st);

    assert_eq!(st.light.light_n, 9);
    let actual = st.light.light_y[..9].iter().copied().zip(st.light.light_x[..9].iter().copied());
    let expected = [
        (cy, cx),
        (cy - 1, cx - 1), (cy - 1, cx), (cy - 1, cx + 1),
        (cy, cx - 1), (cy, cx + 1),
        (cy + 1, cx - 1), (cy + 1, cx), (cy + 1, cx + 1),
    ];
    assert!(actual.eq(expected.map(|(y, x)| (y as u8, x as u8))));
    for (y, x, _) in &terrain {
        let light_bit = st.cave.grid(*x, *y).info & BORG_LIGHT != 0;
        assert_eq!(light_bit, expected.contains(&(*y, *x)), "tile ({y}, {x})");
    }

    st.borg.trait_[BI_LIGHT as usize] = 3;
    st.cave.grid_mut(cx + 1, cy).feat = FEAT_GRANITE as u8;
    borg_update_light(st);
    assert_ne!(st.cave.grid(cx + 1, cy).info & BORG_LIGHT, 0);
    assert_eq!(st.cave.grid(cx + 2, cy).info & BORG_LIGHT, 0);
    assert_ne!(st.cave.grid(cx - 2, cy).info & BORG_LIGHT, 0);

    st.items.items[light_slot].iqty = 0;
    borg_update_light(st);
    assert_eq!(st.light.light_n, 0);
    for (y, x, grid) in terrain {
        assert_eq!(st.cave.grid(x, y).info & BORG_LIGHT, 0);
        *st.cave.grid_mut(x, y) = grid;
    }
    // Use radius one so adjacent LOS checks need only Borg's map. Place the
    // Borg past AUTO_MAX_Y to make a swapped width and height observable.
    let wide_x = AUTO_MAX_Y + 2;
    let original_x = st.borg.c.x;
    st.borg.c.x = wide_x;
    st.borg.trait_[BI_LIGHT as usize] = 2;
    let border = [
        (cy - 1, wide_x - 1), (cy - 1, wide_x), (cy - 1, wide_x + 1),
        (cy, wide_x - 1), (cy, wide_x + 1),
        (cy + 1, wide_x - 1), (cy + 1, wide_x), (cy + 1, wide_x + 1),
    ];
    let original_info = border.map(|(y, x)| st.cave.grid(x, y).info);
    st.light.light_n = (AUTO_LIGHT_MAX - 1) as i16;
    collect_light(st, cy, wide_x, 2);
    assert_eq!(st.light.light_n as usize, AUTO_LIGHT_MAX);
    assert_eq!(st.light.light_y[AUTO_LIGHT_MAX - 1], (cy - 1) as u8);
    assert_eq!(st.light.light_x[AUTO_LIGHT_MAX - 1], (wide_x - 1) as u8);
    for ((y, x), info) in border.into_iter().zip(original_info) {
        st.cave.grid_mut(x, y).info = info;
    }
    st.borg.c.x = original_x;

    st.items.items[light_slot].iqty = original_qty;
    st.borg.trait_[BI_LIGHT as usize] = original_trait;
    st.light = original_light;
}
