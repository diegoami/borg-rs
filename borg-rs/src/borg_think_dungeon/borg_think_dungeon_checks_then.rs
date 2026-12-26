//! The checks of the dungeon think's table, second part: from a town broken into to the twitchy Borg.
//!
//! Moved from `borg_think_dungeon.rs` (Track O2, O14), no body changed.

use super::*;
use crate::borg_execute::{borg_record, Record};

pub(super) fn dungeon_broke_in_town(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
        if borg_flow_stair_more(st, GOAL_FLEE, false, false, StairFlowCommit::AtCheckEnd, rng) {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_return_to_stair(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
        if borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::AtCheckEnd, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_less, Fleeing.");
            return true;
        }
    }
    false
}

pub(super) fn dungeon_flee_level(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flee the level */
    if st.borg.goal.fleeing && st.borg.goal.recalling == 0 {
        /* Take the next stairs */
        borg_record(&st.cmds, Record::StairMore(true));
        borg_record(&st.cmds, Record::StairLess(!force_descend(&st.game)));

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
        if borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng) {
            borg_note(&st.log, "# Looking for stairs. Fleeing.");
            return true;
        }

        /* Try to find some stairs down */
        if borg_flow_stair_more(st, GOAL_FLEE, false, false, StairFlowCommit::AtCheckEnd, rng) {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_morgoth_glyph(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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

pub(super) fn dungeon_continue_take_near(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if crate::borg_flow::flow_continue(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_take_near_5(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    flow_take_at_check_end(st, false, 5, rng)
}

pub(super) fn dungeon_vein_near_5(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    flow_vein_at_check_end(st, true, 5, rng)
}

pub(super) fn dungeon_continue_kill_near(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards (the hopefully close) monsters */
    if crate::borg_flow::flow_continue(st, GOAL_KILL, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_kill_near_20(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close monster */
    flow_kill_at_check_end(st, true, 20, rng)
}

pub(super) fn dungeon_continue_take_mid(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if crate::borg_flow::flow_continue(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_take_mid_10(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    flow_take_at_check_end(st, false, 10, rng)
}

pub(super) fn dungeon_vein_mid_10(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    flow_vein_at_check_end(st, false, 10, rng)
}

pub(super) fn dungeon_continue_kill(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards monsters */
    if crate::borg_flow::flow_continue(st, GOAL_KILL, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_vault_first(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue towards a vault */
    if crate::borg_flow::flow_continue(st, GOAL_VAULT, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_kill_aim(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a viewable monster and line up a shot on him */
    if borg_flow_kill_aim(st, true, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_use_things(st: &BorgState) -> bool {
    /*** Deal with inventory objects ***/

    /* check for anything that should be inscribed */
    /* if (borg_inscribe_food()) return true; */

    /* Use things */
    if borg_use_things(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_test_stuff(st: &BorgState) -> bool {
    /* Identify unknown things */
    if borg_test_stuff(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_enchant(st: &BorgState) -> bool {
    /* Enchant things */
    if borg_enchanting(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_recharge(st: &BorgState) -> bool {
    /* Recharge things */
    if borg_recharging(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_drop_junk(st: &mut BorgState) -> bool {
    /* Drop junk */
    if borg_drop_junk(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_drop_hole(st: &mut BorgState) -> bool {
    /* Drop items to make space */
    if borg_drop_hole(st, false) {
        return true;
    }
    false
}

pub(super) fn dungeon_drop_slow(st: &mut BorgState) -> bool {
    /* Drop items if we are slow */
    if borg_drop_slow(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_take_far(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Flow towards objects ***/

    /* Continue flowing towards objects */
    if crate::borg_flow::flow_continue(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_take_far_250(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a (viewable) object */
    flow_take_at_check_end(st, true, 250, rng)
}

pub(super) fn dungeon_vein_far_250(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    flow_vein_at_check_end(st, true, 250, rng)
}

pub(super) fn dungeon_leave_level_goal(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Leave the level XXX XXX XXX ***/

    /* Leave the level */
    if (st.borg.goal.leaving && st.borg.goal.recalling == 0 && st.borg.mon.unique == 0)
        || borg_trip::legacy_sale_hold(st)
    {
        let mut stair_less = st.borg.stair_less;
        if st.borg.ready_morgoth == 0 && !force_descend(&st.game) {
            borg_note(&st.log, "# Fleeing and leaving the level (Looking for Up Stair).");
            stair_less = true;
            borg_record(&st.cmds, Record::StairLess(true));
        }

        /* Only go down if fleeing or prepared. */
        let mut stair_more = st.borg.stair_more;
        let d = st.borg.tr(BI_CDEPTH) + 1;
        if prepared_null(st, d) {
            stair_more = true;
            borg_record(&st.cmds, Record::StairMore(true));
        }

        /* Continue leaving the level */
        if borg_flow_old(st, GOAL_FLEE, rng) {
            return true;
        }

        /* Try to find some stairs up */
        if stair_less && borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng) {
            borg_note(&st.log, "# Looking for stairs. Goal_Leaving.");

            return true;
        }

        /* Only go up if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            stair_more = false;
            borg_record(&st.cmds, Record::StairMore(false));
        }

        /* Try to find some stairs down */
        if stair_more && borg_flow_stair_more(st, GOAL_FLEE, false, false, StairFlowCommit::AtCheckEnd, rng) {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_power_dive(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
        borg_record(&st.cmds, Record::StairMore(true));

        /* Continue leaving the level */
        if borg_flow_old(st, GOAL_BORE, rng) {
            return true;
        }

        /* No down if needing to sell */
        if borg_trip::legacy_sale_hold(st) {
            borg_record(&st.cmds, Record::StairMore(false));
            return false;
        }

        /* Attempt to use those stairs */
        if borg_flow_stair_more(st, GOAL_BORE, true, false, StairFlowCommit::AtCheckEnd, rng) {
            /* Leave a note */
            borg_note(&st.log, "# Powerdiving.");
            return true;
        }
    }
    false
}

pub(super) fn dungeon_continue_misc(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Exploration ***/

    /* Continue flowing (see below) */
    if crate::borg_flow::flow_continue(st, GOAL_MISC, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_dark(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if crate::borg_flow::flow_continue(st, GOAL_DARK, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_xtra(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if crate::borg_flow::flow_continue(st, GOAL_XTRA, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_bore(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing (see below) */
    if crate::borg_flow::flow_continue(st, GOAL_BORE, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_vault(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    if crate::borg_flow::flow_continue(st, GOAL_VAULT, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_vault(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
        if borg_flow_dark(st, true, DarkFlowCommit::Immediate, rng) {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_kill_old(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Chase old monsters */
    flow_kill_at_check_end(st, false, 250, rng)
}

pub(super) fn dungeon_take_old(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Chase old objects */
    flow_take_at_check_end(st, false, 250, rng)
}

pub(super) fn dungeon_vein_old(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    flow_vein_at_check_end(st, false, 250, rng)
}

pub(super) fn dungeon_dark_close(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    borg_flow_dark(st, true, DarkFlowCommit::AtCheckEnd, rng)
}

pub(super) fn dungeon_leave_level_unless_scumming(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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

pub(super) fn dungeon_dark_far(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    borg_flow_dark(st, false, DarkFlowCommit::AtCheckEnd, rng)
}

pub(super) fn dungeon_visit_shops(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Deal with shops ***/

    /* Visit the shops */
    if borg_choose_shop(st) {
        if crate::borg_town_live::execute_outside(st) { return true; }
        /* Try and visit a shop, if so desired */
        let shop = i32::from(st.borg.goal.shop_raw());
        if shop >= 0 && borg_flow_shop_entry(st, shop, rng) {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_play_magic(st: &BorgState) -> bool {
    /*** Leave the Level ***/

    /* Study/Test boring spells/prayers */
    if !st.borg.goal.fleeing && borg_play_magic(st, true) {
        return true;
    }
    false
}

pub(super) fn dungeon_door_light_first(st: &mut BorgState) -> bool {
    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_spastic_close(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Search for secret doors */
    flow_spastic_at_check_end(st, false, rng)
}

pub(super) fn dungeon_kill_direct_first(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flow directly to a monster if not able to be spastic */
    borg_flow_kill_direct(st, false, rng)
}

pub(super) fn dungeon_wear_recharge(st: &BorgState) -> bool {
    /* Recharge items before leaving the level */
    if borg_wear_recharge(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_leave_level_or_scum(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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

pub(super) fn dungeon_door_light(st: &mut BorgState) -> bool {
    /* Search for secret door via spell before spastic */
    if check_light_for_doors(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_spastic(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Search for secret doors */
    flow_spastic_at_check_end(st, true, rng)
}

pub(super) fn dungeon_kill_direct(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Flow directly to a monster if not able to be spastic */
    borg_flow_kill_direct(st, false, rng)
}

pub(super) fn dungeon_wait_for_recall(st: &BorgState) -> bool {
    /*** Wait for recall ***/

    /* Wait for recall, unless in danger */
    if st.borg.goal.recalling != 0
        && borg_danger(st, st.borg.c, 1, true, false) <= 0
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

pub(super) fn dungeon_reset_stale_level(st: &BorgState) -> Decision {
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

pub(super) fn dungeon_no_retreat_5(_st: &BorgState) -> Decision {
    /* Set a flag that the borg is  not allowed to retreat for 5 rounds */
    Decision::change(Change::NoRetreat(5))
}

pub(super) fn dungeon_boost_bravery_1(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Boost slightly */
    let to = st.borg.tr(BI_CURHP).wrapping_mul(2);
    if i32::from(st.borg.avoidance) < to && boost_bravery(st, 1, to, |_| {}, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_count_twitch_phase(_st: &BorgState) -> Decision {
    /* try phase before boosting bravery further and acting goofy */
    Decision::change(Change::CountTwitch)
}

pub(super) fn dungeon_twitch_phase(st: &mut BorgState) -> bool {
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
                || (cfg!(feature = "vanilla-angband") && borg_read_scroll(st, st.item_val.sv_scroll_phase_door))
                || borg_dimension_door(st, 90)
                || borg_spell(st, TELEPORT_SELF)
                || borg_spell(st, PORTAL)
                || borg_shadow_shift(st, 90))
        {
            /* Success */
            return true;
        }
        if !cfg!(feature = "vanilla-angband")
            && borg_allow_teleport(&st.borg, &st.game)
            && st.borg.tr(BI_GOLD) > 10_000
            && borg_read_scroll(st, st.item_val.sv_scroll_phase_door)
        {
            return true;
        }
    }
    false
}

pub(super) fn dungeon_no_retreat_10(_st: &BorgState) -> Decision {
    /* Set a flag that the borg is not allowed */
    /*  to retreat for 10 rounds */
    Decision::change(Change::NoRetreat(10))
}

pub(super) fn dungeon_boost_bravery_2(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Boost some more */
    let to = st.borg.tr(BI_MAXHP).wrapping_mul(4);
    if i32::from(st.borg.avoidance) < to && boost_bravery(st, 2, to, |_| {}, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_boost_bravery_3(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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

pub(super) fn dungeon_count_twitch_teleport(_st: &BorgState) -> Decision {
    /* try teleporting before acting goofy */
    Decision::change(Change::CountTwitch)
}

pub(super) fn dungeon_twitch_teleport(st: &mut BorgState) -> bool {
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

pub(super) fn dungeon_twitch_recall(st: &BorgState) -> bool {
    /* Recall to town */
    if st.borg.tr(BI_CDEPTH) != 0 && borg_recall(st) {
        /* Note */
        borg_note(&st.log, "# Recalling (twitchy)");

        /* Success */
        return true;
    }
    false
}

pub(super) fn dungeon_jumpstart(st: &mut BorgState) -> bool {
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

pub(super) fn dungeon_dig_to_center(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to dig to the center of the dungeon */
    borg_flow_kill_direct(st, true, rng)
}

pub(super) fn dungeon_twitchy(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Twitch around */
    if borg_twitchy(st, rng) {
        return true;
    }
    false
}
