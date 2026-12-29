//! Admission rules for a grid considered during flow spreading.
//! The pinned C block also checks lunal and munchkin modes, which this fork
//! retired.

use super::{decide, Entry};
use crate::borg_headers::borg_trait_h::{
    BI_CLEVEL, BI_CURHP, BI_DISM, BI_DISP, BI_FOOD, BI_IFIRE, BI_ISAFRAID, BI_MAXCLEVEL,
};
use crate::headers::list_terrain_h::{
    FEAT_LAVA, FEAT_NONE, FEAT_PASS_RUBBLE, FEAT_PERM, FEAT_SECRET,
};

pub(crate) struct SpreadCell {
    pub feature: u8,
    pub occupied: bool,
    pub trap: bool,
    pub glyph: bool,
    pub shop: i16,
    pub goal_shop: i16,
    pub same_row: bool,
    pub same_column: bool,
    pub desperate: bool,
    pub avoid_unknown: bool,
    pub tunneling: bool,
    pub twitchy: bool,
    pub vanilla: bool,
}

impl SpreadCell {
    pub(crate) fn blocked(
        self,
        mut read: impl FnMut(u32) -> i32,
        is_shop: impl FnOnce(i32) -> bool,
    ) -> bool {
        let feature = u32::from(self.feature);
        if !self.tunneling
            && feature >= FEAT_SECRET
            && feature != FEAT_PASS_RUBBLE
            && feature != FEAT_LAVA
        {
            return true;
        }
        if feature == FEAT_PERM || (feature == FEAT_LAVA && read(BI_IFIRE) == 0) {
            return true;
        }
        if (self.avoid_unknown || self.desperate) && feature == FEAT_NONE && !self.twitchy {
            return true;
        }
        if self.occupied
            && (self.desperate
                || read(BI_ISAFRAID) != 0
                || (!self.twitchy && read(BI_FOOD) >= 2 && read(BI_MAXCLEVEL) < 5))
        {
            return true;
        }

        // Vanilla avoids another shop only when both coordinates differ.
        let avoid_shop = if self.vanilla {
            !self.same_row && !self.same_column
        } else {
            !self.same_row || !self.same_column
        };
        if self.goal_shop >= 0
            && is_shop(i32::from(self.feature))
            && self.shop != self.goal_shop
            && avoid_shop
        {
            return true;
        }

        if self.trap && !self.glyph && !self.twitchy {
            if read(BI_CURHP) < 60 {
                return true;
            }
            for skill in [BI_DISP, BI_DISM] {
                if (read(skill) < 30 && read(BI_CLEVEL) < 20)
                    || (read(skill) < 45 && read(BI_CLEVEL) < 10)
                {
                    return true;
                }
            }
        }

        false
    }
}

pub(crate) fn record_coverage() {
    decide(Entry::FlowSpreadBlocked, || ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_MAGMA, FEAT_RUBBLE};

    fn floor() -> SpreadCell {
        SpreadCell {
            feature: FEAT_FLOOR as u8,
            occupied: false,
            trap: false,
            glyph: false,
            shop: 2,
            goal_shop: -1,
            same_row: false,
            same_column: false,
            desperate: false,
            avoid_unknown: false,
            tunneling: false,
            twitchy: false,
            vanilla: false,
        }
    }

    fn no_shop(_: i32) -> bool {
        panic!("shop queried before its gate");
    }

    #[test]
    fn terrain_and_monster_checks_precede_shop_queries() {
        let no_trait = |_| panic!("unexpected trait query");
        for (feature, tunneling, avoid_unknown, twitchy, blocked) in [
            (FEAT_SECRET, false, false, false, true),
            (FEAT_RUBBLE, false, false, false, true),
            (FEAT_MAGMA, false, false, false, true),
            (FEAT_GRANITE, false, false, false, true),
            (FEAT_GRANITE, true, false, false, false),
            (FEAT_PERM, true, false, true, true),
            (FEAT_PASS_RUBBLE, false, false, false, false),
            (FEAT_NONE, false, true, false, true),
            (FEAT_NONE, false, true, true, false),
        ] {
            let cell = SpreadCell {
                feature: feature as u8,
                tunneling,
                avoid_unknown,
                twitchy,
                ..floor()
            };
            assert_eq!(cell.blocked(no_trait, no_shop), blocked);
        }

        for immune in [0, 1] {
            let cell = SpreadCell {
                feature: FEAT_LAVA as u8,
                ..floor()
            };
            assert_eq!(
                cell.blocked(
                    |key| {
                        assert_eq!(key, BI_IFIRE);
                        immune
                    },
                    no_shop
                ),
                immune == 0
            );
        }

        assert!(SpreadCell {
            occupied: true,
            desperate: true,
            goal_shop: 0,
            ..floor()
        }
        .blocked(no_trait, no_shop));
        for (afraid, food, level, twitchy, blocked) in [
            (1, 0, 10, true, true),
            (0, 2, 4, false, true),
            (0, 2, 5, false, false),
            (0, 1, 4, false, false),
            (0, 2, 4, true, false),
        ] {
            assert_eq!(
                SpreadCell {
                    occupied: true,
                    twitchy,
                    ..floor()
                }
                .blocked(
                    |key| match key {
                        BI_ISAFRAID => afraid,
                        BI_FOOD => food,
                        BI_MAXCLEVEL => level,
                        _ => panic!("unexpected trait {key}"),
                    },
                    no_shop
                ),
                blocked
            );
        }
    }

    #[test]
    fn shop_avoidance_preserves_patched_and_vanilla_coordinate_rules() {
        for vanilla in [false, true] {
            for same_row in [false, true] {
                for same_column in [false, true] {
                    let cell = SpreadCell {
                        vanilla,
                        same_row,
                        same_column,
                        goal_shop: 1,
                        ..floor()
                    };
                    assert_eq!(
                        cell.blocked(|_| panic!("unexpected trait query"), |_| true),
                        if vanilla {
                            !same_row && !same_column
                        } else {
                            !same_row || !same_column
                        }
                    );
                }
            }
        }
        let goal = SpreadCell {
            goal_shop: 2,
            ..floor()
        };
        assert!(!goal.blocked(|_| panic!("unexpected trait query"), |_| true));
    }

    #[test]
    fn trap_checks_keep_the_health_disarm_and_level_boundaries() {
        for (hp, physical, magical, level, blocked) in [
            (59, 45, 45, 20, true),
            (60, 45, 45, 20, false),
            (60, 29, 45, 19, true),
            (60, 45, 29, 19, true),
            (60, 30, 30, 19, false),
            (60, 29, 29, 20, false),
            (60, 44, 45, 9, true),
            (60, 45, 44, 9, true),
            (60, 44, 44, 10, false),
            (60, 45, 45, 9, false),
        ] {
            let cell = SpreadCell {
                trap: true,
                ..floor()
            };
            assert_eq!(
                cell.blocked(
                    |key| match key {
                        BI_CURHP => hp,
                        BI_DISP => physical,
                        BI_DISM => magical,
                        BI_CLEVEL => level,
                        _ => panic!("unexpected trait {key}"),
                    },
                    no_shop
                ),
                blocked
            );
        }
        for (glyph, twitchy) in [(true, false), (false, true)] {
            let cell = SpreadCell {
                trap: true,
                glyph,
                twitchy,
                ..floor()
            };
            assert!(!cell.blocked(|_| panic!("trap queried despite exemption"), no_shop));
        }
    }
}
