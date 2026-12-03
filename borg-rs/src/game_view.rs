//! The live game values the Borg reads (Track O, O7): what the donor's
//! decision code read from the engine at the moment it decided, read here
//! at the engine boundary instead and kept in the state (`st.game`).
//!
//! The game changes these values only while it runs, never while a Borg
//! entry runs, except where the Borg lends its state to an engine call that
//! may run the game (`engine::lend`) or sets an option itself
//! (`engine::option_set`). The boundary reads them again at each of those
//! points (`engine::read_game_view`), so every read in decision code sees
//! what the donor's engine call returned at that moment. A test builds its
//! own record.

use crate::headers::z_type_h::loc;

/// The live game values (see the module).
#[derive(Clone, Debug, Default)]
pub struct GameView {
    /// `player->opts.opt[i]` for `i < OPT_MAX`
    pub opts: Vec<bool>,
    /// `player->timed[i]` for `i < TMD_MAX`
    pub timed: Vec<i16>,
    /// `player->state.pflags`
    pub pflags: [u8; 3],
    /// `turn`: the game turn
    pub turn: i32,
    /// `(cave->width, cave->height)`, `None` when there is no level
    pub cave_size: Option<(i32, i32)>,
}

impl GameView {
    /// `player_opt(opt)`: `player->opts.opt[opt]`.
    pub fn opt(&self, opt: u32) -> bool {
        self.opts[opt as usize]
    }

    /// `player->timed[idx]` (panics out of range).
    pub fn timed(&self, idx: u32) -> i16 {
        assert!((idx as usize) < self.timed.len(), "timed index out of range");
        self.timed[idx as usize]
    }

    /// `player_has(player, flag)`: `pf_has(player->state.pflags, flag)`.
    pub fn has(&self, flag: u32) -> bool {
        crate::knowledge::flag_has(&self.pflags, flag as i32)
    }

    /// `(cave->width, cave->height)` of the current level.
    pub fn cave_size(&self) -> (i32, i32) {
        self.cave_size.expect("borg-rs: no current level")
    }

    /// `square_in_bounds(cave, loc(x, y))` on the current level.
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        let (w, h) = self.cave_size();
        square_in_bounds(w, h, loc { x, y })
    }

    /// `square_in_bounds_fully(cave, loc(x, y))` on the current level.
    pub fn in_bounds_fully(&self, x: i32, y: i32) -> bool {
        let (w, h) = self.cave_size();
        square_in_bounds_fully(w, h, loc { x, y })
    }
}

/// `square_in_bounds(c, grid)` (cave-square.c) for a level of this size.
pub fn square_in_bounds(width: i32, height: i32, grid: loc) -> bool {
    grid.x >= 0 && grid.x < width && grid.y >= 0 && grid.y < height
}

/// `square_in_bounds_fully(c, grid)` (cave-square.c) for a level of this
/// size.
pub fn square_in_bounds_fully(width: i32, height: i32, grid: loc) -> bool {
    grid.x > 0 && grid.x < width - 1 && grid.y > 0 && grid.y < height - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_as_cave_square_c() {
        // a 198 x 66 level
        assert!(square_in_bounds(198, 66, loc { x: 0, y: 0 }));
        assert!(!square_in_bounds_fully(198, 66, loc { x: 0, y: 5 }));
        assert!(square_in_bounds_fully(198, 66, loc { x: 1, y: 1 }));
        assert!(square_in_bounds_fully(198, 66, loc { x: 196, y: 64 }));
        assert!(!square_in_bounds_fully(198, 66, loc { x: 197, y: 64 }));
        assert!(square_in_bounds(198, 66, loc { x: 197, y: 65 }));
        assert!(!square_in_bounds(198, 66, loc { x: 198, y: 65 }));
        assert!(!square_in_bounds(198, 66, loc { x: -1, y: 0 }));
    }
}
