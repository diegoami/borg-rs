//! Bolts, balls and arcs: where a projection goes and what it hits, and their scores.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Simulate / Invoke the launching of a bolt at a monster
/// (`borg_launch_bolt_aux_hack`).
pub(super) fn borg_launch_bolt_aux_hack(st: &BorgState, sc: &mut FightScratch, i: i32, dam: i32, typ: i32, ammo_location: i32) -> i32 {
    let mut walls = 0;
    let mut unknown = 0;

    /* Monster */
    let kill = st.kills.kills[i as usize];
    let r = kill.r_idx;

    /* Skip dead monsters */
    if r == crate::borg_types::RaceIdx(0) {
        return 0;
    }

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }

    /* Require current knowledge */
    if borg_timer(&st.borg, kill.when) > 2 {
        return 0;
    }

    /* Acquire location */
    let x = kill.pos.x;
    let y = kill.pos.y;

    /* Acquire the grid */
    let ag = grid(&st.cave, loc { x: x, y: y });

    /* Never shoot walls/doors */
    if !borg_cave_floor_grid(&ag) {
        return 0;
    }

    /* dont shoot at ghosts if not on known floor grid */
    let feat = u32::from(ag.feat);
    if rf(r, RF_PASS_WALL) && (feat != FEAT_FLOOR && feat != FEAT_OPEN && feat != FEAT_BROKEN && !ag.trap)
    {
        return 0;
    }

    /* dont shoot at ghosts in walls, not perfect */
    if rf(r, RF_PASS_WALL) {
        /* if 2 walls and 1 unknown skip this monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let ag = grid(&st.cave, loc { x: kill.pos.x + o_x, y: kill.pos.y + o_y });
                let f = u32::from(ag.feat);

                if (FEAT_MAGMA..=FEAT_PERM).contains(&f) {
                    walls += 1;
                }
                if f == FEAT_NONE {
                    unknown += 1;
                }
            }
        }
        /* Is the ghost likely in a wall? */
        if walls >= 2 && unknown >= 1 {
            return 0;
        }
    }

    /* Calculate damage */
    let mut d = borg_launch_damage_one(st, sc, i, dam, typ, ammo_location);

    /* Return Damage, on Teleport Other, true damage is
     * calculated elsewhere */
    if typ as u32 == BORG_ATTACK_AWAY_ALL || typ as u32 == BORG_ATTACK_AWAY_ALL_MORGOTH {
        return d;
    }

    /* Return Damage as pure danger of the monster */
    if typ as u32 == BORG_ATTACK_AWAY_EVIL {
        return d;
    }

    /* Return 0 if the true damage (w/o the danger bonus) is 0 */
    if d <= 0 {
        return d;
    }

    /* Calculate danger (at the monster's grid: `x`, `y` are still the
     * monster's position, or its last neighbour for a ghost) */
    let (dy, dx) = if rf(r, RF_PASS_WALL) { (kill.pos.y + 1, kill.pos.x + 1) } else { (y, x) };
    let p2 = borg_danger_one_kill(st, loc { y: dy, x: dx }, 1, i, true, false);

    /* Avoid waking most "hard" sleeping monsters */
    // (Patched carry 0148 leaves a sleeper alone when the damage does not
    // exceed its hit points, `d <= power`; the stock test is `d < power`.)
    let sleeper = if cfg!(feature = "vanilla-angband") { d < i32::from(kill.power) } else { d <= i32::from(kill.power) };
    if !kill.awake && p2 > avoid(&st.borg) / 2 && sleeper {
        return -999;
    }

    /* Ignore sleeping town monsters */
    if tr(&st.borg, BI_CDEPTH) == 0 && !kill.awake {
        return 0;
    }

    /* Calculate "danger" to player */
    let p1 = danger_one_here(st, 1, i, false);

    /* Extra bonus for damage that takes the monster below zero HP. */
    if d > i32::from(kill.power)
        || (cfg!(feature = "vanilla-angband") && d == i32::from(kill.power))
    {
        d *= 2;
    }

    /* Add in dangers */
    d + p1
}

