//! The goal record's transitions (Track O, O5).
//!
//! Every change to the Borg's goal (`borg.goal`, C's `borg_goal_*`
//! globals) goes through one of these named transitions; no other code
//! assigns a goal field. Each transition is the assignment the donor made at
//! that place, so the order of changes (and of the notes around them) is
//! the donor's.

use crate::borg::{BorgBest, BorgGoal};
use crate::headers::z_type_h::loc;

impl BorgGoal {
    /// Forget the current flow goal (`goal.type = 0`).
    pub(crate) fn forget(&mut self) {
        self.type_0 = 0;
    }

    /// Follow a flow towards a goal of this kind (`goal.type = kind`).
    pub(crate) fn flow(&mut self, kind: i16) {
        self.type_0 = kind;
    }

    /// Aim the flow at a grid (`goal.g`).
    pub(crate) fn aim(&mut self, g: loc) {
        self.g = g;
    }

    /// Aim the flow at a column (`goal.g.x`).
    pub(crate) fn aim_x(&mut self, x: i32) {
        self.g.x = x;
    }

    /// Aim the flow at a row (`goal.g.y`).
    pub(crate) fn aim_y(&mut self, y: i32) {
        self.g.y = y;
    }

    /// `goal.rising`
    pub(crate) fn set_rising(&mut self, on: bool) {
        self.rising = on;
    }

    /// `goal.leaving`
    pub(crate) fn set_leaving(&mut self, on: bool) {
        self.leaving = on;
    }

    /// `goal.fleeing`
    pub(crate) fn set_fleeing(&mut self, on: bool) {
        self.fleeing = on;
    }

    /// `goal.fleeing_to_town`
    pub(crate) fn set_fleeing_to_town(&mut self, on: bool) {
        self.fleeing_to_town = on;
    }

    /// `goal.ignoring`
    pub(crate) fn set_ignoring(&mut self, on: bool) {
        self.ignoring = on;
    }

    /// `goal.less`
    pub(crate) fn set_less(&mut self, on: bool) {
        self.less = on;
    }

    /// `goal.waiting`
    pub(crate) fn set_waiting(&mut self, on: bool) {
        self.waiting = on;
    }

    /// Recall in this many game turns (`goal.recalling`; 0: not recalling).
    pub(crate) fn recall_in(&mut self, turns: i32) {
        self.recalling = turns;
    }

    /// Count the recall down (`goal.recalling -= turns`).
    pub(crate) fn count_down_recall(&mut self, turns: i32) {
        self.recalling -= turns;
    }

    /// Descend (deep descent) in this many game turns (`goal.descending`).
    pub(crate) fn descend_in(&mut self, turns: i32) {
        self.descending = turns;
    }

    /// The shop to visit (`goal.shop`; -1: none).
    pub(crate) fn visit_shop(&mut self, shop: i16) {
        self.shop = shop;
    }

    /// The ware to buy there (`goal.ware`; -1: none).
    pub(crate) fn choose_ware(&mut self, ware: i16) {
        self.ware = ware;
    }

    /// The pack item to sell or drop there (`goal.item`; -1: none).
    pub(crate) fn choose_item(&mut self, item: i16) {
        self.item = item;
    }

    /// Whether the "best stuff" optimisation is to run (`goal.do_best`).
    pub(crate) fn set_do_best(&mut self, on: bool) {
        self.do_best = on;
    }

    /// Replace the "best stuff" list (`goal.best_item`).
    pub(crate) fn set_best_list(&mut self, list: Vec<BorgBest>) {
        self.best_item = list;
    }

    /// One entry of the "best stuff" list (`goal.best_item[k]`).
    pub(crate) fn best_mut(&mut self, k: usize) -> &mut BorgBest {
        &mut self.best_item[k]
    }
}
