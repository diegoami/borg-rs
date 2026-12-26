//! Port of `borg-think-dungeon.c`: decide on an action while in the
//! dungeon.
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
//! `borg_think_dungeon` is the ordered list of things the Borg tries each
//! turn in the dungeon; the order of every step and every early return is
//! C's. The level feelings (`borg_feeling_danger`, `borg_feeling_stuff`)
//! live in `ThinkDungeonState`. C bugs kept are listed in
//! `docs/c-bugs.md` (section 49).

use crate::borg_decision::{Change, Decision};
use crate::borg_goal::GoalChange;
use crate::borg::BorgTime;
use crate::borg_caution::borg_caution;
use crate::borg_danger::borg_danger;
use crate::borg_escape::{borg_allow_teleport, borg_dimension_door, borg_recall, borg_shadow_shift};
use crate::borg_fight_defend::borg_defend;
use crate::borg_fight_perm::borg_perma_spell;
use crate::borg_flow::borg_flow_old;
use crate::borg_flow_dark::{borg_flow_dark, DarkFlowCommit};
use crate::borg_flow_glyph::borg_flow_glyph;
use crate::borg_flow_kill::{
    borg_delete_kill, borg_flow_kill, borg_flow_kill_aim, borg_flow_kill_corridor,
    borg_flow_kill_direct, borg_near_monster_type, flow_kill_at_check_end,
};
use crate::borg_flow_misc::{
    borg_flow_recover, borg_flow_shop_entry, borg_flow_spastic, borg_flow_vault,
    borg_flow_vein, borg_twitchy, flow_spastic_at_check_end, flow_vein_at_check_end,
};
use crate::borg_flow_stairs::{borg_flow_stair_both, borg_flow_stair_less, borg_flow_stair_more, StairFlowCommit};
use crate::borg_flow_take::{borg_delete_take, borg_flow_take, flow_take_at_check_end};
use crate::borg_execute::{borg_execute, Command};
use crate::borg_think::{Check, Run};
use crate::borg_io::borg_note;
use crate::borg_item_enchant::borg_enchanting;
use crate::borg_item_use::{
    borg_activate_item, borg_read_scroll, borg_recharging, borg_use_staff, borg_use_things,
};
use crate::borg_item_wear::{
    borg_swap_rings, borg_test_stuff, borg_wear_recharge, borg_wear_rings, borg_wear_stuff,
};
use crate::borg_junk::{
    borg_destroy_floor, borg_drop_hole, borg_drop_junk, borg_drop_slow, borg_dump_quiver,
    borg_remove_stuff,
};
use crate::borg_light::{borg_check_light, borg_light_beam, borg_maintain_light, BorgNeed};
use crate::borg_magic::borg_spell;
use crate::borg_magic_play::borg_play_magic;
use crate::borg_prepared::borg_must_return_to_town;
use crate::borg_recover::borg_recover;
use crate::borg_store_sell::borg_count_sell;
use crate::borg_trip;
use crate::borg_think_dungeon_util::{
    borg_excavate_vault, borg_leave_level, borg_money_scum, borg_think_dungeon_light,
    borg_think_stair_scum,
};
use crate::borg_think_store::borg_choose_shop;
use crate::borg_trait::borg_notice;

use crate::borg_headers::borg_h::{
    BORG_DELAY_FACTOR, BORG_MONEY_SCUM_AMOUNT, BORG_PLAYS_RISKY,
};
use crate::borg_headers::borg_magic_h::{PHASE_DOOR, PORTAL, TELEPORT_SELF};
use crate::borg_headers::borg_trait_h::{
    BI_AGLYPH, BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_GOLD, BI_ISBLIND,
    BI_ISCONFUSED, BI_ISCUT, BI_ISPOISONED, BI_KING, BI_LIGHT, BI_MAXCLEVEL, BI_MAXHP, BI_MAXSP, BI_QUIVER_SLOTS, BI_RECALL,
};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_player_flags_h::PF_COMBAT_REGEN;
use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
use crate::headers::list_tvals_h::TV_DIGGING;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// borg-think-dungeon.c globals: the current level "feeling".
#[derive(Default)]
pub struct ThinkDungeonState {
    /// `borg_feeling_danger`
    pub feeling_danger: i32,
    /// `borg_feeling_stuff`
    pub feeling_stuff: i32,
}

/// `GOAL_KILL` (borg-flow.h)
const GOAL_KILL: i32 = 1;
/// `GOAL_TAKE` (borg-flow.h)
const GOAL_TAKE: i32 = 2;
/// `GOAL_MISC` (borg-flow.h)
const GOAL_MISC: i32 = 3;
/// `GOAL_DARK` (borg-flow.h)
const GOAL_DARK: i32 = 4;
/// `GOAL_XTRA` (borg-flow.h)
const GOAL_XTRA: i32 = 5;
/// `GOAL_BORE` (borg-flow.h)
const GOAL_BORE: i32 = 6;
/// `GOAL_FLEE` (borg-flow.h)
const GOAL_FLEE: i32 = 7;
/// `GOAL_VAULT` (borg-flow.h)
const GOAL_VAULT: i32 = 8;
/// `GOAL_RECOVER` (borg-flow.h)
const GOAL_RECOVER: i32 = 9;
/// `GOAL_DIGGING` (borg-flow.h)
const GOAL_DIGGING: i32 = 10;

/// `BORG_TIME_MAX` (borg.h: `INT32_MAX`)
const BORG_TIME_MAX: BorgTime = i32::MAX;

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `INVEN_WIELD` (`z_info->pack_size`).
fn inven_wield() -> usize {
    usize::from(crate::knowledge::z_info().pack_size)
}

/// `borg_items[PACK_SLOTS - back].iqty` (`PACK_SLOTS` is
/// `z_info->pack_size - borg.trait[BI_QUIVER_SLOTS]`). A negative index
/// panics (C reads before `borg_items`).
fn pack_slot_iqty(borg: &crate::borg::Borg, items: &crate::borg_item::ItemState, back: i32) -> u8 {
    let i = i32::from(crate::knowledge::z_info().pack_size) - borg.tr(BI_QUIVER_SLOTS) - back;
    items.items[usize::try_from(i).expect("PACK_SLOTS index")].iqty
}

/// `borg_grids[y][x].feat` as a terrain index.
fn feat_at(cave: &crate::borg_cave::CaveState, at: loc) -> u32 {
    let (x, y) = (at.x, at.y);
    u32::from(cave.grid(loc { x: x, y: y }).feat)
}

/// `OPT(player, birth_force_descend)`
fn force_descend(game: &crate::game_view::LiveGame) -> bool {
    game.opt(OPT_birth_force_descend)
}

/// `(char *)NULL == borg_prepared(depth)`. Goes through
/// `borg_prepared::borg_prepared_buf`, so a formatted reason is written into
/// `borg_prepared_buffer` as in C.
fn prepared_null(st: &mut BorgState, depth: i32) -> bool {
    crate::borg_prepared::borg_prepared_buf(st, depth).is_none()
}

/// The distance to the nearest up staircase, starting from the best
/// distance `b_j` found so far (-1 = none). (The lunal and munchkin
/// thinkers also scanned the down list and skipped stairs they could not
/// project to; they were removed, borg-rs#60.)
fn nearest_up_stair(borg: &crate::borg::Borg, stairs: &crate::borg_flow_stairs::StairsState, mut b_j: i32) -> i32 {
    let t = &stairs.less;
    for i in 0..usize::try_from(t.num).unwrap_or(0) {
        /* How far is the nearest stairs */
        let j = crate::knowledge::distance(borg.c, loc { x: t.x[i], y: t.y[i] });

        /* skip the far ones */
        if b_j <= j && b_j != -1 {
            continue;
        }

        /* track it */
        b_j = j;
    }
    b_j
}

/// `borg_check_light()` when the last door detection is unset or at least
/// 500 turns old ("Search for secret door via spell before spastic").
fn check_light_for_doors(st: &BorgState) -> bool {
    (st.borg.time.detect_doors == 0 || borg_timer(&st.borg, st.borg.time.detect_doors) >= 500)
        && borg_check_light(st)
}

