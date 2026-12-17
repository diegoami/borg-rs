//! The goal record's transitions (Track O, O5).
//!
//! Every change to the Borg's goal (`borg.goal`, C's `borg_goal_*`
//! globals) goes through one of these named transitions; no other code
//! assigns a goal field. Each transition is the assignment the donor made at
//! that place, so the order of changes (and of the notes around them) is
//! the donor's.

use crate::borg::{BorgBest, BorgGoal};
use crate::borg_io::{borg_note, NoteLog};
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

    /// The shop to visit (`goal.shop`; `None` for the donor's -1).
    pub(crate) fn visit_shop(&mut self, shop: Option<crate::borg_types::ShopIdx>) {
        self.shop = shop;
    }

    /// The donor's `goal.shop` as its integer (-1 for none), to compare with
    /// the shop the Borg is in (`shop_num`) and to print.
    pub(crate) fn shop_raw(&self) -> i16 {
        self.shop.map_or(-1, |s| i16::from(s.0))
    }

    /// The donor's `goal.ware` as its integer (-1 for none), to print.
    pub(crate) fn ware_raw(&self) -> i16 {
        self.ware.map_or(-1, |w| i16::from(w.0))
    }

    /// The ware to buy there (`goal.ware`; `None` for the donor's -1).
    pub(crate) fn choose_ware(&mut self, ware: Option<crate::borg_types::StockSlot>) {
        self.ware = ware;
    }

    /// The pack item to sell or drop there (`goal.item`; `None` for the
    /// donor's -1).
    pub(crate) fn choose_item(&mut self, item: Option<crate::borg_types::Slot>) {
        self.item = crate::borg::GoalItem(item);
    }

    /// The donor's `goal.ware = goal.item`: the item's slot number (-1 for
    /// none) becomes the ware's, as in C's chained assignment.
    pub(crate) fn copy_item_into_ware(&mut self) {
        self.ware = self.item.0.map(|s| crate::borg_types::StockSlot(s.0 as u8));
    }

    /// The donor's `goal.shop = goal.ware`: the ware's number (-1 for none)
    /// becomes the shop's, as in C's chained assignment.
    pub(crate) fn copy_ware_into_shop(&mut self) {
        self.shop = self.ware.map(|w| crate::borg_types::ShopIdx(w.0));
    }

    /// Whether the "best stuff" optimisation is to run (`goal.do_best`).
    pub(crate) fn set_do_best(&mut self, on: bool) {
        self.do_best = on;
    }

    /// Replace the "best stuff" list (`goal.best_item`).
    pub(crate) fn set_best_list(&mut self, list: Vec<BorgBest>) {
        self.best_item = list;
    }

    /// Start leaving the level, with its note, if not leaving yet
    /// (`borg.goal.leaving = true`).
    pub(crate) fn start_leaving(&mut self, log: &NoteLog, why: &str) {
        if !self.leaving {
            borg_note(log, why);
            self.set_leaving(true);
        }
    }

    /// Start fleeing the level, with its note, if not fleeing yet
    /// (`borg.goal.fleeing = true`).
    pub(crate) fn start_fleeing(&mut self, log: &NoteLog, why: &str) {
        if !self.fleeing {
            borg_note(log, why);
            self.set_fleeing(true);
        }
    }

    /// "Start leaving" and "Start fleeing", each with its note
    /// (`# Leaving (why)`, `# Fleeing (why)`).
    pub(crate) fn start_leaving_fleeing(&mut self, log: &NoteLog, why: &str) {
        for change in self.leaving_fleeing(log, why) {
            self.apply(change);
        }
    }

    /// The changes of [`BorgGoal::start_leaving_fleeing`], with its notes,
    /// for a check that decides them (O11). Neither change reads the field
    /// the other writes, so deciding both before making either is the
    /// donor's order.
    pub(crate) fn leaving_fleeing(&self, log: &NoteLog, why: &str) -> Vec<GoalChange> {
        let mut changes = Vec::new();
        if !self.leaving {
            borg_note(log, &format!("# Leaving ({why})"));
            changes.push(GoalChange::Leaving(true));
        }
        if !self.fleeing {
            borg_note(log, &format!("# Fleeing ({why})"));
            changes.push(GoalChange::Fleeing(true));
        }
        changes
    }


    /// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1`, in C's
    /// right-to-left order.
    pub(crate) fn clear_shop(&mut self) {
        self.choose_item(None);
        self.copy_item_into_ware();
        self.copy_ware_into_shop();
    }

    /// Point the Borg at one shop ware for purchase. A pending pack-sale goal
    /// (`goal.item`) is cleared first: `borg_think_shop_sell` would otherwise
    /// sell it on entering the chosen shop instead of buying the ware.
    pub(crate) fn buy_ware(&mut self, shop: crate::borg_types::ShopIdx, ware: crate::borg_types::StockSlot) {
        self.choose_item(None);
        self.visit_shop(Some(shop));
        self.choose_ware(Some(ware));
    }

    /// Clear out the "best" swap list and trigger to do another
    /// (`borg_clear_best`).
    pub(crate) fn clear_best(&mut self) {
        self.set_best_list(Vec::new());
        self.set_do_best(true);
    }

    /// Make a change a deciding check returned (O11).
    pub(crate) fn apply(&mut self, change: GoalChange) {
        change.apply(self);
    }

    /// One entry of the "best stuff" list (`goal.best_item[k]`).
    pub(crate) fn best_mut(&mut self, k: usize) -> &mut BorgBest {
        &mut self.best_item[k]
    }
}

/// A goal transition decided by a check and applied by the check table the
/// moment the check returns (Track O2, O11). A check that only reads the
/// state returns its changes instead of writing them. This is used only where
/// nothing reads the goal between the donor's write and the check's return,
/// so play is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GoalChange {
    /// [`BorgGoal::forget`]
    Forget,
    /// [`BorgGoal::set_less`]
    Less(bool),
    /// [`BorgGoal::set_fleeing`]
    Fleeing(bool),
    /// [`BorgGoal::set_leaving`]
    Leaving(bool),
    /// [`BorgGoal::clear_shop`]
    ClearShop,
    /// [`BorgGoal::aim_x`]
    AimX(i32),
    /// [`BorgGoal::aim_y`]
    AimY(i32),
    /// [`BorgGoal::aim`] (O20)
    Aim(loc),
    /// [`BorgGoal::set_waiting`] (O20)
    Waiting(bool),
}

impl GoalChange {
    /// Make the change, as the donor's assignment did.
    pub(crate) fn apply(self, goal: &mut BorgGoal) {
        match self {
            GoalChange::Forget => goal.forget(),
            GoalChange::Less(on) => goal.set_less(on),
            GoalChange::Fleeing(on) => goal.set_fleeing(on),
            GoalChange::Leaving(on) => goal.set_leaving(on),
            GoalChange::ClearShop => goal.clear_shop(),
            GoalChange::AimX(x) => goal.aim_x(x),
            GoalChange::AimY(y) => goal.aim_y(y),
            GoalChange::Aim(g) => goal.aim(g),
            GoalChange::Waiting(on) => goal.set_waiting(on),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_apply_in_order() {
        let mut goal = BorgGoal::default();
        goal.flow(3);
        goal.set_less(true);
        for c in [GoalChange::Less(false), GoalChange::Forget, GoalChange::Fleeing(true)] {
            goal.apply(c);
        }
        assert!(!goal.less);
        assert_eq!(goal.type_0, 0);
        assert!(goal.fleeing);
    }
}
