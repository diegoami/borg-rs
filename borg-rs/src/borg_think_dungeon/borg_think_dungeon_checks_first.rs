//! The checks of the dungeon think's table, first part: from the clock to staying close to the stairs.
//!
//! Moved from `borg_think_dungeon.rs` (Track O2, O14), no body changed.

use super::*;

pub(super) fn dungeon_clock_wrap_escape(st: &BorgState) -> Decision {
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

pub(super) fn dungeon_clock_reset(st: &mut BorgState) -> bool {
    /* Prevent clock wrapping Step 2: reset the clock gracefully and keep
     * playing.  This must run before any panic: the borg_think() overflow
     * check remains as a failsafe in case the reset was somehow missed. */
    if st.borg.time.now >= BORG_TIME_MAX - 3000 {
        /* The stock Borg panics instead (0052, #502) */
        if cfg!(feature = "vanilla-angband") {
            crate::borg_think::borg_oops(st, "clock overflow");
            return true;
        }
        st.borg.time.now = 1;
        crate::borg_io::borg_warning(st, "*****WARNING***** Borg Clock Overflow");
    }
    false
}

pub(super) fn dungeon_clear_trying_unknown(_st: &BorgState) -> Decision {
    /* no longer trying an unknown object */
    Decision::change(Change::TryingUnknown(false))
}

pub(super) fn dungeon_destroy_floor(st: &BorgState) -> bool {
    /* if standing on something valueless, destroy it */
    /* this can be done first because it takes no "turns" */
    if borg_destroy_floor(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_viewing_delay(st: &BorgState, screen: &mut dyn crate::screen::Screen) -> bool {
    /* add a short pause to slow the borg down for viewing */
    let delay = i32::from(st.game.delay_factor);
    let cfg_delay = st.cfg(BORG_DELAY_FACTOR);
    let msec = (delay * delay).wrapping_add(cfg_delay.wrapping_mul(cfg_delay));
    screen.delay(msec);
    false
}

pub(super) fn dungeon_redraw(st: &mut BorgState, screen: &mut dyn crate::screen::Screen) -> bool {
    /* redraw the screen if we need to */
    if st.borg.status.redraw {
        borg_note(&st.log, "#  Redrawing screen.");
        screen.redraw(st);
        st.borg.status.redraw = false;
    }
    false
}

pub(super) fn dungeon_boredom(st: &BorgState) -> Decision {
    /* Prevent clock overflow */
    if borg_timer(&st.borg, st.borg.time.level) >= 10000 {
        return Decision::goal(st.borg.goal.leaving_fleeing(&st.log, "boredom"));
    }
    Decision::none()
}

pub(super) fn dungeon_near_monster_type(st: &mut BorgState) -> bool {
    /* am I fighting a unique or a summoner, or scaryguy? */
    let dist = if st.borg.tr(BI_MAXCLEVEL) < 15 {
        i32::from(crate::knowledge::z_info().max_sight)
    } else {
        12
    };
    borg_near_monster_type(st, dist);
    false
}

pub(super) fn dungeon_stair_scum(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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

pub(super) fn dungeon_bounciness(st: &mut BorgState) -> bool {
    /* check if we need to do something due to bouncing between spots
     * this will set flags to change behavior even if it doesn't force
     * an action */
    if borg_check_bounciness(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_breeders(st: &mut BorgState) -> bool {
    /* check if we need to do something due to breeders */
    if borg_check_breeders(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_reset_avoidance(st: &mut BorgState) -> bool {
    /* Reset avoidance */
    if i32::from(st.borg.avoidance) != st.borg.tr(BI_CURHP) {
        /* Reset "avoidance" */
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

        /* Re-calculate danger */
        st.work.get_mut().wipe = true;

        /* Forget goals */
    }
    false
}

pub(super) fn dungeon_leash(st: &BorgState) -> Decision {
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

pub(super) fn dungeon_notice(st: &mut BorgState) -> bool {
    /* examine equipment and swaps */
    borg_notice(st, true);
    false
}

pub(super) fn dungeon_correct_depth(st: &mut BorgState) -> bool {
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
        if feat_at(&st.cave, st.borg.c) == FEAT_LESS && !force_descend(&st.game) {
            borg_execute(&st.cmds, Command::GoUp);
            return true;
        }
    }
    false
}

pub(super) fn dungeon_light(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** crucial goals ***/

    /* require light-- Special handle for being out of a light source.*/
    if borg_think_dungeon_light(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_no_retreat_countdown(st: &BorgState) -> Decision {
    /* Decrease the amount of time not allowed to retreat */
    if st.borg.no_retreat > 0 {
        return Decision::change(Change::NoRetreat(st.borg.no_retreat - 1));
    }
    Decision::none()
}

pub(super) fn dungeon_twitch_flee(st: &BorgState) -> Decision {
    /* if we twitch a lot, time to leave */
    if st.borg.times_twitch > 20 {
        return Decision::goal(vec![GoalChange::Fleeing(true)]);
    }
    Decision::default()
}

pub(super) fn dungeon_continue_digging(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Important goals ***/

    /* Continue flowing towards good anti-summon grid */
    if crate::borg_flow::flow_continue(st, GOAL_DIGGING, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_caution(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Try not to die */
    if borg_caution(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_bad_shape(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
            let shop = i32::from(st.borg.goal.shop_raw());
            if shop >= 0 && borg_flow_shop_entry(st, shop, rng) {
                return true;
            }
        }
    }
    false
}

pub(super) fn dungeon_must_return_to_town(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* if I must go to town without delay */
    if borg_must_return_to_town(st).is_some() && borg_leave_level(st, false, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_learn_spells(st: &BorgState) -> bool {
    /* Learn useful spells immediately */
    if borg_play_magic(st, false) {
        return true;
    }
    false
}

pub(super) fn dungeon_wear_with_digger(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If using a digger, Wear "useful" equipment before fighting monsters */
    if u32::from(st.items.items[inven_wield()].tval) == TV_DIGGING && borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_wear_empty_handed(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If not using anything, Wear "useful" equipment before fighting monsters
     */
    if st.items.items[inven_wield()].tval == 0 && borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_kill_corridor(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Dig an anti-summon corridor */
    if borg_flow_kill_corridor(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_attack(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attack monsters */
    if crate::borg_fight_attack::borg_attack(st, false, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_wear_stuff(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Wear things that need to be worn, but try to avoid swap loops */
    /* if (borg_best_stuff()) return true; */
    if borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_swap_rings(st: &mut BorgState) -> bool {
    if borg_swap_rings(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_wear_rings(st: &mut BorgState) -> bool {
    if borg_wear_rings(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_take_first(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing towards objects */
    if crate::borg_flow::flow_continue(st, GOAL_TAKE, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_take_close_5(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Find a really close object */
    if borg_flow_take(st, true, 5, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_repair_rings(st: &mut BorgState) -> bool {
    /* Remove "backwards" rings */
    /* Only do this in Stores to avoid loops     if (borg_swap_rings()) return
     * (true); */

    /* Repair "backwards" rings */
    if borg_wear_rings(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_remove_stuff(st: &mut BorgState) -> bool {
    /* Remove stuff that is useless or detrimental */
    if borg_remove_stuff(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_dump_quiver(st: &BorgState) -> bool {
    if borg_dump_quiver(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_check_light(st: &mut BorgState) -> bool {
    /* Check the light */
    if borg_check_light(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_continue_recover(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Continue flowing to a safe grid on which I may recover */
    if crate::borg_flow::flow_continue(st, GOAL_RECOVER, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Recover from damage */
    if borg_recover(st, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_flow_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to find a grid which is safe and I can recover on it.  This
     * should work closely with borg_recover. */
    if borg_flow_recover(st, 50, rng) {
        return true;
    }
    false
}

pub(super) fn dungeon_perma_spell(st: &BorgState) -> bool {
    /* Perform "cool" perma spells */
    if borg_perma_spell(st) {
        return true;
    }
    false
}

pub(super) fn dungeon_stair_hug(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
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
                if borg_danger(st, st.borg.c, 1, true, false) == 0 {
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
                if borg_danger(st, st.borg.c, 1, true, false) == 0 {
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
