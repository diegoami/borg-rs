//! Static minimum preparedness, evaluated on either side of the spell-stat read.

pub(crate) const CLASS_WARRIOR: i32 = 0;
pub(crate) const CLASS_MAGE: i32 = 1;
pub(crate) const CLASS_DRUID: i32 = 2;
pub(crate) const CLASS_PRIEST: i32 = 3;
pub(crate) const CLASS_NECROMANCER: i32 = 4;
pub(crate) const CLASS_PALADIN: i32 = 5;
pub(crate) const CLASS_ROGUE: i32 = 6;
pub(crate) const CLASS_RANGER: i32 = 7;
pub(crate) const CLASS_BLACKGUARD: i32 = 8;

/// Order the static minimum checks around the engine's casting-stat read.
pub(crate) fn run<S>(
    state: &mut S,
    depth: i32,
    ready_morgoth: impl FnOnce(&S) -> i32,
    mut write_ready: impl FnMut(&mut S, i32),
    king: impl FnOnce(&S) -> bool,
    early: impl FnOnce(&S) -> EarlyMinimum,
    late: impl FnOnce(&S, bool) -> LateMinimum,
) -> Option<&'static str> {
    if ready_morgoth(state) == -1 {
        write_ready(state, 0);
    }
    if king(state) {
        write_ready(state, 1);
        return None;
    }
    if depth == 0 {
        return None;
    }

    let early = early(state);
    let reason = super::minimum_early(early);
    if reason.is_some() || depth <= 20 {
        return reason;
    }
    super::minimum_late(late(state, early.risky))
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EarlyMinimum {
    pub depth: i32,
    pub current_depth: i32,
    pub class: i32,
    pub level: i32,
    pub hp: i32,
    pub risky: bool,
    pub light: i32,
    pub food: i32,
    pub fuel: i32,
    pub cure_light: i32,
    pub cure_serious: i32,
    pub cure_critical: i32,
    pub recall: i32,
    pub teleport: i32,
    pub escape: i32,
    pub see_invisible: bool,
    pub detect_invisible: bool,
    pub telepathy: bool,
    pub free_action: bool,
    pub fire: bool,
    pub acid: i32,
    pub cold: i32,
    pub electricity: i32,
    pub strength: i32,
}

impl EarlyMinimum {
    fn class_floor(self, shallow: bool) -> Option<&'static str> {
        let ((hp, hp_reason), (level, level_reason)) = match (shallow, self.class) {
            (true, CLASS_WARRIOR | CLASS_BLACKGUARD | CLASS_RANGER | CLASS_PALADIN) =>
                ((50, "50 hp"), (4, "4 clevel")),
            (true, CLASS_ROGUE) => ((50, "50 hp"), (8, "8 clevel")),
            (true, CLASS_PRIEST | CLASS_DRUID) => ((40, "40 hp"), (9, "9 level")),
            (true, CLASS_MAGE | CLASS_NECROMANCER) => ((60, "60 hp"), (11, "11 clevel")),
            (false, CLASS_WARRIOR | CLASS_BLACKGUARD | CLASS_RANGER | CLASS_PALADIN) =>
                ((60, "60 hp"), (6, "6 clevel")),
            (false, CLASS_ROGUE) => ((60, "60 hp"), (10, "10 clevel")),
            (false, CLASS_PRIEST | CLASS_DRUID) => ((60, "60 hp"), (15, "15 clevel")),
            (false, CLASS_MAGE | CLASS_NECROMANCER) => ((80, "80 hp"), (15, "15 level")),
            _ => return None,
        };
        if self.hp < hp {
            Some(hp_reason)
        } else if self.level < level {
            Some(level_reason)
        } else {
            None
        }
    }

    pub(crate) fn reason(self) -> Option<&'static str> {
        if self.light < 1 {
            return Some("1 Lite");
        }
        if self.food < 5 {
            return Some("5 Food");
        }
        if self.depth <= 1 {
            return None;
        }
        if self.fuel < 5 && self.light == 0 {
            return Some("5 Fuel");
        }
        if !self.risky && self.hp < 30 {
            return Some("30 hp");
        }
        if self.depth <= 2 {
            return None;
        }

        if !self.risky {
            if let Some(reason) = self.class_floor(true) {
                return Some(reason);
            }
        }
        if self.level < 30 && self.cure_light + self.cure_serious + self.cure_critical < 2 {
            return Some("2 cure");
        }
        if self.depth <= 4 {
            return None;
        }
        if !self.risky && self.current_depth != 0 {
            if let Some(reason) = self.class_floor(false) {
                return Some(reason);
            }
        }
        if self.recall < 1 {
            return Some("1 recall");
        }
        if self.depth <= 9 {
            return None;
        }

        if self.light < 2 && self.class != CLASS_NECROMANCER {
            return Some("2 light radius");
        }
        if self.teleport + self.escape < 2 {
            return Some("2 tele + teleport staffs");
        }
        if !self.risky {
            match self.class {
                CLASS_WARRIOR | CLASS_BLACKGUARD if self.level < self.depth - 4 && self.depth <= 19 => {
                    return Some("dlevel - 4 >= clevel");
                }
                CLASS_ROGUE | CLASS_PRIEST | CLASS_DRUID | CLASS_PALADIN | CLASS_RANGER
                    if self.level < self.depth && self.depth <= 19 =>
                {
                    return Some("dlevel >= clevel");
                }
                CLASS_MAGE | CLASS_NECROMANCER if self.level < self.depth + 5 && self.level <= 28 => {
                    return Some("dlevel + 5 > = clevel");
                }
                _ => {}
            }
        }
        if self.level < 30 && self.cure_critical < 3 {
            return Some("ccw < 3");
        }
        if !self.see_invisible && !self.detect_invisible && !self.telepathy {
            return Some("See Invis : ESP");
        }
        if self.depth <= 19 {
            return None;
        }
        if !self.free_action {
            return Some("free action");
        }
        if self.depth <= 20 {
            return None;
        }
        if !self.fire {
            return Some("resist fire");
        }
        if self.acid + self.cold + self.electricity < 2 {
            return Some("2 basic resists");
        }
        if self.strength < 7 {
            return Some("low STR");
        }
        None
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LateMinimum {
    pub depth: i32,
    pub class: i32,
    pub level: i32,
    pub risky: bool,
    pub hp: i32,
    pub casting_stat: Option<i32>,
    pub strength: i32,
    pub dexterity: i32,
    pub constitution: i32,
    pub cold: bool,
    pub electricity: bool,
    pub acid: bool,
    pub poison: bool,
    pub confusion: bool,
    pub blindness: bool,
    pub chaos: bool,
    pub disenchantment: bool,
    pub teleport: i32,
    pub escape: i32,
    pub cure_serious: i32,
    pub cure_critical: i32,
    pub heal: i32,
    pub extra_heal: i32,
    pub speed: i32,
    pub hold_life: bool,
    pub telepathy: bool,
}

