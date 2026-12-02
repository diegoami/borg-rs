//! Decision policy for selecting and completing a glyph sea.

use crate::headers::list_terrain_h::FEAT_FLOOR;
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    NewSea {
        unset: bool,
        distance: i32,
    },
    Arrived {
        x: i32,
        y: i32,
        goal_x: i32,
        goal_y: i32,
    },
    Candidate {
        floor: bool,
        glyph: bool,
    },
    Cost {
        cost: i32,
    },
    Existing {
        offset_matches: bool,
        glyph: bool,
    },
    Prefer {
        value: i32,
        best: i32,
    },
    Complete {
        glyphs: i32,
    },
}

impl Check {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::NewSea { unset, distance } => unset || distance >= 50,
            Self::Arrived {
                x,
                y,
                goal_x,
                goal_y,
            } => x == goal_x && y == goal_y,
            Self::Candidate { floor, glyph } => floor || !glyph,
            Self::Cost { cost } => cost < 75,
            Self::Existing {
                offset_matches,
                glyph,
            } => offset_matches && !glyph,
            Self::Prefer { value, best } => value > 0 && value >= best,
            Self::Complete { glyphs } => glyphs == 24,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Center {
    pub floor: bool,
    pub glyph: bool,
    pub cost: i32,
    pub around: [(u8, bool); 24],
}

impl Center {
    pub(crate) fn value(self) -> i32 {
        if self
            .around
            .iter()
            .any(|&(feat, glyph)| feat != FEAT_FLOOR as u8 && !glyph)
        {
            return -1;
        }
        let glyphs = self.around.iter().filter(|&&(_, glyph)| glyph).count() as i32;
        if self.glyph && glyphs != 24 {
            return -1;
        }
        100 + glyphs * 500 - self.cost
            + if self.floor { 3000 } else { 0 }
            + if glyphs == 24 { 5000 } else { 0 }
    }
}

pub(crate) fn rim_value(cost: i32) -> i32 {
    500 - cost
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Spell,
    Scroll,
    Activation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Methods(pub [Method; 3]);

impl fmt::Display for Methods {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn methods() -> Methods {
    Methods([Method::Spell, Method::Scroll, Method::Activation])
}
