//! Port of `borg-danger.c`: determine how dangerous a square is.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!
//! Integer semantics: all of the danger arithmetic is C `int` (i32), with
//! C's truncating division; `ac` is an `int16_t`. The monster comes from
//! `borg_kills` (`st.kills`, borg-flow-kill.c), copied once per monster,
//! and its race from the engine's `r_info`.

use crate::headers::z_type_h::loc;
use crate::borg_projection::borg_projectable_as;
use crate::borg_magic::borg_spell_legal_as;
use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_feature_protected};
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_magic::borg_spell_stat;
use crate::borg_projection::{borg_distance, borg_projectable_pure};
// the MONBLOW_* blow effects (borg-danger.h)
use crate::borg_headers::borg_danger_h::*;
use crate::borg_flow_kill::BorgKill;
use crate::borg_headers::borg_magic_h::{REMEMBRANCE, RESTORATION, REVITALIZE, UNHOLY_REPRIEVE};
use crate::borg_headers::borg_trait_h::{
    BI_AFUEL, BI_ARMOR, BI_CCON, BI_CDEPTH, BI_CDEX, BI_CINT, BI_CLASS, BI_CLEVEL, BI_CSTR,
    BI_CURHP, BI_CURSP, BI_CWIS, BI_DAM_RED, BI_DEX_INDEX, BI_FOOD, BI_FRACT, BI_GOLD, BI_HLIFE,
    BI_IACID, BI_ICOLD, BI_IELEC, BI_IFIRE, BI_IPOIS, BI_ISHEAVYSTUN, BI_ISSTUN, BI_MAXDEPTH,
    BI_MAXHP, BI_MAXSP, BI_PSTUN, BI_RACID, BI_RBLIND, BI_RCOLD, BI_RCONF, BI_RDARK, BI_RDIS,
    BI_RELEC, BI_RFEAR, BI_RFIRE, BI_RKAOS, BI_RLITE, BI_RNTHR, BI_RNXUS, BI_RPOIS, BI_RSHRD,
    BI_RSND, BI_SAV, BI_SCON, BI_SDEX, BI_SINT, BI_SPEED, BI_SSTR, BI_SWIS, BI_VACID, BI_VCOLD,
    BI_VELEC, BI_VFIRE,
};
use crate::headers::list_mon_race_flags_h::{
    RF_EVIL, RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_BLOW, RF_NEVER_MOVE, RF_NO_SLEEP, RF_PASS_WALL,
    RF_UNIQUE,
};
// the RSF_* monster spells (list-mon-spells.h)
use crate::headers::list_mon_spells_h::*;
use crate::headers::list_object_flags_h::OF_NO_FUEL;
use crate::headers::list_stats_h::{STAT_INT, STAT_WIS};
use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE,
};
use crate::borg::Borg;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_trait_swap::TraitSwapState;
use crate::borg_fight_attack::TpOther;
use crate::borg_trait::TraitState;
use crate::state::BorgState;

/// `CLASS_MAGE`
const CLASS_MAGE: i32 = 1;

/// Rows of `borg_fear_region` (`AUTO_MAX_Y / 11 + 1`).
pub const FEAR_REGION_HGT: usize = (AUTO_MAX_Y / 11 + 1) as usize;
/// Columns of `borg_fear_region` (`AUTO_MAX_X / 11 + 1`).
pub const FEAR_REGION_WID: usize = (AUTO_MAX_X / 11 + 1) as usize;
/// Rows of `borg_fear_monsters` (`AUTO_MAX_Y + 1`).
pub const FEAR_MONSTERS_HGT: usize = (AUTO_MAX_Y + 1) as usize;
/// Columns of `borg_fear_monsters` (`AUTO_MAX_X + 1`).
pub const FEAR_MONSTERS_WID: usize = (AUTO_MAX_X + 1) as usize;

