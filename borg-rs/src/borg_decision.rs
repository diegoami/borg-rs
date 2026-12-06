//! What a deciding check returns (Track O2, O11: update, decide, act).
//!
//! A check that reads the state and decides returns a [`Decision`]: whether
//! it acted, and the changes to the Borg's own records it decided. The check
//! table makes the changes, in order, the moment the check returns and
//! before the next check runs. A check returns its changes instead of making
//! them only where nothing reads a changed field between the donor's write
//! and the check's return, so the Borg plays as the donor does.

use crate::borg::Borg;
use crate::borg_goal::GoalChange;
use crate::borg_think::ThinkState;
#[cfg(test)]
use crate::state::BorgState;

/// One change to the Borg's own records, named after the donor's
/// assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// A goal transition ([`GoalChange`])
    Goal(GoalChange),
    /// `borg.antibounce_count++` (an `int16_t`)
    CountBounce,
    /// `borg.times_twitch++` (an `int16_t`)
    CountTwitch,
    /// `borg.no_retreat = n`
    NoRetreat(i16),
    /// `borg.trying_unknown = on`
    TryingUnknown(bool),
    /// `borg.in_shop = on`
    InShop(bool),
    /// `borg.shop_override = shop` (the human's shop request)
    ShopOverride(Option<crate::borg_types::ShopIdx>),
    /// `borg.trait[i] = v`
    Trait(u32, i32),
    /// `borg.old_depth = 126`: forget the level's exploration and shopping
    /// (the donor's "reset the level" hack)
    ResetLevel,
    /// `borg_do_spell = true`: acquire the spell info at the next think
    CheckSpells,
    /// `shop_num = n`: the current shop
    ShopNum(i16),
}

impl Change {
    /// Make the change, as the donor's assignment did. A change writes only
    /// the Borg's record and the think's globals.
    pub(crate) fn apply(self, borg: &mut Borg, think: &mut ThinkState) {
        match self {
            Change::Goal(change) => borg.goal.apply(change),
            Change::CountBounce => borg.antibounce_count = borg.antibounce_count.wrapping_add(1),
            Change::CountTwitch => borg.times_twitch = borg.times_twitch.wrapping_add(1),
            Change::NoRetreat(n) => borg.no_retreat = n,
            Change::TryingUnknown(on) => borg.trying_unknown = on,
            Change::InShop(on) => borg.in_shop = on,
            Change::ShopOverride(shop) => borg.shop_override = shop,
            Change::Trait(i, v) => borg.trait_[i as usize] = v,
            Change::ResetLevel => borg.status.old_depth = 126,
            Change::CheckSpells => think.do_spell = true,
            Change::ShopNum(n) => think.shop_num = n,
        }
    }
}

/// What a deciding check returns: whether it acted (which ends the think),
/// and the changes to make, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Decision {
    pub(crate) done: bool,
    pub(crate) changes: Vec<Change>,
}

impl Decision {
    /// No action; nothing to change.
    pub(crate) fn none() -> Self {
        Decision::default()
    }

    /// No action, with these changes.
    pub(crate) fn changes(changes: Vec<Change>) -> Self {
        Decision { done: false, changes }
    }

    /// No action, with one change.
    pub(crate) fn change(change: Change) -> Self {
        Decision::changes(vec![change])
    }

    /// No action, with these goal changes.
    pub(crate) fn goal(changes: Vec<GoalChange>) -> Self {
        Decision::changes(changes.into_iter().map(Change::Goal).collect())
    }

    /// The check acted (the think ends), with these changes.
    pub(crate) fn acted(changes: Vec<Change>) -> Self {
        Decision { done: true, changes }
    }

    /// Make the changes, in order; whether the check acted.
    pub(crate) fn apply(self, borg: &mut Borg, think: &mut ThinkState) -> bool {
        for change in self.changes {
            change.apply(borg, think);
        }
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_wrap_like_int16() {
        let mut st = BorgState::default();
        st.borg.antibounce_count = i16::MAX;
        st.borg.times_twitch = i16::MAX;
        assert!(!Decision::changes(vec![Change::CountBounce, Change::CountTwitch]).apply(&mut st.borg, &mut st.think));
        assert_eq!(st.borg.antibounce_count, i16::MIN);
        assert_eq!(st.borg.times_twitch, i16::MIN);
    }

    #[test]
    fn changes_apply_in_order() {
        let mut st = BorgState::default();
        let done = Decision::acted(vec![Change::NoRetreat(5), Change::NoRetreat(4), Change::ResetLevel]).apply(&mut st.borg, &mut st.think);
        assert!(done);
        assert_eq!(st.borg.no_retreat, 4);
        assert_eq!(st.borg.status.old_depth, 126);
    }
}
