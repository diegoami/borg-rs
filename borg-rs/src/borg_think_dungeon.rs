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
use crate::borg_flow_dark::borg_flow_dark;
use crate::borg_flow_glyph::borg_flow_glyph;
use crate::borg_flow_kill::{
    borg_delete_kill, borg_flow_kill, borg_flow_kill_aim, borg_flow_kill_corridor,
    borg_flow_kill_direct, borg_near_monster_type,
};
use crate::borg_flow_misc::{
    borg_flow_recover, borg_flow_shop_entry, borg_flow_spastic, borg_flow_vault,
    borg_flow_vein, borg_twitchy,
};
use crate::borg_flow_stairs::{borg_flow_stair_both, borg_flow_stair_less, borg_flow_stair_more};
use crate::borg_flow_take::{borg_delete_take, borg_flow_take};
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
fn feat_at(cave: &crate::borg_cave::CaveState, x: i32, y: i32) -> u32 {
    u32::from(cave.grid(x, y).feat)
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
fn check_light_for_doors(st: &mut BorgState) -> bool {
    (st.borg.time.detect_doors == 0 || borg_timer(&st.borg, st.borg.time.detect_doors) >= 500)
        && borg_check_light(st)
}

/// Perform an action in the dungeon under boosted bravery
///
/// This function is a sub-set of the standard dungeon goals, and is
/// only executed when all of the standard dungeon goals fail, because
/// of excessive danger, or because the level is "bizarre".
fn borg_think_dungeon_brave(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Local stuff ***/
    let p1 = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);

    /* Try a defense maneuver on 100 */
    if st.borg.tr(BI_CDEPTH) == 100 && borg_defend(st, p1, rng) {
        return true;
    }

    /* Attack monsters */
    if crate::borg_fight_attack::borg_attack(st, true, rng) {
        return true;
    }

    /* Cast a light beam to remove fear of an area */
    if borg_light_beam(st) {
        return true;
    }

    /*** Flee (or leave) the level ***/

    /* Take stairs down */
    /* Usable stairs */
    if feat_at(&st.cave, st.borg.c.x, st.borg.c.y) == FEAT_MORE {
        /* Take the stairs */
        borg_note(&st.log, "# Fleeing via stairs.");
        borg_execute(&st.cmds, Command::GoDown);

        /* Success */
        return true;
    }

    /* Return to Stairs, but not use them */
    if st.borg.goal.less {
        /* Continue fleeing to stair */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary
            && st.borg.tr(BI_CDEPTH) == 0
            && borg_flow_stair_both(st, GOAL_FLEE, false, rng)
        {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_less, brave.");
            return true;
        }
    }

    /* Flee the level */
    if st.borg.goal.fleeing || st.borg.goal.leaving || st.borg.mon.scary {
        /* Take the next stairs */
        st.borg.stair_less = st.borg.goal.fleeing;

        if st.borg.ready_morgoth == 0 {
            st.borg.stair_less = true;
        }

        if force_descend(&st.game) {
            st.borg.stair_less = false;
        }

        if st.borg.stair_less {
            borg_note(&st.log, "# Fleeing and leaving the level. Brave Thinking.");
        }

        /* Go down if fleeing or prepared. */
        st.borg.stair_more = st.borg.goal.fleeing;
        let d = st.borg.tr(BI_CDEPTH) + 1;
        if prepared_null(st, d) {
            st.borg.stair_more = true;
        }

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if st.borg.stair_less && borg_flow_stair_less(st, GOAL_FLEE, false, rng) {
            borg_note(&st.log, "# Looking for stairs. Flee, brave.");
            return true;
        }

        /* Try to find some stairs down */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, true, rng) {
            return true;
        }
    }

    /* Do short looks on special levels */
    if st.borg.status.vault {
        /* Continue flowing towards monsters */
        if borg_flow_old(st, GOAL_KILL, rng) {
            return true;
        }

        /* Find a (viewable) monster */
        if borg_flow_kill(st, true, 35, rng) {
            return true;
        }

        /* Continue flowing towards objects */
        if borg_flow_old(st, GOAL_TAKE, rng) {
            return true;
        }

        /* Find a (viewable) object */
        if borg_flow_take(st, true, 35, rng) {
            return true;
        }
        if borg_flow_vein(st, true, 35, rng) {
            return true;
        }

        /* Continue to dig out a vault */
        if borg_flow_old(st, GOAL_VAULT, rng) {
            return true;
        }

        /* Find a vault to excavate */
        if borg_flow_vault(st, 35, rng) {
            return true;
        }
    }

    /* Continue flowing towards monsters */
    if borg_flow_old(st, GOAL_KILL, rng) {
        return true;
    }

    /* Find a (viewable) monster */
    if borg_flow_kill(st, true, 250, rng) {
        return true;
    }

    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE, rng) {
        return true;
    }

    /* Find a (viewable) object */
    if borg_flow_take(st, true, 250, rng) {
        return true;
    }
    if borg_flow_vein(st, true, 250, rng) {
        return true;
    }

    /*** Exploration ***/

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_MISC, rng) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_DARK, rng) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_XTRA, rng) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_BORE, rng) {
        return true;
    }

    /*** Explore the dungeon ***/

    /* Explore interesting grids */
    if borg_flow_dark(st, true, rng) {
        return true;
    }

    /* Explore interesting grids */
    if borg_flow_dark(st, false, rng) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /*** Track down old stuff ***/

    /* Chase old objects */
    if borg_flow_take(st, false, 250, rng) {
        return true;
    }
    if borg_flow_vein(st, false, 250, rng) {
        return true;
    }

    /* Chase old monsters */
    if borg_flow_kill(st, false, 250, rng) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /* Attempt to leave the level */
    if borg_leave_level(st, true, rng) {
        return true;
    }

    /* Search for secret doors */
    if borg_flow_spastic(st, true, rng) {
        return true;
    }

    /* Nothing */
    false
}

