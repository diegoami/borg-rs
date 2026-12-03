//! Stair and level-changing alternatives to a local escape.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ascending { on_stair: bool, forced_down: bool },
    Pending { recall: i32, descent: i32 },
    TownAilment { depth: i32, needs_shop: bool },
    SeaOfRunes { depth: i32, hp: i32, max_hp: i32 },
    EnoughGlyphs(i32),
    StarvingAtOne { weak: bool, depth: i32 },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Ascending {
                on_stair,
                forced_down,
            } => on_stair && !forced_down,
            Self::Pending { recall, descent } => recall != 0 || descent != 0,
            Self::TownAilment { depth, needs_shop } => depth == 0 && needs_shop,
            Self::SeaOfRunes { depth, hp, max_hp } => depth == 100 && hp >= max_hp * 5 / 10,
            Self::EnoughGlyphs(count) => count >= 3,
            Self::StarvingAtOne { weak, depth } => weak && depth == 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    TeleportScroll,
    TeleportActivation,
    DescentActivation,
    DescentScroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub &'static [Method]);

impl std::fmt::Display for Methods {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods(allow_delayed: bool) -> Methods {
    use Method::*;
    if allow_delayed {
        Methods(&[
            TeleportScroll,
            TeleportActivation,
            DescentActivation,
            DescentScroll,
        ])
    } else {
        Methods(&[TeleportScroll, TeleportActivation])
    }
}
