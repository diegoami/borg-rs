//! Floor disposal, quiver cleanup, and equipment removal policy.

#[derive(Clone, Copy, Debug)]
pub(crate) enum CleanupAction {
    Floor,
    Quiver,
    Equipment,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CleanupCheck {
    TrackedFloor { take: u8 },
    FloorJunk { value: i32 },
    Rested { hungry: bool, weak: bool },
    WithinLevelBudget { elapsed: i32, bounces: i16 },
    QuiverSlot { quantity: u8 },
    ProtectAmmo { cursed: bool, matching: bool },
    ValuableAmmo { to_damage: i16, to_hit: i16 },
    WithinAmmoLimit { carried: i32, capacity: i32, to_damage: i16, to_hit: i16 },
    PreferQuiver { slot: i32, selected: Option<i32> },
    SplitStack { quantity: u8 },
    PackHole { slot: i32 },
    KnownEquipment { quantity: u8, aware: bool },
    Removable { needs_id: bool, cursed: bool, one_ring: bool },
}

impl CleanupCheck {
    pub(crate) fn applies(self) -> bool {
        use CleanupCheck::*;
        match self {
            TrackedFloor { take } => take != 0,
            FloorJunk { value } => value == -10,
            Rested { hungry, weak } => !(hungry || weak),
            WithinLevelBudget { elapsed, bounces } => elapsed <= 2000 && bounces <= 150,
            QuiverSlot { quantity } => quantity != 0,
            ProtectAmmo { cursed, matching } => matching && !cursed,
            ValuableAmmo { to_damage, to_hit } => to_damage.min(to_hit) > 0,
            WithinAmmoLimit { carried, capacity, to_damage, to_hit } => {
                carried <= capacity && to_damage.min(to_hit) >= 0
            }
            PreferQuiver { slot, selected } => selected.map_or(true, |previous| slot < previous),
            SplitStack { quantity } => quantity > 1,
            PackHole { slot } => slot != -1,
            KnownEquipment { quantity, aware } => aware && quantity != 0,
            Removable { needs_id, cursed, one_ring } => !one_ring && (!needs_id || cursed),
        }
    }
}

pub(crate) fn quiver_capacity(stack_limit: i32, slots: i32, martial: bool) -> i32 {
    (stack_limit - 1) * slots * if martial { 2 } else { 1 }
}

/// The adapter scans in ascending order and replaces the selection on every
/// qualifying trial. The baseline is the original power for the entire scan.
pub(crate) fn accepts_removal(after: i32, baseline: i32) -> bool {
    after >= baseline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiver_selection_replaces_with_a_lower_eligible_slot() {
        assert!(CleanupCheck::PreferQuiver { slot: 2, selected: Some(4) }.applies());
        assert!(!CleanupCheck::PreferQuiver { slot: 4, selected: Some(2) }.applies());
        assert_eq!(quiver_capacity(10, 4, true), 72);
        assert!(CleanupCheck::WithinAmmoLimit { carried: 72, capacity: 72, to_damage: 0, to_hit: 0 }.applies());
    }

    #[test]
    fn removal_accepts_any_later_trial_at_the_original_baseline() {
        assert!(accepts_removal(120, 100));
        assert!(accepts_removal(100, 100));
        assert!(!accepts_removal(99, 100));
    }
}