/// Prevent a "bouncing Borg" bug. Where borg with telepathy
/// will sit in a narrow area bouncing between 2 or 3 places
/// tracking and flowing to a bouncing monster behind a wall.
/// First, reset goals.
/// Second, clear all known monsters/takes
/// Third, Flee the level
fn borg_check_bounciness(st: &mut BorgState) -> bool {
    if st.borg.tr(BI_CDEPTH) != 0 && (300..=303).contains(&st.borg.antibounce_count) {
        /* Clear Goals */
        st.borg.goal.forget();
    }
    if st.borg.tr(BI_CDEPTH) != 0 && (500..=503).contains(&st.borg.antibounce_count) {
        /* Forget old objects */
        let mut i = 1;
        while i < i32::from(st.takes.nxt) {
            borg_delete_take(st, i);
            i += 1;
        }

        /* No objects here */
        st.takes.cnt = 0;
        st.takes.nxt = 1;

        /* Forget old monsters */
        let mut i = 1;
        while i < i32::from(st.kills.nxt) {
            borg_delete_kill(st, i);
            i += 1;
        }

        /* No monsters here */
        st.kills.cnt = 0;
        st.kills.nxt = 1;
    }

    if st.borg.tr(BI_CDEPTH) != 0 && st.borg.antibounce_count >= 700 {
        st.borg.goal.start_leaving_fleeing(&st.log, "bouncing-borg");
    }
    false
}

fn borg_check_breeders(st: &mut BorgState) -> bool {
    /* Close doors on breeder levels */
    if st.borg.mon.breeders >= 3 {
        /* set the flag to close doors */
        st.borg.near.breeder = true;
    }

    /* Caution from breeders */
    if (i32::from(st.borg.mon.breeders) >= (st.borg.tr(BI_CLEVEL) + 2).min(5))
        && (st.borg.tr(BI_RECALL) <= 0 || st.borg.tr(BI_CLEVEL) < 35)
    {
        /* Ignore monsters from caution */
        if !st.borg.goal.ignoring && borg_timer(&st.borg, st.borg.time.level) >= 2500 {
            /* Flee */
            borg_note(&st.log, "# Ignoring breeders (no recall)");

            /* Ignore multipliers */
            st.borg.goal.set_ignoring(true);
        }

        st.borg.goal.start_leaving_fleeing(&st.log, "no recall");
    }

    false
}

/// "Boost bravery": raise `borg.avoidance` to `to`, try
/// `borg_think_dungeon_brave`, then reset the avoidance to the current HP.
/// `before` runs after the danger fields are forgotten and before the
/// brave attempt.
fn boost_bravery(st: &mut BorgState, n: i32, to: i32, before: impl FnOnce(&mut BorgState), rng: &mut dyn crate::rng::Draw) -> bool {
    /* Note */
    let from = st.borg.avoidance;
    borg_note(&st.log, &format!("# Boosting bravery ({n}) from {from} to {to}!"));

    /* Ignore some danger */
    st.borg.avoidance = to as i16;

    /* Forget the danger fields */
    st.danger.wipe = true;

    before(st);

    /* Try anything */
    let done = borg_think_dungeon_brave(st, rng);

    /* Reset "avoidance" */
    st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

    /* Re-calculate danger */
    st.danger.wipe = true;

    /* Done */
    done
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
    Check { name: "continue_digging", run: Run::Draws(dungeon_continue_digging) },
    Check { name: "caution", run: Run::Draws(dungeon_caution) },
    Check { name: "bad_shape", run: Run::Draws(dungeon_bad_shape) },
    Check { name: "must_return_to_town", run: Run::Draws(dungeon_must_return_to_town) },
    Check { name: "learn_spells", run: Run::Plain(dungeon_learn_spells) },
    Check { name: "wear_with_digger", run: Run::Draws(dungeon_wear_with_digger) },
    Check { name: "wear_empty_handed", run: Run::Draws(dungeon_wear_empty_handed) },
    Check { name: "kill_corridor", run: Run::Draws(dungeon_kill_corridor) },
    Check { name: "attack", run: Run::Draws(dungeon_attack) },
    Check { name: "wear_stuff", run: Run::Draws(dungeon_wear_stuff) },
    Check { name: "swap_rings", run: Run::Plain(dungeon_swap_rings) },
    Check { name: "wear_rings", run: Run::Plain(dungeon_wear_rings) },
    Check { name: "continue_take_first", run: Run::Draws(dungeon_continue_take_first) },
    Check { name: "take_close_5", run: Run::Draws(dungeon_take_close_5) },
    Check { name: "repair_rings", run: Run::Plain(dungeon_repair_rings) },
    Check { name: "remove_stuff", run: Run::Plain(dungeon_remove_stuff) },
    Check { name: "dump_quiver", run: Run::Plain(dungeon_dump_quiver) },
    Check { name: "check_light", run: Run::Plain(dungeon_check_light) },
    Check { name: "continue_recover", run: Run::Draws(dungeon_continue_recover) },
    Check { name: "recover", run: Run::Draws(dungeon_recover) },
    Check { name: "flow_recover", run: Run::Draws(dungeon_flow_recover) },
    Check { name: "perma_spell", run: Run::Plain(dungeon_perma_spell) },
    Check { name: "stair_hug", run: Run::Draws(dungeon_stair_hug) },
    Check { name: "broke_in_town", run: Run::Draws(dungeon_broke_in_town) },
    Check { name: "return_to_stair", run: Run::Draws(dungeon_return_to_stair) },
    Check { name: "flee_level", run: Run::Draws(dungeon_flee_level) },
    Check { name: "morgoth_glyph", run: Run::Draws(dungeon_morgoth_glyph) },
    Check { name: "continue_take_near", run: Run::Draws(dungeon_continue_take_near) },
    Check { name: "take_near_5", run: Run::Draws(dungeon_take_near_5) },
    Check { name: "vein_near_5", run: Run::Draws(dungeon_vein_near_5) },
    Check { name: "continue_kill_near", run: Run::Draws(dungeon_continue_kill_near) },
    Check { name: "kill_near_20", run: Run::Draws(dungeon_kill_near_20) },
    Check { name: "continue_take_mid", run: Run::Draws(dungeon_continue_take_mid) },
    Check { name: "take_mid_10", run: Run::Draws(dungeon_take_mid_10) },
    Check { name: "vein_mid_10", run: Run::Draws(dungeon_vein_mid_10) },
    Check { name: "continue_kill", run: Run::Draws(dungeon_continue_kill) },
    Check { name: "continue_vault_first", run: Run::Draws(dungeon_continue_vault_first) },
    Check { name: "kill_aim", run: Run::Draws(dungeon_kill_aim) },
    Check { name: "use_things", run: Run::Plain(dungeon_use_things) },
    Check { name: "test_stuff", run: Run::Plain(dungeon_test_stuff) },
    Check { name: "enchant", run: Run::Plain(dungeon_enchant) },
    Check { name: "recharge", run: Run::Plain(dungeon_recharge) },
    Check { name: "drop_junk", run: Run::Plain(dungeon_drop_junk) },
    Check { name: "drop_hole", run: Run::Plain(dungeon_drop_hole) },
    Check { name: "drop_slow", run: Run::Plain(dungeon_drop_slow) },
    Check { name: "continue_take_far", run: Run::Draws(dungeon_continue_take_far) },
    Check { name: "take_far_250", run: Run::Draws(dungeon_take_far_250) },
    Check { name: "vein_far_250", run: Run::Draws(dungeon_vein_far_250) },
    Check { name: "leave_level_goal", run: Run::Draws(dungeon_leave_level_goal) },
    Check { name: "power_dive", run: Run::Draws(dungeon_power_dive) },
    Check { name: "continue_misc", run: Run::Draws(dungeon_continue_misc) },
    Check { name: "continue_dark", run: Run::Draws(dungeon_continue_dark) },
    Check { name: "continue_xtra", run: Run::Draws(dungeon_continue_xtra) },
    Check { name: "continue_bore", run: Run::Draws(dungeon_continue_bore) },
    Check { name: "continue_vault", run: Run::Draws(dungeon_continue_vault) },
    Check { name: "vault", run: Run::Draws(dungeon_vault) },
    Check { name: "kill_old", run: Run::Draws(dungeon_kill_old) },
    Check { name: "take_old", run: Run::Draws(dungeon_take_old) },
    Check { name: "vein_old", run: Run::Draws(dungeon_vein_old) },
    Check { name: "dark_close", run: Run::Draws(dungeon_dark_close) },
    Check { name: "leave_level_unless_scumming", run: Run::Draws(dungeon_leave_level_unless_scumming) },
    Check { name: "dark_far", run: Run::Draws(dungeon_dark_far) },
    Check { name: "visit_shops", run: Run::Draws(dungeon_visit_shops) },
    Check { name: "play_magic", run: Run::Plain(dungeon_play_magic) },
    Check { name: "door_light_first", run: Run::Plain(dungeon_door_light_first) },
    Check { name: "spastic_close", run: Run::Draws(dungeon_spastic_close) },
    Check { name: "kill_direct_first", run: Run::Draws(dungeon_kill_direct_first) },
    Check { name: "wear_recharge", run: Run::Plain(dungeon_wear_recharge) },
    Check { name: "leave_level_or_scum", run: Run::Draws(dungeon_leave_level_or_scum) },
    Check { name: "door_light", run: Run::Plain(dungeon_door_light) },
    Check { name: "spastic", run: Run::Draws(dungeon_spastic) },
    Check { name: "kill_direct", run: Run::Draws(dungeon_kill_direct) },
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
    Check { name: "twitch_recall", run: Run::Plain(dungeon_twitch_recall) },
    Check { name: "jumpstart", run: Run::Plain(dungeon_jumpstart) },
    Check { name: "dig_to_center", run: Run::Draws(dungeon_dig_to_center) },
    Check { name: "twitchy", run: Run::Draws(dungeon_twitchy) },
];

