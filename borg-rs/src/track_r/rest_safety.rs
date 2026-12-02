//! Whether the Borg can safely rest at an observed grid.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    CombatRegen {
        hp: i32,
        max_hp: i32,
        combat_regen: bool,
    },
    BreederCooldown {
        elapsed: i32,
    },
    ActiveBuff {
        buffed: bool,
        hp: i32,
        max_hp: i32,
        sp: i32,
        max_sp: i32,
    },
    Prepared {
        timer: i32,
        sp: i32,
        max_sp: i32,
        depth: i32,
    },
    Lava {
        lava: bool,
        immune: bool,
    },
    Fear {
        fear: i32,
        hp: i32,
        depth: i32,
        regional: bool,
    },
    GridDanger {
        danger: i32,
        hp: i32,
        depth: i32,
    },
    Supplies {
        lit: bool,
        weak: bool,
        food: i32,
    },
    InRange {
        distance: i32,
        maximum: i32,
    },
    Spacing {
        distance: i32,
        stationary: bool,
    },
    Breeder {
        distance: i32,
        multiplies: bool,
    },
    ThreatProbe {
        awake: bool,
        distance: i32,
    },
    Threat {
        in_vault: bool,
        distance: i32,
        danger: i32,
        avoidance: i32,
    },
    Ranged {
        line_of_sight: bool,
        ranged: bool,
    },
    Walls {
        in_vault: bool,
        crosses_walls: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::CombatRegen {
                hp,
                max_hp,
                combat_regen,
            } => hp != max_hp || !combat_regen,
            Self::BreederCooldown { elapsed } => !(1..4).contains(&elapsed),
            Self::ActiveBuff {
                buffed,
                hp,
                max_hp,
                sp,
                max_sp,
            } => !buffed || hp < max_hp * 8 / 10 || sp < max_sp * 7 / 10,
            Self::Prepared {
                timer,
                sp,
                max_sp,
                depth,
            } => timer < 1 || sp <= max_sp / 4 || depth >= 85,
            Self::Lava { lava, immune } => !lava || immune,
            Self::Fear {
                fear,
                hp,
                depth,
                regional,
            } => depth == 100 || fear <= hp / if regional { 20 } else { 10 },
            Self::GridDanger { danger, hp, depth } => depth < 85 || danger <= hp / 40,
            Self::Supplies { lit, weak, food } => lit && !weak && food >= 2,
            Self::InRange { distance, maximum } => distance <= maximum,
            Self::Spacing {
                distance,
                stationary,
            } => distance != 1 && (distance >= 2 || stationary),
            Self::Breeder {
                distance,
                multiplies,
            } => distance >= 10 || !multiplies,
            Self::ThreatProbe { awake, distance } => awake || distance <= 8,
            Self::Threat {
                in_vault,
                distance,
                danger,
                avoidance,
            } => in_vault || distance >= 5 || danger <= avoidance / 3,
            Self::Ranged {
                line_of_sight,
                ranged,
            } => !line_of_sight || !ranged,
            Self::Walls {
                in_vault,
                crosses_walls,
            } => in_vault || !crosses_walls,
        }
    }
}
