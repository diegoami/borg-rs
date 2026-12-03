//! Urgent combat cures and mana restoration gates.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    DeepConfusion {
        percent: i32,
        danger: i32,
        hp: i32,
        healing: i32,
    },
    LethalConfusion {
        percent: i32,
        danger: i32,
        hp: i32,
    },
    TreatableConfusion {
        danger: i32,
        hp: i32,
        healing: i32,
    },
    StaffFailure {
        failure: i32,
        danger: i32,
        avoidance: i32,
        healing: i32,
    },
    StaffEscape {
        danger: i32,
        avoidance: i32,
    },
    BlindRoll(i32),
    BlindEscape {
        danger: i32,
        avoidance: i32,
    },
    BlindPotion(i32),
    CanWaitBlind {
        warrior: bool,
        hp: i32,
        max_hp: i32,
        esp: bool,
    },
    ReserveCure {
        impaired: bool,
        missing: i32,
        danger: i32,
        hp: i32,
    },
    ManaStaff {
        current: i32,
        maximum: i32,
    },
    ManaRoll(i32),
    LowMana {
        current: i32,
        maximum: i32,
    },
    ManaPressure {
        unique: i32,
        danger: i32,
        avoidance: i32,
        escapes: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::DeepConfusion {
                percent,
                danger,
                hp,
                healing,
            } => percent >= 80 && danger - healing < hp,
            Self::LethalConfusion {
                percent,
                danger,
                hp,
            } => percent >= 85 && danger >= hp * 2,
            Self::TreatableConfusion {
                danger,
                hp,
                healing,
            } => danger < hp + healing,
            Self::StaffFailure {
                failure,
                danger,
                avoidance,
                healing,
            } => failure > 650 && danger < (avoidance + healing) * 15 / 10,
            Self::StaffEscape { danger, avoidance } => danger > avoidance * 2,
            Self::BlindRoll(draw) => draw < 85,
            Self::BlindEscape { danger, avoidance } => danger > avoidance * 25 / 10,
            Self::BlindPotion(missing) => missing >= 300,
            Self::CanWaitBlind {
                warrior,
                hp,
                max_hp,
                esp,
            } => warrior && hp > max_hp / 4 && esp,
            Self::ReserveCure {
                impaired,
                missing,
                danger,
                hp,
            } => impaired && (missing >= 400 || (missing > 100 && danger > hp * 5)),
            Self::ManaStaff { current, maximum } => current < maximum / 5,
            Self::ManaRoll(draw) => draw < 50,
            Self::LowMana { current, maximum } => {
                current < maximum / 10 || (current < 70 && maximum > 200)
            }
            Self::ManaPressure {
                unique,
                danger,
                avoidance,
                escapes,
            } => {
                unique >= 10
                    || (unique != 0 && danger < avoidance * 2)
                    || (escapes == 0 && danger > avoidance)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Roll {
    Blindness,
    ManaStaff,
}