fn dungeon_clock_wrap_escape(st: &BorgState) -> Decision {
    /* HACK: Prevent clock wrapping Step 1 */
    let now = st.borg.time.now;
    if (12000..=12025).contains(&now) || (25000..=25025).contains(&now) {
        /* Clear Possible errors */
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);
        borg_execute(&st.cmds, Command::Escape);

        /* enter a special routine to handle this behavior.  Messing with
         * the old_level forces him to re-explore this level, and reshop,
         * if in town.
         */
        /* Continue on */
        return Decision::acted(vec![Change::ResetLevel]);
    }
    Decision::none()
}

fn dungeon_clock_reset(st: &mut BorgState) -> bool {
    /* Prevent clock wrapping Step 2: reset the clock gracefully and keep
     * playing.  This must run before any panic: the borg_think() overflow
     * check remains as a failsafe in case the reset was somehow missed. */
    if st.borg.time.now >= BORG_TIME_MAX - 3000 {
        st.borg.time.now = 1;
        crate::borg_io::borg_warning(st, "*****WARNING***** Borg Clock Overflow");
    }
    false
}

fn dungeon_clear_trying_unknown(_st: &BorgState) -> Decision {
    /* no longer trying an unknown object */
    Decision::change(Change::TryingUnknown(false))
}

fn dungeon_destroy_floor(st: &BorgState) -> bool {
    /* if standing on something valueless, destroy it */
    /* this can be done first because it takes no "turns" */
    if borg_destroy_floor(st) {
        return true;
    }
    false
}

fn dungeon_viewing_delay(st: &BorgState, screen: &mut dyn crate::screen::Screen) -> bool {
    /* add a short pause to slow the borg down for viewing */
    let delay = i32::from(st.game.delay_factor);
    let cfg_delay = st.cfg(BORG_DELAY_FACTOR);
    let msec = (delay * delay).wrapping_add(cfg_delay.wrapping_mul(cfg_delay));
    screen.delay(msec);
    false
}

fn dungeon_redraw(st: &mut BorgState, screen: &mut dyn crate::screen::Screen) -> bool {
    /* redraw the screen if we need to */
    if st.borg.status.redraw {
        borg_note(&st.log, "#  Redrawing screen.");
        screen.redraw(st);
        st.borg.status.redraw = false;
    }
    false
}

fn dungeon_boredom(st: &BorgState) -> Decision {
    /* Prevent clock overflow */
    if borg_timer(&st.borg, st.borg.time.level) >= 10000 {
        return Decision::goal(st.borg.goal.leaving_fleeing(&st.log, "boredom"));
    }
    Decision::none()
}

fn dungeon_near_monster_type(st: &mut BorgState) -> bool {
    /* am I fighting a unique or a summoner, or scaryguy? */
    let dist = if st.borg.tr(BI_MAXCLEVEL) < 15 {
        i32::from(crate::knowledge::z_info().max_sight)
    } else {
        12
    };
    borg_near_monster_type(st, dist);
    false
}

