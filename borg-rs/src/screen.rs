//! The engine actions a decision takes on the screen (Track O, O7).
//!
//! The dungeon think pauses for viewing and redraws the screen in the
//! middle of its checks, as the donor did. A redraw lets the game update
//! the panel and the player's bonuses, which the checks after it read, so
//! the action happens where the donor took it: the check is given a
//! `Screen` and asks it. In play the screen is `engine::GameScreen`, which
//! calls the engine at once; in tests it records the requests.

use crate::state::BorgState;

pub trait Screen {
    /// `Term_xtra(TERM_XTRA_DELAY, msec)`: pause for viewing.
    fn delay(&mut self, msec: i32);
    /// `do_cmd_redraw()`: redraw the screen (the game updates the panel,
    /// the bonuses, the hit points and the spells; the live game values are
    /// read again after it).
    fn redraw(&mut self, st: &mut BorgState);
}

/// For tests.
#[cfg(test)]
pub(crate) mod testing {
    use super::Screen;
    use crate::state::BorgState;

    /// A screen that records what a decision asked of it (for tests).
    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct Recorded {
        pub delays: Vec<i32>,
        pub redraws: usize,
    }

    impl Screen for Recorded {
        fn delay(&mut self, msec: i32) {
            self.delays.push(msec);
        }
        fn redraw(&mut self, _st: &mut BorgState) {
            self.redraws += 1;
        }
    }
}
