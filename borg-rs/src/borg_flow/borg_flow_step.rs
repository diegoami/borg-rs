//! Taking one step of a flow: doors, objects, digging, the step itself (`borg_play_step`).
//!
//! Moved from `borg_flow.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// A note `prefix` + `name` + `' at (y,x)`.
pub(super) fn note_at(log: &crate::borg_io::NoteLog, prefix: &str, name: &[u8], at: loc) {
    let (y, x) = (at.y, at.x);
    let mut msg = prefix.as_bytes().to_vec();
    msg.extend_from_slice(name);
    msg.extend_from_slice(format!("' at ({y},{x})").as_bytes());
    borg_note_bytes(&log, &msg);
}

/// Breeder levels: close an open door next to the Borg (not the goal
/// grid). `true` if a door was found (and a close queued).
pub(super) fn close_breeder_door(st: &BorgState, at2: loc) -> bool {
    let (y2, x2) = (at2.y, at2.x);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let mut o_y = 0;
    let mut o_x = 0;
    let mut door_found = 0;

    /* scan the adjacent grids */
    for ox in -1..=1 {
        for oy in -1..=1 {
            /* skip our own spot */
            if oy + cy == cy && ox + cx == cx {
                continue;
            }

            /* Acquire location */
            let ag = *st.cave.grid(loc { x: ox + cx, y: oy + cy });

            /* skip non open doors */
            if u32::from(ag.feat) != FEAT_OPEN {
                continue;
            }

            /* skip monster on door */
            if ag.kill != 0 {
                continue;
            }

            /* skip our original goal */
            if oy + cy == y2 && ox + cx == x2 {
                continue;
            }

            /* save this spot */
            o_y = oy;
            o_x = ox;
            door_found += 1;
        }
    }

    /* Is there a door to close? */
    if door_found == 0 {
        return false;
    }

    /* Get a direction, if possible */
    let dir = borg_flow_misc::borg_goto_dir(&st.cave, &st.game, loc { y: cy, x: cx }, loc { y: cy + o_y, x: cx + o_x });

    /* Obtain the destination */
    let x = st.borg.c.x + dir.dx();
    let y = st.borg.c.y + dir.dy();

    /* Set goal (written after the check, O21) */
    borg_record(&st.cmds, Record::Goal(crate::borg_goal::GoalChange::Aim(loc { x: x, y: y })));

    /* Close */
    borg_note(&st.log, "# Closing a door");
    borg_execute(&st.cmds, Command::Close);
    borg_queue_direction(&st.cmds, dir);

    /* Check for an existing flag */
    let t = &st.flow.track_door;
    let mut i = 0;
    while i < i32::from(t.num) {
        /* Stop if we already new about this door */
        if t.x[i as usize] == x && t.y[i as usize] == y {
            return true;
        }
        i += 1;
    }

    /* Track the newly closed door */
    if i == i32::from(st.flow.track_door.num) && i < i32::from(st.flow.track_door.size) {
        borg_note(&st.log, "# Noting the closing of a door.");
        borg_record(&st.cmds, Record::TrackDoor(loc { x: x, y: y }));
    }
    true
}