/// Determine the penalty for destroying stuff by launching a spell at it
/// (`borg_launch_destroy_stuff`).
pub(super) fn borg_launch_destroy_stuff(st: &BorgState, ag: &BorgGrid, typ: i32) -> i32 {
    let take = &st.takes.takes[usize::from(ag.take)];
    let k_ptr = crate::knowledge::kind(take.kidx);
    let iv = &st.item_val;

    match typ as u32 {
        BORG_ATTACK_ACID => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_BOOTS as i32 && !st.game.kind_aware(take.kidx) {
                return 20;
            }
        }
        BORG_ATTACK_ELEC => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_RING as i32 && !st.game.kind_aware(take.kidx) {
                return 20;
            }
            if k_ptr.tval == TV_RING as i32 && k_ptr.sval == iv.sv_ring_speed {
                return 2000;
            }
        }
        BORG_ATTACK_FIRE => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_BOOTS as i32 && !st.game.kind_aware(take.kidx) {
                return 20;
            }
        }
        BORG_ATTACK_COLD => {
            if k_ptr.tval == TV_POTION as i32 {
                let need = &st.borg.need_statgain;
                /* Extra penalty for cool potions */
                if !st.game.kind_aware(take.kidx)
                    || k_ptr.sval == iv.sv_potion_healing
                    || k_ptr.sval == iv.sv_potion_star_healing
                    || k_ptr.sval == iv.sv_potion_life
                    || (k_ptr.sval == iv.sv_potion_inc_str && need[STAT_STR as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_int && need[STAT_INT as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_wis && need[STAT_WIS as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_dex && need[STAT_DEX as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_con && need[STAT_CON as usize])
                {
                    return 2000;
                }

                return 20;
            }
        }
        /* Used against uniques, allow the stuff to burn */
        BORG_ATTACK_MANA => {}
        _ => {}
    }

    0
}

/// The "stop here" result of the path scans: beams (`rad == -1`) and
/// "dispels" (`rad == 10`) keep what they collected, everything else
/// scores 0.
pub(super) fn path_stop(rad: i32, n: i32) -> i32 {
    if rad != -1 && rad != 10 {
        0
    } else {
        n
    }
}

/// "Stop at unseen walls / we just shot and missed": with
/// `successful_target < 0` the shot is skipped (a miss of -12 or worse is
/// forgotten, so only one round is skipped). `true` = stop.
pub(super) fn missed_before(sc: &mut FightScratch) -> bool {
    if sc.successful_target < 0 {
        /* When throwing things, it is common to just 'miss' */
        /* Skip only one round in this case */
        if sc.successful_target <= -12 {
            sc.successful_target = 0;
        }
        return true;
    }
    false
}

/// "if this area has been magic mapped, ok to shoot in the dark" is
/// false: no wall detection in the four panels around `(q_x, q_y)` and
/// the region's fear below `avoidance / 20` (C's `&&` order).
pub(super) fn not_mapped(borg: &crate::borg::Borg, danger: &crate::borg_danger::DangerState, update: &crate::borg_update::UpdateState, q_at: loc) -> bool {
    let (q_x, q_y) = (q_at.x, q_at.y);
    !update.detect(Detect::Wall, loc { y: q_y, x: q_x })
        && !update.detect(Detect::Wall, loc { y: q_y, x: q_x + 1 })
        && !update.detect(Detect::Wall, loc { y: q_y + 1, x: q_x })
        && !update.detect(Detect::Wall, loc { y: q_y + 1, x: q_x + 1 })
        && i32::from(danger.fear_region[(borg.c.y / 11) as usize][(borg.c.x / 11) as usize])
            < avoid(&borg) / 20
}

/// Determine the "reward" of launching a beam/bolt/ball at a location
/// (`borg_launch_bolt_at_location`).
///
/// An "unreachable" location always has zero reward.
///
/// Basically, we sum the "rewards" of doing the appropriate amount of
/// damage to each of the "affected" monsters.
#[allow(clippy::too_many_arguments)]
pub(super) fn borg_launch_bolt_at_location(
    st: &BorgState,
    sc: &mut FightScratch,
    at: loc,
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    let (y, x) = (at.y, at.x);
    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid(&st.game);
    let q_y = st.core.w_y / borg_panel_hgt(&st.game);

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !st.game.in_bounds_fully(loc { x: x, y: y }) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(&st.cave, loc { x: x2, y: y2 }).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = crate::knowledge::race(kill_r).light;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, loc { y: y1, x: x1 }, loc { y: y2, x: x2 });

        /* Bounds Check */
        if !st.game.in_bounds_fully(loc { x: x, y: y }) {
            break;
        }

        /* Get the grid of the pathway */
        let ag = grid(&st.cave, loc { x: x, y: y });

        /* Stop at walls */
        /* note if beam, this is the end of the beam */
        /* dispel spells act like beams (sort of) */
        if !borg_cave_floor_grid(&ag) || u32::from(ag.feat) == FEAT_PASS_RUBBLE {
            return path_stop(rad, n);
        }

        /* Collect damage (bolts/beams); the stock Borg also collects for
         * the dispels (rad 10), which keep going like beams (#502) */
        let beam_like = cfg!(feature = "vanilla-angband") && rad == 10;
        if rad <= 0 || beam_like {
            n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam, typ, ammo_location);
        }

        /* Check for arrival at "final target" */
        /* except beams, which keep going. */
        if rad != -1 && !beam_like && (x == x2 && y == y2) {
            break;
        }

        /* Stop bolts at monsters  */
        if rad == 0 && ag.kill != 0 {
            return n;
        }

        /* The missile path can be complicated.  There are several checks
         * which need to be made.  First we assume that we targeting
         * a monster.  That monster could be known from either sight or
         * ESP.  If the entire pathway from us to the monster is known,
         * then there is no concern.  But if the borg is shooting through
         * unknown grids, then there is a concern when he has ESP; without
         * ESP he would not see that monster if the unknown grids
         * contained walls or closed doors.
         *
         * 1.  ESP Inactive
         *   A.  No Infravision
         *       -Then the monster must be in a lit grid. OK to shoot
         *   B.  Yes Infravision
         *       -Then the monster must be projectable()  OK to shoot
         * 2.  ESP Active
         *   A. No Infravision
         *       -Then the monster could be in a lit grid.  Try to shoot
         *       -Or I detect it with ESP and it's not projectable().
         *   B.  Yes Infravision
         *       -Then the monster could be projectable()
         *       -Or I detect it with ESP and it's not projectable().
         *   -In the cases of ESP Active, the borg will test fire a missile.
         *    Then wait for a 'painful ouch' from the monster.
         *
         * Low level borgs will not take the shot unless they have
         * a clean and known pathway.  Borgs over a certain clevel,
         * will attempt the shot and listen for the 'ouch' response
         * to know that the clear.  If no 'Ouch' is heard, then the
         * borg will assume there is a wall in the way.  Exception to
         * this is with arrows.  Arrows can miss the target or fall
         * fall short, in which case no 'ouch' is heard.  So the borg
         * allowed to miss two shots with arrows/bolts/thrown objects.
         */

        /* dont do the check if esp */
        if tr(&st.borg, BI_ESP) == 0 {
            /* Check the missile path--no Infra, no HAS_LIGHT */
            if tr(&st.borg, BI_INFRA) <= 0 && r_light <= 0 {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(sc) {
                return path_stop(rad, n);
            }
        } else {
            /* I do have ESP */
            /* if this area has been magic mapped,
             * ok to shoot in the dark
             */
            if not_mapped(&st.borg, &st.danger, &st.update, loc { x: q_x, y: q_y }) {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
                /* Stop at unseen walls */
                /* We just shot and missed, this is our next shot */
                if missed_before(sc) {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(sc) {
                return path_stop(rad, n);
            }
        }
        dist += 1;
    }

    /* Bolt/Beam attack */
    if rad <= 0 {
        return n;
    }

    /* Excessive distance */
    if dist >= max {
        return 0;
    }

    /* Check monsters and objects in blast radius */
    /* the stock Borg's box stops one short of the radius (#502) */
    let reach = if cfg!(feature = "vanilla-angband") { rad - 1 } else { rad };
    for ry in (y2 - rad)..=(y2 + reach) {
        for rx in (x2 - rad)..=(x2 + reach) {
            /* Bounds check */
            if !st.game.in_bounds(loc { x: rx, y: ry }) {
                continue;
            }

            /* Get the grid */
            let ag = grid(&st.cave, loc { x: rx, y: ry });

            /* Check distance */
            let mut r = borg_distance(loc { y: y2, x: x2 }, loc { y: ry, x: rx });

            /* Maximal distance */
            if r > rad {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(&st.cave, &st.game, loc { y: y2, x: x2 }, loc { y: ry, x: rx }) {
                continue;
            }

            /*  dispel spells should hurt the same no matter the rad: make r= y
             * and x */
            if rad == 10 {
                r = 0;
            }

            /* Collect damage, lowered by distance */
            n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam / (r + 1), typ, ammo_location);

            /* probable damage int was just changed by b_l_b_a_h*/

            /* check destroyed stuff. */
            let ag = grid(&st.cave, loc { x: rx, y: ry });
            if ag.take != 0 && st.takes.takes[usize::from(ag.take)].kidx != crate::borg_types::KindIdx(0) {
                n -= borg_launch_destroy_stuff(st, &ag, typ);
            }
        }
    }

    /* Result */
    n
}

/// Simulate/Apply the optimal result of launching a beam/bolt/ball
/// (`borg_launch_bolt`).
///
/// Note that "beams" have a "rad" of "-1", "bolts" have a "rad" of "0",
/// and "balls" have a "rad" of "2" or "3", depending on "blast radius".
///  dispel spells have a rad  of 10
/// Score of launching a bolt or ball at the best location of the target list
/// (`borg_launch_bolt`, Track O, O3): its value, with the location the
/// donor's second pass aimed at recorded in `sc`.
pub(crate) fn borg_launch_bolt_score(
    st: &BorgState,
    sc: &mut FightScratch,
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    let targets: Vec<(i32, i32)> = (0..usize::from(st.work.get().temp_n as u16)).map(|i| st.work.get().temp_at(i)).collect();
    borg_launch_bolt_score_on(st, sc, &targets, rad, dam, typ, max, ammo_location)
}

/// `borg_launch_bolt` over the given target list (`borg_temp_*`), which
/// the Teleport Other defences fill themselves.
#[allow(clippy::too_many_arguments)]
pub(crate) fn borg_launch_bolt_score_on(
    st: &BorgState,
    sc: &mut FightScratch,
    targets: &[(i32, i32)],
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_n: i32 = -1;
    let mut b_o_y = 0;
    let mut b_o_x = 0;
    let mut b_d = max_range();

    /* Examine possible destinations */

    /* This will allow the borg to target places adjacent to a monster
     * in order to exploit and abuse a feature of the game.  Whereas,
     * the borg, while targeting a monster will not score d/t walls, he
     * could land a successful hit by targeting adjacent to the monster.
     * For example:
     * ######################
     * #####....@......######
     * ############Px........
     * ######################
     * In order to hit the P, the borg must target the x and not the P.
     *
     */
    let mut i = 0;
    while (i as usize) < targets.len() {
        let (ty, tx) = targets[i as usize];

        /* Consider each adjacent spot to and on top of the monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let x = tx + o_x;
                let y = ty + o_y;

                /* Reset Teleport Other variables */
                sc.tp_other.n = 0;
                let mut n = 0;

                /* Bounds check */
                if !st.game.in_bounds(loc { x: x, y: y }) {
                    continue;
                }

                /* Remember how far away the monster is */
                let d = dist_to(&st.borg, loc { x: tx, y: ty });

                /* Skip certain types of Offset attacks */
                if (x != tx || y != ty) && typ as u32 == BORG_ATTACK_AWAY_ALL {
                    continue;
                }

                /* Skip places that are out of range */
                if dist_to(&st.borg, loc { x: x, y: y }) > max {
                    continue;
                }

                /* Consider it if its a ball spell or right on top of it */
                if (rad >= 2 && u32::from(grid(&st.cave, loc { x: x, y: y }).feat) != FEAT_NONE) || (y == ty && x == tx) {
                    n = borg_launch_bolt_at_location(st, sc, loc { y: y, x: x }, rad, dam, typ, max, ammo_location);
                }

                /* Teleport Other is now considered */
                if typ as u32 == BORG_ATTACK_AWAY_ALL && n > 0 {
                    /* Consider danger with certain monsters removed
                     * from the danger check.  They were removed from the list
                     * of considered monsters (borg_tp_other array)
                     */
                    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
                    let me = Me::of(st).with_tp_other(&sc.tp_other);
                    n = borg_danger_as(st, &me, loc { y: cy, x: cx }, 1, true, false);

                    /* since this is the danger after monster removal */
                    /* and dam for tel away is the previous danger */
                    /* we want the biggest reduction in danger */
                    n = dam - n;
                }

                /* Reset Teleport Other variables */
                sc.tp_other.n = 0;

                /* Skip useless attacks */
                if n <= 0 {
                    continue;
                }

                /* The game forbids targeting the outside walls */
                if x == 0 || y == 0 || x == DUNGEON_WID - 1 || y == DUNGEON_HGT - 1 {
                    continue;
                }

                /* Collect best attack */
                if b_i >= 0 && n < b_n {
                    continue;
                }

                /* Skip attacking farther monster if rewards are equal. */
                if n == b_n && d > b_d {
                    continue;
                }

                /* Track it */
                b_i = i;
                b_n = n;
                b_o_y = o_y;
                b_o_x = o_x;
                b_d = d;
            }
        }
        i += 1;
    }
    if b_i == -1 {
        /* the stock Borg returns its "no target" score, -1 (#502) */
        return if cfg!(feature = "vanilla-angband") { b_n } else { 0 };
    }

    /* Reset Teleport Other variables */
    sc.tp_other.n = 0;

    /* The donor's second pass saved this location and targeted it */
    let (ty, tx) = targets[b_i as usize];
    let g = loc { x: tx + b_o_x, y: ty + b_o_y };

    /* will need to add SINGLE COMBAT and COMMAND if those end up coded */
    let require_monster = typ as u32 == BORG_ATTACK_CURSE;
    sc.events.push(FightEvent::Target(g, require_monster));

    /* Result */
    b_n
}

