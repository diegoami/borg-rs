//! Room illumination, wizard light, and the Necromancer's room darkness.

use std::fmt;

use crate::borg_headers::borg_magic_h::{
    borg_spells, CALL_LIGHT, CLAIRVOYANCE, CREATE_DARKNESS, FUME_OF_MORDOR, LIGHT_ROOM,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Visible {
        depth: i32,
        blind: bool,
        hallucinating: bool,
    },
    WizardLight {
        now: i32,
        last: i32,
    },
    Darkness {
        necromancer: bool,
    },
    Room {
        now: i32,
        last: i32,
    },
    UnlitNeighbor { present: bool },
    Qualified {
        scan: Scan,
        count: i32,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Visible {
                depth,
                blind,
                hallucinating,
            } => depth != 0 && !blind && !hallucinating,
            Self::WizardLight { now, last } => last == 0 || now.wrapping_sub(last) >= 1000,
            Self::Darkness { necromancer } => necromancer,
            Self::Room { now, last } => last == 0 || now.wrapping_sub(last) >= 7,
            Self::UnlitNeighbor { present } => present,
            Self::Qualified { scan, count } => match scan {
                Scan::Corners => count <= 2,
                Scan::Torchlit | Scan::Glowing => count >= 11,
                Scan::None => true,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scan {
    None,
    Corners,
    Torchlit,
    Glowing,
}

impl fmt::Display for Scan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn light_scan(radius: i32, vanilla: bool) -> Scan {
    match (vanilla, radius) {
        (true, 1) | (false, ..=2) => Scan::Corners,
        (true, 2..) | (false, 3..) => Scan::Torchlit,
        _ => Scan::None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    WizardLight,
    Light,
    Darkness,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    ActivateClairvoyance,
    ActivateEnlightenment,
    ActivateIllumination,
    ActivateLight,
    RodIllumination,
    StaffLight,
    ScrollLight,
    Spell(borg_spells),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub &'static [Source]);

impl fmt::Display for Sources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Action {
    pub(crate) fn sources(self) -> Sources {
        use Source::*;
        Sources(match self {
            Self::WizardLight => &[
                ActivateClairvoyance,
                ActivateEnlightenment,
                Spell(FUME_OF_MORDOR),
                Spell(CLAIRVOYANCE),
            ],
            Self::Light => &[
                ActivateIllumination,
                ActivateLight,
                RodIllumination,
                StaffLight,
                ScrollLight,
                Spell(LIGHT_ROOM),
                Spell(CALL_LIGHT),
            ],
            Self::Darkness => &[Spell(CREATE_DARKNESS)],
        })
    }
}
