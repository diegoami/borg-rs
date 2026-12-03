//! Reactive Teleport Other thresholds, target filtering and source order.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    HoldMana {
        danger: i32,
        avoidance: i32,
        unique: bool,
        mana: i32,
        simulation: bool,
    },
    LowDanger {
        danger: i32,
        avoidance: i32,
        simulation: bool,
    },
    EmptySimulation {
        empty: bool,
        simulation: bool,
    },
    TargetGrid {
        on_panel: bool,
        visible: bool,
        solid: bool,
    },
    Improvement {
        score: i32,
        avoidance: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::HoldMana {
                danger,
                avoidance,
                unique,
                mana,
                simulation,
            } => simulation && mana > 30 && danger < avoidance * if unique { 7 } else { 5 } / 10,
            Self::LowDanger {
                danger,
                avoidance,
                simulation,
            } => simulation && danger < avoidance * 4 / 10,
            Self::EmptySimulation { empty, simulation } => empty && simulation,
            Self::TargetGrid {
                on_panel,
                visible,
                solid,
            } => on_panel && visible && !solid,
            Self::Improvement { score, avoidance } => score != 0 && score > avoidance / 2,
        }
    }
}

pub(crate) fn failure(danger: i32, avoidance: i32) -> i32 {
    if danger > avoidance * 3 {
        40
    } else if danger > avoidance * 2 {
        45
    } else {
        50
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Spell,
    Activation,
    Wand,
    Rod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub &'static [Source]);

impl std::fmt::Display for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn sources() -> Sources {
    Sources(&[Source::Spell, Source::Activation, Source::Wand, Source::Rod])
}
