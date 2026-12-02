//! Policy for dropping a single unwanted pack item.

#[derive(Clone, Copy, Debug)]
pub(crate) enum JunkGuard {
    Available { town_plan: bool, requested: bool, recalling: bool },
    Dangerous { danger: i32, hp: i32 },
    KeepUnidentified { scroll: bool, boots: bool, aware: bool, identified: bool },
    KeepUnvalued { below_chest: bool, identified: bool, value: i32 },
    ReserveSupply { always: bool, restore_mana: bool, max_mana: i32, warrior_supply: bool, warrior: bool },
    ReserveTeleportLevel { scroll: bool, available: i32 },
    KeepForGold { value: i32, worship: bool, level: i32, target: i32, gold: i32, cursed: bool },
    KeepAtDepth { depth: i32, value: i32 },
    KeepRandomArtifact { enabled: bool, artifact: bool, identified: bool },
    SplitStack { quantity: u8 },
}

impl JunkGuard {
    pub(crate) fn applies(self) -> bool {
        use JunkGuard::*;
        match self {
            Available { town_plan, requested, recalling } => requested && !recalling && !town_plan,
            Dangerous { danger, hp } => danger > hp / 10,
            KeepUnidentified { scroll, boots, aware, identified } => {
                (scroll && !aware) || (boots && !identified)
            }
            KeepUnvalued { below_chest, identified, value } => below_chest || (!identified && value > 0),
            ReserveSupply { always, restore_mana, max_mana, warrior_supply, warrior } => {
                always || (restore_mana && max_mana > 0) || (warrior_supply && warrior)
            }
            ReserveTeleportLevel { scroll, available } => scroll && available < 1_000,
            KeepForGold { value, worship, level, target, gold, cursed } => {
                value > 0 && level <= 20 && !cursed
                    && (worship || level < 10 || (target != 0 && target < gold))
            }
            KeepAtDepth { depth, value } => {
                let minimum = match depth {
                    ..=4 => 0,
                    5..=9 => 15,
                    10..=14 => 100,
                    15..=29 => 500,
                    30..=39 => 1000,
                    40..=59 => 1200,
                    60..=79 => 1400,
                    80..=89 => 1600,
                    90..=94 => 4800,
                    95..=126 => 5600,
                    127.. => return false,
                };
                value > minimum
            }
            KeepRandomArtifact { enabled, artifact, identified } => enabled && artifact && !identified,
            SplitStack { quantity } => quantity > 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum JunkValue {
    Uncharged { value: i32, device: bool, aware: bool, quantity: u8, charges: i16 },
    Bonuses { value: i32, raises_stat: bool, matching_ammo: bool },
    Supply { value: i32, reserve: bool, digger: bool, mismatched_ammo: bool },
}

impl JunkValue {
    pub(crate) fn score(self) -> i32 {
        match self {
            Self::Uncharged { value, device, aware, quantity, charges } => {
                if device && aware && i16::from(quantity) > charges { 0 } else { value }
            }
            Self::Bonuses { mut value, raises_stat, matching_ammo } => {
                if raises_stat && value > 0 {
                    value = value.wrapping_add(2_000);
                }
                if matching_ammo && value > 0 {
                    value = value.wrapping_add(5_000);
                }
                value
            }
            Self::Supply { value, reserve, digger, mismatched_ammo } => {
                if digger || mismatched_ammo {
                    0
                } else {
                    value.wrapping_add(if reserve { 5_000 } else { 0 })
                }
            }
        }
    }
}

pub(crate) fn prefers_trial(after: i32, best: i32) -> bool {
    after > best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_strictly_more_valuable_items_at_each_depth() {
        for (depth, cutoff) in [(0, 0), (5, 15), (10, 100), (15, 500), (30, 1000),
            (40, 1200), (60, 1400), (80, 1600), (90, 4800), (95, 5600), (126, 5600)]
        {
            assert!(!JunkGuard::KeepAtDepth { depth, value: cutoff }.applies());
            assert!(JunkGuard::KeepAtDepth { depth, value: cutoff + 1 }.applies());
        }
        assert!(!JunkGuard::KeepAtDepth { depth: 127, value: i32::MAX }.applies());
    }

    #[test]
    fn a_tied_trial_keeps_the_earlier_slot_and_wrapping_changes_the_next_bonus() {
        assert!(!prefers_trial(50, 50));
        assert!(prefers_trial(51, 50));
        assert_eq!(
            JunkValue::Bonuses { value: i32::MAX, raises_stat: true, matching_ammo: true }.score(),
            i32::MAX.wrapping_add(2_000)
        );
    }
}
