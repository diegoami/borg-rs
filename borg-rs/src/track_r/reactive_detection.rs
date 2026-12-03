//! Reactive detection for an unseen attacker and the hallway beam fallback.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    NeedsSight {
        impaired: bool,
        seeing_invisible: bool,
    },
    InvisoAge(i32),
    InvisoDanger {
        danger: i32,
        avoidance: i32,
    },
    BeamAge(i32),
    BeamDanger {
        danger: i32,
        avoidance: i32,
        simulation: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::NeedsSight {
                impaired,
                seeing_invisible,
            } => !impaired && !seeing_invisible,
            Self::InvisoAge(age) => age <= 45,
            Self::InvisoDanger { danger, avoidance } => danger <= avoidance * 2,
            Self::BeamAge(age) => age >= 48,
            Self::BeamDanger {
                danger,
                avoidance,
                simulation,
            } => !simulation || danger <= avoidance * 3 / 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Potion,
    Scroll,
    InvisStaff,
    EvilStaff,
    SenseInvisible,
    Detection,
    RevealMonsters,
    DetectInvis,
    TimedInvis,
    TimedEsp,
    DetectEvil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub &'static [Source]);

impl std::fmt::Display for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn sources(execution: bool) -> Sources {
    use Source::*;
    Sources(if execution {
        &[
            RevealMonsters,
            Detection,
            Scroll,
            InvisStaff,
            EvilStaff,
            DetectInvis,
            TimedInvis,
            TimedEsp,
            DetectEvil,
            Potion,
            SenseInvisible,
        ]
    } else {
        &[
            Potion,
            Scroll,
            InvisStaff,
            EvilStaff,
            SenseInvisible,
            Detection,
            RevealMonsters,
            DetectInvis,
            TimedInvis,
            TimedEsp,
            DetectEvil,
        ]
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Duration {
    pub see_invis: i16,
    pub no_rest_prep: Option<i32>,
}

impl std::fmt::Display for Duration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

pub(crate) fn duration(source: Source) -> Duration {
    match source {
        Source::Potion => Duration {
            see_invis: 18000,
            no_rest_prep: Some(18000),
        },
        Source::SenseInvisible => Duration {
            see_invis: 30000,
            no_rest_prep: Some(16000),
        },
        _ => Duration {
            see_invis: 3000,
            no_rest_prep: None,
        },
    }
}