/// Step onto an object grid (chests, Orb of Draining, pick up).
pub(super) fn step_take(st: &BorgState, ag: &BorgGrid, dir: Dir, at2: loc) -> (bool, Option<i32>) {
    let (y2, x2) = (at2.y, at2.x);
    let t = usize::from(ag.take);
    let take = st.takes.takes[t];
    let name = crate::knowledge::kind_name(take.kidx);

    /*** Handle Chests ***/
    /* The borg will cheat when it comes to chests.
     * He does not have to but it makes him faster and
     * it does not give him any information that a
     * person would not know by looking at the trap.
     * So there is no advantage to the borg.
     */

    if contains(name, b"chest") && !contains(name, b"Ruined") {
        let Some(o) = st.game.top_floor_object(loc { x: x2, y: y2 }) else {
            /* this should only happen when something picks up the chest */
            /* outside the borgs view.  */
            return (false, Some(i32::from(ag.take)));
        };

        /* Traps. Disarm it w/ fail check */
        let pval = i32::from(o.pval);
        if pval > 1
            && o.has_known
            && st.borg.tr(BI_DEV) - pval >= st.core.cfg[BORG_CHEST_FAIL_TOLERANCE as usize]
        {
            note_at(&st.log, "# Disarming a '", name, loc { y: i32::from(take.y), x: i32::from(take.x) });

            /* Open it */
            borg_execute(&st.cmds, Command::Disarm);
            borg_queue_direction(&st.cmds, dir);
            return (true, None);
        }

        /* No trap, or unknown trap that passed above checks - Open it */
        if pval < 0 || !o.has_known {
            note_at(&st.log, "# Opening a '", name, loc { y: i32::from(take.y), x: i32::from(take.x) });

            /* Open it */
            borg_execute(&st.cmds, Command::Open);
            borg_queue_direction(&st.cmds, dir);
            return (true, None);
        }

        /* Empty chest */
        /* continue in routine and pick it up */
    }

    /*** Handle Orb of Draining ***/

    /* Priest/Paladin borgs who have very limited ID ability can save some
     * money and inventory space my casting Orb of Draining on objects.
     * Cursed objects will melt under the Orb of Draining spell.  This will
     * save the borg from carrying the item around until he can ID it.
     *
     * By default, the flag ORBED is set to false when an item is created.
     * If the borg gets close to an item, and the conditions are favorable,
     * he will cast OoD on the item and change the flag.
     */
    if !take.orbed
        && (take.tval >= TV_SHOT as i32 && take.tval < TV_STAFF as i32)
        && crate::knowledge::distance(loc { x: i32::from(take.x), y: i32::from(take.y) }, st.borg.c) == 1
        && borg_spell_okay_fail(&Means::of(st), ORB_OF_DRAINING, 25)
    {
        /* Target the Take location */
        borg_target(st, loc { x: i32::from(take.x), y: i32::from(take.y) }, false);

        /* Cast the prayer */
        borg_spell(st, ORB_OF_DRAINING);

        /* Message */
        borg_note(&st.log, "# Orbing an object to check for cursed item.");

        /* use the old target */
        borg_execute(&st.cmds, Command::UseTarget);

        /* Change the take flag */
        borg_record(&st.cmds, Record::Orbed(t));

        /* check the blast radius of the prayer for other items */
        for i in 0..24 {
            /* Extract the location */
            let (dx, dy) = borg_ddxy_ddd(i);
            let xx = i32::from(st.takes.takes[t].x) + dx;
            let yy = i32::from(st.takes.takes[t].y) + dy;

            /* Check the grid for a take */
            if !st.game.in_bounds_fully(loc { x: xx, y: yy }) {
                continue;
            }
            let t2 = st.cave.grid(loc { x: xx, y: yy }).take;
            if t2 != 0 {
                /* This item was orbed (mostly true)*/
                borg_record(&st.cmds, Record::Orbed(usize::from(t2)));
            }
        }

        /* Return */
        return (true, None);
    }

    /*** Handle other takes ***/
    /* Message */
    note_at(&st.log, "# Walking onto and deleting a '", name, loc { y: i32::from(take.y), x: i32::from(take.x) });

    /* Delete the item from the list: `borg_flow_old` does, at once */
    /* Walk onto it */
    borg_execute(&st.cmds, Command::Move(dir));

    (true, Some(i32::from(ag.take)))
}

/// `borg_spell(TURN_STONE_TO_MUD) || borg_spell(SHATTER_STONE) ||
/// borg_activate_ring(sv_ring_digging) || borg_activate_item(act_stone_to_mud)`
pub(super) fn melt(st: &BorgState) -> bool {
    borg_spell(st, TURN_STONE_TO_MUD)
        || borg_spell(st, SHATTER_STONE)
        || borg_activate_ring(st, st.item_val.sv_ring_digging)
        || borg_activate_item(st, st.act.stone_to_mud)
}

