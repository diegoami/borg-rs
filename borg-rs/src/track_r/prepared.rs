//! Readiness and supply policy over observations from the Borg.

use std::fmt;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Restock {
    pub depth: i32,
    pub level: i32,
    pub necromancer: bool,
    pub light: i32,
    pub fuel: i32,
    pub food: i32,
    pub phase: i32,
    pub cure_light: i32,
    pub cure_serious: i32,
    pub cure_critical: i32,
    pub teleport: i32,
    pub escape: i32,
    pub teleport_level: i32,
    pub heal: i32,
    pub extra_heal: i32,
    pub healing_rods: Option<i32>,
    pub now: i32,
    pub level_entered: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SupplyReason(pub Option<&'static str>);

impl fmt::Display for SupplyReason {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(reason) => write!(out, "{reason:?}"),
            None => out.write_str("null"),
        }
    }
}

impl Restock {
    pub(crate) fn reason(self) -> Option<&'static str> {
        if self.light < 1 {
            return Some("restock light radius < 1");
        }
        if self.fuel < 1 && self.light == 0 {
            return Some("restock fuel");
        }
        if self.depth <= 1 {
            return None;
        }
        if self.fuel < 2 && self.light == 0 {
            return Some("restock fuel < 2");
        }
        if self.food < 3 {
            return Some("restock food < 3");
        }
        if self.depth <= 5 {
            return None;
        }

        if self.phase < 1 {
            return Some("restock phase door");
        }
        let below_level_30 = self.level < 30;
        if below_level_30 && self.cure_light + self.cure_serious + self.cure_critical < 1 {
            return Some("restock clw+csw+ccw");
        }
        if self.depth <= 9 {
            return None;
        }
        if self.light < 2 && !self.necromancer {
            return Some("2 light radius");
        }
        if below_level_30 && self.cure_light + self.cure_serious + self.cure_critical < 2 {
            return Some("restock clw + csw + ccw ");
        }
        if self.teleport + self.escape < 2 {
            return Some("restock tele + tele staff < 2");
        }
        if self.depth <= 19 {
            return None;
        }

        if below_level_30 && self.cure_serious + self.cure_critical < 4 {
            return Some("restock csw + ccw < 4");
        }
        if self.teleport + self.escape < 4 {
            return Some("restock 4 > teleport + teleport staff ");
        }
        if self.depth <= 35 {
            return None;
        }
        if self.teleport + self.teleport_level < 2 {
            return Some("restock teleport + teleport level scrolls");
        }
        if self.depth <= 64 {
            return None;
        }

        let rods = self.healing_rods.expect("deep restock needs a known healing rod kind");
        if self.heal + rods + self.extra_heal < 1 {
            return Some("restock heal");
        }
        if self.depth > 99 && self.now - self.level_entered < 10 && self.extra_heal < 15 {
            return Some("restock *heal*");
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PreparationCheck {
    LevelMismatch { level: i32, depth: i32 },
    DepthLimit { depth: i32, limit: i32 },
    RefreshHome { depth: i32, home: i32, extra_heal: i32, life: i32 },
    FinalReserve { depth: i32, deepest: i32 },
    CollectHomeReserve { carried: i32, total: i32, home_extra_heal: i32, deepest: i32 },
    HuntUnique { depth: i32, hunted_depth: i32, living: i32, enabled: bool },
    OnlyMorgoth { living: i32, first_is_morgoth: bool },
    TryLevelTeleport { deepest: i32, depth: i32 },
    ReturnIfShort { depth: i32, now: i32, level_entered: i32 },
}

impl PreparationCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::LevelMismatch { level, depth } => level < depth && level < 50,
            Self::DepthLimit { depth, limit } => depth >= limit,
            Self::RefreshHome { depth, home, extra_heal, life } => {
                depth >= 82 && home < 10 && extra_heal + life < 10
            }
            Self::FinalReserve { depth, deepest } => deepest >= 97 && depth >= 82,
            Self::CollectHomeReserve { carried, total, home_extra_heal, deepest } => {
                deepest >= 99 && home_extra_heal >= 1 && carried < 30 && total >= 30
            }
            Self::HuntUnique { depth, hunted_depth, living, enabled } => {
                enabled && living >= 3 && depth > hunted_depth
            }
            Self::OnlyMorgoth { living, first_is_morgoth } => living < 1 || first_is_morgoth,
            Self::TryLevelTeleport { deepest, depth } => deepest == 99 && depth <= 98,
            Self::ReturnIfShort { depth, now, level_entered } => {
                depth != 0 && (now - level_entered >= 100 || depth == 100)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restock_keeps_earliest_reason_and_necromancer_light_exception() {
        let stock = Restock { depth: 10, food: 2, ..Restock::default() };
        assert_eq!(stock.reason(), Some("restock light radius < 1"));
        let stock = Restock { light: 1, ..stock };
        assert_eq!(stock.reason(), Some("restock food < 3"));
        let stock = Restock { food: 3, phase: 1, cure_light: 1, ..stock };
        assert_eq!(stock.reason(), Some("2 light radius"));
        let stock = Restock { necromancer: true, ..stock };
        assert_eq!(stock.reason(), Some("restock clw + csw + ccw "));
    }

    #[test]
    fn early_depth_100_restock_uses_the_strict_turn_cutoff() {
        let stock = Restock {
            depth: 100, level: 50, food: 3, phase: 1, light: 2, teleport: 4,
            extra_heal: 14, healing_rods: Some(0), now: 109, level_entered: 100,
            ..Restock::default()
        };
        assert_eq!(stock.reason(), Some("restock *heal*"));
        assert_eq!(Restock { now: 110, ..stock }.reason(), None);
        assert_eq!(Restock { depth: 99, ..stock }.reason(), None);
    }
}