fn dungeon_stair_scum(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Allow borg to jump back up to town if needed.  He probably fled town
     * because he saw a scaryguy (BSV, SER, Maggot).  Since he is here on depth
     * 1, do a quick check for items near the stairs that I can pick up before
     * returning to town.
     */
    if st.borg.tr(BI_CDEPTH) == 1 && st.borg.goal.fleeing_to_town {
        /* Try to grab a close item while I'm down here */
        if borg_think_stair_scum(st, rng) {
            return true;
        }

        st.borg.goal.start_leaving_fleeing(&st.log, "finish shopping");
    }
    false
}

fn dungeon_bounciness(st: &mut BorgState) -> bool {
    /* check if we need to do something due to bouncing between spots
     * this will set flags to change behavior even if it doesn't force
     * an action */
    if borg_check_bounciness(st) {
        return true;
    }
    false
}

fn dungeon_breeders(st: &mut BorgState) -> bool {
    /* check if we need to do something due to breeders */
    if borg_check_breeders(st) {
        return true;
    }
    false
}

fn dungeon_reset_avoidance(st: &mut BorgState) -> bool {
    /* Reset avoidance */
    if i32::from(st.borg.avoidance) != st.borg.tr(BI_CURHP) {
        /* Reset "avoidance" */
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

        /* Re-calculate danger */
        st.danger.wipe = true;

        /* Forget goals */
    }
    false
}

fn dungeon_leash(st: &BorgState) -> Decision {
    let mut b_j = -1;
    let mut goal = Vec::new();

    /* Keep borg on a short leash */
    if st.stairs.less.num != 0
        && (st.borg.tr(BI_MAXHP) < 30 || st.borg.tr(BI_CLEVEL) < 15)
        && st.borg.tr(BI_CDEPTH) >= st.borg.tr(BI_CLEVEL) - 5
    {
        /* Check for an existing "up stairs" */
        b_j = nearest_up_stair(&st.borg, &st.stairs, b_j);

        let leash = st.borg.tr(BI_CLEVEL).wrapping_mul(3).wrapping_add(14);

        /* Return to the upstair-- too far away? */
        if !st.borg.goal.less && b_j > leash {
            /* Return to Stairs */
            if !st.borg.goal.less {
                /* Note */
                borg_note(&st.log, &format!("# Return to Stair (wandered too far.  Leash: {leash})"));

                /* Start returning */
                goal.push(GoalChange::Less(true));
            }
        }
        /* Clear the flag to Return to the upstair-- we are close enough now */
        else if st.borg.goal.less && b_j < 3 {
            /* Note */
            borg_note(&st.log, "# Close enough to Stair.");

            /* Clear the flag */
            goal.push(GoalChange::Less(false));
            goal.push(GoalChange::Forget);
        }
    }
    Decision::goal(goal)
}

fn dungeon_notice(st: &mut BorgState) -> bool {
    /* examine equipment and swaps */
    borg_notice(st, true);
    false
}

fn dungeon_correct_depth(st: &mut BorgState) -> bool {
    /* Keep borg on a suitable level */
    if st.stairs.less.num != 0 && st.borg.tr(BI_CLEVEL) < 10 && !st.borg.goal.less && {
        let d = st.borg.tr(BI_CDEPTH);
        !prepared_null(st, d)
    } {
        /* Note */
        borg_note(&st.log, "# Needing to get back on correct depth");

        /* Start returning */
        st.borg.goal.set_less(true);

        /* Take stairs */
        if feat_at(&st.cave, st.borg.c.x, st.borg.c.y) == FEAT_LESS && !force_descend(&st.game) {
            borg_execute(&st.cmds, Command::GoUp);
            return true;
        }
    }
    false
}

fn dungeon_light(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** crucial goals ***/

    /* require light-- Special handle for being out of a light source.*/
    if borg_think_dungeon_light(st, rng) {
        return true;
    }
    false
}

fn dungeon_no_retreat_countdown(st: &BorgState) -> Decision {
    /* Decrease the amount of time not allowed to retreat */
    if st.borg.no_retreat > 0 {
        return Decision::change(Change::NoRetreat(st.borg.no_retreat - 1));
    }
    Decision::none()
}

fn dungeon_twitch_flee(st: &BorgState) -> Decision {
    /* if we twitch a lot, time to leave */
    if st.borg.times_twitch > 20 {
        return Decision::goal(vec![GoalChange::Fleeing(true)]);
    }
    Decision::default()
}

fn dungeon_continue_digging(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Important goals ***/

    /* Continue flowing towards good anti-summon grid */
    if borg_flow_old(st, GOAL_DIGGING, rng) {
        return true;
    }
    false
}

fn dungeon_caution(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Try not to die */
    if borg_caution(st, rng) {
        return true;
    }
    false
}

fn dungeon_bad_shape(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** if returning from dungeon in bad shape...***/
    if st.borg.tr(BI_LIGHT) == 0
        || st.borg.tr(BI_ISCUT) != 0
        || st.borg.tr(BI_ISPOISONED) != 0
        || st.borg.tr(BI_FOOD) == 0
    {
        /* First try to wear something */
        if st.borg.tr(BI_LIGHT) == 0 {
            /* attempt to refuel/swap */
            if borg_maintain_light(st) == BorgNeed::MetNeed {
                return true;
            }

            /* wear stuff and see if it glows */
            if borg_wear_stuff(st, rng) {
                return true;
            }
        }

        /* Recover from damage */
        if borg_recover(st, rng) {
            return true;
        }

        /* If full of items, we won't be able to buy stuff, crush stuff */
        if pack_slot_iqty(&st.borg, &st.items, 1) != 0 && borg_drop_hole(st, false) {
            return true;
        }

        if borg_choose_shop(st) {
            if crate::borg_town_live::execute_outside(st) { return true; }
            /* Try and visit a shop, if so desired */
            let shop = i32::from(st.borg.goal.shop);
            if shop >= 0 && borg_flow_shop_entry(st, shop, rng) {
                return true;
            }
        }
    }
    false
}