/// Step into a closed door: open (or melt) it.
pub(super) fn step_closed_door(st: &BorgState, dir: Dir, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Paranoia XXX XXX XXX */
    if rng.randint0(100) == 0 {
        return false;
    }

    /* Not a good idea to open locked doors if a monster
     * is next to the borg beating on him
     */

    /* scan the adjacent grids */
    for i in 0..8 {
        /* Grid in that direction */
        let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(i));

        /* If monster adjacent to me and I'm weak, don't
         * even try to open the door
         */
        if st.cave.grid(loc { x: x, y: y }).kill != 0
            && st.borg.tr(BI_CLEVEL) < 15
            && st.borg.tr(BI_ISAFRAID) == 0
        {
            return false;
        }
    }

    /* Use other techniques from time to time */
    if rng.randint0(100) == 0 || st.borg.antibounce_count >= 500 {
        /* Mega-Hack -- allow "destroy doors" */
        if borg_spell(st, DISABLE_TRAPS_DESTROY_DOORS)
            || borg_activate_item(st, st.act.destroy_doors)
        {
            borg_note(&st.log, "# Disable Traps, Destroy Doors");
            return true;
        }

        /* Mega-Hack -- allow "stone to mud" */
        if melt(st) {
            borg_note(&st.log, "# Melting a door");
            borg_execute(&st.cmds, Command::Direction(dir));

            /* Remove this closed door from the list.
             * Its faster to clear all doors from the list
             * then rebuild the list.
             */
            if st.flow.track_closed.num != 0 {
                borg_record(&st.cmds, Record::ClosedDoorsForgotten);
            }
            return true;
        }
    }

    /* Open */
    if st.borg.status.need_alter {
        borg_execute(&st.cmds, Command::AlterStart);
        borg_record(&st.cmds, Record::AlterUsed);
    } else {
        borg_note(&st.log, "# Opening a door");
        borg_execute(&st.cmds, Command::Open);
    }
    borg_queue_direction(&st.cmds, dir);

    /* Remove this closed door from the list.
     * Its faster to clear all doors from the list
     * then rebuild the list.
     */
    if st.flow.track_closed.num != 0 {
        borg_record(&st.cmds, Record::ClosedDoorsForgotten);
    }

    true
}

/// What a step changed that its caller writes at once (Track O3, O21).
///
/// A step's other writes are records, written after the check. When the
/// step is not taken, these three are read again: in the same check,
/// `borg_flow_old` reads the goal's kind for its anti-summon mark and the
/// brave check reads the object list (`take_select`); in a later check of
/// the same think, the twitchy flow reads the goal's grid (#559 review, N1).
/// So `borg_flow_old` writes them as the donor's step did, before it reads
/// anything else; for the grid a record would also do (`flow_continue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Step {
    /// The step was taken (`borg_play_step` returned true)
    pub(super) taken: bool,
    /// The grid the goal was aimed at (`goal.g`)
    pub(super) aimed: Option<loc>,
    /// The goal was forgotten (`borg.goal.type = 0`, `BorgGoal::forget`)
    pub(super) forgot: bool,
    /// The object stepped onto, or gone, to forget (`borg_delete_take`)
    pub(super) forget_take: Option<i32>,
}

impl Step {
    fn new(taken: bool, aimed: Option<loc>) -> Step {
        Step { taken: taken, aimed: aimed, forgot: false, forget_take: None }
    }
}

