//! Port of `borg-cave-view.c`: routines to update the cave view.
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
use crate::borg_cave_util::borg_cave_sight_grid;
use crate::borg_projection::borg_los;
use crate::state::BorgState;
use crate::engine;
use crate::track_r::cave_view_geometry::{collect_view, ViewMap, ViewTile};

/// Size of the view arrays (`AUTO_VIEW_MAX`).
pub const AUTO_VIEW_MAX: usize = 9000;

/// Grid info flag: the grid is in view (`BORG_VIEW`, borg-cave.h).
pub const BORG_VIEW: u16 = 0x20;
/// Grid info flag: scratch "easily viewable" mark (`BORG_XTRA`, borg-cave.h).
pub const BORG_XTRA: u16 = 0x80;

/// The set of grids marked as `BORG_VIEW` (`borg_view_n`, `borg_view_x`,
/// `borg_view_y`). The player grid is always entry 0 after
/// `borg_update_view()`.
pub struct ViewState {
    /// `borg_view_n`
    pub view_n: i16,
    /// `borg_view_x`
    pub view_x: Vec<u8>,
    /// `borg_view_y`
    pub view_y: Vec<u8>,
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            view_n: 0,
            view_x: vec![0; AUTO_VIEW_MAX],
            view_y: vec![0; AUTO_VIEW_MAX],
        }
    }
}

/// Clear the viewable space (`borg_forget_view`).
pub fn borg_forget_view(st: &mut BorgState) {
    /* None to forget */
    if st.view.view_n == 0 {
        return;
    }

    /* Clear them all */
    for i in 0..i32::from(st.view.view_n) {
        let y = i32::from(st.view.view_y[i as usize]);
        let x = i32::from(st.view.view_x[i as usize]);

        /* Forget that the grid is viewable */
        st.cave.grid_mut(x, y).info &= !BORG_VIEW;
    }

    /* None left */
    st.view.view_n = 0;
}

impl ViewMap for BorgState {
    fn in_bounds_fully(&self, y: i32, x: i32) -> bool {
        engine::square_in_bounds_fully(x, y)
    }

    fn tile(&self, y: i32, x: i32) -> ViewTile {
        let grid = self.cave.grid(x, y);
        ViewTile {
            transparent: borg_cave_sight_grid(grid),
            viewed: grid.info & BORG_VIEW != 0,
            easy: grid.info & BORG_XTRA != 0,
        }
    }

    fn line_of_sight(&self, y: i32, x: i32) -> bool {
        borg_los(self, self.borg.c.y, self.borg.c.x, y, x)
    }

    fn mark(&mut self, y: i32, x: i32, easy: bool) {
        let grid = self.cave.grid_mut(x, y);
        if easy {
            grid.info |= BORG_XTRA;
        }
        grid.info |= BORG_VIEW;

        let n = self.view.view_n as usize;
        self.view.view_y[n] = y as u8;
        self.view.view_x[n] = x as u8;
        self.view.view_n += 1;
    }
}

/// Calculate the region currently viewable by the player (`borg_update_view`).
/// The player grid stays at index zero in the view array.
pub fn borg_update_view(st: &mut BorgState) {
    let max_sight = i32::from(engine::z_info().max_sight);
    borg_forget_view(st);
    let origin = (st.borg.c.y, st.borg.c.x);
    collect_view(st, origin, (AUTO_MAX_Y, AUTO_MAX_X), max_sight);

    for n in 0..st.view.view_n as usize {
        let y = i32::from(st.view.view_y[n]);
        let x = i32::from(st.view.view_x[n]);
        st.cave.grid_mut(x, y).info &= !BORG_XTRA;
    }
}

#[cfg(feature = "test-recall-stairs")]
pub(crate) fn test_cave_view(st: &mut BorgState) {
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_PASS_RUBBLE};

    assert!(crate::track_r::PATCHED_V19);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let original_view = std::mem::take(&mut st.view);
    let mut terrain = Vec::new();
    for dy in -3i32..=3 {
        for dx in -3i32..=3 {
            let grid = st.cave.grid_mut(cx + dx, cy + dy);
            terrain.push((cy + dy, cx + dx, *grid));
            grid.feat = if dy.abs() <= 1 && dx.abs() <= 1 {
                FEAT_FLOOR as u8
            } else {
                FEAT_GRANITE as u8
            };
            grid.info &= !(BORG_VIEW | BORG_XTRA);
        }
    }

    st.cave.grid_mut(cx + 1, cy).feat = FEAT_PASS_RUBBLE as u8;
    st.mark(cy + 3, cx, false);
    borg_update_view(st);

    let expected = [
        (0, 0), (1, 1), (2, 2), (1, -1), (2, -2),
        (-1, 1), (-2, 2), (-1, -1), (-2, -2),
        (1, 0), (2, 0), (-1, 0), (-2, 0), (0, 1), (0, -1), (0, -2),
    ];
    let count = st.view.view_n as usize;
    let actual: Vec<_> = (0..count)
        .map(|n| (i32::from(st.view.view_y[n]) - cy, i32::from(st.view.view_x[n]) - cx))
        .collect();
    assert!(actual.starts_with(&expected));
    assert!(actual.iter().any(|&(dy, dx)| dy != 0 && dx != 0 && dy.abs() != dx.abs()));
    assert_eq!(st.cave.grid(cx + 2, cy).info & BORG_VIEW, 0);
    assert_eq!(st.cave.grid(cx, cy + 3).info & BORG_VIEW, 0);
    for &(dy, dx) in &actual {
        assert!(dy.abs() <= 2 && dx.abs() <= 2);
        let info = st.cave.grid(cx + dx, cy + dy).info;
        assert_eq!(info & (BORG_VIEW | BORG_XTRA), BORG_VIEW);
    }

    for (y, x, grid) in terrain {
        *st.cave.grid_mut(x, y) = grid;
    }
    st.view = original_view;
}