/// Perform an action in the dungeon
///
/// Return true if a "meaningful" action was performed
/// Otherwise, return false so we will be called again
///
/// Strategy:
///   Make sure we are happy with our "status" (see above)
///   Attack and kill visible monsters, if near enough
///   Open doors, disarm traps, tunnel through rubble
///   Pick up (or tunnel to) gold and useful objects
///   Explore "interesting" grids, to expand the map
///   Explore the dungeon and revisit old grids
///
/// Fleeing:
///   Use word of recall when level is "scary"
///   Flee to stairs when there is a chance of death
///   Avoid "stair bouncing" if at all possible
///
/// Note that the various "flow" actions allow the Borg to flow
/// "through" closed doors, which will be opened when he attempts
/// to pass through them, so we do not have to pursue terrain until
/// all monsters and objects have been dealt with.
///
/// XXX XXX XXX The poor Borg often kills a nasty monster, and
/// then takes a nap to recover from damage, but gets yanked
/// back to town before he can collect his reward.
pub fn borg_think_dungeon(st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {
    for check in DUNGEON_CHECKS {
        if check.run.call(st, rng, screen) {
            return true;
        }
    }
    /* Oops */
    false
}

/// The dungeon think's checks, in the donor's order (`borg_think_dungeon`). Each one is the donor's statement or statements at that place, with their guards, state writes and early returns.
pub(crate) const DUNGEON_CHECKS: &[Check] = &[
    Check { name: "clock_wrap_escape", run: Run::Decides(dungeon_clock_wrap_escape) },
    Check { name: "clock_reset", run: Run::Plain(dungeon_clock_reset) },
    Check { name: "clear_trying_unknown", run: Run::Decides(dungeon_clear_trying_unknown) },
    Check { name: "destroy_floor", run: Run::Reads(dungeon_destroy_floor) },
    Check { name: "viewing_delay", run: Run::ReadsShows(dungeon_viewing_delay) },
    Check { name: "redraw", run: Run::Shows(dungeon_redraw) },
    Check { name: "boredom", run: Run::Decides(dungeon_boredom) },
    Check { name: "near_monster_type", run: Run::Plain(dungeon_near_monster_type) },
    Check { name: "stair_scum", run: Run::Draws(dungeon_stair_scum) },
    Check { name: "bounciness", run: Run::Plain(dungeon_bounciness) },
    Check { name: "breeders", run: Run::Plain(dungeon_breeders) },
    Check { name: "reset_avoidance", run: Run::Plain(dungeon_reset_avoidance) },
    Check { name: "leash", run: Run::Decides(dungeon_leash) },
    Check { name: "notice", run: Run::Plain(dungeon_notice) },
    Check { name: "correct_depth", run: Run::Plain(dungeon_correct_depth) },
    Check { name: "light", run: Run::Draws(dungeon_light) },
    Check { name: "no_retreat_countdown", run: Run::Decides(dungeon_no_retreat_countdown) },
    Check { name: "twitch_flee", run: Run::Decides(dungeon_twitch_flee) },
    Check { name: "continue_digging", run: Run::ReadsDraws(dungeon_continue_digging) },
    Check { name: "caution", run: Run::Draws(dungeon_caution) },
    Check { name: "bad_shape", run: Run::Draws(dungeon_bad_shape) },
    Check { name: "must_return_to_town", run: Run::Draws(dungeon_must_return_to_town) },
    Check { name: "learn_spells", run: Run::Reads(dungeon_learn_spells) },
    Check { name: "wear_with_digger", run: Run::Draws(dungeon_wear_with_digger) },
    Check { name: "wear_empty_handed", run: Run::Draws(dungeon_wear_empty_handed) },
    Check { name: "kill_corridor", run: Run::Draws(dungeon_kill_corridor) },
    Check { name: "attack", run: Run::Draws(dungeon_attack) },
    Check { name: "wear_stuff", run: Run::Draws(dungeon_wear_stuff) },
    Check { name: "swap_rings", run: Run::Plain(dungeon_swap_rings) },
    Check { name: "wear_rings", run: Run::Plain(dungeon_wear_rings) },
    Check { name: "continue_take_first", run: Run::ReadsDraws(dungeon_continue_take_first) },
    Check { name: "take_close_5", run: Run::ReadsDraws(dungeon_take_close_5) },
    Check { name: "repair_rings", run: Run::Plain(dungeon_repair_rings) },
    Check { name: "remove_stuff", run: Run::Plain(dungeon_remove_stuff) },
    Check { name: "dump_quiver", run: Run::Reads(dungeon_dump_quiver) },
    Check { name: "check_light", run: Run::Reads(dungeon_check_light) },
    Check { name: "continue_recover", run: Run::ReadsDraws(dungeon_continue_recover) },
    Check { name: "recover", run: Run::Draws(dungeon_recover) },
    Check { name: "flow_recover", run: Run::ReadsDraws(dungeon_flow_recover) },
    Check { name: "perma_spell", run: Run::Reads(dungeon_perma_spell) },
    Check { name: "stair_hug", run: Run::Draws(dungeon_stair_hug) },
    Check { name: "broke_in_town", run: Run::Draws(dungeon_broke_in_town) },
    Check { name: "return_to_stair", run: Run::Draws(dungeon_return_to_stair) },
    Check { name: "flee_level", run: Run::Draws(dungeon_flee_level) },
    Check { name: "morgoth_glyph", run: Run::Draws(dungeon_morgoth_glyph) },
    Check { name: "continue_take_near", run: Run::ReadsDraws(dungeon_continue_take_near) },
    Check { name: "take_near_5", run: Run::ReadsDraws(dungeon_take_near_5) },
    Check { name: "vein_near_5", run: Run::ReadsDraws(dungeon_vein_near_5) },
    Check { name: "continue_kill_near", run: Run::ReadsDraws(dungeon_continue_kill_near) },
    Check { name: "kill_near_20", run: Run::ReadsDraws(dungeon_kill_near_20) },
    Check { name: "continue_take_mid", run: Run::ReadsDraws(dungeon_continue_take_mid) },
    Check { name: "take_mid_10", run: Run::ReadsDraws(dungeon_take_mid_10) },
    Check { name: "vein_mid_10", run: Run::ReadsDraws(dungeon_vein_mid_10) },
    Check { name: "continue_kill", run: Run::ReadsDraws(dungeon_continue_kill) },
    Check { name: "continue_vault_first", run: Run::ReadsDraws(dungeon_continue_vault_first) },
    Check { name: "kill_aim", run: Run::Draws(dungeon_kill_aim) },
    Check { name: "use_things", run: Run::Reads(dungeon_use_things) },
    Check { name: "test_stuff", run: Run::Reads(dungeon_test_stuff) },
    Check { name: "enchant", run: Run::Reads(dungeon_enchant) },
    Check { name: "recharge", run: Run::Reads(dungeon_recharge) },
    Check { name: "drop_junk", run: Run::Plain(dungeon_drop_junk) },
    Check { name: "drop_hole", run: Run::Plain(dungeon_drop_hole) },
    Check { name: "drop_slow", run: Run::Plain(dungeon_drop_slow) },
    Check { name: "continue_take_far", run: Run::ReadsDraws(dungeon_continue_take_far) },
    Check { name: "take_far_250", run: Run::ReadsDraws(dungeon_take_far_250) },
    Check { name: "vein_far_250", run: Run::ReadsDraws(dungeon_vein_far_250) },
    Check { name: "leave_level_goal", run: Run::Draws(dungeon_leave_level_goal) },
    Check { name: "power_dive", run: Run::Draws(dungeon_power_dive) },
    Check { name: "continue_misc", run: Run::ReadsDraws(dungeon_continue_misc) },
    Check { name: "continue_dark", run: Run::ReadsDraws(dungeon_continue_dark) },
    Check { name: "continue_xtra", run: Run::ReadsDraws(dungeon_continue_xtra) },
    Check { name: "continue_bore", run: Run::ReadsDraws(dungeon_continue_bore) },
    Check { name: "continue_vault", run: Run::ReadsDraws(dungeon_continue_vault) },
    Check { name: "vault", run: Run::Draws(dungeon_vault) },
    Check { name: "kill_old", run: Run::ReadsDraws(dungeon_kill_old) },
    Check { name: "take_old", run: Run::ReadsDraws(dungeon_take_old) },
    Check { name: "vein_old", run: Run::ReadsDraws(dungeon_vein_old) },
    Check { name: "dark_close", run: Run::Draws(dungeon_dark_close) },
    Check { name: "leave_level_unless_scumming", run: Run::Draws(dungeon_leave_level_unless_scumming) },
    Check { name: "dark_far", run: Run::Draws(dungeon_dark_far) },
    Check { name: "visit_shops", run: Run::Draws(dungeon_visit_shops) },
    Check { name: "play_magic", run: Run::Reads(dungeon_play_magic) },
    Check { name: "door_light_first", run: Run::Plain(dungeon_door_light_first) },
    Check { name: "spastic_close", run: Run::ReadsDraws(dungeon_spastic_close) },
    Check { name: "kill_direct_first", run: Run::ReadsDraws(dungeon_kill_direct_first) },
    Check { name: "wear_recharge", run: Run::Reads(dungeon_wear_recharge) },
    Check { name: "leave_level_or_scum", run: Run::Draws(dungeon_leave_level_or_scum) },
    Check { name: "door_light", run: Run::Plain(dungeon_door_light) },
    Check { name: "spastic", run: Run::ReadsDraws(dungeon_spastic) },
    Check { name: "kill_direct", run: Run::ReadsDraws(dungeon_kill_direct) },
    Check { name: "wait_for_recall", run: Run::Reads(dungeon_wait_for_recall) },
    Check { name: "reset_stale_level", run: Run::Decides(dungeon_reset_stale_level) },
    Check { name: "no_retreat_5", run: Run::Decides(dungeon_no_retreat_5) },
    Check { name: "boost_bravery_1", run: Run::Draws(dungeon_boost_bravery_1) },
    Check { name: "count_twitch_phase", run: Run::Decides(dungeon_count_twitch_phase) },
    Check { name: "twitch_phase", run: Run::Plain(dungeon_twitch_phase) },
    Check { name: "no_retreat_10", run: Run::Decides(dungeon_no_retreat_10) },
    Check { name: "boost_bravery_2", run: Run::Draws(dungeon_boost_bravery_2) },
    Check { name: "boost_bravery_3", run: Run::Draws(dungeon_boost_bravery_3) },
    Check { name: "count_twitch_teleport", run: Run::Decides(dungeon_count_twitch_teleport) },
    Check { name: "twitch_teleport", run: Run::Plain(dungeon_twitch_teleport) },
    Check { name: "twitch_recall", run: Run::Reads(dungeon_twitch_recall) },
    Check { name: "jumpstart", run: Run::Plain(dungeon_jumpstart) },
    Check { name: "dig_to_center", run: Run::ReadsDraws(dungeon_dig_to_center) },
    Check { name: "twitchy", run: Run::ReadsDraws(dungeon_twitchy) },
];

#[cfg(test)]
mod engine_free_tests {
    //! The dungeon think runs without the engine (Track O, O7): no engine
    //! is linked into the tests (`engine_free.rs`), so a call into it would
    //! abort the test. The draws come from the game's simple generator
    //! (`rng::QuickRng`), the screen requests are recorded.
    use crate::borg_execute::Command;
    use crate::screen::testing::Recorded;

    fn think(seed: u32) -> (bool, Vec<crate::borg_execute::Command>, Recorded, u32) {
        let mut st = crate::test_state::warrior_in_a_room();
        let mut rng = crate::rng::QuickRng { value: seed };
        let mut screen = Recorded::default();
        let acted = super::borg_think_dungeon(&mut st, &mut rng, &mut screen);
        (acted, st.cmds.recorded(), screen, rng.value)
    }

    #[test]
    fn a_warrior_in_an_empty_room_takes_a_step() {
        let (acted, cmds, screen, _) = think(1);
        assert!(acted);
        // With nothing to fight, take or flee, and no door, the think
        // searches the walls for one (the spastic check): one step east.
        // (In the build of upstream's own Borg, `vanilla-angband`, the
        // search finds no grid and the Borg twitches: south-west.)
        let step = if cfg!(feature = "vanilla-angband") { 1 } else { 6 };
        assert_eq!(cmds, vec![crate::borg_execute::Command::Move(crate::borg_types::Dir(step))]);
        // It paused once for viewing (the delay factors are 0) and did not
        // redraw.
        assert_eq!(screen, Recorded { delays: vec![0], redraws: 0 });
    }

    #[test]
    fn the_think_is_a_function_of_the_state_and_the_seed() {
        assert_eq!(think(12345), think(12345));
    }

    #[test]
    fn the_recovery_check_commits_its_flow_before_the_next_check() {
        use crate::borg_headers::borg_trait_h::{BI_CURHP, BI_FOOD};
        use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_LESS};
        use crate::headers::z_type_h::loc;

        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.trait_[BI_CURHP as usize] = 10;
        st.borg.trait_[BI_FOOD as usize] = 3;
        st.cave.grid_mut(loc { x: 56, y: 30 }).feat = FEAT_FLOOR as u8;
        st.cave.grid_mut(loc { x: 57, y: 30 }).feat = FEAT_LESS as u8;
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "flow_recover").unwrap();
        assert!(matches!(check.run, super::Run::ReadsDraws(_)));

        let mut rng = crate::rng::QuickRng { value: 7 };
        assert!(check.run.call(&mut st, &mut rng, &mut Recorded::default()));
        assert_eq!(i32::from(st.borg.goal.type_0), crate::borg_flow_misc::GOAL_RECOVER);
        assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][57]), (7, 0));
        assert!(matches!(st.cmds.recorded().as_slice(), [Command::Move(_)]));
        assert!(st.cmds.records().is_empty());
    }

    #[test]
    fn the_vein_check_commits_the_take_goal_before_forgetting_an_object() {
        use crate::borg_headers::borg_h::BORG_VERBOSE;
        use crate::borg_headers::borg_trait_h::BI_DIG;
        use crate::borg_types::{Dir, KindIdx};
        use crate::headers::list_terrain_h::FEAT_QUARTZ_K;
        use crate::headers::z_type_h::loc;

        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.trait_[BI_DIG as usize] = 100;
        st.core.cfg[BORG_VERBOSE as usize] = 1;
        let east = loc { x: 51, y: 30 };
        let vein = loc { x: 52, y: 30 };
        st.cave.grid_mut(vein).feat = FEAT_QUARTZ_K as u8;
        st.flow_misc.track_vein.num = 1;
        st.flow_misc.track_vein.x[0] = vein.x;
        st.flow_misc.track_vein.y[0] = vein.y;
        st.takes.takes[1] = crate::borg_flow_take::BorgTake {
            kidx: KindIdx(1), x: 51, y: 30, ..Default::default()
        };
        st.takes.cnt = 1;
        st.takes.nxt = 2;
        st.cave.grid_mut(east).take = 1;
        let before = st.log.pending().len();
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "vein_near_5").unwrap();
        assert!(matches!(check.run, super::Run::ReadsDraws(_)));

        let mut rng = crate::rng::QuickRng { value: 7 };
        assert!(check.run.call(&mut st, &mut rng, &mut Recorded::default()));
        assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][52]), (2, 0));
        assert_eq!(st.borg.goal.g, east);
        assert_eq!(st.borg.goal.type_0, 0);
        assert_eq!((st.takes.cnt, st.cave.grid(east).take), (0, 0));
        assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))]);
        let notes = st.log.pending();
        let notes = &notes[before..];
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert_eq!(notes[0], "# Flowing toward vein at cost 2");
        assert!(notes[1].starts_with("# Walking onto and deleting a '"), "{notes:?}");
        assert!(notes[2].starts_with("# Forgetting an object '"), "{notes:?}");
    }

    #[test]
    fn low_light_check_records_a_flow_even_when_the_first_step_fails() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_trait_h::{BI_LIGHT, BI_RECALL};
        use crate::borg_types::Dir;
        use crate::headers::z_type_h::loc;

        const BORG_GLOW: u16 = 0x02;
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "light").unwrap();
        let super::Run::Draws(decide) = check.run else {
            panic!("expected the low-light check to use the drawing runner");
        };
        let east = loc { x: 51, y: 30 };
        for (lit, blocked) in [(false, false), (true, false), (true, true)] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.borg.trait_[BI_LIGHT as usize] = 0;
            st.borg.trait_[BI_RECALL as usize] = 1;
            let light_slot = crate::borg_item::inven_wield() as usize + 5;
            st.items.items[light_slot].timeout = 1;
            st.core.w_y = 20;
            for y in 26..=34 {
                for grid in st.cave.row_mut(y) {
                    grid.info &= !BORG_GLOW;
                }
            }
            if lit {
                st.cave.grid_mut(east).info |= BORG_GLOW;
            }
            if blocked {
                st.kills.kills[1] = crate::borg_flow_kill::BorgKill::BLANK;
                st.cave.grid_mut(east).kill = 1;
            }
            let before = st.log.pending().len();
            let mut rng = crate::rng::QuickRng { value: 7 };

            assert_eq!(decide(&mut st, &mut rng), lit && !blocked);
            assert_eq!(st.flow.data_flow[30][51], 255);
            assert_eq!(st.cmds.records().iter().any(|record| matches!(record,
                Record::FlowCommit { costs, kind }
                    if *kind == super::GOAL_FLEE as i16 && costs[30][50] == 1 && costs[30][51] == 0
            )), lit);
            crate::borg_execute::apply_records(&mut st);
            assert_eq!(st.borg.goal.type_0, if lit && !blocked { super::GOAL_FLEE as i16 } else { 0 });
            if lit {
                assert_eq!(st.borg.goal.g, east);
                assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][51]), (1, 0));
                assert!(st.log.pending()[before..].iter().any(|note| note == "# Flowing toward a lighted area at cost 1"));
            } else {
                assert_eq!(st.flow.data_flow[30][51], 255);
            }
            let expected = (lit && !blocked).then_some(Command::Move(Dir(6)));
            assert_eq!(st.cmds.recorded(), expected.as_slice());
        }
    }

    #[test]
    fn the_final_exploration_attempt_matches_the_immediate_flow() {
        use crate::borg_execute::Record;
        use crate::borg_flow_dark::{borg_flow_dark, DarkFlowCommit};
        use crate::borg_goal::GoalChange;
        use crate::borg_types::Dir;
        use crate::headers::list_terrain_h::FEAT_CLOSED;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        for (name, near, label) in [("dark_close", true, "dark-3"), ("dark_far", false, "dark-5")] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            let super::Run::Draws(decide) = check.run else {
                panic!("{name} must use the drawing runner");
            };
            for blocked in [false, true] {
                let setup = || {
                    let mut st = crate::test_state::warrior_in_a_room();
                    // Skip the torch-lit scan and the vault-sensitive method 4.
                    st.light.light_n = 0;
                    st.borg.status.vault = !near;
                    let door = st.cave.grid_mut(east);
                    door.feat = FEAT_CLOSED as u8;
                    if blocked {
                        st.kills.kills[1] = crate::borg_flow_kill::BorgKill::BLANK;
                        st.cave.grid_mut(east).kill = 1;
                    }
                    st
                };
                let mut immediate = setup();
                let mut old_rng = crate::rng::QuickRng { value: 7 };
                assert_eq!(borg_flow_dark(&mut immediate, near, DarkFlowCommit::Immediate, &mut old_rng), !blocked);
                crate::borg_execute::apply_records(&mut immediate);

                let mut deferred = setup();
                let before = deferred.log.pending().len();
                let mut rng = crate::rng::QuickRng { value: 7 };
                assert_eq!(decide(&mut deferred, &mut rng), !blocked, "{name}");
                assert_eq!(deferred.flow.data_flow[30][51], 255, "{name}");
                let records = deferred.cmds.records();
                assert!(matches!(records.first(),
                    Some(Record::FlowCommit { costs, kind })
                        if *kind == super::GOAL_DARK as i16 && costs[30][50] == 1 && costs[30][51] == 0
                ), "{name}");
                let step_record = if blocked {
                    Record::Goal(GoalChange::Forget)
                } else {
                    Record::QueueDirection(Dir(6))
                };
                assert_eq!(records[1..], [Record::Goal(GoalChange::Aim(east)), step_record], "{name}");
                assert_eq!(deferred.log.pending()[before], format!("# Flowing toward {label} at cost 1"));
                crate::borg_execute::apply_records(&mut deferred);

                assert!(deferred.flow.data_flow == immediate.flow.data_flow, "{name}");
                assert_eq!(deferred.borg.goal.g, east);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.type_0, if blocked { 0 } else { super::GOAL_DARK as i16 });
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                assert_eq!(deferred.cmds.recorded().is_empty(), blocked);
                assert_eq!(deferred.log.pending(), immediate.log.pending());
                assert_eq!(rng.value, old_rng.value);
            }
        }
    }

    #[test]
    fn vault_exploration_commits_before_the_executor_runs() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_trait_h::BI_DIG;
        use crate::headers::list_terrain_h::FEAT_CLOSED;
        use crate::headers::z_type_h::loc;

        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "vault").unwrap();
        let super::Run::Draws(decide) = check.run else {
            panic!("expected the vault check to use the drawing runner");
        };
        let mut st = crate::test_state::warrior_in_a_room();
        let east = loc { x: 51, y: 30 };
        st.borg.status.vault = true;
        st.borg.trait_[BI_DIG as usize] = 0;
        st.light.light_n = 0;
        st.cave.grid_mut(east).feat = FEAT_CLOSED as u8;
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(decide(&mut st, &mut rng));
        assert_eq!(st.log.pending()[before], "# Flowing toward dark-3 at cost 1");
        assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][51]), (1, 0));
        assert_eq!(st.borg.goal.type_0, super::GOAL_DARK as i16);
        assert_eq!(st.borg.goal.g, east);
        assert!(!st.cmds.records().iter().any(|record| matches!(record, Record::FlowCommit { .. })));
    }

    #[test]
    fn the_final_up_stair_flows_match_the_immediate_flow() {
        use crate::borg_execute::Record;
        use crate::borg_flow_take::BorgTake;
        use crate::borg_goal::GoalChange;
        use crate::borg_headers::borg_h::BORG_VERBOSE;
        use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_MAXSP};
        use crate::borg_types::{Dir, KindIdx};
        use crate::headers::list_tvals_h::TV_POTION;
        use crate::headers::list_terrain_h::{FEAT_CLOSED, FEAT_LESS, FEAT_PERM};
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        let stairs = loc { x: 52, y: 30 };
        let take = BorgTake {
            kidx: KindIdx(crate::test_tables::KIND_CLW as u16),
            x: east.x as u8,
            y: east.y as u8,
            tval: TV_POTION as i32,
            value: 5,
            ..Default::default()
        };
        for (name, sneak, note) in [
            ("return_to_stair", false, "# Looking for stairs. Goal_less, Fleeing."),
            ("stair_hug", true, "# Looking for stairs. Stair hugging."),
        ] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            let super::Run::Draws(decide) = check.run else {
                panic!("{name} must use the drawing runner");
            };
            for (blocked, object, verbose) in [
                (false, false, false),
                (true, false, false),
                (false, true, true),
                (true, true, true),
                (false, true, false),
            ] {
                let setup = || {
                    let mut st = crate::test_state::warrior_in_a_room();
                    st.borg.goal.set_less(!sneak);
                    st.borg.trait_[BI_CLEVEL as usize] = 9;
                    st.borg.trait_[BI_MAXSP as usize] = 1;
                    st.stairs.less.num = 1;
                    st.stairs.less.x[0] = stairs.x;
                    st.stairs.less.y[0] = stairs.y;
                    st.cave.grid_mut(stairs).feat = FEAT_LESS as u8;
                    for y in 29..=31 {
                        for x in 49..=51 {
                            let at = loc { x, y };
                            if at != st.borg.c && at != east {
                                st.cave.grid_mut(at).feat = FEAT_PERM as u8;
                            }
                        }
                    }
                    if blocked && object {
                        // A stale monster record refuses the step before the
                        // object is considered. Door handling comes after it.
                        // Boost bravery so even sneaking can reach the grid.
                        st.borg.avoidance += 1;
                        st.cave.grid_mut(east).kill = 1;
                    } else if blocked {
                        st.cave.grid_mut(east).feat = FEAT_CLOSED as u8;
                    }
                    if object {
                        st.core.cfg[BORG_VERBOSE as usize] = i32::from(verbose);
                        st.takes.takes[1] = take;
                        st.takes.cnt = 1;
                        st.takes.nxt = 2;
                        st.cave.grid_mut(east).take = 1;
                    }
                    st
                };
                let mut immediate = setup();
                // Seed zero makes the first draw refuse the closed door.
                let mut old_rng = crate::rng::QuickRng { value: 0 };
                let acted = super::borg_flow_stair_less(
                    &mut immediate, super::GOAL_FLEE, sneak, super::StairFlowCommit::Immediate, &mut old_rng,
                );
                assert_eq!(acted, !blocked, "{name}");
                if acted {
                    crate::borg_io::borg_note(&immediate.log, note);
                }
                let expected_take = if blocked { take } else { BorgTake::default() };
                if object {
                    assert_eq!(immediate.takes.cnt, i16::from(blocked), "{name}");
                    assert_eq!(immediate.cave.grid(east).take, u8::from(blocked), "{name}");
                    assert_eq!(immediate.takes.takes[1], expected_take, "{name}");
                    assert_eq!(immediate.takes.nxt, 2, "{name}");
                }
                crate::borg_execute::apply_records(&mut immediate);

                let mut pending = setup();
                let mut pending_rng = crate::rng::QuickRng { value: 0 };
                assert_eq!(decide(&mut pending, &mut pending_rng), acted, "{name}");
                assert_eq!(pending.flow.data_flow[30][52], 255, "{name}");
                assert!(matches!(pending.cmds.records().first(),
                    Some(Record::FlowCommit { costs, kind })
                        if *kind == super::GOAL_FLEE as i16 && costs[30][50] == 2 && costs[30][52] == 0
                ), "{name}");
                if object {
                    assert_eq!(pending.takes.cnt, 1, "{name}");
                    assert_eq!(pending.cave.grid(east).take, 1, "{name}");
                    assert_eq!(pending.takes.takes[1], take, "{name}");
                    let last = if blocked {
                        Record::Goal(GoalChange::Forget)
                    } else {
                        Record::ForgetTake(1)
                    };
                    assert_eq!(pending.cmds.records()[1..], [Record::Goal(GoalChange::Aim(east)), last], "{name}");
                    let notes = pending.log.pending();
                    assert_eq!(notes.iter().any(|note| note.starts_with("# Walking onto and deleting a '")), !blocked, "{name}");
                    assert_eq!(notes.iter().any(|note| note.starts_with("# Forgetting an object '")), !blocked && verbose, "{name}");
                }

                let mut deferred = setup();
                let mut rng = crate::rng::QuickRng { value: 0 };
                assert_eq!(check.run.call(&mut deferred, &mut rng, &mut Recorded::default()), acted, "{name}");
                assert!(deferred.cmds.records().is_empty());

                assert!(deferred.flow.data_flow == immediate.flow.data_flow, "{name}");
                assert_eq!(deferred.borg.goal.g, east);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.type_0, if blocked { 0 } else { super::GOAL_FLEE as i16 });
                if object {
                    assert_eq!(deferred.takes.cnt, immediate.takes.cnt, "{name}");
                    assert_eq!(deferred.cave.grid(east).take, immediate.cave.grid(east).take, "{name}");
                    assert_eq!(deferred.takes.takes[1], expected_take, "{name}");
                    assert_eq!(deferred.takes.nxt, immediate.takes.nxt, "{name}");
                }
                assert_eq!(deferred.log.pending(), immediate.log.pending());
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                let expected = acted.then_some(Command::Move(Dir(6)));
                assert_eq!(deferred.cmds.recorded(), expected.as_slice());
                assert_eq!(rng.value, old_rng.value);
                assert_eq!(rng.value, if blocked && !object { 12345 } else { 0 });
            }
        }
    }

    #[test]
    fn leave_level_reads_readiness_before_preparing_the_next_depth() {
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;

        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "leave_level_goal").unwrap();
        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        st.borg.goal.set_leaving(true);
        st.borg.ready_morgoth = -1;
        let mut rng = crate::rng::QuickRng { value: 7 };

        // The preparation query changes readiness, but the up-stair request
        // belongs to the readiness that was visible at entry.
        assert!(!check.run.call(&mut st, &mut rng, &mut Recorded::default()));
        assert_eq!(st.borg.ready_morgoth, 0);
        assert!(!st.borg.stair_less);
        assert!(st.borg.stair_more);
        assert!(st.log.pending().is_empty());

        assert!(!check.run.call(&mut st, &mut rng, &mut Recorded::default()));
        assert!(st.borg.stair_less);
        assert!(st.borg.stair_more);
        assert_eq!(st.log.pending(), ["# Fleeing and leaving the level (Looking for Up Stair)."]);
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(rng.value, 7);
    }

    #[test]
    fn leave_level_runs_the_sale_hold_only_after_the_up_stair_attempts() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
        use crate::borg_types::Dir;
        use crate::headers::list_terrain_h::FEAT_LESS;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "leave_level_goal").unwrap();
        let super::Run::Draws(decide) = check.run else {
            panic!("leave_level_goal must use the drawing runner");
        };
        for path in ["continue", "up", "fall through"] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
            for slot in 0..13 {
                crate::test_state::carry(&mut st, slot, crate::test_tables::KIND_CLW, 10, "Cure Light Wounds");
                st.items.items[slot].value = 1000;
            }
            crate::test_state::snapshot(&mut st);
            crate::test_state::think_before_dungeon(&mut st);
            st.borg.ready_morgoth = 0;
            st.borg.goal.set_leaving(true);
            if path == "continue" {
                st.borg.goal.flow(super::GOAL_FLEE as i16);
                st.flow.data_flow[30][50] = 1;
                st.flow.data_flow[30][51] = 0;
            } else if path == "up" {
                st.stairs.less.num = 1;
                st.stairs.less.x[0] = east.x;
                st.stairs.less.y[0] = east.y;
                st.cave.grid_mut(east).feat = FEAT_LESS as u8;
            }
            let mut rng = crate::rng::QuickRng { value: 7 };
            let moved = path != "fall through";
            assert_eq!(decide(&mut st, &mut rng), moved, "{path}");
            let requests: Vec<_> = st.cmds.records().into_iter()
                .filter(|record| matches!(record, Record::StairLess(_) | Record::StairMore(_)))
                .collect();
            let mut expected = vec![Record::StairLess(true), Record::StairMore(true)];
            if !moved {
                expected.push(Record::StairMore(false));
            }
            assert_eq!(requests, expected, "{path}");
            crate::borg_execute::apply_records(&mut st);
            assert!(st.borg.stair_less, "{path}");
            assert_eq!(st.borg.stair_more, moved, "{path}");
            assert_eq!(st.cmds.recorded(), moved.then_some(Command::Move(Dir(6))).as_slice(), "{path}");
            assert_eq!(rng.value, 7, "{path}");
        }
    }

    #[test]
    fn twitchy_bravery_records_both_stair_requests_before_leaving() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_trait_h::BI_CLEVEL;

        for (level, twitch, requests) in [(4, 4, true), (5, 4, false), (4, 3, false)] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.borg.trait_[BI_CLEVEL as usize] = level;
            st.borg.times_twitch = twitch;
            st.cave.grid_mut(st.borg.c).feat = super::FEAT_MORE as u8;
            let mut rng = crate::rng::QuickRng { value: 7 };
            let carried_request = requests && !cfg!(feature = "vanilla-angband");

            assert!(super::borg_think_dungeon_brave(&mut st, &mut rng));
            assert_eq!(st.cmds.recorded(), [Command::GoDown]);
            let expected = [Record::StairMore(true), Record::StairLess(true)];
            assert_eq!(st.cmds.records(), if carried_request { &expected[..] } else { &[] });
            assert_eq!(st.borg.goal.leaving, carried_request);
            assert!(!st.borg.stair_more && !st.borg.stair_less);
            crate::borg_execute::apply_records(&mut st);
            assert_eq!((st.borg.stair_more, st.borg.stair_less), (carried_request, carried_request));
        }
    }

    #[test]
    fn power_dive_honors_the_up_stair_request_from_leave_level() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
        use crate::borg_headers::borg_trait_h::BI_GOLD;

        let checks = super::DUNGEON_CHECKS.windows(2)
            .find(|checks| checks[0].name == "leave_level_goal")
            .unwrap();
        assert_eq!(checks[1].name, "power_dive");
        let super::Run::Draws(power_dive) = checks[1].run else {
            panic!("power_dive must use the drawing runner");
        };

        for request_ascent in [false, true] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
            st.borg.trait_[BI_GOLD as usize] = 25_000;
            st.borg.goal.set_leaving(true);
            st.borg.ready_morgoth = i32::from(!request_ascent);
            let mut rng = crate::rng::QuickRng { value: 7 };

            assert!(!st.borg.stair_less);
            assert!(!checks[0].run.call(&mut st, &mut rng, &mut Recorded::default()));
            assert_eq!(st.borg.stair_less, request_ascent);
            assert!(st.cmds.records().is_empty());

            // Inspect the next check's own records before its runner applies them.
            assert!(!power_dive(&mut st, &mut rng));
            let descent = (!request_ascent).then_some(Record::StairMore(true));
            assert_eq!(st.cmds.records(), descent.as_slice());
        }
    }

    #[test]
    fn power_dive_clears_the_descent_request_when_the_sale_hold_applies() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;

        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "power_dive").unwrap();
        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        for slot in 0..13 {
            crate::test_state::carry(&mut st, slot, crate::test_tables::KIND_CLW, 10, "Cure Light Wounds");
            st.items.items[slot].value = 1000;
        }
        crate::test_state::snapshot(&mut st);
        crate::test_state::think_before_dungeon(&mut st);
        st.borg.stair_more = true;
        let mut rng = crate::rng::QuickRng { value: 7 };

        let super::Run::Draws(decide) = check.run else {
            panic!("power_dive must use the drawing runner");
        };
        assert!(!decide(&mut st, &mut rng));
        assert_eq!(st.cmds.records(), [Record::StairMore(true), Record::StairMore(false)]);
        crate::borg_execute::apply_records(&mut st);
        assert!(!st.borg.stair_more);
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(rng.value, 7);
    }

    #[test]
    fn flee_level_publishes_both_stair_requests_on_early_success() {
        use crate::borg_execute::Record;
        use crate::borg_types::Dir;
        use crate::headers::list_terrain_h::FEAT_LESS;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "flee_level").unwrap();
        let super::Run::Draws(decide) = check.run else {
            panic!("flee_level must use the drawing runner");
        };
        for path in ["continue", "any stair", "up"] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.borg.goal.set_fleeing(true);
            if path == "continue" {
                st.borg.goal.flow(super::GOAL_FLEE as i16);
                st.flow.data_flow[30][50] = 1;
                st.flow.data_flow[30][51] = 0;
            } else {
                st.borg.mon.scary = path == "any stair";
                st.stairs.less.num = 1;
                st.stairs.less.x[0] = east.x;
                st.stairs.less.y[0] = east.y;
                st.cave.grid_mut(east).feat = FEAT_LESS as u8;
            }
            let mut rng = crate::rng::QuickRng { value: 7 };
            assert!(decide(&mut st, &mut rng), "{path}");
            assert_eq!(st.cmds.records()[..2], [Record::StairMore(true), Record::StairLess(true)], "{path}");
            crate::borg_execute::apply_records(&mut st);
            assert!(st.borg.stair_less && st.borg.stair_more, "{path}");
            assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))], "{path}");
        }
    }

    #[test]
    fn power_dive_keeps_the_descent_request_when_no_stair_is_known() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
        use crate::borg_headers::borg_trait_h::BI_GOLD;

        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "power_dive").unwrap();
        let super::Run::Draws(decide) = check.run else {
            panic!("power_dive must use the drawing runner");
        };
        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        st.borg.trait_[BI_GOLD as usize] = 25_000;
        let mut rng = crate::rng::QuickRng { value: 7 };
        assert!(!decide(&mut st, &mut rng));
        assert_eq!(st.cmds.records(), [Record::StairMore(true)]);
        crate::borg_execute::apply_records(&mut st);
        assert!(st.borg.stair_more);
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(rng.value, 7);
    }

    #[test]
    fn the_final_down_stair_flows_commit_at_the_check_boundary() {
        use crate::borg_execute::Record;
        use crate::borg_flow_take::BorgTake;
        use crate::borg_goal::GoalChange;
        use crate::borg_headers::borg_h::{BORG_USES_DYNAMIC_CALCS, BORG_VERBOSE};
        use crate::borg_types::{Dir, KindIdx};
        use crate::headers::list_tvals_h::TV_POTION;
        use crate::headers::list_terrain_h::{FEAT_CLOSED, FEAT_MORE, FEAT_PERM};
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        let stairs = loc { x: 52, y: 30 };
        let take = BorgTake {
            kidx: KindIdx(crate::test_tables::KIND_CLW as u16),
            x: east.x as u8,
            y: east.y as u8,
            tval: TV_POTION as i32,
            value: 5,
            ..Default::default()
        };
        for (name, goal, sneak, before) in [
            ("broke_in_town", super::GOAL_FLEE, false, Some("# Nothing to sell in town (leaving).")),
            ("flee_level", super::GOAL_FLEE, false, Some("# Fleeing and leaving the level. (Looking for any stair)")),
            ("leave_level_goal", super::GOAL_FLEE, false, Some("# Fleeing and leaving the level (Looking for Up Stair).")),
            ("power_dive", super::GOAL_BORE, true, None),
        ] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            let super::Run::Draws(decide) = check.run else {
                panic!("{name} must use the drawing runner");
            };
            for (refused, object, verbose) in [
                (false, false, false),
                (true, false, false),
                (false, true, true),
                (true, true, true),
                (false, true, false),
            ] {
                let setup = || {
                    let mut st = crate::test_state::warrior_in_a_room_with(|game| {
                        if name == "broke_in_town" {
                            let player = game.notice.as_mut().unwrap();
                            player.depth = 0;
                            player.au = 0;
                            player.lev = 5;
                        }
                    });
                    match name {
                        "broke_in_town" => {},
                        "flee_level" => st.borg.goal.set_fleeing(true),
                        "leave_level_goal" | "power_dive" => {
                            // An empty dynamic formula table permits the descent.
                            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
                            st.borg.ready_morgoth = 0;
                            st.borg.goal.set_leaving(name == "leave_level_goal");
                        }
                        _ => unreachable!(),
                    }
                    st.stairs.more.num = 1;
                    st.stairs.more.x[0] = stairs.x;
                    st.stairs.more.y[0] = stairs.y;
                    st.cave.grid_mut(stairs).feat = FEAT_MORE as u8;
                    for y in 29..=31 {
                        for x in 49..=51 {
                            let at = loc { x, y };
                            if at != st.borg.c && at != east {
                                st.cave.grid_mut(at).feat = FEAT_PERM as u8;
                            }
                        }
                    }
                    if refused && object {
                        // A stale monster record refuses the step before the
                        // object is considered. Door handling comes after it.
                        // Boost bravery so even sneaking can reach the grid.
                        st.borg.avoidance += 1;
                        st.cave.grid_mut(east).kill = 1;
                    } else if refused {
                        st.cave.grid_mut(east).feat = FEAT_CLOSED as u8;
                    }
                    if object {
                        st.core.cfg[BORG_VERBOSE as usize] = i32::from(verbose);
                        st.takes.takes[1] = take;
                        st.takes.cnt = 1;
                        st.takes.nxt = 2;
                        st.cave.grid_mut(east).take = 1;
                    }
                    st
                };
                let mut immediate = setup();
                let mut old_rng = crate::rng::QuickRng { value: 0 };
                if let Some(note) = before {
                    crate::borg_io::borg_note(&immediate.log, note);
                }
                let acted = super::borg_flow_stair_more(
                    &mut immediate, goal, sneak, false, super::StairFlowCommit::Immediate, &mut old_rng,
                );
                assert_eq!(acted, !refused, "{name}");
                if acted && name == "power_dive" {
                    crate::borg_io::borg_note(&immediate.log, "# Powerdiving.");
                }
                let expected_take = if refused { take } else { BorgTake::default() };
                if object {
                    assert_eq!(immediate.takes.cnt, i16::from(refused), "{name}");
                    assert_eq!(immediate.cave.grid(east).take, u8::from(refused), "{name}");
                    assert_eq!(immediate.takes.takes[1], expected_take, "{name}");
                    assert_eq!(immediate.takes.nxt, 2, "{name}");
                }
                crate::borg_execute::apply_records(&mut immediate);

                let mut pending = setup();
                let mut pending_rng = crate::rng::QuickRng { value: 0 };
                assert_eq!(decide(&mut pending, &mut pending_rng), acted, "{name}");
                assert_eq!(pending.flow.data_flow[30][52], 255, "{name}");
                let stair_requests: &[Record] = match name {
                    "flee_level" => &[Record::StairMore(true), Record::StairLess(true)],
                    "leave_level_goal" => &[Record::StairLess(true), Record::StairMore(true)],
                    "power_dive" => &[Record::StairMore(true)],
                    _ => &[],
                };
                let records = pending.cmds.records();
                let (requests, flow_records) = records.split_at(stair_requests.len());
                assert_eq!(requests, stair_requests, "{name}");
                assert!(!pending.borg.stair_less && !pending.borg.stair_more, "{name}");
                assert!(matches!(flow_records.first(),
                    Some(Record::FlowCommit { costs, kind })
                        if *kind == goal as i16 && costs[30][50] == 2 && costs[30][52] == 0
                ), "{name}");

                if object {
                    assert_eq!(pending.takes.cnt, 1, "{name}");
                    assert_eq!(pending.cave.grid(east).take, 1, "{name}");
                    assert_eq!(pending.takes.takes[1], take, "{name}");
                    let last = if refused {
                        Record::Goal(GoalChange::Forget)
                    } else {
                        Record::ForgetTake(1)
                    };
                    assert_eq!(flow_records[1..], [Record::Goal(GoalChange::Aim(east)), last], "{name}");
                    let notes = pending.log.pending();
                    assert_eq!(notes.iter().any(|note| note.starts_with("# Walking onto and deleting a '")), !refused, "{name}");
                    assert_eq!(notes.iter().any(|note| note.starts_with("# Forgetting an object '")), !refused && verbose, "{name}");
                }

                let mut deferred = setup();
                let mut rng = crate::rng::QuickRng { value: 0 };
                assert_eq!(check.run.call(&mut deferred, &mut rng, &mut Recorded::default()), acted, "{name}");
                assert!(deferred.cmds.records().is_empty());
                assert_eq!(deferred.borg.stair_less, matches!(name, "flee_level" | "leave_level_goal"), "{name}");
                assert_eq!(deferred.borg.stair_more, name != "broke_in_town", "{name}");
                assert!(deferred.flow.data_flow == immediate.flow.data_flow);
                assert_eq!(deferred.borg.goal.g, east);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.type_0, if refused { 0 } else { goal as i16 });
                assert_eq!(deferred.takes.cnt, immediate.takes.cnt, "{name}");
                assert_eq!(deferred.cave.grid(east).take, immediate.cave.grid(east).take, "{name}");
                if object {
                    assert_eq!(deferred.takes.takes[1], expected_take, "{name}");
                    assert_eq!(deferred.takes.nxt, immediate.takes.nxt, "{name}");
                }
                assert_eq!(deferred.log.pending(), immediate.log.pending(), "{name}");
                let expected = acted.then_some(Command::Move(Dir(6)));
                assert_eq!(deferred.cmds.recorded(), expected.as_slice());
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                assert_eq!(rng.value, old_rng.value);
                assert_eq!(rng.value, if refused && !object { 12345 } else { 0 });
            }
        }
    }

    #[test]
    fn the_monster_checks_match_the_immediate_flow_with_visibility_and_depth_limits() {
        use crate::borg_cave_view::BORG_VIEW;
        use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_FOOD};
        use crate::borg_types::RaceIdx;
        use crate::headers::list_terrain_h::FEAT_FLOOR;
        use crate::headers::z_type_h::loc;

        let setup = |distance, visible| {
            let mut st = crate::test_state::warrior_in_a_room();
            // A level 20 Borg can pursue the monster without an up stair.
            st.borg.trait_[BI_CLEVEL as usize] = 20;
            st.borg.trait_[BI_FOOD as usize] = 3;
            let target = loc { x: st.borg.c.x + distance, y: st.borg.c.y };
            // Extend the room straight east so the flow costs one per square.
            for x in st.borg.c.x + 1..=target.x {
                st.cave.grid_mut(loc { x, y: target.y }).feat = FEAT_FLOOR as u8;
            }
            crate::test_state::add_monster(
                &mut st, RaceIdx(crate::test_tables::CAVE_SPIDER), target.x, target.y, 7, false,
            );
            let grid = st.cave.grid_mut(target);
            if visible {
                grid.info |= BORG_VIEW;
            } else {
                grid.info &= !BORG_VIEW;
            }
            st
        };

        for (name, viewable, nearness) in [("kill_near_20", true, 20), ("kill_old", false, 250)] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            assert!(matches!(check.run, super::Run::ReadsDraws(_)));

            for (distance, visible) in [(3, true), (3, false), (20, true), (21, true)] {
                let mut immediate = setup(distance, visible);
                let mut old_rng = crate::rng::QuickRng { value: 7 };
                let old_acted = super::borg_flow_kill(&mut immediate, viewable, nearness, &mut old_rng);
                crate::borg_execute::apply_records(&mut immediate);

                let mut deferred = setup(distance, visible);
                let mut rng = crate::rng::QuickRng { value: 7 };
                let acted = check.run.call(&mut deferred, &mut rng, &mut Recorded::default());
                assert_eq!(
                    acted,
                    (visible || !viewable) && distance <= nearness,
                    "{name}, distance={distance}, visible={visible}",
                );
                assert_eq!(acted, old_acted);
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert!(deferred.flow.data_flow == immediate.flow.data_flow, "{name} committed different costs");
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                assert_eq!(deferred.log.pending(), immediate.log.pending());
                assert_eq!(rng.value, old_rng.value);
                if acted {
                    assert_eq!(i32::from(deferred.borg.goal.type_0), super::GOAL_KILL);
                    let origin = deferred.borg.c;
                    assert_eq!(
                        deferred.flow.data_flow[origin.y as usize][origin.x as usize],
                        distance as u8,
                    );
                    assert!(matches!(deferred.cmds.recorded().as_slice(), [Command::Move(_)]));
                } else {
                    assert!(deferred.cmds.recorded().is_empty());
                }
            }
        }
    }

    #[test]
    fn the_shop_checks_match_the_immediate_flow() {
        use crate::borg_flow::{borg_flow_clear, borg_flow_enqueue_grid, borg_flow_old, borg_flow_spread, flow_commit, with_work};
        use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_FOOD};
        use crate::borg_types::{Dir, ShopIdx};
        use crate::headers::list_terrain_h::FEAT_STORE_GENERAL;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        for name in ["visit_shops", "bad_shape"] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            for (reenter, blocked, expected_command) in [
                (false, false, Some(Command::Move(Dir(6)))),
                (false, true, None),
                (true, false, Some(Command::StayInPlace)),
            ] {
                let setup = || {
                    let mut st = crate::test_state::warrior_in_a_room_knowing(
                        |knowledge| {
                            knowledge.store_feat_names = vec![b"General Store".to_vec()];
                            knowledge.feat_shop[FEAT_STORE_GENERAL as usize] = true;
                        },
                        |_| {},
                    );
                    st.borg.trait_[BI_CDEPTH as usize] = 0;
                    // Out of food, with no other condition for recovery to treat.
                    st.borg.trait_[BI_FOOD as usize] = 0;
                    st.borg.shop_override = Some(ShopIdx(0));
                    let entrance = if reenter { st.borg.c } else { east };
                    st.flow_misc.track_shop_x[0] = entrance.x;
                    st.flow_misc.track_shop_y[0] = entrance.y;
                    st.cave.grid_mut(entrance).feat = FEAT_STORE_GENERAL as u8;
                    if blocked {
                        // A player ghost lets the flow reach the entrance but refuses the step.
                        st.kills.kills[1] = crate::borg_flow_kill::BorgKill::BLANK;
                        st.cave.grid_mut(entrance).kill = 1;
                    }
                    st
                };

                let mut immediate = setup();
                let mut old_rng = crate::rng::QuickRng { value: 7 };
                if name == "bad_shape" {
                    assert!(!crate::borg_recover::borg_recover(&mut immediate, &mut old_rng));
                }
                assert!(crate::borg_think_store::borg_choose_shop(&mut immediate));
                assert!(!crate::borg_town_live::execute_outside(&mut immediate));
                if reenter {
                    crate::borg_io::borg_note(&immediate.log, "# Re-entering a shop");
                    crate::borg_execute::borg_execute(&immediate.cmds, Command::StayInPlace);
                } else {
                    let map = with_work(&immediate, |st, work| {
                        let mut map = borg_flow_clear(&st.flow, work);
                        borg_flow_enqueue_grid(st, work, &mut map, east);
                        borg_flow_spread(st, work, &mut map, 250, true, false, false, None, false);
                        map
                    });
                    assert!(flow_commit(&mut immediate, &map, Some(b"General Store"), super::GOAL_MISC));
                    assert_eq!(borg_flow_old(&mut immediate, super::GOAL_MISC, &mut old_rng), !blocked);
                }
                crate::borg_execute::apply_records(&mut immediate);

                let mut deferred = setup();
                let mut rng = crate::rng::QuickRng { value: 7 };
                assert_eq!(check.run.call(&mut deferred, &mut rng, &mut Recorded::default()), !blocked, "{name}");
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert!(deferred.flow.data_flow == immediate.flow.data_flow, "{name} committed different costs");
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                assert_eq!(deferred.cmds.recorded(), expected_command.as_slice());
                assert_eq!(deferred.log.pending(), immediate.log.pending());
                assert_eq!(rng.value, old_rng.value);
                if blocked {
                    assert_eq!(deferred.borg.goal.type_0, 0);
                    assert_eq!(deferred.borg.goal.g, east);
                    assert_eq!(deferred.flow.data_flow[30][50], 1);
                    assert_eq!(deferred.flow.data_flow[30][51], 0);
                }
            }
        }
    }

    #[test]
    fn the_object_checks_match_immediate_pickup_and_respect_visibility() {
        use crate::borg_cave_view::BORG_VIEW;
        use crate::borg_headers::borg_h::BORG_VERBOSE;
        use crate::borg_headers::borg_trait_h::BI_CLEVEL;
        use crate::borg_types::{Dir, KindIdx};
        use crate::headers::list_tvals_h::TV_LIGHT;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        let setup = |visible| {
            let mut st = crate::test_state::warrior_in_a_room();
            st.borg.trait_[BI_CLEVEL as usize] = 20;
            st.borg.goal.flow(super::GOAL_KILL as i16);
            st.core.cfg[BORG_VERBOSE as usize] = 1;
            st.takes.takes[1] = crate::borg_flow_take::BorgTake {
                kidx: KindIdx(1), x: 51, y: 30, tval: TV_LIGHT as i32, value: 5, ..Default::default()
            };
            st.takes.cnt = 1;
            st.takes.nxt = 2;
            let grid = st.cave.grid_mut(east);
            grid.take = 1;
            if visible {
                grid.info |= BORG_VIEW;
            } else {
                grid.info &= !BORG_VIEW;
            }
            st
        };

        for (name, viewable, nearness) in [
            ("take_close_5", true, 5),
            ("take_near_5", false, 5),
            ("take_mid_10", false, 10),
            ("take_far_250", true, 250),
            ("take_old", false, 250),
        ] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            assert!(matches!(check.run, super::Run::ReadsDraws(_)));
            for visible in [true, false] {
                let mut immediate = setup(visible);
                let mut old_rng = crate::rng::QuickRng { value: 7 };
                let old_acted = super::borg_flow_take(&mut immediate, viewable, nearness, &mut old_rng);
                crate::borg_execute::apply_records(&mut immediate);

                let mut deferred = setup(visible);
                let mut rng = crate::rng::QuickRng { value: 7 };
                let acted = check.run.call(&mut deferred, &mut rng, &mut Recorded::default());
                assert_eq!(acted, visible || !viewable, "{name}, visible={visible}");
                assert_eq!(acted, old_acted);
                assert_eq!(deferred.borg.goal.type_0, immediate.borg.goal.type_0);
                assert_eq!(deferred.borg.goal.g, immediate.borg.goal.g);
                assert_eq!(deferred.takes.cnt, immediate.takes.cnt);
                assert_eq!(deferred.cave.grid(east).take, immediate.cave.grid(east).take);
                assert!(deferred.flow.data_flow == immediate.flow.data_flow, "{name} committed different costs");
                assert_eq!(deferred.cmds.recorded(), immediate.cmds.recorded());
                assert_eq!(deferred.log.pending(), immediate.log.pending());
                assert_eq!(rng.value, old_rng.value);

                if acted {
                    assert_eq!(deferred.borg.goal.type_0, 0);
                    assert_eq!(deferred.takes.cnt, 0);
                    assert_eq!(deferred.cmds.recorded(), [Command::Move(Dir(6))]);
                }
            }
        }
    }

    #[test]
    fn the_direct_digging_checks_keep_the_map_after_a_failed_step() {
        use crate::borg_headers::borg_trait_h::{BI_DIG, BI_FOOD};
        use crate::borg_types::{Dir, RaceIdx};
        use crate::headers::list_terrain_h::FEAT_CLOSED;
        use crate::headers::z_type_h::loc;

        let east = loc { x: 51, y: 30 };
        for name in ["kill_direct_first", "kill_direct"] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            assert!(matches!(check.run, super::Run::ReadsDraws(_)));
            for door in [false, true] {
                let mut st = crate::test_state::warrior_in_a_room();
                st.borg.trait_[BI_DIG as usize] = 100;
                st.borg.trait_[BI_FOOD as usize] = 3;
                st.borg.times_twitch = 5;
                st.borg.avoidance = 1000;
                st.borg.goal.flow(super::GOAL_KILL as i16);
                crate::test_state::add_monster(&mut st, RaceIdx(crate::test_tables::CAVE_SPIDER), 53, 30, 7, false);
                if door {
                    st.cave.grid_mut(east).feat = FEAT_CLOSED as u8;
                }
                let before = st.log.pending().len();
                // The first randint0(100) is zero, so a closed door refuses the step.
                let mut rng = crate::rng::QuickRng { value: 0 };
                let acted = check.run.call(&mut st, &mut rng, &mut Recorded::default());
                assert_eq!(acted, !door, "{name}, door={door}: {:?}", &st.log.pending()[before..]);
                assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][53]), (3, 0), "{name}");
                assert_eq!(st.borg.goal.g, east, "{name}");
                assert_eq!(st.log.pending()[before], "# Flowing toward kill direct at cost 3");
                if door {
                    assert_eq!(st.borg.goal.type_0, 0);
                    assert!(st.cmds.recorded().is_empty());
                    assert_eq!(rng.value, 12_345);
                } else {
                    assert_eq!(i32::from(st.borg.goal.type_0), super::GOAL_DIGGING);
                    assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))]);
                    assert_eq!(rng.value, 0);
                }
            }
        }
    }

    #[test]
    fn direct_digging_targets_the_map_center_after_jumpstart() {
        use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
        use crate::borg_headers::borg_trait_h::BI_DIG;
        use crate::borg_types::{Dir, RaceIdx};
        use crate::headers::list_terrain_h::FEAT_FLOOR;
        use crate::headers::z_type_h::loc;

        let mut st = crate::test_state::warrior_in_a_room();
        let center = loc { x: AUTO_MAX_X / 2, y: AUTO_MAX_Y / 2 };
        st.borg.c = loc { x: center.x - 3, y: center.y };
        st.game.player_grid = st.borg.c;
        st.borg.trait_[BI_DIG as usize] = 100;
        for y in center.y - 2..=center.y + 2 {
            for x in center.x - 4..=center.x + 1 {
                st.cave.grid_mut(loc { x, y }).feat = FEAT_FLOOR as u8;
            }
        }
        crate::test_state::add_monster(&mut st, RaceIdx(crate::test_tables::CAVE_SPIDER), 53, 30, 7, false);
        assert!(!super::dungeon_jumpstart(&mut st));
        let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == "dig_to_center").unwrap();
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 0 };
        assert!(check.run.call(&mut st, &mut rng, &mut Recorded::default()));
        assert_eq!(st.log.pending()[before], "# Flowing toward center direct at cost 3");
        assert_eq!(st.flow.data_flow[center.y as usize][center.x as usize], 0);
        assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))]);
    }

    #[test]
    fn secret_door_search_records_arrival_even_when_the_check_returns_false() {
        use crate::headers::z_type_h::loc;

        for name in ["spastic_close", "spastic"] {
            let check = super::DUNGEON_CHECKS.iter().find(|check| check.name == name).unwrap();
            let super::Run::ReadsDraws(decide) = check.run else {
                panic!("{name} must record its writes");
            };
            let mut st = crate::test_state::warrior_in_a_room();
            let at = st.borg.c;
            let east = loc { x: at.x + 1, y: at.y };
            st.flow_misc.spastic_x = at.x as u8;
            st.flow_misc.spastic_y = at.y as u8;
            st.cave.grid_mut(at).xtra = 99;
            st.cave.grid_mut(east).xtra = 100;
            let before = st.log.pending().len();
            let mut rng = crate::rng::QuickRng { value: 7 };
            assert!(!decide(&st, &mut rng));
            assert_eq!(st.cave.grid(at).xtra, 99);
            assert_eq!(st.cmds.records(), [crate::borg_execute::Record::SpasticSearch(at)]);
            assert_eq!(&st.log.pending()[before..], ["# Spastic Searching at (50,30)...value:99"]);

            crate::borg_execute::apply_records(&mut st);
            assert_eq!((st.flow_misc.spastic_x, st.flow_misc.spastic_y), (0, 0));
            assert_eq!(st.cave.grid(at).xtra, 104);
            assert_eq!(st.cave.grid(east).xtra, 100);
            assert!(st.cmds.recorded().is_empty());
        }
    }

    #[test]
    fn brave_secret_door_search_applies_arrival_immediately() {
        use crate::headers::z_type_h::loc;

        let mut st = crate::test_state::warrior_in_a_room();
        let at = st.borg.c;
        st.flow_misc.spastic_x = at.x as u8;
        st.flow_misc.spastic_y = at.y as u8;
        for y in at.y - 1..=at.y + 1 {
            for x in at.x - 1..=at.x + 1 {
                st.cave.grid_mut(loc { x, y }).xtra = 40;
            }
        }
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(!crate::borg_flow_misc::borg_flow_spastic(&mut st, true, &mut rng));
        assert_eq!((st.flow_misc.spastic_x, st.flow_misc.spastic_y), (0, 0));
        for y in at.y - 1..=at.y + 1 {
            for x in at.x - 1..=at.x + 1 {
                assert_eq!(st.cave.grid(loc { x, y }).xtra, 45, "grid ({x},{y})");
            }
        }
        assert!(st.cmds.records().is_empty());
        assert!(st.cmds.recorded().is_empty());
        assert_eq!(&st.log.pending()[before..], ["# Spastic Searching at (50,30)...value:40"]);
    }

    #[cfg(not(feature = "vanilla-angband"))]
    #[test]
    fn secret_door_search_records_the_target_before_the_flow_commit() {
        use crate::borg_execute::Record;

        let mut st = crate::test_state::warrior_in_a_room();
        let mut rng = crate::rng::QuickRng { value: 1 };
        assert!(super::flow_spastic_at_check_end(&st, true, &mut rng));
        let records = st.cmds.records();
        let [Record::SpasticTarget(at), Record::FlowCommit { .. }, ..] = records.as_slice() else {
            panic!("expected the search target before the flow commit");
        };
        assert_ne!(*at, st.borg.c);
        crate::borg_execute::apply_records(&mut st);
        assert_eq!((i32::from(st.flow_misc.spastic_x), i32::from(st.flow_misc.spastic_y)), (at.x, at.y));
        assert_eq!(st.flow.data_flow[at.y as usize][at.x as usize], 0);
    }

    /// The check of the table that acts on `st`, as `borg_think_dungeon`
    /// runs them, and the commands it gave.
    fn test_acting(st: &mut crate::state::BorgState, seed: u32) -> (Option<&'static str>, Vec<crate::borg_execute::Command>) {
        let mut rng = crate::rng::QuickRng { value: seed };
        let mut screen = Recorded::default();
        let name = super::DUNGEON_CHECKS.iter().find(|c| c.run.call(st, &mut rng, &mut screen)).map(|c| c.name);
        (name, st.cmds.recorded())
    }

    #[test]
    fn the_checks_have_distinct_names() {
        let mut names: Vec<_> = super::DUNGEON_CHECKS.iter().map(|c| c.name).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
    }

    #[test]
    fn a_room_without_exits_is_searched_for_secret_doors() {
        // Nothing to fight, take or explore: the room has no door, and the
        // Borg walks to a wall to search for one.
        let mut st = crate::test_state::warrior_in_a_room();
        let (name, cmds) = test_acting(&mut st, 1);
        // (vanilla-angband: the search finds no grid; the Borg twitches)
        let expected = if cfg!(feature = "vanilla-angband") { ("twitchy", 1) } else { ("spastic", 6) };
        assert_eq!((name, cmds), (Some(expected.0), vec![Command::Move(crate::borg_types::Dir(expected.1))]));
    }

    #[test]
    fn grip_beside_the_borg_is_attacked() {
        let mut st = crate::test_state::warrior_in_a_room();
        crate::test_state::add_monster(&mut st, crate::borg_types::RaceIdx(crate::test_tables::GRIP), 51, 30, 25, true);
        // Grip's danger (8) is far below the Borg's avoidance (its 100
        // hit points): it hits Grip, to the east.
        let (name, cmds) = test_acting(&mut st, 1);
        assert_eq!((name, cmds), (Some("attack"), vec![Command::Alter(crate::borg_types::Dir(6))]));
    }

    #[test]
    fn the_borg_backs_away_from_a_floating_eye() {
        let mut st = crate::test_state::warrior_in_a_room();
        crate::test_state::add_monster(&mut st, crate::borg_types::RaceIdx(crate::test_tables::FLOATING_EYE), 51, 30, 11, true);
        // Its paralysing gaze (danger 200) is above the avoidance: caution,
        // before the attack, backs away out of its reach.
        // (vanilla-angband: the stock back-away scan finds no grid, and the
        // Borg attacks the eye, to the east (#497).)
        let (name, cmds) = test_acting(&mut st, 1);
        let expected = if cfg!(feature = "vanilla-angband") {
            (Some("attack"), vec![Command::Alter(crate::borg_types::Dir(6))])
        } else {
            (Some("caution"), vec![Command::Move(crate::borg_types::Dir(7))])
        };
        assert_eq!((name, cmds), expected);
    }

    #[test]
    fn a_sleeping_cave_spider_two_grids_away() {
        let mut st = crate::test_state::warrior_in_a_room();
        crate::test_state::add_monster(&mut st, crate::borg_types::RaceIdx(crate::test_tables::CAVE_SPIDER), 52, 30, 7, false);
        // Out of reach of a blow, and asleep: the Borg leaves it be and
        // searches the room's walls, as in the empty room.
        let (name, cmds) = test_acting(&mut st, 1);
        let expected = if cfg!(feature = "vanilla-angband") { ("twitchy", 9) } else { ("spastic", 6) };
        assert_eq!((name, cmds), (Some(expected.0), vec![Command::Move(crate::borg_types::Dir(expected.1))]));
    }
}

// The parts of this module (Track O2, O14).
mod borg_think_dungeon_brave;
#[allow(unused_imports)]
pub use borg_think_dungeon_brave::*;
mod borg_think_dungeon_checks_first;
#[allow(unused_imports)]
pub use borg_think_dungeon_checks_first::*;
mod borg_think_dungeon_checks_then;
#[allow(unused_imports)]
pub use borg_think_dungeon_checks_then::*;