/// Take one "step" towards the given location, return true if possible.
pub(super) fn borg_play_step(st: &BorgState, at2: loc, kind: i32, rng: &mut dyn crate::rng::Draw) -> Step {
    let (y2, x2) = (at2.y, at2.x);
    /* Breeder levels, close all doors */
    if st.borg.near.breeder && close_breeder_door(st, loc { y: y2, x: x2 }) {
        return Step::new(true, None);
    }

    /* Stand stairs up */
    if st.borg.goal.less {
        /* Define the grid we are looking at to be our own grid */
        let feat = st.cave.grid(st.borg.c).feat;

        /* Up stairs. Cheat the game grid info in.
         * (cave_feat[borg.c.y][borg.c.x] == FEAT_LESS) */
        if u32::from(feat) == FEAT_LESS && !st.game.opt(OPT_birth_force_descend) {
            borg_record(&st.cmds, Record::Goal(crate::borg_goal::GoalChange::Less(false)));
            borg_execute(&st.cmds, Command::GoUp);

            /* Success */
            return Step::new(true, None);
        }
    }

    /* Get a direction, if possible */
    let dir = borg_flow_misc::borg_goto_dir(&st.cave, &st.game, st.borg.c, loc { y: y2, x: x2 });

    /* We have arrived */
    if dir == Dir(5) {
        return Step::new(false, None);
    }

    /* Obtain the destination */
    let x = st.borg.c.x + dir.dx();
    let y = st.borg.c.y + dir.dy();

    /* Access the grid we are stepping on */
    let ag = *st.cave.grid(loc { x: x, y: y });

    /* Set goal (written by the caller, at once) */
    let aimed = Some(loc { x: x, y: y });

    /* Monsters -- Attack */
    if ag.kill != 0 {
        let kill = st.kills.kills[usize::from(ag.kill)];
        let r_idx = kill.r_idx;

        /* dead monsters or "player ghosts" */
        if r_idx == crate::borg_types::RaceIdx(0) || i32::from(r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1 {
            return Step::new(false, aimed);
        }

        /* can't attack someone if afraid! */
        if st.borg.tr(BI_ISAFRAID) != 0 || st.borg.tr(BI_CRSFEAR) != 0 {
            return Step::new(false, aimed);
        }

        /* Ignore Maggot until later. */
        if crate::knowledge::race_flag_has(r_idx, RF_UNIQUE)
            && st.borg.tr(BI_CDEPTH) == 0
            && st.borg.tr(BI_CLEVEL) < 5
        {
            return Step::new(false, aimed);
        }

        /* Message */
        note_at(
            &st.log,
            "# Walking into a '",
            borg_flow_kill::borg_race_name(r_idx).to_bytes(),
            kill.pos,
        );

        /* Walk into it */
        if st.borg.status.no_alter {
            borg_record(&st.cmds, Record::NoAlterUsed);
            borg_execute(&st.cmds, Command::Walk(dir));
        } else {
            borg_execute(&st.cmds, Command::Alter(dir));
        }
        return Step::new(true, aimed);
    }

    /* Objects -- Take */
    if ag.take != 0 && st.takes.takes[usize::from(ag.take)].kidx != crate::borg_types::KindIdx(0) {
        let (taken, forget_take) = step_take(st, &ag, dir, loc { y: y2, x: x2 });
        return Step { forget_take: forget_take, ..Step::new(taken, aimed) };
    }

    /* Glyph of Warding */
    if ag.glyph {
        /* Message */
        borg_note(&st.log, "# Walking onto a glyph of warding.");

        /* Walk onto it */
        borg_execute(&st.cmds, Command::Move(dir));
        return Step::new(true, aimed);
    }

    /* Traps -- disarm -- */
    /* NOTE: If a scary guy is on the level, we allow the borg to run over */
    /* the trap in order to escape this level. */
    if st.borg.tr(BI_LIGHT) != 0
        && st.borg.tr(BI_ISBLIND) == 0
        && st.borg.tr(BI_ISCONFUSED) == 0
        && !st.borg.mon.scary
        && ag.trap
    {
        /* allow "destroy doors" activation */
        if borg_activate_item(st, st.act.disable_traps) {
            borg_note(&st.log, "# Activation to Disable Traps, Destroy Doors");
            borg_record(&st.cmds, Record::TrapGone(loc { x: x, y: y }));
            /* since this just disables the trap and doesn't remove it, */
            /* don't rest next to it */
            borg_record(&st.cmds, Record::NoRestPrep(3000));

            /* the activation needs to target the trap */
            borg_target(st, loc { x: x, y: y }, false);
            return Step::new(true, aimed);
        }

        /* allow "destroy doors" spell */
        /* don't bother unless we are near full mana */
        if st.borg.tr(BI_CURSP) > (st.borg.tr(BI_MAXSP) * 4) / 5
            && borg_spell(st, DISABLE_TRAPS_DESTROY_DOORS)
        {
            borg_note(&st.log, "# Disable Traps, Destroy Doors");
            borg_record(&st.cmds, Record::TrapGone(loc { x: x, y: y }));
            /* since this just disables the trap and doesn't remove it, */
            /* don't rest next to it */
            borg_record(&st.cmds, Record::NoRestPrep(3000));
            return Step::new(true, aimed);
        }

        /* Disarm */
        borg_note(&st.log, "# Disarming a trap");
        borg_execute(&st.cmds, Command::Disarm);
        borg_queue_direction(&st.cmds, dir);

        /* We are not sure if the trap will get 'untrapped'. pretend it will*/
        borg_record(&st.cmds, Record::TrapGone(loc { x: x, y: y }));
        return Step::new(true, aimed);
    }

    let feat = u32::from(ag.feat);

    /* Closed Doors -- Open */
    if feat == FEAT_CLOSED {
        return Step::new(step_closed_door(st, dir, rng), aimed);
    }

    /* eliminate things we can't step on */
    /* we only seem to get this far when trying to dig out vaults */
    if feat == FEAT_PERM {
        return Step::new(false, aimed);
    }

    if feat == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0 {
        return Step::new(false, aimed);
    }

    /* Rubble, Treasure, Seams, Walls -- Tunnel or Melt */
    /* HACK depends on FEAT order, kinda evil. */
    if (FEAT_SECRET..=FEAT_GRANITE).contains(&feat) {
        /* Don't dig walls and seams when exploring (do dig rubble) */
        if feat != FEAT_RUBBLE && kind == GOAL_DARK {
            return Step::new(false, aimed);
        }

        /* Don't bother digging without sufficient dig ability */
        if !borg_can_dig(&Means::of(st), false, ag.feat) {
            return Step { forgot: true, ..Step::new(false, aimed) };
        }

        /* Use Stone to Mud when available */
        if melt(st) {
            borg_note(&st.log, "# Melting a wall/etc");
            borg_execute(&st.cmds, Command::Direction(dir));

            /* Forget number of mineral veins to force rebuild of vein list */
            borg_record(&st.cmds, Record::VeinsForgotten);

            return Step::new(true, aimed);
        }

        /* Mega-Hack -- prevent infinite loops */
        if rng.randint0(500) <= 5 && !st.borg.status.vault {
            return Step::new(false, aimed);
        }

        /* Switch to a digger if we have one is automatic */

        /* Dig */
        borg_note(&st.log, "# Digging through wall/etc");
        borg_execute(&st.cmds, Command::Tunnel(dir));

        /* Forget number of mineral veins to force rebuild of vein list */
        /* XXX Maybe only do this if successful? */
        borg_record(&st.cmds, Record::VeinsForgotten);

        return Step::new(true, aimed);
    }

    /* Shops -- Enter */
    if crate::knowledge::feat_is_shop(i32::from(ag.feat)) {
        /* Message */
        borg_note(&st.log, &format!("# Entering a '{}' shop", ag.store));

        /* Enter the shop */
        borg_execute(&st.cmds, Command::Move(dir));
        return Step::new(true, aimed);
    }

    /* Walk in that direction */
    let alter = st.borg.status.need_alter;
    if alter {
        borg_record(&st.cmds, Record::AlterUsed);
    }

    /* Actually enter the direction */
    borg_execute(&st.cmds, if alter { Command::Alter(dir) } else { Command::Move(dir) });

    /* I'm not in a store */
    borg_record(&st.cmds, Record::InShop(false));

    /* (C resets a local, never-set event here: no effect) */

    /* Did something */
    Step::new(true, aimed)
}

/// Attempt to take an optimal step towards the current goal location
///
/// Note that the "borg_update()" routine notices new monsters and objects,
/// and movement of monsters and objects, and cancels any flow in progress.
///
/// Note that the "borg_update()" routine notices when a grid which was
/// not thought to block motion is discovered to in fact be a grid which
/// blocks motion, and removes that grid from any flow in progress.
///
/// When given multiple alternative steps, this function attempts to choose
/// the "safest" path, by penalizing grids containing embedded gold, monsters,
/// rubble, doors, traps, store doors, and even floors.  This allows the Borg
/// to "step around" dangerous grids, even if this means extending the path by
/// a step or two, and encourages him to prefer grids such as objects and stairs
/// which are not only interesting but which are known not to be invisible traps.
///
/// XXX XXX XXX XXX This function needs some work.  It should attempt to
/// analyze the "local region" around the player and determine the optimal
/// choice of locations based on some useful computations.
///
/// If it works, return true, otherwise, cancel the goal and return false.
pub fn borg_flow_old(st: &mut BorgState, why: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(go) = continue_flow(st, why, rng) else {
        /* Nothing to do */
        return false;
    };

    /* What the donor's step wrote before it returned (`Step`) */
    if let Some(g) = go.step.aimed {
        st.borg.goal.aim(g);
    }
    if let Some(i) = go.step.forget_take {
        borg_flow_take::borg_delete_take(st, i);
    }
    if go.step.forgot {
        st.borg.goal.forget();
    }
    if go.step.taken {
        return true;
    }

    /* Mark a timestamp to wait on a anti-summon spot for a few turns */
    if go.antisummon {
        st.borg.time.antisummon = st.borg.time.now;
    }

    /* Cancel goal */
    st.borg.goal.forget();

    /* Nothing to do */
    false
}

/// `borg_flow_old` for a check that ends when it returns (Track O3, O21b):
/// the `dungeon_continue_*` checks. It writes nothing: the step's changes,
/// the anti-summon mark and the cancelled goal are records, in the donor's
/// order, and the forgotten object is noted at once. The next check reads
/// them after the executor wrote them; nothing in this check reads them.
pub fn flow_continue(st: &BorgState, why: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(go) = continue_flow(st, why, rng) else {
        /* Nothing to do */
        return false;
    };
    record_flow_step(st, go)
}

/// Commit a candidate flow and try its first step as the last action in a
/// check. The step uses the candidate cost map and goal while the executor
/// holds the commit for application after the check.
pub(crate) fn flow_start(st: &BorgState, map: &FlowMap, who: &CStr, kind: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    if !note_flow_commit(&st.log, map.cost_at(st.borg.c), Some(who.to_bytes())) {
        return false;
    }

    // The working map can be reused. Record a snapshot of its costs.
    let costs = map.data.borrow().cost.clone();
    let next = select_step(&st.borg, &costs, kind, st.work.get().first(), rng);
    borg_record(&st.cmds, Record::FlowCommit { costs, kind: kind as i16 });
    let step = attempt_flow_step(st, next, kind, rng);
    record_flow_step(st, step)
}

fn record_flow_step(st: &BorgState, go: Continued) -> bool {
    let goal = |change| borg_record(&st.cmds, Record::Goal(change));
    if let Some(g) = go.step.aimed {
        /* before the step's own records, where the donor aimed (#564
         * review): no aimed path records anything before its aim */
        st.cmds.record_at(go.mark, Record::Goal(crate::borg_goal::GoalChange::Aim(g)));
    }
    if let Some(i) = go.step.forget_take {
        if borg_flow_take::note_forgetting_take(&st.log, st.cfg(crate::borg_headers::borg_h::BORG_VERBOSE) != 0, &st.takes, i) {
            borg_record(&st.cmds, Record::ForgetTake(i));
        }
    }
    if go.step.forgot {
        goal(crate::borg_goal::GoalChange::Forget);
    }
    if go.step.taken {
        return true;
    }
    if go.antisummon {
        borg_record(&st.cmds, Record::Antisummon(st.borg.time.now));
    }
    goal(crate::borg_goal::GoalChange::Forget);
    false
}

/// What continuing a flow changes (Track O3, O21b): the step's own changes
/// and whether a step not taken marks the anti-summon spot. `None` where the
/// donor's `borg_flow_old` returned false at once (another flow's goal).
pub(super) struct Continued {
    step: Step,
    antisummon: bool,
    /// Where the step's entries start in the command log: the donor aimed
    /// the goal before the step wrote anything else
    mark: usize,
}

/// The decision of `borg_flow_old`, on the state as it was: which step to
/// take, and (when none is taken) whether the Borg stands on the anti-summon
/// grid it was digging to, with the goal's kind as the step's own writes
/// left it.
fn continue_flow(st: &BorgState, why: i32, rng: &mut dyn crate::rng::Draw) -> Option<Continued> {
    /* Continue */
    if i32::from(st.borg.goal.type_0) != why {
        return None;
    }

    let next = select_step(&st.borg, &st.flow.data_flow, why, st.work.get().first(), rng);
    Some(attempt_flow_step(st, next, why, rng))
}

fn attempt_flow_step(st: &BorgState, next: i32, mut kind: i32, rng: &mut dyn crate::rng::Draw) -> Continued {
    /* Try it */
    let mut step = Step::new(false, None);
    let mark = st.cmds.mark();
    if next >= 0 {
        /* Access the location */
        let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(next as usize));
        let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(next as usize));

        /* Attempt motion */
        step = borg_play_step(st, loc { y: y, x: x }, kind, rng);
    }
    if step.taken {
        return Continued { step, antisummon: false, mark };
    }

    /* The goal's kind after the step: forgetting the object wipes a take
     * goal (`borg_delete_take`, when the object is not already wiped), and
     * the step may have forgotten the goal. Only the second can change the
     * anti-summon answer below: a take goal is never a digging goal; the
     * first is kept so `kind` is the donor's (#560 review, N1). */
    if let Some(i) = step.forget_take {
        if st.takes.takes[i as usize].kidx != crate::borg_types::KindIdx(0) && kind == i32::from(borg_flow_take::GOAL_TAKE) {
            kind = 0;
        }
    }
    if step.forgot {
        kind = 0;
    }
    let (fy, fx) = st.work.get().first();
    let antisummon = kind == GOAL_DIGGING && st.borg.c.y == fy && st.borg.c.x == fx;
    Continued { step, antisummon, mark }
}