/// Determine the "reward" of launching an arc/spray/cone at a location
/// (`borg_launch_arc_at_location`).
///
/// This code is copied from borg_launch_bolt_at_location
/// both need to be optimized for shared code !FIX
pub(super) fn borg_launch_arc_at_location(st: &BorgState, sc: &mut FightScratch, at: loc, degrees: i32, dam: i32, typ: i32, max: i32) -> i32 {
    let (y, x) = (at.y, at.x);
    let mut path_grids = [loc { x: 0, y: 0 }; 256];

    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid(&st.game);
    let q_y = st.core.w_y / borg_panel_hgt(&st.game);

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !st.game.in_bounds_fully(loc { x: x, y: y }) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(&st.cave, loc { x: x2, y: y2 }).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = crate::knowledge::race(kill_r).light;

    /* starting square is always good */
    path_grids[0].x = x;
    path_grids[0].y = y;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, loc { y: y1, x: x1 }, loc { y: y2, x: x2 });

        /* Bounds Check */
        if !st.game.in_bounds_fully(loc { x: x, y: y }) {
            break;
        }

        let ag = grid(&st.cave, loc { x: x, y: y });

        /* Stop at walls */
        /* note if beam, this is the end of the beam */
        /* dispel spells act like beams (sort of) */
        if !borg_cave_floor_grid(&ag) || u32::from(ag.feat) == FEAT_PASS_RUBBLE {
            break;
        }

        path_grids[dist as usize].x = x;
        path_grids[dist as usize].y = y;

        /* Check for arrival at "final target" */
        /* except beams, which keep going. */
        if x == x2 && y == y2 {
            break;
        }

        /* check unmapped squares */
        if u32::from(ag.feat) == FEAT_NONE {
            /* Check if we have ESP */
            if tr(&st.borg, BI_ESP) != 0 {
                /* no Infra, no HAS_LIGHT */
                if tr(&st.borg, BI_INFRA) <= 0 && r_light <= 0 {
                    break;
                }
            } else {
                /* no ESP */
                /* if this area has been magic mapped,
                 * ok to shoot in the dark
                 */
                if not_mapped(&st.borg, &st.danger, &st.update, loc { x: q_x, y: q_y }) {
                    break;
                }
            }

            /* Stop if we missed previously */
            if missed_before(sc) {
                /* reset the "miss" so only one shot is skipped  */
                break;
            }
        }
        dist += 1;
    }

    if dist < 21 {
        dist -= 1;
    } else {
        dist = 20;
    }

    /* Use angle comparison to delineate an arc. */

    /* reorient arc beam */
    let n1 = loc { y: path_grids[dist as usize].y - y1, x: path_grids[dist as usize].x - x1 };

    /* Check monsters and objects in blast radius and on the arc */
    /* for an arc, blast radius starts at player */
    /* the stock Borg's box stops one short of the range (#502) */
    let reach = if cfg!(feature = "vanilla-angband") { max - 1 } else { max };
    for ry in (y1 - max)..=(y1 + reach) {
        for rx in (x1 - max)..=(x1 + reach) {
            /* Bounds check */
            if !st.game.in_bounds(loc { x: rx, y: ry }) {
                continue;
            }

            /* Get the grid */
            let ag = grid(&st.cave, loc { x: rx, y: ry });

            /* Check distance */
            let r = borg_distance(loc { y: y1, x: x1 }, loc { y: ry, x: rx });

            /* Maximal distance */
            if r > max {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(&st.cave, &st.game, loc { y: y1, x: x1 }, loc { y: ry, x: rx }) {
                continue;
            }

            /* check on angle */
            /* The current grid's offset from the arc's origin. */
            /* The stock Borg reads the last grid of the path here, not the
             * current grid, so every grid in range passes its angle test
             * when that grid is the arc's end (#502) */
            let n2 = if cfg!(feature = "vanilla-angband") { loc { y: y - y1, x: x - x1 } } else { loc { y: ry - y1, x: rx - x1 } };

            /* Find the angular difference (/2) between the lines to
             * the end of the arc's center-line and to the current grid.
             */
            let rotate = 90 - i32::from(crate::knowledge::get_angle_to_grid(n1));
            let tmp = (i32::from(crate::knowledge::get_angle_to_grid(n2)) + rotate).abs() % 180;
            let diff = (90 - tmp).abs();

            /* If difference is greater then that allowed, skip it,
             * unless it's on the target path */
            if diff >= (degrees + 6) / 4 {
                continue;
            }

            if ag.kill != 0 {
                /* Collect damage, lowered by distance */
                n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam / (r + 1), typ, 0);
            }

            let ag = grid(&st.cave, loc { x: rx, y: ry });
            if ag.take != 0 && st.takes.takes[usize::from(ag.take)].kidx != crate::borg_types::KindIdx(0) {
                n -= borg_launch_destroy_stuff(st, &ag, typ);
            }
        }
    }

    /* Result */
    n
}

