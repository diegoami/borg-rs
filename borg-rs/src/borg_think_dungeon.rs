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
use crate::borg_io::{borg_keypress, borg_note, ESCAPE};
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
    borg_think_stair_scum, wait_for_recall,
};
use crate::borg_think_store::borg_choose_shop;
use crate::borg_trait::borg_notice;
use crate::engine;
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
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::dungeon::{DungeonAction, DungeonPhase, DungeonPlan, FlowGoal};
use crate::track_r::fallback::{BraveryCheck, EscapeAttempt, EscapePlan, EscapeStage};
use crate::track_r::startup::{ClockAction, StartupCheck};
use crate::track_r::dungeon_checks::{Bounce, BounceResponse, BreederResponse, Breeders, DungeonGuard};
use crate::track_r::effects::Effect;
use crate::track_r::navigation::{LeashDecision, RecallWait, StairLeash};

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

/// `TERM_XTRA_DELAY` (ui-term.h)
const TERM_XTRA_DELAY: i32 = 13;

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// A literal key (`'<'`, `'R'`, ...).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `INVEN_WIELD` (`z_info->pack_size`).
fn inven_wield() -> usize {
    usize::from(engine::z_info().pack_size)
}

/// `borg_items[PACK_SLOTS - back].iqty` (`PACK_SLOTS` is
/// `z_info->pack_size - borg.trait[BI_QUIVER_SLOTS]`). A negative index
/// panics (C reads before `borg_items`).
fn pack_slot_iqty(st: &BorgState, back: i32) -> u8 {
    let i = i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS) - back;
    st.items.items[usize::try_from(i).expect("PACK_SLOTS index")].iqty
}

/// `borg_grids[y][x].feat` as a terrain index.
fn feat_at(st: &BorgState, x: i32, y: i32) -> u32 {
    u32::from(st.cave.grid(x, y).feat)
}

