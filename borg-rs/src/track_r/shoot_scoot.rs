//! Safety gates for phase-door repositioning while fighting.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Available {
        level: i32,
        depth: i32,
        phase: i32,
        light: i32,
    },
    Supplies {
        level: i32,
        mana: i32,
        missiles: i32,
        caster: bool,
    },
    Position {
        morgoth: bool,
        anti_summon: bool,
    },
    Target {
        awake: bool,
        mobile: bool,
        power: i32,
        level: i32,
    },
    Threat {
        danger: i32,
        avoidance: i32,
    },
    LandsInRange {
        distance: i32,
    },
    InsideMap {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Floor {
        known: bool,
        floor: bool,
        empty: bool,
    },
    LandingDanger {
        danger: i32,
        current_danger: i32,
    },
    Safe {
        scary: i32,
        tolerance: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Available {
                level,
                depth,
                phase,
                light,
            } => (depth != 0 || level < 8) && phase != 0 && light != 0,
            Self::Supplies {
                level,
                mana,
                missiles,
                caster,
            } => {
                if caster {
                    mana >= if level < 45 { 5 } else { 15 }
                } else {
                    level < 45 && missiles >= 5
                }
            }
            Self::Position {
                morgoth,
                anti_summon,
            } => !(morgoth || anti_summon),
            Self::Target {
                awake,
                mobile,
                power,
                level,
            } => awake && mobile && power >= level,
            Self::Threat { danger, avoidance } => danger > avoidance * 3 / 10,
            Self::LandsInRange { distance } => (5..=10).contains(&distance),
            Self::InsideMap {
                x,
                y,
                width,
                height,
            } => (1..width - 2).contains(&x) && (1..height - 2).contains(&y),
            Self::Floor {
                known,
                floor,
                empty,
            } => known && floor && empty,
            Self::LandingDanger {
                danger,
                current_danger,
            } => danger <= current_danger,
            Self::Safe { scary, tolerance } => scary <= tolerance,
        }
    }
}