/// borg-danger.c globals.
pub struct DangerState {
    /// `borg_fear_region`: extra fear per "region" (11x11 grids)
    pub fear_region: [[u16; FEAR_REGION_WID]; FEAR_REGION_HGT],
    /// `borg_fear_monsters`: extra fear per grid induced from extra
    /// monsters
    pub fear_monsters: [[u16; FEAR_MONSTERS_WID]; FEAR_MONSTERS_HGT],
    /// `borg_danger_wipe`: recalculate danger
    pub wipe: bool,
}

impl Default for DangerState {
    fn default() -> Self {
        DangerState {
            fear_region: [[0; FEAR_REGION_WID]; FEAR_REGION_HGT],
            fear_monsters: [[0; FEAR_MONSTERS_WID]; FEAR_MONSTERS_HGT],
            wipe: false,
        }
    }
}

/// The borg-trait.c globals the danger code reads (they do
/// not change during a danger calculation).
#[derive(Clone, Copy)]
struct SpellFlags {
    /// `borg_attacking`
    attacking: bool,
    /// `borg_on_glyph`
    on_glyph: bool,
    /// `borg_create_door`
    create_door: bool,
    /// `borg_sleep_spell`
    sleep_spell: bool,
    /// `borg_sleep_spell_ii`
    sleep_spell_ii: bool,
    /// `borg_crush_spell`
    crush_spell: bool,
    /// `borg_slow_spell`
    slow_spell: bool,
    /// `borg_confuse_spell`
    confuse_spell: bool,
    /// `borg_fear_mon_spell`
    fear_mon_spell: bool,
}

impl SpellFlags {
    fn read(me: &Me) -> Self {
        SpellFlags {
            attacking: me.traits.attacking,
            on_glyph: me.traits.on_glyph,
            create_door: me.traits.create_door,
            sleep_spell: me.traits.sleep_spell,
            sleep_spell_ii: me.traits.sleep_spell_ii,
            crush_spell: me.traits.crush_spell,
            slow_spell: me.traits.slow_spell,
            confuse_spell: me.traits.confuse_spell,
            fear_mon_spell: me.traits.fear_mon_spell,
        }
    }
}

/// The records the danger computation reads about the Borg itself (Track O,
/// O3): its player record and its trait flags. `Me::of(st)` reads the live
/// ones; a fight score passes a copy with a resistance, a protection or a
/// spell flag assumed, where the donor set the flag on the live state,
/// computed the danger and restored it.
#[derive(Clone, Copy)]
pub(crate) struct Me<'a> {
    pub borg: &'a Borg,
    pub traits: &'a TraitState,
    /// The monsters a Teleport Other being scored would remove: the danger
    /// leaves them out. Empty outside such a score (the donor's live list
    /// was always empty there).
    pub tp_other: &'a TpOther,
    /// The equipment and pack (`borg_items`).
    pub items: &'a [borg_item],
    /// The swap weapon and armour and their traits.
    pub trait_swap: &'a TraitSwapState,
    /// The home counts (`borg_notice_home`).
    pub home: &'a crate::borg_home_notice::HomeState,
}

impl<'a> Me<'a> {
    pub(crate) fn of(st: &'a BorgState) -> Self {
        Me {
            borg: &st.borg,
            traits: &st.traits,
            tp_other: &NO_TP_OTHER,
            items: &st.items.items,
            trait_swap: &st.trait_swap,
            home: &st.home,
        }
    }

    /// A view of separate records (a loadout being examined).
    pub(crate) fn new(
        borg: &'a Borg,
        traits: &'a TraitState,
        items: &'a [borg_item],
        trait_swap: &'a TraitSwapState,
        home: &'a crate::borg_home_notice::HomeState,
    ) -> Self {
        Me { borg, traits, tp_other: &NO_TP_OTHER, items, trait_swap, home }
    }

    /// The same records with other trait flags (a score's assumption).
    pub(crate) fn with_traits(&self, traits: &'a TraitState) -> Self {
        Me { traits, ..*self }
    }

    /// The same records with another player record (a score's assumption).
    pub(crate) fn with_borg(&self, borg: &'a Borg) -> Self {
        Me { borg, ..*self }
    }

    /// The same records with a Teleport Other list (a score's list).
    pub(crate) fn with_tp_other(&self, tp_other: &'a TpOther) -> Self {
        Me { tp_other, ..*self }
    }
}