/// `OPT(player, birth_force_descend)`
fn force_descend() -> bool {
    engine::player_opt(OPT_birth_force_descend)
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
fn nearest_up_stair(st: &BorgState, mut b_j: i32) -> i32 {
    let t = &st.stairs.less;
    for i in 0..usize::try_from(t.num).unwrap_or(0) {
        /* How far is the nearest stairs */
        let j = engine::distance(st.borg.c, loc { x: t.x[i], y: t.y[i] });

        /* skip the far ones */
        if b_j <= j && b_j != -1 {
            continue;
        }

        /* track it */
        b_j = j;
    }
    b_j
}

/// "Start leaving" and "Start fleeing", each with its note.
fn start_leaving_fleeing(st: &mut BorgState, why: &str) {
    /* Start leaving */
    if !st.borg.goal.leaving {
        /* Note */
        borg_note(st, &format!("# Leaving ({why})"));

        /* Start leaving */
        st.borg.goal.leaving = true;
    }

    /* Start fleeing */
    if !st.borg.goal.fleeing {
        /* Note */
        borg_note(st, &format!("# Fleeing ({why})"));

        /* Start fleeing */
        st.borg.goal.fleeing = true;
    }
}

/// `borg_check_light()` when the last door detection is unset or at least
/// 500 turns old ("Search for secret door via spell before spastic").
fn check_light_for_doors(st: &mut BorgState) -> bool {
    (st.borg.time.detect_doors == 0 || borg_timer(st, st.borg.time.detect_doors) >= 500)
        && borg_check_light(st)
}

/// Perform an action in the dungeon under boosted bravery
///
/// This function is a sub-set of the standard dungeon goals, and is
/// only executed when all of the standard dungeon goals fail, because
/// of excessive danger, or because the level is "bizarre".
fn borg_think_dungeon_brave(st: &mut BorgState) -> bool {
    /*** Local stuff ***/
    let p1 = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);

    /* Try a defense maneuver on 100 */
    if st.borg.tr(BI_CDEPTH) == 100 && borg_defend(st, p1) {
        return true;
    }

    /* Attack monsters */
    if crate::borg_fight_attack::borg_attack(st, true) {
        return true;
    }

    /* Cast a light beam to remove fear of an area */
    if borg_light_beam(st, false) {
        return true;
    }

    /*** Flee (or leave) the level ***/

    /* Take stairs down */
    /* Usable stairs */
    if feat_at(st, st.borg.c.x, st.borg.c.y) == FEAT_MORE {
        /* Take the stairs */
        borg_note(st, "# Fleeing via stairs.");
        borg_keypress(st, key(b'>'));

        /* Success */
        return true;
    }

    /* Return to Stairs, but not use them */
    if st.borg.goal.less {
        /* Continue fleeing to stair */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary
            && st.borg.tr(BI_CDEPTH) == 0
            && borg_flow_stair_both(st, GOAL_FLEE, false)
        {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false) {
            borg_note(st, "# Looking for stairs. Goal_less, brave.");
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

        if force_descend() {
            st.borg.stair_less = false;
        }

        if st.borg.stair_less {
            borg_note(st, "# Fleeing and leaving the level. Brave Thinking.");
        }

        /* Go down if fleeing or prepared. */
        st.borg.stair_more = st.borg.goal.fleeing;
        let d = st.borg.tr(BI_CDEPTH) + 1;
        if prepared_null(st, d) {
            st.borg.stair_more = true;
        }

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs up */
        if st.borg.stair_less && borg_flow_stair_less(st, GOAL_FLEE, false) {
            borg_note(st, "# Looking for stairs. Flee, brave.");
            return true;
        }

        /* Try to find some stairs down */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, true) {
            return true;
        }
    }

    /* Do short looks on special levels */
    if st.borg.status.vault {
        /* Continue flowing towards monsters */
        if borg_flow_old(st, GOAL_KILL) {
            return true;
        }

        /* Find a (viewable) monster */
        if borg_flow_kill(st, true, 35) {
            return true;
        }

        /* Continue flowing towards objects */
        if borg_flow_old(st, GOAL_TAKE) {
            return true;
        }

        /* Find a (viewable) object */
        if borg_flow_take(st, true, 35) {
            return true;
        }
        if borg_flow_vein(st, true, 35) {
            return true;
        }

        /* Continue to dig out a vault */
        if borg_flow_old(st, GOAL_VAULT) {
            return true;
        }

        /* Find a vault to excavate */
        if borg_flow_vault(st, 35) {
            return true;
        }
    }

    /* Continue flowing towards monsters */
    if borg_flow_old(st, GOAL_KILL) {
        return true;
    }

    /* Find a (viewable) monster */
    if borg_flow_kill(st, true, 250) {
        return true;
    }

    /* Continue flowing towards objects */
    if borg_flow_old(st, GOAL_TAKE) {
        return true;
    }

    /* Find a (viewable) object */
    if borg_flow_take(st, true, 250) {
        return true;
    }
    if borg_flow_vein(st, true, 250) {
        return true;
    }

    /*** Exploration ***/

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_MISC) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_DARK) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_XTRA) {
        return true;
    }

    /* Continue flowing (see below) */
    if borg_flow_old(st, GOAL_BORE) {
        return true;
    }

    /*** Explore the dungeon ***/

    /* Explore interesting grids */
    if borg_flow_dark(st, true) {
        return true;
    }

    /* Explore interesting grids */
    if borg_flow_dark(st, false) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /*** Track down old stuff ***/

    /* Chase old objects */
    if borg_flow_take(st, false, 250) {
        return true;
    }
    if borg_flow_vein(st, false, 250) {
        return true;
    }

    /* Chase old monsters */
    if borg_flow_kill(st, false, 250) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /* Attempt to leave the level */
    if borg_leave_level(st, true) {
        return true;
    }

    /* Search for secret doors */
    if borg_flow_spastic(st, true) {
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
fn native_bounce(input: Bounce) -> BounceResponse {
    if input.depth != 0 && (300..=303).contains(&input.count) {
        BounceResponse::ClearGoal
    } else if input.depth != 0 && (500..=503).contains(&input.count) {
        BounceResponse::ForgetTargets
    } else if input.depth != 0 && input.count >= 700 {
        BounceResponse::Leave
    } else {
        BounceResponse::Continue
    }
}

fn borg_check_bounciness(st: &mut BorgState) {
    let input = Bounce { depth: st.borg.tr(BI_CDEPTH), count: st.borg.antibounce_count };
    match track_r::bounce(input, native_bounce) {
        BounceResponse::Continue => {}
        BounceResponse::ClearGoal => st.borg.goal.type_0 = 0,
        BounceResponse::ForgetTargets => {
            let mut index = 1;
            while index < i32::from(st.takes.nxt) {
                borg_delete_take(st, index);
                index += 1;
            }
            st.takes.cnt = 0;
            st.takes.nxt = 1;

            let mut index = 1;
            while index < i32::from(st.kills.nxt) {
                borg_delete_kill(st, index);
                index += 1;
            }
            st.kills.cnt = 0;
            st.kills.nxt = 1;
        }
        BounceResponse::Leave => start_leaving_fleeing(st, "bouncing-borg"),
    }
}

fn native_breeders(input: Breeders) -> BreederResponse {
    let close_doors = input.count >= 3;
    if input.count >= (input.level + 2).min(5) && (input.recall <= 0 || input.level < 35) {
        BreederResponse { close_doors, ignore: !input.ignoring && input.elapsed >= 2500, leave: true }
    } else {
        BreederResponse { close_doors, ignore: false, leave: false }
    }
}

fn borg_check_breeders(st: &mut BorgState) {
    let input = Breeders {
        count: i32::from(st.borg.mon.breeders),
        level: st.borg.tr(BI_CLEVEL),
        recall: st.borg.tr(BI_RECALL),
        ignoring: st.borg.goal.ignoring,
        elapsed: borg_timer(st, st.borg.time.level),
    };
    let response = track_r::breeders(input, native_breeders);
    if response.close_doors {
        st.borg.near.breeder = true;
    }
    if response.ignore {
        borg_note(st, "# Ignoring breeders (no recall)");
        st.borg.goal.ignoring = true;
    }
    if response.leave {
        start_leaving_fleeing(st, "no recall");
    }
}

fn native_dungeon_guard(input: DungeonGuard) -> bool {
    use DungeonGuard::*;
    match input {
        Recovery { light, cut, poisoned, food } => light == 0 || cut || poisoned || food == 0,
        PreventRetreat { remaining } => remaining > 0,
        TwitchFlight { twitches } => twitches > 20,
        ManaStair { level, max_mana, mana, rest_prep, boosted } => {
            level < 10 && max_mana != 0 && mana == 0 && rest_prep <= 1 && !boosted
        }
        SafeStair { danger } => danger == 0,
        TownCannotAffordSupplies { depth, level, gold } => depth == 0 && level < 6 && gold < 10,
        TooLittleToSell { quantity } => quantity < 5,
        Flee { fleeing, recall_pending } => fleeing && !recall_pending,
        Leave { leaving, recall_pending, unique } => leaving && !recall_pending && !unique,
        SeekMorgothPosition { winner, near, at_position, glyphs, blind, confused } => {
            !winner && near && !at_position && glyphs >= 10 && (!blind && !confused)
        }
        MoneyScum { gold, target, depth, light, risky } => {
            gold < target && target != 0 && depth == 0 && light != 0 && !risky
        }
    }
}

/// "Boost bravery": raise `borg.avoidance` to `to`, try
/// `borg_think_dungeon_brave`, then reset the avoidance to the current HP.
/// `before` runs after the danger fields are forgotten and before the
/// brave attempt.
fn boost_bravery(st: &mut BorgState, n: i32, to: i32, before: impl FnOnce(&mut BorgState)) -> bool {
    /* Note */
    let from = st.borg.avoidance;
    borg_note(st, &format!("# Boosting bravery ({n}) from {from} to {to}!"));

    /* Ignore some danger */
    st.borg.avoidance = to as i16;

    /* Forget the danger fields */
    st.danger.wipe = true;

    before(st);

    /* Try anything */
    let done = borg_think_dungeon_brave(st);

    /* Reset "avoidance" */
    st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

    /* Re-calculate danger */
    st.danger.wipe = true;

    /* Done */
    done
}

fn native_bravery_check(input: BraveryCheck) -> bool {
    match input {
        BraveryCheck::RefreshLevel { depth, elapsed } => {
            (depth == 0 && elapsed > 800) || elapsed > 28000
        }
        BraveryCheck::Boost { avoidance, target } => avoidance < target,
        BraveryCheck::TryEscape { stage: EscapeStage::Phase, count } => count < 3,
        BraveryCheck::TryEscape { stage: EscapeStage::Teleport, count } => count < 5,
    }
}

fn native_bravery_escape_plan(stage: EscapeStage) -> EscapePlan {
    use EscapeAttempt::*;
    match stage {
        EscapeStage::Phase => EscapePlan(&[
            PhaseDoor, ActivatePhase, PhaseScroll, DimensionDoor, TeleportSelf, Portal,
            ShadowShift,
        ]),
        EscapeStage::Teleport => EscapePlan(&[
            DimensionDoor, TeleportSelf, Portal, ShadowShift, TeleportStaff, TeleportScroll,
            TeleportLevelScroll, ActivateTeleportLevel,
        ]),
    }
}

fn try_bravery_escape(st: &mut BorgState, stage: EscapeStage) -> bool {
    if !borg_allow_teleport(st) {
        return false;
    }
    let plan = track_r::bravery_escape_plan(stage, native_bravery_escape_plan);
    plan.0.iter().copied().any(|attempt| match attempt {
        EscapeAttempt::PhaseDoor => borg_spell(st, PHASE_DOOR),
        EscapeAttempt::ActivatePhase => borg_activate_item(st, st.act.tele_phase),
        EscapeAttempt::PhaseScroll => borg_read_scroll(st, st.item_val.sv_scroll_phase_door),
        EscapeAttempt::DimensionDoor => borg_dimension_door(st, 90),
        EscapeAttempt::TeleportSelf => borg_spell(st, TELEPORT_SELF),
        EscapeAttempt::Portal => borg_spell(st, PORTAL),
        EscapeAttempt::ShadowShift => borg_shadow_shift(st, 90),
        EscapeAttempt::TeleportStaff => borg_use_staff(st, st.item_val.sv_staff_teleportation),
        EscapeAttempt::TeleportScroll => borg_read_scroll(st, st.item_val.sv_scroll_teleport),
        EscapeAttempt::TeleportLevelScroll => borg_read_scroll(st, st.item_val.sv_scroll_teleport_level),
        EscapeAttempt::ActivateTeleportLevel => borg_activate_item(st, st.act.tele_level),
    })
}

fn native_startup_clock(now: BorgTime) -> ClockAction {
    if (12000..=12025).contains(&now) || (25000..=25025).contains(&now) {
        ClockAction::RefreshLevel
    } else if now >= BORG_TIME_MAX - 3000 {
        ClockAction::ResetClock
    } else {
        ClockAction::Continue
    }
}

fn native_startup_check(input: StartupCheck) -> bool {
    match input {
        StartupCheck::DwellLimit { turns } => turns >= 10000,
        StartupCheck::FullMonsterScan { max_level } => max_level < 15,
        StartupCheck::FinishShopping { depth, fled_town } => depth == 1 && fled_town,
        StartupCheck::ResetAvoidance { avoidance, hp } => avoidance != hp,
        StartupCheck::StairLeash { upstairs, max_hp, level, depth } => {
            upstairs != 0 && (max_hp < 30 || level < 15) && depth >= level - 5
        }
        StartupCheck::RecheckDepth { upstairs, level, returning } => {
            upstairs != 0 && level < 10 && !returning
        }
    }
}

fn native_stair_leash(input: StairLeash) -> LeashDecision {
    if !input.returning && input.distance > input.limit {
        LeashDecision::Return
    } else if input.returning && input.distance < 3 {
        LeashDecision::Clear
    } else {
        LeashDecision::Keep
    }
}

fn native_dungeon_plan(phase: DungeonPhase) -> DungeonPlan {
    use DungeonAction::*;
    use FlowGoal::*;
    DungeonPlan(match phase {
        DungeonPhase::Encounter => &[
            Learn,
            ArmDigger,
            ArmUnarmed,
            DigCorridor,
            Attack,
            Wear,
            SwapRings,
            WearRings,
            Continue(Take),
            Collect { visible: true, range: 5 },
            WearRings,
            RemoveEquipment,
            DumpQuiver,
            CheckLight,
            Continue(Recover),
            RecoverNow,
            FindRecovery(50),
            Buff,
        ],
        DungeonPhase::Resources => &[
            Continue(Take),
            Collect { visible: false, range: 5 },
            Vein { visible: true, range: 5 },
            Continue(Kill),
            Hunt { visible: true, range: 20 },
            Continue(Take),
            Collect { visible: false, range: 10 },
            Vein { visible: false, range: 10 },
            Continue(Kill),
            Continue(Vault),
            Aim,
            UseItems,
            Identify,
            Enchant,
            Recharge,
            DropJunk,
            MakeSpace,
            DropHeavy,
            Continue(Take),
            Collect { visible: true, range: 250 },
            Vein { visible: true, range: 250 },
        ],
        DungeonPhase::ResumeExploration => &[
            Continue(Misc),
            Continue(Dark),
            Continue(Extra),
            Continue(Bore),
            Continue(Vault),
        ],
        DungeonPhase::VaultSearch => &[
            HuntVaultRange,
            Collect { visible: false, range: 35 },
            Vein { visible: false, range: 35 },
            ExcavateVault,
            FindVault(35),
            ExploreNearby,
        ],
        DungeonPhase::DeepSearch => &[
            Hunt { visible: false, range: 250 },
            Collect { visible: false, range: 250 },
            Vein { visible: false, range: 250 },
            ExploreNearby,
        ],
    })
}

fn execute_dungeon_action(st: &mut BorgState, action: DungeonAction) -> bool {
    use DungeonAction::*;
    match action {
        Learn => borg_play_magic(st, false),
        ArmDigger => u32::from(st.items.items[inven_wield()].tval) == TV_DIGGING && borg_wear_stuff(st),
        ArmUnarmed => st.items.items[inven_wield()].tval == 0 && borg_wear_stuff(st),
        DigCorridor => borg_flow_kill_corridor(st),
        Attack => crate::borg_fight_attack::borg_attack(st, false),
        Wear => borg_wear_stuff(st),
        SwapRings => borg_swap_rings(st),
        WearRings => borg_wear_rings(st),
        Continue(goal) => borg_flow_old(st, match goal {
            FlowGoal::Kill => GOAL_KILL,
            FlowGoal::Take => GOAL_TAKE,
            FlowGoal::Misc => GOAL_MISC,
            FlowGoal::Dark => GOAL_DARK,
            FlowGoal::Extra => GOAL_XTRA,
            FlowGoal::Bore => GOAL_BORE,
            FlowGoal::Vault => GOAL_VAULT,
            FlowGoal::Recover => GOAL_RECOVER,
        }),
        Collect { visible, range } => borg_flow_take(st, visible, range),
        RemoveEquipment => borg_remove_stuff(st),
        DumpQuiver => borg_dump_quiver(st),
        CheckLight => borg_check_light(st),
        RecoverNow => borg_recover(st),
        FindRecovery(range) => borg_flow_recover(st, range),
        Buff => borg_perma_spell(st),
        Vein { visible, range } => borg_flow_vein(st, visible, range),
        Hunt { visible, range } => borg_flow_kill(st, visible, range),
        Aim => borg_flow_kill_aim(st, true),
        UseItems => borg_use_things(st),
        Identify => borg_test_stuff(st),
        Enchant => borg_enchanting(st),
        Recharge => borg_recharging(st),
        DropJunk => borg_drop_junk(st),
        MakeSpace => borg_drop_hole(st, false),
        DropHeavy => borg_drop_slow(st),
        HuntVaultRange => borg_flow_kill(st, false, i32::from(engine::z_info().max_range) + 1),
        ExcavateVault => borg_excavate_vault(st, i32::from(engine::z_info().max_range) - 2),
        FindVault(range) => borg_flow_vault(st, range),
        ExploreNearby => borg_flow_dark(st, true),
    }
}

fn run_dungeon_phase(st: &mut BorgState, phase: DungeonPhase) -> bool {
    let actions = track_r::dungeon_plan(phase, native_dungeon_plan).0;
    let succeeded = actions.iter().position(|&action| execute_dungeon_action(st, action));
    track_r::observe(Effect::DungeonPhase {
        phase,
        attempts: succeeded.map_or(actions.len(), |index| index + 1),
        succeeded: succeeded.is_some(),
    });
    succeeded.is_some()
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
pub fn borg_think_dungeon(st: &mut BorgState) -> bool {
    let startup = |input| track_r::startup_check(input, native_startup_check);
    let guard = |input| track_r::dungeon_guard(input, native_dungeon_guard);
    let mut b_j = -1;

    match track_r::startup_clock(st.borg.time.now, native_startup_clock) {
        ClockAction::RefreshLevel => {
            for _ in 0..4 {
                borg_keypress(st, ESCAPE);
            }
            /* Force the Borg to re-explore the level or shop again in town. */
            st.borg.status.old_depth = 126;
            return true;
        }
        ClockAction::ResetClock => {
            st.borg.time.now = 1;
            crate::borg_io::borg_warning(st, "*****WARNING***** Borg Clock Overflow");
        }
        ClockAction::Continue => {}
    }

    /* no longer trying an unknown object */
    st.borg.trying_unknown = false;

    /* if standing on something valueless, destroy it */
    /* this can be done first because it takes no "turns" */
    if borg_destroy_floor(st) {
        return true;
    }

    /* add a short pause to slow the borg down for viewing */
    let delay = i32::from(engine::player_delay_factor());
    let cfg_delay = st.cfg(BORG_DELAY_FACTOR);
    let msec = (delay * delay).wrapping_add(cfg_delay.wrapping_mul(cfg_delay));
    engine::term_xtra(TERM_XTRA_DELAY, msec);

    /* redraw the screen if we need to */
    if st.borg.status.redraw {
        borg_note(st, "#  Redrawing screen.");
        engine::do_cmd_redraw(st);
        st.borg.status.redraw = false;
    }

    /* Prevent clock overflow */
    if startup(StartupCheck::DwellLimit { turns: borg_timer(st, st.borg.time.level) }) {
        start_leaving_fleeing(st, "boredom");
    }

    /* am I fighting a unique or a summoner, or scaryguy? */
    let dist = if startup(StartupCheck::FullMonsterScan { max_level: st.borg.tr(BI_MAXCLEVEL) }) {
        i32::from(engine::z_info().max_sight)
    } else {
        12
    };
    borg_near_monster_type(st, dist);

    /* Allow borg to jump back up to town if needed.  He probably fled town
     * because he saw a scaryguy (BSV, SER, Maggot).  Since he is here on depth
     * 1, do a quick check for items near the stairs that I can pick up before
     * returning to town.
     */
    if startup(StartupCheck::FinishShopping {
        depth: st.borg.tr(BI_CDEPTH),
        fled_town: st.borg.goal.fleeing_to_town,
    }) {
        /* Try to grab a close item while I'm down here */
        if borg_think_stair_scum(st) {
            return true;
        }

        start_leaving_fleeing(st, "finish shopping");
    }

    /* check if we need to do something due to bouncing between spots
     * this will set flags to change behavior even if it doesn't force
     * an action */
    borg_check_bounciness(st);

    /* check if we need to do something due to breeders */
    borg_check_breeders(st);

    /* Reset avoidance */
    if startup(StartupCheck::ResetAvoidance {
        avoidance: i32::from(st.borg.avoidance),
        hp: st.borg.tr(BI_CURHP),
    }) {
        /* Reset "avoidance" */
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

        /* Re-calculate danger */
        st.danger.wipe = true;

        /* Forget goals */
    }

    /* Keep borg on a short leash */
    if startup(StartupCheck::StairLeash {
        upstairs: st.stairs.less.num,
        max_hp: st.borg.tr(BI_MAXHP),
        level: st.borg.tr(BI_CLEVEL),
        depth: st.borg.tr(BI_CDEPTH),
    }) {
        /* Check for an existing "up stairs" */
        b_j = nearest_up_stair(st, b_j);

        let leash = st.borg.tr(BI_CLEVEL).wrapping_mul(3).wrapping_add(14);

        let input = StairLeash { distance: b_j, limit: leash, returning: st.borg.goal.less };
        match track_r::stair_leash(input, native_stair_leash) {
            LeashDecision::Return => {
                borg_note(st, &format!("# Return to Stair (wandered too far.  Leash: {leash})"));
                st.borg.goal.less = true;
            }
            LeashDecision::Clear => {
                borg_note(st, "# Close enough to Stair.");
                st.borg.goal.less = false;
                st.borg.goal.type_0 = 0;
            }
            LeashDecision::Keep => {}
        }
    }

    /* examine equipment and swaps */
    borg_notice(st, true);

    /* Keep borg on a suitable level */
    if startup(StartupCheck::RecheckDepth {
        upstairs: st.stairs.less.num,
        level: st.borg.tr(BI_CLEVEL),
        returning: st.borg.goal.less,
    }) && {
        let d = st.borg.tr(BI_CDEPTH);
        !prepared_null(st, d)
    } {
        /* Note */
        borg_note(st, "# Needing to get back on correct depth");

        /* Start returning */
        st.borg.goal.less = true;

        /* Take stairs */
        if feat_at(st, st.borg.c.x, st.borg.c.y) == FEAT_LESS && !force_descend() {
            borg_keypress(st, key(b'<'));
            return true;
        }
    }

    /*** crucial goals ***/

    /* require light-- Special handle for being out of a light source.*/
    if borg_think_dungeon_light(st) {
        return true;
    }

    /* Decrease the amount of time not allowed to retreat */
    if guard(DungeonGuard::PreventRetreat { remaining: st.borg.no_retreat }) {
        st.borg.no_retreat -= 1;
    }

    /* if we twitch a lot, time to leave */
    if guard(DungeonGuard::TwitchFlight { twitches: st.borg.times_twitch }) {
        st.borg.goal.fleeing = true;
    }

    /*** Important goals ***/

    /* Continue flowing towards good anti-summon grid */
    if borg_flow_old(st, GOAL_DIGGING) {
        return true;
    }

    /* Try not to die */
    if borg_caution(st) {
        return true;
    }

    /*** if returning from dungeon in bad shape...***/
    if guard(DungeonGuard::Recovery {
        light: st.borg.tr(BI_LIGHT),
        cut: st.borg.tr(BI_ISCUT) != 0,
        poisoned: st.borg.tr(BI_ISPOISONED) != 0,
        food: st.borg.tr(BI_FOOD),
    }) {
        /* First try to wear something */
        if st.borg.tr(BI_LIGHT) == 0 {
            /* attempt to refuel/swap */
            if borg_maintain_light(st) == BorgNeed::MetNeed {
                return true;
            }

            /* wear stuff and see if it glows */
            if borg_wear_stuff(st) {
                return true;
            }
        }

        /* Recover from damage */
        if borg_recover(st) {
            return true;
        }

        /* If full of items, we won't be able to buy stuff, crush stuff */
        if pack_slot_iqty(st, 1) != 0 && borg_drop_hole(st, false) {
            return true;
        }

        if borg_choose_shop(st) {
            if crate::borg_town_live::execute_outside(st) { return true; }
            /* Try and visit a shop, if so desired */
            let shop = i32::from(st.borg.goal.shop);
            if shop >= 0 && borg_flow_shop_entry(st, shop) {
                return true;
            }
        }
    }

    /* if I must go to town without delay */
    if borg_must_return_to_town(st).is_some() && borg_leave_level(st, false) {
        return true;
    }

    if run_dungeon_phase(st, DungeonPhase::Encounter) {
        return true;
    }

    /* Try to stick close to stairs if weak */
    if guard(DungeonGuard::ManaStair {
        level: st.borg.tr(BI_CLEVEL),
        max_mana: st.borg.tr(BI_MAXSP),
        mana: st.borg.tr(BI_CURSP),
        rest_prep: st.borg.no_rest_prep,
        boosted: st.borg.temp.bless || st.borg.temp.hero || st.borg.temp.berserk || st.borg.temp.fastcast,
    }) && !engine::player_has(PF_COMBAT_REGEN) {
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
                st.borg.goal.less = false;

                /* if not dangerous, wait here */
                let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
                if guard(DungeonGuard::SafeStair { danger }) {
                    /* rest here a moment */
                    borg_note(st, "# Resting on stair to gain Mana.");
                    borg_keypress(st, key(b','));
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
                let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
                if guard(DungeonGuard::SafeStair { danger }) {
                    /* rest here a moment */
                    borg_note(st, "# Resting on town stair to gain Mana.");
                    borg_keypress(st, key(b','));
                    return true;
                }
            }
        }

        /* In town, standing on stairs, sit tight */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, true) {
            borg_note(st, "# Looking for stairs. Stair hugging.");
            return true;
        }
    }

    /* If in town and have no money, and nothing to sell,
     * then do not stay in town, its too dangerous.
     */
    if guard(DungeonGuard::TownCannotAffordSupplies {
        depth: st.borg.tr(BI_CDEPTH),
        level: st.borg.tr(BI_CLEVEL),
        gold: st.borg.tr(BI_GOLD),
    }) && guard(DungeonGuard::TooLittleToSell { quantity: borg_count_sell(st) }) {
        borg_note(st, "# Nothing to sell in town (leaving).");
        st.borg.goal.leaving = true;

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs down */
        if borg_flow_stair_more(st, GOAL_FLEE, false, false) {
            return true;
        }
    }

    /*** Flee the level XXX XXX XXX ***/

    /* Return to Stairs, but not use them */
    if st.borg.goal.less {
        /* Continue fleeing to stair */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary && borg_flow_stair_both(st, GOAL_FLEE, false) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false) {
            borg_note(st, "# Looking for stairs. Goal_less, Fleeing.");
            return true;
        }
    }

    /* Flee the level */
    if guard(DungeonGuard::Flee {
        fleeing: st.borg.goal.fleeing,
        recall_pending: st.borg.goal.recalling != 0,
    }) {
        /* Take the next stairs */
        st.borg.stair_more = true;
        st.borg.stair_less = true;
        if force_descend() {
            st.borg.stair_less = false;
        }

        borg_note(st, "# Fleeing and leaving the level. (Looking for any stair)");

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs */
        if st.borg.mon.scary && borg_flow_stair_both(st, GOAL_FLEE, false) {
            return true;
        }

        /* Try to find some stairs up */
        if borg_flow_stair_less(st, GOAL_FLEE, false) {
            borg_note(st, "# Looking for stairs. Fleeing.");
            return true;
        }

        /* Try to find some stairs down */
        if borg_flow_stair_more(st, GOAL_FLEE, false, false) {
            return true;
        }
    }

    /* Flee to a safe Morgoth grid if appropriate */
    if guard(DungeonGuard::SeekMorgothPosition {
        winner: st.borg.tr(BI_KING) != 0,
        near: st.borg.near.morgoth,
        at_position: st.borg.morgoth_position,
        glyphs: st.borg.tr(BI_AGLYPH),
        blind: st.borg.tr(BI_ISBLIND) != 0,
        confused: st.borg.tr(BI_ISCONFUSED) != 0,
    }) {
        /* Continue flowing towards good morgoth grid */
        if borg_flow_old(st, GOAL_MISC) {
            return true;
        }

        /* Attempt to locate a good Glyphed grid */
        if borg_flow_glyph(st) {
            return true;
        }

        /* Have the borg excavate the dungeon with Stone to Mud */
    }

    if run_dungeon_phase(st, DungeonPhase::Resources) {
        return true;
    }

    /*** Leave the level XXX XXX XXX ***/

    /* Leave the level */
    if guard(DungeonGuard::Leave {
        leaving: st.borg.goal.leaving,
        recall_pending: st.borg.goal.recalling != 0,
        unique: st.borg.mon.unique != 0,
    }) || borg_trip::legacy_sale_hold(st) {
        if st.borg.ready_morgoth == 0 && !force_descend() {
            borg_note(st, "# Fleeing and leaving the level (Looking for Up Stair).");
            st.borg.stair_less = true;
        }

        /* Only go down if fleeing or prepared. */
        let d = st.borg.tr(BI_CDEPTH) + 1;
        if prepared_null(st, d) {
            st.borg.stair_more = true;
        }

        /* Continue leaving the level */
        if borg_flow_old(st, GOAL_FLEE) {
            return true;
        }

        /* Try to find some stairs up */
        if st.borg.stair_less && borg_flow_stair_less(st, GOAL_FLEE, false) {
            borg_note(st, "# Looking for stairs. Goal_Leaving.");

            return true;
        }

        /* Only go up if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            st.borg.stair_more = false;
        }

        /* Try to find some stairs down */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, false) {
            return true;
        }
    }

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
        if borg_flow_old(st, GOAL_BORE) {
            return true;
        }

        /* No down if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            st.borg.stair_more = false;
        }

        /* Attempt to use those stairs */
        if st.borg.stair_more && borg_flow_stair_more(st, GOAL_BORE, true, false) {
            /* Leave a note */
            borg_note(st, "# Powerdiving.");
            return true;
        }
    }

    if run_dungeon_phase(st, DungeonPhase::ResumeExploration) {
        return true;
    }

    if st.borg.status.vault && run_dungeon_phase(st, DungeonPhase::VaultSearch) {
        return true;
    }

    if run_dungeon_phase(st, DungeonPhase::DeepSearch) {
        return true;
    }

    /* Leave the level (if needed) */
    if guard(DungeonGuard::MoneyScum {
        gold: st.borg.tr(BI_GOLD),
        target: st.cfg(BORG_MONEY_SCUM_AMOUNT),
        depth: st.borg.tr(BI_CDEPTH),
        light: st.borg.tr(BI_LIGHT),
        risky: false,
    }) {
        /* Stay in town and scum for money after shopping */
    } else if borg_leave_level(st, false) {
        return true;
    }

    /* Explore interesting grids */
    if borg_flow_dark(st, false) {
        return true;
    }

    /*** Deal with shops ***/

    /* Visit the shops */
    if borg_choose_shop(st) {
        if crate::borg_town_live::execute_outside(st) { return true; }
        /* Try and visit a shop, if so desired */
        let shop = i32::from(st.borg.goal.shop);
        if shop >= 0 && borg_flow_shop_entry(st, shop) {
            return true;
        }
    }

    /*** Leave the Level ***/

    /* Study/Test boring spells/prayers */
    if !st.borg.goal.fleeing && borg_play_magic(st, true) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /* Search for secret doors */
    if borg_flow_spastic(st, false) {
        return true;
    }

    /* Flow directly to a monster if not able to be spastic */
    if borg_flow_kill_direct(st, false) {
        return true;
    }

    /* Recharge items before leaving the level */
    if borg_wear_recharge(st) {
        return true;
    }

    /* Leave the level (if possible) */
    if guard(DungeonGuard::MoneyScum {
        gold: st.borg.tr(BI_GOLD),
        target: st.cfg(BORG_MONEY_SCUM_AMOUNT),
        depth: st.borg.tr(BI_CDEPTH),
        light: st.borg.tr(BI_LIGHT),
        risky: st.cfg(BORG_PLAYS_RISKY) != 0,
    }) {
        /* Stay in town, scum for money now that shopping is done. */
        if borg_money_scum(st) {
            return true;
        }
    } else if borg_leave_level(st, true) {
        return true;
    }

    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }

    /* Search for secret doors */
    if borg_flow_spastic(st, true) {
        return true;
    }

    /* Flow directly to a monster if not able to be spastic */
    if borg_flow_kill_direct(st, false) {
        return true;
    }

    /*** Wait for recall ***/

    if st.borg.goal.recalling != 0 {
        let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
        if wait_for_recall(st, RecallWait::SafeGrid { danger }) {
            return true;
        }
    }

    /*** Nothing to do ***/

    let bravery = |input| track_r::bravery_check(input, native_bravery_check);

    /* Twitching in town can be fatal.  Really he should not become twitchy
     * but sometimes he cant recall to the dungeon and that may induce the
     * twitchy behavior.  So we reset the level if this happens.  That will
     * force him to go shopping all over again.
     */
    if bravery(BraveryCheck::RefreshLevel {
        depth: st.borg.tr(BI_CDEPTH),
        elapsed: borg_timer(st, st.borg.time.level),
    }) {
        st.borg.status.old_depth = 126;
    }

    /* Set a flag that the borg is  not allowed to retreat for 5 rounds */
    st.borg.no_retreat = 5;

    /* Boost slightly */
    let to = st.borg.tr(BI_CURHP).wrapping_mul(2);
    if bravery(BraveryCheck::Boost { avoidance: i32::from(st.borg.avoidance), target: to })
        && boost_bravery(st, 1, to, |_| {})
    {
        return true;
    }

    /* try phase before boosting bravery further and acting goofy */
    st.borg.times_twitch = st.borg.times_twitch.wrapping_add(1);

    /* Phase to get out of being twitchy up to 3 times per level. */
    if bravery(BraveryCheck::TryEscape { stage: EscapeStage::Phase, count: st.borg.times_twitch }) {
        borg_note(st, "# Considering Phase (twitchy)");

        if try_bravery_escape(st, EscapeStage::Phase) {
            return true;
        }
    }

    /* Set a flag that the borg is not allowed */
    /*  to retreat for 10 rounds */
    st.borg.no_retreat = 10;

    /* Boost some more */
    let to = st.borg.tr(BI_MAXHP).wrapping_mul(4);
    if bravery(BraveryCheck::Boost { avoidance: i32::from(st.borg.avoidance), target: to })
        && boost_bravery(st, 2, to, |_| {})
    {
        return true;
    }

    /* Boost a lot */
    if bravery(BraveryCheck::Boost { avoidance: i32::from(st.borg.avoidance), target: 30000 })
        && boost_bravery(st, 3, 30000, |st| {
            /* Reset multiple factors to jumpstart the borg */
            st.borg.mon.unique = 0;
            st.borg.mon.scary = false;

            /* reset our breeder flag */
            st.borg.near.breeder = false;

            /* Forget goals */
            st.borg.goal.type_0 = 0;

            /* Cannot rise past town */
            if st.borg.tr(BI_CDEPTH) == 0 {
                st.borg.goal.rising = false;
            }

            /* Assume not ignoring monsters */
            st.borg.goal.ignoring = false;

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
        })
    {
        return true;
    }

    /* try teleporting before acting goofy */
    st.borg.times_twitch = st.borg.times_twitch.wrapping_add(1);

    /* Teleport to get out of being twitchy up to 5 times per level. */
    if bravery(BraveryCheck::TryEscape { stage: EscapeStage::Teleport, count: st.borg.times_twitch })
        && try_bravery_escape(st, EscapeStage::Teleport)
    {
        borg_note(st, "# Teleport (twitchy)");
        return true;
    }

    /* Recall to town */
    if st.borg.tr(BI_CDEPTH) != 0 && borg_recall(st) {
        /* Note */
        borg_note(st, "# Recalling (twitchy)");

        /* Success */
        return true;
    }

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

    /* Attempt to dig to the center of the dungeon */
    if borg_flow_kill_direct(st, true) {
        return true;
    }

    /* Twitch around */
    if borg_twitchy(st) {
        return true;
    }

    /* Oops */
    false
}
