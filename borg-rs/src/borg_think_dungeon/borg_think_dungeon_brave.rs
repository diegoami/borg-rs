//! The brave think, the anti-bounce and breeder checks, and bravery.
//!
//! Moved from `borg_think_dungeon.rs` (Track O2, O14), no body changed.

use super::*;
use crate::borg_execute::{borg_record, Record};

/// Perform an action in the dungeon under boosted bravery
///
/// This function is a sub-set of the standard dungeon goals, and is
/// only executed when all of the standard dungeon goals fail, because
/// of excessive danger, or because the level is "bizarre".
pub(super) fn borg_think_dungeon_brave(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Local stuff ***/
    let p1 = borg_danger(st, st.borg.c, 1, true, false);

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

    if !cfg!(feature = "vanilla-angband") && st.borg.tr(BI_CLEVEL) < 5 && st.borg.times_twitch > 3 {
        borg_record(&st.cmds, Record::StairMore(true));
        borg_record(&st.cmds, Record::StairLess(true));
        // `start_leaving` supplies the donor's check for an existing leave goal.
        if !st.borg.goal.fleeing {
            st.borg.goal.start_leaving(&st.log, "# Leaving (twitchy and low level)");
        }
    }

    /* Take stairs down */
    /* Usable stairs */
    if feat_at(&st.cave, st.borg.c) == FEAT_MORE {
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
        if borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_less, brave.");
            return true;
        }
    }

    /* Flee the level */
    if st.borg.goal.fleeing || st.borg.goal.leaving || st.borg.mon.scary {
        /* Take the next stairs */
        let stair_less = (st.borg.goal.fleeing || st.borg.ready_morgoth == 0) && !force_descend(&st.game);
        borg_record(&st.cmds, Record::StairLess(stair_less));

        if stair_less {
            borg_note(&st.log, "# Fleeing and leaving the level. Brave Thinking.");
        }

        /* Go down if fleeing or prepared. */
        let fleeing = st.borg.goal.fleeing;
        let d = st.borg.tr(BI_CDEPTH) + 1;
        let stair_more = prepared_null(st, d) || fleeing;
        borg_record(&st.cmds, Record::StairMore(stair_more));

        /* Continue fleeing the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if stair_less && borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng) {
            borg_note(&st.log, "# Looking for stairs. Flee, brave.");
            return true;
        }

        /* Try to find some stairs down */
        if stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, true, StairFlowCommit::Immediate, rng) {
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
    if borg_flow_dark(st, true, DarkFlowCommit::Immediate, rng) {
        return true;
    }

    /* Explore interesting grids */
    if borg_flow_dark(st, false, DarkFlowCommit::Immediate, rng) {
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
pub(super) fn borg_check_bounciness(st: &mut BorgState) -> bool {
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

pub(super) fn borg_check_breeders(st: &mut BorgState) -> bool {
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
pub(super) fn boost_bravery(st: &mut BorgState, n: i32, to: i32, before: impl FnOnce(&mut BorgState), rng: &mut dyn crate::rng::Draw) -> bool {
    /* Note */
    let from = st.borg.avoidance;
    borg_note(&st.log, &format!("# Boosting bravery ({n}) from {from} to {to}!"));

    /* Ignore some danger */
    st.borg.avoidance = to as i16;

    /* Forget the danger fields */
    st.work.get_mut().wipe = true;

    before(st);

    /* Try anything */
    let done = borg_think_dungeon_brave(st, rng);

    /* Reset "avoidance" */
    st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

    /* Re-calculate danger */
    st.work.get_mut().wipe = true;

    /* Done */
    done
}