static NO_TP_OTHER: TpOther = TpOther::empty();

/// The Borg's means (Track O2, #432): the records that say what it is,
/// what it carries and what it can cast or activate, read together by the
/// spell, item and slot checks. The map, the monsters, the command log and
/// the notes are not here: a function that takes `Means` decides from the
/// Borg's own means alone. The fields are named as `BorgState` names them.
#[derive(Clone, Copy)]
pub(crate) struct Means<'a> {
    pub borg: &'a Borg,
    pub traits: &'a TraitState,
    pub items: &'a crate::borg_item::ItemState,
    pub trait_swap: &'a TraitSwapState,
    pub home: &'a crate::borg_home_notice::HomeState,
    pub game: &'a crate::game_view::LiveGame,
    pub magic: &'a crate::borg_magic::MagicState,
    pub item_val: &'a crate::borg_item_val::ItemValState,
    pub act: &'a crate::borg_item_activation::ActivationIds,
}

impl<'a> Means<'a> {
    pub(crate) fn of(st: &'a BorgState) -> Self {
        Means {
            borg: &st.borg,
            traits: &st.traits,
            items: &st.items,
            trait_swap: &st.trait_swap,
            home: &st.home,
            game: &st.game,
            magic: &st.magic,
            item_val: &st.item_val,
            act: &st.act,
        }
    }

    /// The `Me` view of the same records ([`Me::of`]).
    pub(crate) fn me(&self) -> Me<'a> {
        Me::new(self.borg, self.traits, &self.items.items, self.trait_swap, self.home)
    }
}

/// No home counts: the view the home notice reads while it writes them.
pub(crate) static NO_HOME: std::sync::LazyLock<crate::borg_home_notice::HomeState> =
    std::sync::LazyLock::new(Default::default);

/// `borg_danger_one_kill` with the live records (see [`borg_danger_one_kill_as`]).
#[allow(clippy::too_many_arguments)]
pub fn borg_danger_one_kill(
    st: &BorgState,
    at: loc,
    c: i32,
    i: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    borg_danger_one_kill_as(st, &Me::of(st), loc { y: y, x: x }, c, i, average, full_damage)
}

/// `borg_danger` with the live records (see [`borg_danger_as`]).
pub fn borg_danger(
    st: &BorgState,
    at: loc,
    c: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    borg_danger_as(st, &Me::of(st), loc { y: y, x: x }, c, average, full_damage)
}