fn dungeon_must_return_to_town(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* if I must go to town without delay */
    if borg_must_return_to_town(st).is_some() && borg_leave_level(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_learn_spells(st: &mut BorgState) -> bool {
    /* Learn useful spells immediately */
    if borg_play_magic(st, false) {
        return true;
    }
    false
}

fn dungeon_wear_with_digger(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If using a digger, Wear "useful" equipment before fighting monsters */
    if u32::from(st.items.items[inven_wield()].tval) == TV_DIGGING && borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

fn dungeon_wear_empty_handed(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If not using anything, Wear "useful" equipment before fighting monsters
     */
    if st.items.items[inven_wield()].tval == 0 && borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

fn dungeon_kill_corridor(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Dig an anti-summon corridor */
    if borg_flow_kill_corridor(st, rng) {
        return true;
    }
    false
}

fn dungeon_attack(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attack monsters */
    if crate::borg_fight_attack::borg_attack(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_wear_stuff(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Wear things that need to be worn, but try to avoid swap loops */
    /* if (borg_best_stuff()) return true; */
    if borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

fn dungeon_swap_rings(st: &mut BorgState) -> bool {
    if borg_swap_rings(st) {
        return true;
    }
    false
}

fn dungeon_wear_rings(st: &mut BorgState) -> bool {
    if borg_wear_rings(st) {
        return true;
    }
    false
}

fn dungeon_continue_take_first(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

fn dungeon_take_close_5(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    if borg_flow_take(st, true, 5, rng) {
        return true;
    }
    false
}

fn dungeon_repair_rings(st: &mut BorgState) -> bool {
    /* Remove "backwards" rings */
    /* Only do this in Stores to avoid loops     if (borg_swap_rings()) return
     * (true); */

    /* Repair "backwards" rings */
    if borg_wear_rings(st) {
        return true;
    }
    false
}

fn dungeon_remove_stuff(st: &mut BorgState) -> bool {
    /* Remove stuff that is useless or detrimental */
    if borg_remove_stuff(st) {
        return true;
    }
    false
}

fn dungeon_dump_quiver(st: &mut BorgState) -> bool {
    if borg_dump_quiver(st) {
        return true;
    }
    false
}

fn dungeon_check_light(st: &mut BorgState) -> bool {
    /* Check the light */
    if borg_check_light(st) {
        return true;
    }
    false
}

fn dungeon_continue_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing to a safe grid on which I may recover */
    if borg_flow_old(st, GOAL_RECOVER, rng) {
        return true;
    }
    false
}

fn dungeon_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Recover from damage */
    if borg_recover(st, rng) {
        return true;
    }
    false
}

fn dungeon_flow_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to find a grid which is safe and I can recover on it.  This
     * should work closely with borg_recover. */
    if borg_flow_recover(st, 50, rng) {
        return true;
    }
    false
}

fn dungeon_perma_spell(st: &mut BorgState) -> bool {
    /* Perform "cool" perma spells */
    if borg_perma_spell(st) {
        return true;
    }
    false
}

fn dungeon_stair_hug(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Try to stick close to stairs if weak */
    if st.borg.tr(BI_CLEVEL) < 10
        && st.borg.tr(BI_MAXSP) != 0
        && st.borg.tr(BI_CURSP) == 0
        && st.borg.no_rest_prep <= 1
        && !st.borg.temp.bless
        && !st.borg.temp.hero
        && !st.borg.temp.berserk
        && !st.borg.temp.fastcast
        && !st.game.has(PF_COMBAT_REGEN)
    {
        if st.borg.tr(BI_CDEPTH) != 0 {
            /* Check for an existing "up stairs" */
            let mut tmp_i = 0;
            while tmp_i < i32::from(st.stairs.less.num) {
                let x = st.stairs.less.x[tmp_i as usize];
                let y = st.stairs.less.y[tmp_i as usize];
                tmp_i += 1;

                /* Not on a stair */
                if st.borg.c.y != y || st.borg.c.x != x {
                    continue;
                }

                /* I am standing on a stair */

                /* reset the goal_less flag */
                st.borg.goal.set_less(false);

                /* if not dangerous, wait here */
                if borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false) == 0 {
                    /* rest here a moment */
                    borg_note(&st.log, "# Resting on stair to gain Mana.");
                    borg_execute(&st.cmds, Command::Hold);
                    return true;
                }
            }
        } else
        /* in town */
        {
            /* Check for an existing "dn stairs" */
            let mut tmp_i = 0;
            while tmp_i < i32::from(st.stairs.more.num) {
                let x = st.stairs.more.x[tmp_i as usize];
                let y = st.stairs.more.y[tmp_i as usize];
                tmp_i += 1;

                /* Not on a stair */
                if st.borg.c.y != y || st.borg.c.x != x {
                    continue;
                }

                /* I am standing on a stair */

                /* if not dangerous, wait here */
                if borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false) == 0 {
                    /* rest here a moment */
                    borg_note(&st.log, "# Resting on town stair to gain Mana.");
                    borg_execute(&st.cmds, Command::Hold);
                    return true;
                }
            }
        }

        /* In town, standing on stairs, sit tight */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, true, rng) {
            borg_note(&st.log, "# Looking for stairs. Stair hugging.");
            return true;
        }
    }
    false
}

fn dungeon_broke_in_town(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If in town and have no money, and nothing to sell,
     * then do not stay in town, its too dangerous.
     */
    if st.borg.tr(BI_CDEPTH) == 0
        && st.borg.tr(BI_CLEVEL) < 6
        && st.borg.tr(BI_GOLD) < 10
        && borg_count_sell(st) < 5
    {
        borg_note(&st.log, "# Nothing to sell in town (leaving).");
        st.borg.goal.set_leaving(true);

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs down */
        if borg_flow_stair_more(st, GOAL_FLEE, false, false, rng) {
            return true;
        }
    }
    false
}

fn dungeon_return_to_stair(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Flee the level XXX XXX XXX ***/

    /* Return to Stairs, but not use them */
    if st.borg.goal.less {
        /* Continue fleeing to stair */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary && borg_flow_stair_both(st, GOAL_FLEE, false, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_less, Fleeing.");
            return true;
        }
    }
    false
}

fn dungeon_flee_level(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flee the level */
    if st.borg.goal.fleeing && st.borg.goal.recalling == 0 {
        /* Take the next stairs */
        st.borg.stair_more = true;
        st.borg.stair_less = true;
        if force_descend(&st.game) {
            st.borg.stair_less = false;
        }

        borg_note(&st.log, "# Fleeing and leaving the level. (Looking for any stair)");

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary && borg_flow_stair_both(st, GOAL_FLEE, false, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false, rng) {
            borg_note(&st.log, "# Looking for stairs. Fleeing.");
            return true;
        }

        /* Try to find some stairs down */
        if borg_flow_stair_more(st, GOAL_FLEE, false, false, rng) {
            return true;
        }
    }
    false
}

fn dungeon_morgoth_glyph(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flee to a safe Morgoth grid if appropriate */
    if st.borg.tr(BI_KING) == 0
        && st.borg.near.morgoth
        && !st.borg.morgoth_position
        && (st.borg.tr(BI_AGLYPH) >= 10
            && (st.borg.tr(BI_ISBLIND) == 0 && st.borg.tr(BI_ISCONFUSED) == 0))
    {
        /* Continue flowing towards good morgoth grid */
        if borg_flow_old(st, GOAL_MISC, rng) {
            return true;
        }

        /* Attempt to locate a good Glyphed grid */
        if borg_flow_glyph(st, rng) {
            return true;
        }

        /* Have the borg excavate the dungeon with Stone to Mud */
    }
    false
}

fn dungeon_continue_take_near(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

fn dungeon_take_near_5(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    if borg_flow_take(st, false, 5, rng) {
        return true;
    }
    false
}

fn dungeon_vein_near_5(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if borg_flow_vein(st, true, 5, rng) {
        return true;
    }
    false
}

fn dungeon_continue_kill_near(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards (the hopefully close) monsters */
    if borg_flow_old(st, GOAL_KILL, rng) {
        return true;
    }
    false
}

fn dungeon_kill_near_20(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close monster */
    if borg_flow_kill(st, true, 20, rng) {
        return true;
    }
    false
}

fn dungeon_continue_take_mid(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

fn dungeon_take_mid_10(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    if borg_flow_take(st, false, 10, rng) {
        return true;
    }
    false
}

fn dungeon_vein_mid_10(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if borg_flow_vein(st, false, 10, rng) {
        return true;
    }
    false
}

fn dungeon_continue_kill(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards monsters */
    if borg_flow_old(st, GOAL_KILL, rng) {
        return true;
    }
    false
}

fn dungeon_continue_vault_first(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue towards a vault */
    if borg_flow_old(st, GOAL_VAULT, rng) {
        return true;
    }
    false
}

fn dungeon_kill_aim(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a viewable monster and line up a shot on him */
    if borg_flow_kill_aim(st, true, rng) {
        return true;
    }
    false
}

fn dungeon_use_things(st: &mut BorgState) -> bool {
    /*** Deal with inventory objects ***/

    /* check for anything that should be inscribed */
    /* if (borg_inscribe_food()) return true; */

    /* Use things */
    if borg_use_things(st) {
        return true;
    }
    false
}

fn dungeon_test_stuff(st: &mut BorgState) -> bool {
    /* Identify unknown things */
    if borg_test_stuff(st) {
        return true;
    }
    false
}

fn dungeon_enchant(st: &mut BorgState) -> bool {
    /* Enchant things */
    if borg_enchanting(st) {
        return true;
    }
    false
}

fn dungeon_recharge(st: &mut BorgState) -> bool {
    /* Recharge things */
    if borg_recharging(st) {
        return true;
    }
    false
}

fn dungeon_drop_junk(st: &mut BorgState) -> bool {
    /* Drop junk */
    if borg_drop_junk(st) {
        return true;
    }
    false
}

fn dungeon_drop_hole(st: &mut BorgState) -> bool {
    /* Drop items to make space */
    if borg_drop_hole(st, false) {
        return true;
    }
    false
}

fn dungeon_drop_slow(st: &mut BorgState) -> bool {
    /* Drop items if we are slow */
    if borg_drop_slow(st) {
        return true;
    }
    false
}

fn dungeon_continue_take_far(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Flow towards objects ***/

    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

fn dungeon_take_far_250(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a (viewable) object */
    if borg_flow_take(st, true, 250, rng) {
        return true;
    }
    false
}

fn dungeon_vein_far_250(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if borg_flow_vein(st, true, 250, rng) {
        return true;
    }
    false
}

fn dungeon_leave_level_goal(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Leave the level XXX XXX XXX ***/

    /* Leave the level */
    if (st.borg.goal.leaving && st.borg.goal.recalling == 0 && st.borg.mon.unique == 0)
        || borg_trip::legacy_sale_hold(st)
    {
        if st.borg.ready_morgoth == 0 && !force_descend(&st.game) {
            borg_note(&st.log, "# Fleeing and leaving the level (Looking for Up Stair).");
            st.borg.stair_less = true;
        }

        /* Only go down if fleeing or prepared. */
        let d = st.borg.tr(BI_CDEPTH) + 1;
        if prepared_null(st, d) {
            st.borg.stair_more = true;
        }

        /* Continue leaving the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if st.borg.stair_less && borg_flow_stair_less(st, GOAL_FLEE, false, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_Leaving.");

            return true;
        }

        /* Only go up if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            st.borg.stair_more = false;
        }

        /* Try to find some stairs down */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, false, rng) {
            return true;
        }
    }
    false
}

fn dungeon_power_dive(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Power dive if I am playing too shallow
     * This is also seen in leave_level().  If
     * this formula is modified here, change it
     * in leave_level too.
     */
    if st.borg.tr(BI_CDEPTH) != 0
        && {
            let d = st.borg.tr(BI_CDEPTH) + 5;
            prepared_null(st, d)
        }
        && !st.borg.stair_less
    {
        /* Take next stairs */
        st.borg.stair_more = true;

        /* Continue leaving the level */
        if borg_flow_old(st, GOAL_BORE, rng) {
            return true;
        }

        /* No down if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            st.borg.stair_more = false;
        }

        /* Attempt to use those stairs */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_BORE, true, false, rng) {
            /* Leave a note */
            borg_note(&st.log, "# Powerdiving.");
            return true;
        }
    }
    false
}

fn dungeon_continue_misc(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Exploration ***/

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_MISC, rng) {
        return true;
    }
    false
}

fn dungeon_continue_dark(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_DARK, rng) {
        return true;
    }
    false
}

fn dungeon_continue_xtra(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_XTRA, rng) {
        return true;
    }
    false
}