/// Simulate/Apply the optimal result of launching an arc/cone/spray
/// (`borg_launch_arc`).
pub(super) fn borg_launch_arc_score(st: &BorgState, sc: &mut FightScratch, degrees: i32, dam: i32, typ: i32, mut max: i32) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_n: i32 = -1;

    /* (the offsets are never changed: arcs aim at the monster) */
    let b_o_y = 0;
    let b_o_x = 0;
    let mut b_d = max_range();

    if max > 20 {
        max = 20;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);
        i += 1;

        /* Remember how far away the monster is */
        let d = dist_to(&st.borg, loc { x: x, y: y });

        /* Skip places that are out of range */
        if d > max {
            continue;
        }

        /* Consider it if its a ball spell or right on top of it */
        let n = borg_launch_arc_at_location(st, sc, loc { y: y, x: x }, degrees, dam, typ, max);

        /* Skip useless attacks */
        if n <= 0 {
            continue;
        }

        /* Collect best attack */
        if b_i >= 0 && n < b_n {
            continue;
        }

        /* Skip attacking farther monster if rewards are equal. */
        if n == b_n && d > b_d {
            continue;
        }

        /* Track it */
        b_i = i - 1;
        b_n = n;
        b_d = d;
    }
    if b_i == -1 {
        return b_n;
    }

    /* The donor's second pass saved this location and targeted it */
    let (ty, tx) = st.work.get().temp_at(b_i as usize);
    sc.events.push(FightEvent::Target(loc { x: tx + b_o_x, y: ty + b_o_y }, false));

    /* Result */
    b_n
}