/// `rf_has(r_info[kill->r_idx].flags, flag)`
fn rf(kill: &BorgKill, flag: u32) -> bool {
    crate::knowledge::race_flag_has(kill.r_idx, flag)
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`)
fn inven_light() -> usize {
    usize::from(crate::knowledge::z_info().pack_size) + 5
}

/// Does protection from evil work against this monster?
fn pfe_applies(me: &Me, kill: &BorgKill) -> bool {
    let r_ptr = crate::knowledge::race(kill.r_idx);
    me.borg.temp.prot_from_evil && rf(kill, RF_EVIL) && me.borg.tr(BI_CLEVEL) >= r_ptr.level
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fear_map_sizes_match_c() {
        // C: [(AUTO_MAX_Y / 11) + 1][(AUTO_MAX_X / 11) + 1] and
        // [AUTO_MAX_Y + 1][AUTO_MAX_X + 1] with a 198x66 dungeon
        assert_eq!((FEAR_REGION_HGT, FEAR_REGION_WID), (7, 19));
        assert_eq!((FEAR_MONSTERS_HGT, FEAR_MONSTERS_WID), (67, 199));
    }

    #[test]
    fn wall_tests_match_v11() {
        assert!(wall_like(FEAT_GRANITE));
        assert!(wall_like(FEAT_RUBBLE));
        assert!(wall_like(FEAT_MAGMA_K));
        assert!(wall_like(FEAT_QUARTZ_K));
        // lava (23), permanent wall and closed doors are not wall/seam grids
        assert!(!wall_like(23));
        assert!(!wall_like(FEAT_CLOSED));
    }
}

/// Danger on recorded game facts, without the engine (Track O, O9): a
/// level 10 Warrior (speed 110, 100 hit points, no resistances, no spells)
/// in the test room, and monsters of monster.txt beside or near it. Each
/// expected value is worked from the formulas above, with the game's
/// `extract_energy` (10 at speed 110, 20 at 120).
#[cfg(test)]
mod engine_free_tests {
    use super::borg_danger;
    use crate::test_state::{add_monster, warrior_in_a_room};
    use crate::test_tables::{BULLROARER_THE_HOBBIT, CAVE_SPIDER, FLOATING_EYE, GRIP};

    /// The danger at the Borg's grid for `c` turns, full damage.
    /// The danger at the Borg's grid for `c` turns.
    macro_rules! danger {
        ($st:expr, $c:expr) => {
            borg_danger(&$st, $st.borg.c, $c, true, true)
        };
    }

    fn noticed_warrior() -> crate::state::BorgState {
        let mut st = warrior_in_a_room();
        crate::borg_trait::borg_notice(&mut st, true);
        st
    }

    #[test]
    fn an_empty_room_has_no_danger() {
        let st = noticed_warrior();
        assert_eq!(danger!(st, 1), 0);
    }

    #[test]
    fn grip_beside_the_borg() {
        // One BITE:HURT:1d4 blow: 4. Grip is fast (120): the Borg's 10
        // game turns a move give it 20 energy a turn, q = 20 a Borg turn,
        // and next to the Borg the blows scale by q / 10.
        let mut st = noticed_warrior();
        add_monster(&mut st, crate::borg_types::RaceIdx(GRIP), 51, 30, 25, true);
        assert_eq!(danger!(st, 1), 4 * 20 / 10);
        assert_eq!(danger!(st, 2), 4 * 40 / 10);
    }

    #[test]
    fn a_monster_beyond_twenty_grids_has_no_danger() {
        let mut st = noticed_warrior();
        add_monster(&mut st, crate::borg_types::RaceIdx(GRIP), 80, 30, 25, true);
        assert_eq!(danger!(st, 1), 0);
    }

    #[test]
    fn a_floating_eye_is_dangerous_only_beside_the_borg() {
        // GAZE:PARALYZE has no dice: 0, and 200 of fear without free
        // action. The eye is slow to act (110: q = 10, no scaling) and
        // never moves, so two grids away its blows do not count.
        let mut st = noticed_warrior();
        let near = add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 51, 30, 11, true);
        assert_eq!(danger!(st, 1), 200);
        st.kills.kills[near].pos.x = 52;
        assert_eq!(danger!(st, 1), 0);
    }

    #[test]
    fn a_sleeping_cave_spider_with_friends() {
        // BITE:HURT:1d4: 4; friends against a level 10 Borg add 18/10:
        // 4 + 7 = 11; asleep (sleepiness 80) adds 85%: 11 + 9 = 20; fast
        // (120), next to the Borg: 20 * 20 / 10 = 40.
        let mut st = noticed_warrior();
        add_monster(&mut st, crate::borg_types::RaceIdx(CAVE_SPIDER), 49, 29, 7, false);
        assert_eq!(danger!(st, 1), 40);
    }

    #[test]
    fn bullroarer_beside_the_borg() {
        // Two HIT:HURT:1d8 blows: 16; his escort (friends) adds 18/10:
        // 16 + 28 = 44; fast (120), next to the Borg: 44 * 20 / 10 = 88.
        let mut st = noticed_warrior();
        add_monster(&mut st, crate::borg_types::RaceIdx(BULLROARER_THE_HOBBIT), 50, 31, 60, true);
        assert_eq!(danger!(st, 1), 88);
    }
}

// The parts of this module (Track O2, O14).
mod borg_danger_physical;
#[allow(unused_imports)]
pub use borg_danger_physical::*;
mod borg_danger_spell;
#[allow(unused_imports)]
pub use borg_danger_spell::*;
mod borg_danger_kill;
#[allow(unused_imports)]
pub use borg_danger_kill::*;