impl LateMinimum {
    fn class_limit(self) -> Option<&'static str> {
        let (offset, level_cap, reason) = match self.class {
            CLASS_WARRIOR | CLASS_BLACKGUARD => (5, 38, "dlevel + 5 >= clevel"),
            CLASS_ROGUE => (10, 43, "dlevel + 10 >= clevel"),
            CLASS_PRIEST | CLASS_DRUID => (13, 46, "dlevel + 13 >= clevel"),
            CLASS_PALADIN => (7, 40, "dlevel + 7 >= clevel"),
            CLASS_RANGER if self.level > 28 => (8, 41, "dlevel + 8 >= clevel"),
            CLASS_MAGE | CLASS_NECROMANCER => (8, 38, "dlevel + 8 >= clevel"),
            _ => return None,
        };
        if self.level < self.depth + offset && self.level <= level_cap {
            return Some(reason);
        }
        if matches!(self.class, CLASS_MAGE | CLASS_NECROMANCER)
            && (self.level - 38) * 2 + 30 < self.depth
            && (39..=44).contains(&self.level)
        {
            return Some("(clevel-38)*2+30 < dlevel");
        }
        None
    }

    pub(crate) fn reason(self) -> Option<&'static str> {
        if self.casting_stat.is_some_and(|stat| stat < 7) {
            return Some("low spell stat");
        }
        if self.dexterity < 7 {
            return Some("low DEX");
        }
        if self.constitution < 7 {
            return Some("low CON");
        }
        if !self.risky {
            if let Some(reason) = self.class_limit() {
                return Some(reason);
            }
        }
        if self.depth <= 25 {
            return None;
        }
        if !self.cold {
            return Some("resist cold");
        }
        if !self.electricity {
            return Some("resist elec");
        }
        if !self.acid {
            return Some("resist acid");
        }
        if self.teleport + self.escape < 6 {
            return Some("6 tell + telep staffs");
        }
        if self.level < 30 && self.cure_critical + self.cure_serious < 10 {
            return Some("10 ccw + csw");
        }
        if self.depth <= 33 {
            return None;
        }
        if self.level < 40 && !self.risky {
            return Some("level 40");
        }
        if self.depth <= 39 {
            return None;
        }

        if !self.poison {
            return Some("resist pois");
        }
        if !self.confusion {
            return Some("resist conf");
        }
        if self.strength < 16 {
            return Some("STR < 16");
        }
        if self.casting_stat.is_some_and(|stat| stat < 16) {
            return Some("spell stat < 16");
        }
        if self.dexterity < 16 {
            return Some("dex < 16");
        }
        if self.constitution < 16 {
            return Some("con < 16");
        }
        if self.depth <= 45 {
            return None;
        }
        if self.speed < 115 {
            return Some("+5 speed");
        }
        if self.heal < 1 && self.extra_heal < 1 {
            return Some("1 heal");
        }
        if !self.risky && self.hp < 500 {
            return Some("HP 500");
        }
        if self.strength < 18 + 40 {
            return Some("str < 18(40)");
        }
        if self.casting_stat.is_some_and(|stat| stat < 18 + 100) {
            return Some("spell stat needs to be max");
        }
        if self.dexterity < 18 + 60 {
            return Some("dex < 18 (60)");
        }
        if self.constitution < 18 + 60 {
            return Some("con < 18 (60)");
        }
        if !self.hold_life && self.level < 50 {
            return Some("hold life");
        }
        if self.depth <= 55 {
            return None;
        }

        if self.heal < 2 && self.extra_heal < 1 {
            return Some("2 heal + *heal*");
        }
        if !self.blindness {
            return Some("resist blind");
        }
        if !self.telepathy {
            return Some("ESP");
        }
        if self.depth <= 59 {
            return None;
        }
        if self.speed < 120 {
            return Some("+10 speed");
        }
        if !self.chaos {
            return Some("resist chaos");
        }
        if !self.disenchantment {
            return Some("resist disenchant");
        }
        if self.depth > 80 && self.speed < 130 {
            return Some("+20 Speed");
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct RouteTrace {
        ready: i32,
        king: bool,
        reads: std::cell::RefCell<Vec<&'static str>>,
    }

    fn donor_route(st: &mut RouteTrace, early: EarlyMinimum, late: LateMinimum) -> Option<&'static str> {
        if st.ready == -1 {
            st.ready = 0;
        }
        st.reads.get_mut().push("king");
        if st.king {
            st.ready = 1;
            return None;
        }
        if early.depth == 0 {
            return None;
        }
        st.reads.get_mut().push("early");
        let reason = early.reason();
        if reason.is_some() || early.depth <= 20 {
            return reason;
        }
        st.reads.get_mut().push("late");
        late.reason()
    }

    #[test]
    fn minimum_route_matches_donor_state_and_read_order() {
        for ready in [-2, -1, 0, 1, 2] {
            for king in [false, true] {
                for depth in [-1, 0, 1, 19, 20, 21, 25, 26] {
                    for light in [0, 2] {
                        let initial = || RouteTrace { ready, king, reads: Default::default() };
                        let early = EarlyMinimum {
                            depth, light, food: 5, risky: true, level: 50, recall: 1,
                            teleport: 2, see_invisible: true, free_action: true, fire: true,
                            acid: 1, cold: 1, strength: 10, ..EarlyMinimum::default()
                        };
                        let late = LateMinimum {
                            depth, casting_stat: Some(5), risky: true, ..LateMinimum::default()
                        };
                        let mut expected = initial();
                        let reason = donor_route(&mut expected, early, late);
                        let mut actual = initial();
                        let actual_reason = run(
                            &mut actual,
                            depth,
                            |st| st.ready,
                            |st, value| st.ready = value,
                            |st| {
                                assert_eq!(st.ready, if ready == -1 { 0 } else { ready });
                                st.reads.borrow_mut().push("king");
                                st.king
                            },
                            |st| {
                                st.reads.borrow_mut().push("early");
                                early
                            },
                            |st, risky| {
                                assert!(risky);
                                st.reads.borrow_mut().push("late");
                                late
                            },
                        );
                        assert_eq!(actual_reason, reason, "depth {depth}, light {light}");
                        assert_eq!(actual, expected);
                    }
                }
            }
        }
    }

    #[test]
    fn class_minimum_preserves_first_failure_and_town_exception() {
        let mage = EarlyMinimum {
            depth: 5, class: CLASS_MAGE, level: 11, hp: 59, light: 1, food: 5,
            cure_critical: 2, recall: 1, ..EarlyMinimum::default()
        };
        assert_eq!(mage.reason(), Some("60 hp"));
        let mage = EarlyMinimum { hp: 60, ..mage };
        assert_eq!(mage.reason(), None);
        assert_eq!(EarlyMinimum { current_depth: 1, ..mage }.reason(), Some("80 hp"));
    }

    #[test]
    fn mage_progression_applies_the_second_curve_after_level_38() {
        let mage = LateMinimum {
            depth: 35, class: CLASS_MAGE, level: 40, dexterity: 7, constitution: 7,
            ..LateMinimum::default()
        };
        assert_eq!(mage.reason(), Some("(clevel-38)*2+30 < dlevel"));
        assert_eq!(LateMinimum { level: 45, ..mage }.reason(), Some("resist cold"));
        assert_eq!(LateMinimum { casting_stat: Some(6), ..mage }.reason(), Some("low spell stat"));
    }
}
