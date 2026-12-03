//! Eligibility for reactive glyphs, door creation and resistance refresh.

use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_GRANITE, FEAT_LESS, FEAT_MORE, FEAT_OPEN, FEAT_PERM,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub feature: u32,
    pub glyph: bool,
    pub monster: bool,
    pub object: bool,
    pub trap: bool,
}

impl Grid {
    fn permits_glyph(self) -> bool {
        !self.object
            && !self.trap
            && !matches!(self.feature, FEAT_LESS | FEAT_MORE | FEAT_OPEN | FEAT_BROKEN)
    }

    pub(crate) fn door_penalty(self) -> i32 {
        let protected = self.glyph
            || self.monster
            || matches!(self.feature, FEAT_GRANITE | FEAT_PERM | FEAT_CLOSED);
        let cannot_protect = self.monster || !self.permits_glyph();
        i32::from(protected) + i32::from(cannot_protect)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    GlyphGrid(Grid),
    GlyphOpponent(i32),
    GlyphUsable { available: bool, impaired: bool, dark: bool },
    DoorWorthwhile(i32),
    RefreshExpiring { remaining: i32, ratio: i32 },
    RefreshThreat { danger: i32, fear: i32, unique: bool },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::GlyphGrid(grid) => grid.permits_glyph(),
            Self::GlyphOpponent(unique) => unique < 10,
            Self::GlyphUsable { available, impaired, dark } => available && !impaired && !dark,
            Self::DoorWorthwhile(penalty) => penalty < 6,
            Self::RefreshExpiring { remaining, ratio } => remaining != 0 && remaining < ratio * 2,
            Self::RefreshThreat { danger, fear, unique } => danger > fear || unique,
        }
    }
}

#[cfg(test)]
#[test]
fn door_penalty_counts_occupied_and_blocked_terms_independently() {
    let clear = Grid { feature: 0, glyph: false, monster: false, object: false, trap: false };
    assert_eq!(clear.door_penalty(), 0);
    assert_eq!(Grid { monster: true, ..clear }.door_penalty(), 2);
    assert_eq!(Grid { object: true, feature: FEAT_CLOSED, ..clear }.door_penalty(), 2);
    assert!(Check::DoorWorthwhile(5).allowed());
    assert!(!Check::DoorWorthwhile(6).allowed());
}