fn dungeon_continue_bore(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_BORE, rng) {
        return true;
    }
    false
}

fn dungeon_continue_vault(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if borg_flow_old(st, GOAL_VAULT, rng) {
        return true;
    }
    false
}

fn dungeon_vault(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Explore the dungeon ***/

    if st.borg.status.vault {
        /* Chase close monsters */
        if borg_flow_kill(st, false, i32::from(crate::knowledge::z_info().max_range) + 1, rng) {
            return true;
        }

        /* Chase close objects */
        if borg_flow_take(st, false, 35, rng) {
            return true;
        }
        if borg_flow_vein(st, false, 35, rng) {
            return true;
        }

        /* Excavate a vault safely */
        if borg_excavate_vault(st, i32::from(crate::knowledge::z_info().max_range) - 2) {
            return true;
        }

        /* Find a vault to excavate */
        if borg_flow_vault(st, 35, rng) {
            return true;
        }

        /* Explore close interesting grids */
        if borg_flow_dark(st, true, rng) {
            return true;
        }
    }
    false
}

fn dungeon_kill_old(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Chase old monsters */
    if borg_flow_kill(st, false, 250, rng) {
        return true;
    }
    false
}

fn dungeon_take_old(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Chase old objects */
    if borg_flow_take(st, false, 250, rng) {
        return true;
    }
    false
}

