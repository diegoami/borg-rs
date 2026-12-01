//! Policy for the emergency light and darkness routine.

use std::fmt;

use crate::headers::list_terrain_h::{FEAT_BROKEN, FEAT_NONE, FEAT_OPEN, FEAT_PERM, FEAT_RUBBLE};

#[derive(Clone, Copy, Debug)]
pub(crate) enum LightCheck {
    CheckFuel { vanilla: bool, quantity: u8, timeout: i16 },
    Emergency { depth: i32, unlit: bool, dying: bool },
    MissingMana { current: i32, maximum: i32 },
    RestOnGrid { glowing: bool, necromancer: bool, weak: bool },
    SafeToRest { adjacent_monster: bool, regional_fear: i32, monster_fear: i32, hp: i32 },
    Scan { last_cast: i32, elapsed: i32 },
}

impl LightCheck {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::CheckFuel { vanilla, quantity, timeout } => {
                !vanilla && quantity != 0 && timeout <= 3
            }
            Self::Emergency { depth, unlit, dying } => depth >= 1 && (unlit || dying),
            Self::MissingMana { current, maximum } => maximum > 0 && current < maximum,
            Self::RestOnGrid { glowing, necromancer, weak } => !weak && (glowing || necromancer),
            Self::SafeToRest { adjacent_monster, regional_fear, monster_fear, hp } => {
                let limit = hp / 10;
                !adjacent_monster && regional_fear <= limit && monster_fear <= limit
            }
            Self::Scan { last_cast, elapsed } => last_cast == 0 || elapsed > 7,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LightGrid {
    pub feature: u32,
    pub at_player: bool,
    pub necromancer: bool,
    pub dark: bool,
    pub marked: bool,
    pub glowing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GridLightAction {
    Skip,
    InspectDoor,
    Light,
    Darken,
}

impl fmt::Display for GridLightAction {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl LightGrid {
    pub(crate) fn action(self) -> GridLightAction {
        if (FEAT_RUBBLE..=FEAT_PERM).contains(&self.feature) {
            return GridLightAction::Skip;
        }
        if self.at_player && matches!(self.feature, FEAT_OPEN | FEAT_BROKEN) {
            return GridLightAction::InspectDoor;
        }

        let suitable = self.feature != FEAT_NONE && self.marked
            && self.dark == self.necromancer && self.glowing != self.necromancer;
        if suitable {
            GridLightAction::Skip
        } else if self.necromancer {
            GridLightAction::Darken
        } else {
            GridLightAction::Light
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::list_terrain_h::FEAT_FLOOR;

    #[test]
    fn expiring_fuel_and_rest_preserve_profile_and_fear_thresholds() {
        let check_fuel = |vanilla, quantity, timeout| {
            LightCheck::CheckFuel { vanilla, quantity, timeout }.applies()
        };
        assert!(check_fuel(false, 1, 3));
        assert!(!check_fuel(true, 1, 3));
        assert!(!check_fuel(false, 0, 0));
        assert!(!check_fuel(false, 1, 4));
        let rest = |adjacent_monster, regional_fear, monster_fear| {
            LightCheck::SafeToRest { adjacent_monster, regional_fear, monster_fear, hp: 29 }.applies()
        };
        assert!(rest(false, 2, 2));
        assert!(!rest(false, 3, 2));
        assert!(!rest(false, 2, 3));
        assert!(!rest(true, 0, 0));
    }

    #[test]
    fn wall_and_underfoot_door_precede_light_and_darkness_actions() {
        let floor = LightGrid {
            feature: FEAT_FLOOR,
            at_player: true,
            necromancer: false,
            dark: true,
            marked: true,
            glowing: false,
        };
        assert_eq!(floor.action(), GridLightAction::Light);
        assert_eq!(LightGrid { necromancer: true, ..floor }.action(), GridLightAction::Skip);
        assert_eq!(
            LightGrid { necromancer: true, glowing: true, ..floor }.action(),
            GridLightAction::Darken
        );
        assert_eq!(LightGrid { feature: FEAT_RUBBLE, ..floor }.action(), GridLightAction::Skip);
        assert_eq!(LightGrid { feature: FEAT_OPEN, ..floor }.action(), GridLightAction::InspectDoor);
        assert_eq!(
            LightGrid { feature: FEAT_OPEN, at_player: false, ..floor }.action(),
            GridLightAction::Light
        );
        assert_eq!(
            LightGrid { necromancer: true, feature: FEAT_NONE, ..floor }.action(),
            GridLightAction::Darken
        );
    }
}