/// The "Look around" part of `borg_flow_old()`: the direction index
/// (`ddx_ddd`) of the best next grid along the committed flow, or -1.
fn select_step(borg: &crate::borg::Borg, costs: &BorgData, kind: i32, queue_first: (i32, i32), rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut b_n = 0;
    let mut b_i: i32 = -1;

    /* Flow cost of current grid */
    let mut b_c = i32::from(costs[borg.c.y as usize][borg.c.x as usize]) * 10;

    /* Prevent loops */
    b_c -= 5;

    /* Look around */
    for i in 0..8 {
        /* Grid in that direction */
        let x = borg.c.x + i32::from(crate::knowledge::ddx_ddd(i));
        let y = borg.c.y + i32::from(crate::knowledge::ddy_ddd(i));

        /* Flow cost at that grid */
        let c = i32::from(costs[y as usize][x as usize]) * 10;

        /* Never backtrack */
        if c > b_c {
            continue;
        }

        /* avoid screen edges */
        if !(1..AUTO_MAX_X).contains(&x) || !(1..AUTO_MAX_Y).contains(&y) {
            continue;
        }

        /* Notice new best value */
        if c < b_c {
            b_n = 0;
        }

        /* Apply the randomizer to equivalent values */
        if borg.tr(BI_CDEPTH) == 0 {
            b_n += 1;
            if b_n >= 2 && rng.randint0(b_n as u32) != 0 {
                continue;
            }
        } else if borg.tr(BI_CDEPTH) >= 1 {
            b_n += 1;
            if b_n >= 2 {
                continue;
            }
        }

        /* Special case when digging anti-summon corridor */
        if kind == GOAL_DIGGING
            && (crate::knowledge::ddx_ddd(i) == 0 || crate::knowledge::ddy_ddd(i) == 0)
        {
            /* No straight lines */
            let (fy, fx) = queue_first;
            if crate::knowledge::distance(borg.c, loc { x: fx, y: fy }) <= 2 {
                continue;
            }
        }

        /* Track it */
        b_i = i as i32;
        b_c = c;
    }

    b_i
}