fn dungeon_vein_old(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if borg_flow_vein(st, false, 250, rng) {
        return true;
    }
    false
}

fn dungeon_dark_close(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Explore interesting grids */
    if borg_flow_dark(st, true, rng) {
        return true;
    }
    false
}

fn dungeon_leave_level_unless_scumming(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Leave the level (if needed) */
    if st.borg.tr(BI_GOLD) < st.cfg(BORG_MONEY_SCUM_AMOUNT)
        && st.cfg(BORG_MONEY_SCUM_AMOUNT) != 0
        && st.borg.tr(BI_CDEPTH) == 0
        && st.borg.tr(BI_LIGHT) != 0
    {
        /* Stay in town and scum for money after shopping */
    } else if borg_leave_level(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_dark_far(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Explore interesting grids */
    if borg_flow_dark(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_visit_shops(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Deal with shops ***/

    /* Visit the shops */
    if borg_choose_shop(st) {
        if crate::borg_town_live::execute_outside(st) { return true; }
        /* Try and visit a shop, if so desired */
        let shop = i32::from(st.borg.goal.shop);
        if shop >= 0 && borg_flow_shop_entry(st, shop, rng) {
            return true;
        }
    }
    false
}

fn dungeon_play_magic(st: &mut BorgState) -> bool {
    /*** Leave the Level ***/

    /* Study/Test boring spells/prayers */
    if !st.borg.goal.fleeing && borg_play_magic(st, true) {
        return true;
    }
    false
}

fn dungeon_door_light_first(st: &mut BorgState) -> bool {
    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }
    false
}

fn dungeon_spastic_close(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Search for secret doors */
    if borg_flow_spastic(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_kill_direct_first(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flow directly to a monster if not able to be spastic */
    if borg_flow_kill_direct(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_wear_recharge(st: &mut BorgState) -> bool {
    /* Recharge items before leaving the level */
    if borg_wear_recharge(st) {
        return true;
    }
    false
}

fn dungeon_leave_level_or_scum(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Leave the level (if possible) */
    if st.borg.tr(BI_GOLD) < st.cfg(BORG_MONEY_SCUM_AMOUNT)
        && st.cfg(BORG_MONEY_SCUM_AMOUNT) != 0
        && st.borg.tr(BI_CDEPTH) == 0
        && st.borg.tr(BI_LIGHT) != 0
        && st.cfg(BORG_PLAYS_RISKY) == 0
    /* risky borgs are in a hurry */
    {
        /* Stay in town, scum for money now that shopping is done. */
        if borg_money_scum(st, rng) {
            return true;
        }
    } else if borg_leave_level(st, true, rng) {
        return true;
    }
    false
}

fn dungeon_door_light(st: &mut BorgState) -> bool {
    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }
    false
}

fn dungeon_spastic(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Search for secret doors */
    if borg_flow_spastic(st, true, rng) {
        return true;
    }
    false
}

fn dungeon_kill_direct(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flow directly to a monster if not able to be spastic */
    if borg_flow_kill_direct(st, false, rng) {
        return true;
    }
    false
}

fn dungeon_wait_for_recall(st: &BorgState) -> bool {
    /*** Wait for recall ***/

    /* Wait for recall, unless in danger */
    if st.borg.goal.recalling != 0
        && borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false) <= 0
    {
        /* Take note */
        borg_note(&st.log, "# Waiting for Recall...");

        /* Rest until done */
        borg_execute(&st.cmds, Command::RestTurns(9));

        /* Done */
        return true;
    }
    false
}

fn dungeon_reset_stale_level(st: &BorgState) -> Decision {
    /*** Nothing to do ***/

    /* Twitching in town can be fatal.  Really he should not become twitchy
     * but sometimes he cant recall to the dungeon and that may induce the
     * twitchy behavior.  So we reset the level if this happens.  That will
     * force him to go shopping all over again.
     */
    if (st.borg.tr(BI_CDEPTH) == 0 && borg_timer(&st.borg, st.borg.time.level) > 800)
        || borg_timer(&st.borg, st.borg.time.level) > 28000
    {
        return Decision::change(Change::ResetLevel);
    }
    Decision::none()
}

fn dungeon_no_retreat_5(_st: &BorgState) -> Decision {
    /* Set a flag that the borg is  not allowed to retreat for 5 rounds */
    Decision::change(Change::NoRetreat(5))
}

fn dungeon_boost_bravery_1(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Boost slightly */
    let to = st.borg.tr(BI_CURHP).wrapping_mul(2);
    if i32::from(st.borg.avoidance) < to && boost_bravery(st, 1, to, |_| {}, rng) {
        return true;
    }
    false
}

fn dungeon_count_twitch_phase(_st: &BorgState) -> Decision {
    /* try phase before boosting bravery further and acting goofy */
    Decision::change(Change::CountTwitch)
}

fn dungeon_twitch_phase(st: &mut BorgState) -> bool {
    /* Phase to get out of being twitchy up to 3 times per level. */
    if st.borg.times_twitch < 3 {
        borg_note(&st.log, "# Considering Phase (twitchy)");

        /* Phase */
        if borg_allow_teleport(&st.borg, &st.game)
            && (borg_spell(st, PHASE_DOOR)
                || {
                    let act = st.act.tele_phase;
                    borg_activate_item(st, act)
                }
                || {
                    let sv = st.item_val.sv_scroll_phase_door;
                    borg_read_scroll(st, sv)
                }
                || borg_dimension_door(st, 90)
                || borg_spell(st, TELEPORT_SELF)
                || borg_spell(st, PORTAL)
                || borg_shadow_shift(st, 90))
        {
            /* Success */
            return true;
        }
    }
    false
}

fn dungeon_no_retreat_10(_st: &BorgState) -> Decision {
    /* Set a flag that the borg is not allowed */
    /*  to retreat for 10 rounds */
    Decision::change(Change::NoRetreat(10))
}

fn dungeon_boost_bravery_2(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Boost some more */
    let to = st.borg.tr(BI_MAXHP).wrapping_mul(4);
    if i32::from(st.borg.avoidance) < to && boost_bravery(st, 2, to, |_| {}, rng) {
        return true;
    }
    false
}

fn dungeon_boost_bravery_3(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Boost a lot */
    if st.borg.avoidance < 30000
        && boost_bravery(st, 3, 30000, |st| {
            /* Reset multiple factors to jumpstart the borg */
            st.borg.mon.unique = 0;
            st.borg.mon.scary = false;

            /* reset our breeder flag */
            st.borg.near.breeder = false;

            /* Forget goals */
            st.borg.goal.forget();

            /* Cannot rise past town */
            if st.borg.tr(BI_CDEPTH) == 0 {
                st.borg.goal.set_rising(false);
            }

            /* Assume not ignoring monsters */
            st.borg.goal.set_ignoring(false);

            /* No known stairs */
            st.stairs.less.num = 0;
            st.stairs.more.num = 0;

            /* No known glyph */
            st.glyph.track.num = 0;

            /* No known steps */
            st.flow.track_step.num = 0;

            /* No known doors */
            st.flow.track_door.num = 0;

            /* No known doors */
            st.flow.track_closed.num = 0;

            /* No mineral veins */
            st.flow_misc.track_vein.num = 0;

            /* No objects here */
            st.takes.cnt = 0;
            st.takes.nxt = 1;
        }, rng)
    {
        return true;
    }
    false
}

fn dungeon_count_twitch_teleport(_st: &BorgState) -> Decision {
    /* try teleporting before acting goofy */
    Decision::change(Change::CountTwitch)
}

fn dungeon_twitch_teleport(st: &mut BorgState) -> bool {
    /* Teleport to get out of being twitchy up to 5 times per level. */
    if st.borg.times_twitch < 5 {
        /* Teleport */
        if borg_allow_teleport(&st.borg, &st.game)
            && (borg_dimension_door(st, 90)
                || borg_spell(st, TELEPORT_SELF)
                || borg_spell(st, PORTAL)
                || borg_shadow_shift(st, 90)
                || {
                    let sv = st.item_val.sv_staff_teleportation;
                    borg_use_staff(st, sv)
                }
                || {
                    let sv = st.item_val.sv_scroll_teleport;
                    borg_read_scroll(st, sv)
                }
                || {
                    let sv = st.item_val.sv_scroll_teleport_level;
                    borg_read_scroll(st, sv)
                }
                || {
                    let act = st.act.tele_level;
                    borg_activate_item(st, act)
                })
        {
            /* Success */
            borg_note(&st.log, "# Teleport (twitchy)");
            return true;
        }
    }
    false
}

fn dungeon_twitch_recall(st: &mut BorgState) -> bool {
    /* Recall to town */
    if st.borg.tr(BI_CDEPTH) != 0 && borg_recall(st) {
        /* Note */
        borg_note(&st.log, "# Recalling (twitchy)");

        /* Success */
        return true;
    }
    false
}

fn dungeon_jumpstart(st: &mut BorgState) -> bool {
    /* Reset multiple factors to jumpstart the borg */
    st.borg.mon.unique = 0;
    st.borg.mon.scary = false;

    /* reset our breeder flag */
    st.borg.near.breeder = false;

    /* No objects here */
    st.takes.cnt = 0;
    st.takes.nxt = 1;

    /* No monsters here */
    st.kills.cnt = 0;
    st.kills.nxt = 1;
    false
}

fn dungeon_dig_to_center(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to dig to the center of the dungeon */
    if borg_flow_kill_direct(st, true, rng) {
        return true;
    }
    false
}

fn dungeon_twitchy(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Twitch around */
    if borg_twitchy(st, rng) {
        return true;
    }
    false
}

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
        crate::test_state::add_monster(&mut st, crate::test_tables::GRIP, 51, 30, 25, true);
        // Grip's danger (8) is far below the Borg's avoidance (its 100
        // hit points): it hits Grip, to the east.
        let (name, cmds) = test_acting(&mut st, 1);
        assert_eq!((name, cmds), (Some("attack"), vec![Command::Alter(crate::borg_types::Dir(6))]));
    }

    #[test]
    fn the_borg_backs_away_from_a_floating_eye() {
        let mut st = crate::test_state::warrior_in_a_room();
        crate::test_state::add_monster(&mut st, crate::test_tables::FLOATING_EYE, 51, 30, 11, true);
        // Its paralysing gaze (danger 200) is above the avoidance: caution,
        // before the attack, backs away out of its reach.
        let (name, cmds) = test_acting(&mut st, 1);
        assert_eq!((name, cmds), (Some("caution"), vec![Command::Move(crate::borg_types::Dir(7))]));
    }

    #[test]
    fn a_sleeping_cave_spider_two_grids_away() {
        let mut st = crate::test_state::warrior_in_a_room();
        crate::test_state::add_monster(&mut st, crate::test_tables::CAVE_SPIDER, 52, 30, 7, false);
        // Out of reach of a blow, and asleep: the Borg leaves it be and
        // searches the room's walls, as in the empty room.
        let (name, cmds) = test_acting(&mut st, 1);
        let expected = if cfg!(feature = "vanilla-angband") { ("twitchy", 9) } else { ("spastic", 6) };
        assert_eq!((name, cmds), (Some(expected.0), vec![Command::Move(crate::borg_types::Dir(expected.1))]));
    }
}
