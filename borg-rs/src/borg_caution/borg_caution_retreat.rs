//! Retreating: to stairs, away from danger, backing off.
//!
//! Moved from `borg_caution.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;
use crate::borg_execute::{borg_record, Record};
use crate::borg_goal::GoalChange;

/// Notes on where the Borg stands: on a glyph, on stairs. Returns
/// `(on_upstair, on_dnstair)`, which C sets to `false` when the Borg stands
/// on such stairs (and leaves `false` otherwise).
pub(super) fn note_standing(st: &BorgState) -> (bool, bool) {
    let mut on_upstair = false;
    let mut on_dnstair = false;

    // Comment on glyph
    let mut i = 0;
    while i < i32::from(st.glyph.track.num) {
        let iu = i as usize;
        if st.glyph.track.y[iu] == st.borg.c.y && st.glyph.track.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(&st.log, "# Standing on Glyph");
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.less.num) {
        let iu = i as usize;
        if st.stairs.less.y[iu] == st.borg.c.y && st.stairs.less.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(&st.log, "# Standing on up-stairs");
            on_upstair = false;
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.more.num) {
        let iu = i as usize;
        if st.stairs.more.y[iu] == st.borg.c.y && st.stairs.more.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(&st.log, "# Standing on dn-stairs");
            on_dnstair = false;
        }
        i += 1;
    }
    (on_upstair, on_dnstair)
}

/// The distance of the nearest stair of `track` without a monster on it,
/// or -1.
///
/// The vanilla build keeps the stock Borg's scan, which keeps the farthest
/// free stair ("skip the closer ones"); the patched build carries
/// better-borg-c's 0055 (neo-angband-tracker#153), which keeps the nearest
/// (#497).
pub(super) fn nearest_free_stair(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState, stairs: &crate::borg_flow_stairs::StairsState, up: bool) -> i32 {
    let track = if up { &stairs.less } else { &stairs.more };
    let mut best = -1;
    for i in 0..track.num.max(0) as usize {
        let x = track.x[i];
        let y = track.y[i];

        // How far is the nearest stair
        let j = crate::knowledge::distance(borg.c, loc { x, y });

        // Skip stairs if a monster is on the stair
        if cave.grid(loc { x: x, y: y }).kill != 0 {
            continue;
        }

        if cfg!(feature = "vanilla-angband") {
            // skip the closer ones
            if best >= j {
                continue;
            }
        } else {
            // skip the farther ones
            if best <= j && best != -1 {
                continue;
            }
        }

        // track it
        best = j;
    }
    best
}

/// `borg_flow_stair_less/more(GOAL_FLEE, ...)` with `borg.status.desperate`
/// set around the call; notes `why` when it worked.
pub(super) fn desperate_flow(st: &mut BorgState, up: bool, why: &str, rng: &mut dyn crate::rng::Draw) -> bool {
    st.borg.status.desperate = true;
    let ok = if up {
        borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng)
    } else {
        borg_flow_stair_more(st, GOAL_FLEE, false, false, StairFlowCommit::Immediate, rng)
    };
    if ok {
        // Note
        borg_note(&st.log, why);

        if !cfg!(feature = "vanilla-angband") {
            if up {
                st.borg.time.flee_less = st.borg.time.now;
            } else {
                st.borg.time.flee_more = st.borg.time.now;
            }
        }
        st.borg.status.desperate = false;
        return true;
    }
    st.borg.status.desperate = false;
    false
}

/// Desperation: head for stairs (the "Flee on foot" block of
/// `borg_caution`). If you are low level and near the stairs and you can
/// hop onto them in very few steps, try to head to them out of
/// desperation.
pub(super) fn desperate_for_stairs(st: &mut BorgState, pos_danger: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    // Check for an existing "up stairs"
    let b_j = nearest_free_stair(&st.borg, &st.cave, &st.stairs, true);

    // Check for an existing "down stairs"
    let b_m = nearest_free_stair(&st.borg, &st.cave, &st.stairs, false);

    // If you are within a few (3) steps of the stairs
    // and you can take some damage to get there
    // go for it
    if b_j < 3
        && b_j != -1
        && pos_danger < st.borg.tr(BI_CURHP)
        && desperate_flow(st, true, "# Desperate for Stairs (one)", rng)
    {
        return true;
    }

    // If you are next to steps of the stairs go for it
    if b_j <= 2 && b_j != -1 && desperate_flow(st, true, "# Desperate for Stairs (two)", rng) {
        return true;
    }

    // Low level guys tend to waste money reading the recall scrolls
    if b_j < 20 && b_j != -1 && st.borg.mon.scary && st.borg.tr(BI_CLEVEL) < 20 {
        let mut safe = true;

        // do not attempt it if an adjacent monster is faster than me
        for i in 0..8 {
            let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(i));
            let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(i));

            // check for bounds
            if !st.game.in_bounds(loc { x: x, y: y }) {
                continue;
            }

            // Monster there ?
            let kill = st.cave.grid(loc { x: x, y: y }).kill;
            if kill == 0 {
                continue;
            }

            // Access the monster and check it's speed
            if i32::from(st.kills.kills[usize::from(kill)].speed) > st.borg.tr(BI_SPEED) {
                safe = false;
            }
        }

        // Don't run from Grip or Fang
        if (st.borg.tr(BI_CDEPTH) <= 5 && st.borg.tr(BI_CDEPTH) != 0 && st.borg.near.unique != 0)
            || !safe
        {
            // try to take them on, you cant outrun them
        } else if desperate_flow(st, true, "# Desperate for Stairs (three)", rng) {
            return true;
        }
    }

    // If you are next to steps of the down stairs go for it
    b_m <= 2 && b_m != -1 && desperate_flow(st, false, "# Desperate for Stairs (four)", rng)
}

/// Strategic retreat to a "happy" grid in view (the first "Retreat" block
/// of `borg_caution`).
pub(super) fn retreat(st: &BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    let mut b_r = -1;
    let mut b_p = -1;
    let mut p1 = -1;
    let mut b_x = st.borg.c.x;
    let mut b_y = st.borg.c.y;

    // Scan the useful viewable grids
    let mut j = 1;
    while j < i32::from(st.view.view_n) {
        let mut x1 = st.borg.c.x;
        let mut y1 = st.borg.c.y;

        let x2 = i32::from(st.view.view_x[j as usize]);
        let y2 = i32::from(st.view.view_y[j as usize]);
        j += 1;

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Require "floor" grids
        if !borg_cave_floor_bold(&st.cave, &st.game, loc { y: y2, x: x2 }) {
            continue;
        }

        // Try to avoid pillar dancing if at good health
        if bouncing(&st.borg, &st.flow, loc { y: y2, x: x2 }) {
            continue;
        }

        // Require "happy" grids (most of the time)
        if !crate::borg_flow_misc::borg_happy_grid_bold(st, loc { y: y2, x: x2 }) {
            continue;
        }

        // Track "nearest" grid
        if b_r >= 0 {
            let ay = (y2 - y1).abs();
            let ax = (x2 - x1).abs();

            // Ignore "distant" locations
            if ax > b_r || ay > b_r {
                continue;
            }
        }

        // Reset
        let mut r = 0;

        // Simulate movement
        loop {
            // Obtain direction
            let d = crate::borg_flow_misc::borg_goto_dir(&st.cave, &st.game, loc { y: y1, x: x1 }, loc { y: y2, x: x2 });

            // Verify direction
            if d == Dir(0) || d == Dir(5) {
                break;
            }

            // Track distance
            r += 1;

            // Simulate the step
            y1 += d.dy();
            x1 += d.dx();

            // Lets make one more check that we are not bouncing
            if bouncing(&st.borg, &st.flow, loc { y: y1, x: x1 }) {
                break;
            }

            // Require floor
            let ag = *st.cave.grid(loc { x: x1, y: y1 });
            if !borg_cave_floor_grid(&ag)
                || (u32::from(ag.feat) == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0)
            {
                break;
            }

            // Require it to be somewhat close
            if r >= 10 {
                break;
            }

            // Check danger of that spot
            p1 = borg_danger(st, loc { y: y1, x: x1 }, 1, true, false);
            if p1 >= pos_danger {
                break;
            }

            // make sure it is not dangerous to take the first step; unless
            // surrounded.
            if r == 1 {
                // Not surrounded or surrounded and ignoring
                if !borg_surround || (borg_surround && st.borg.goal.ignoring) {
                    if p1 >= st.borg.tr(BI_CURHP) * 4 / 10 {
                        break;
                    }

                    // Ought to be worth it
                    if p1 > pos_danger * 5 / 10 {
                        break;
                    }
                } else {
                    // Surrounded, try to back-up
                    if st.borg.tr(BI_CLEVEL) >= 20 {
                        let limit = if b_r <= 5 {
                            st.borg.tr(BI_CURHP) * 15 / 10
                        } else {
                            st.borg.tr(BI_CURHP)
                        };
                        if p1 >= limit {
                            break;
                        }
                    } else if p1 >= st.borg.tr(BI_CURHP) * 4 {
                        break;
                    }
                }

                // A faster monster adjacent to the first step can hit us there.
                // The patched build carries better-borg-c's 0138
                // (neo-angband-tracker#154); the stock Borg's check only
                // leaves its monster loop, so the vanilla build keeps the
                // grid (#497).
                if !cfg!(feature = "vanilla-angband")
                    && !borg_surround
                    && st.kills.kills[1..st.kills.nxt.max(1) as usize]
                        .iter()
                        .any(|kill| {
                            kill.r_idx != crate::borg_types::RaceIdx(0)
                                && borg_timer(&st.borg, kill.when) <= 2
                                && crate::knowledge::distance(kill.pos, loc { x: x1, y: y1 }) <= 1
                                && i32::from(kill.speed) > st.borg.tr(BI_SPEED)
                        })
                {
                    break;
                }
            }

            let ag = *st.cave.grid(loc { x: x1, y: y1 });

            // Skip monsters
            if ag.kill != 0 {
                break;
            }

            // Skip traps
            if ag.trap && !ag.glyph {
                break;
            }

            // Safe arrival
            if x1 == x2 && y1 == y2 {
                // Save distance
                b_r = r;
                b_p = p1;

                // Save location
                b_x = x2;
                b_y = y2;

                // Done
                break;
            }
        }
    }

    // Retreat
    if b_r >= 0 {
        // Save direction
        let b_d = crate::borg_flow_misc::borg_goto_dir(&st.cave, &st.game, st.borg.c, loc { y: b_y, x: b_x });

        // Set goal (written after the step, O18: nothing reads it between)
        let (gx, gy) = (st.borg.c.x + b_d.dx(), st.borg.c.y + b_d.dy());

        // Note
        let note = format!(
            "# Retreating to {},{} (distance {}) via {},{} ({} > {})",
            b_y, b_x, b_r, gy, gx, pos_danger, b_p
        );
        borg_note(&st.log, &note);

        // Strategic retreat
        borg_execute(&st.cmds, Command::Move(b_d));

        // Set the goal, then reset my Movement and Flow Goals
        for change in [GoalChange::AimX(gx), GoalChange::AimY(gy), GoalChange::Forget] {
            borg_record(&st.cmds, Record::Goal(change));
        }

        // Success
        return true;
    }
    false
}

/// Back away from danger to an adjacent grid (the "Back away" block of
/// `borg_caution`).
pub(super) fn back_away(st: &BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    let mut b_i = -1;
    let mut g_k = 0;
    // Whether the grid being examined is next to a monster (reset per grid in the patched build, #497)
    let mut adjacent_monster = false;

    // Current danger
    let mut b_k = pos_danger;

    // Fake the danger down if surrounded so that he can move.
    if borg_surround {
        b_k = b_k * 12 / 10;
    }

    // Check the freedom
    let mut b_f = borg_freedom(&st.borg, &st.stairs, st.borg.c);

    // Attempt to find a better grid
    for i in 0..8 {
        let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(i));

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Access the grid
        let ag = *st.cave.grid(loc { x: x, y: y });

        // Skip walls/doors
        if !borg_cave_floor_grid(&ag) {
            continue;
        }

        // Skip monster grids
        if ag.kill != 0 {
            continue;
        }

        // Mega-Hack -- skip stores XXX XXX XXX
        if crate::knowledge::feat_is_shop(i32::from(ag.feat)) {
            continue;
        }

        // Mega-Hack -- skip traps XXX XXX XXX
        // The stock Borg ends the whole scan at a trap; the patched build
        // carries better-borg-c's 0056 (neo-angband-tracker#155), which skips
        // only the trapped grid (#497).
        if ag.trap && !ag.glyph {
            if cfg!(feature = "vanilla-angband") {
                break;
            }
            continue;
        }

        // If i was here last round and 3 rounds ago, suggesting a "bounce"
        if bouncing(&st.borg, &st.flow, loc { y: y, x: x }) {
            continue;
        }

        // Skip this grid if it is adjacent to a monster.  He will just hit
        // me when I land on that grid.
        // The patched build clears the flag for each grid (0056); the stock
        // Borg never clears it, so once one grid is next to a monster every
        // later grid is skipped too (#497).
        if !cfg!(feature = "vanilla-angband") {
            adjacent_monster = false;
        }
        for ii in 1..i32::from(st.kills.nxt).max(1) {
            let kill = &st.kills.kills[ii as usize];

            // Skip dead monsters
            if kill.r_idx == crate::borg_types::RaceIdx(0) {
                continue;
            }

            // Require current knowledge
            if borg_timer(&st.borg, kill.when) > 2 {
                continue;
            }

            // Check distance -- 1 grid away
            if crate::knowledge::distance(kill.pos, loc { x, y }) <= 1 && !borg_surround {
                adjacent_monster = true;
            }

            // Check distance -- 2 grids away and he is faster than me
            if crate::knowledge::distance(kill.pos, loc { x, y }) <= 2
                && i32::from(kill.speed) > st.borg.tr(BI_SPEED)
                && !borg_surround
            {
                adjacent_monster = true;
            }
        }

        // Skip this grid consideration because it is next to a monster
        if adjacent_monster {
            continue;
        }

        // Extract the danger there
        let k = borg_danger(st, loc { y: y, x: x }, 1, true, false);

        // Skip this grid if danger is higher than my HP.
        // Take my chances with fighting.
        if k > i32::from(st.borg.avoidance) {
            continue;
        }

        // Skip this grid if it is not really worth backing up.  Look for a
        // 40% reduction in the danger if higher level.  If the danger of
        // the new grid is close to the danger of my current grid, I'll stay
        // and fight.
        if st.borg.tr(BI_MAXCLEVEL) >= 35 && k > b_k * 6 / 10 {
            continue;
        }

        // Skip this grid if it is not really worth backing up.  If the
        // danger of the new grid is close to the danger of my current grid,
        // I'll stay and fight unless I am low level and there is an
        // adjacent monster.
        if st.borg.tr(BI_MAXCLEVEL) < 35 && !adjacent_monster && k > b_k * 8 / 10 {
            continue;
        }

        // Skip higher danger
        //     note: if surrounded, then b_k has been adjusted to a higher
        // number to make his current grid seem more dangerous.  This will
        // encourage him to Back-Up.
        if k > b_k {
            continue;
        }

        // Record the danger of this preferred grid
        g_k = k;

        // Check the freedom there
        let f = borg_freedom(&st.borg, &st.stairs, loc { y: y, x: x });

        // Danger is the same, so look at the nature of the grid
        if b_k == k {
            // If I am low level, reward backing-up if safe
            if st.borg.tr(BI_CLEVEL) <= 10
                && st.borg.tr(BI_CDEPTH) != 0
                && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP)
                    || st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP))
            {
                // do consider the retreat
            } else {
                // Freedom of my grid is better than the next grid
                // so stay put and fight.
                if b_f > f || st.borg.tr(BI_CDEPTH) >= 85 {
                    continue;
                }
            }
        }

        // Save the info
        b_i = i as i32;
        b_k = k;
        b_f = f;
    }

    // Back away
    if b_i >= 0 {
        let bi = b_i as usize;

        // Set goal (written after the step, O18: nothing reads it between)
        let gx = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(bi));
        let gy = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(bi));

        // Note
        let note = format!(
            "# Backing up to {},{} ({} > {})",
            gx, gy, pos_danger, g_k
        );
        borg_note(&st.log, &note);

        // Back away from danger
        borg_execute(&st.cmds, Command::Move(crate::knowledge::ddd(bi)));

        // Set the goal, then reset my Movement and Flow Goals
        for change in [GoalChange::AimX(gx), GoalChange::AimY(gy), GoalChange::Forget] {
            borg_record(&st.cmds, Record::Goal(change));
        }

        // Success
        return true;
    }
    false
}

/// The common start of the retreat and back-away tests: some danger and
/// not "nasty", or surrounded; not in a Sea of Runes or an anti-summon
/// corridor, not confused, not in a vault, and not too many HP.
///
/// `retreat` selects the strategic-retreat face: it additionally skips the
/// retreat when a lone adjacent monster would die in one blow
/// (`borg_adjacent_kill_in_one_blow`, consumer improvement unit I-001). The
/// back-away face has no such test, as in the C.
pub(super) fn may_move_away(
    st: &BorgState,
    danger_test: bool,
    nasty: bool,
    borg_surround: bool,
    pos_danger: i32,
    retreat: bool,
) -> bool {
    ((danger_test && !nasty && st.borg.no_retreat == 0) || (borg_surround && pos_danger != 0))
        && !st.borg.morgoth_position
        && borg_timer(&st.borg, st.borg.time.antisummon) >= 50
        && st.borg.tr(BI_ISCONFUSED) == 0
        && !st.game.square(st.borg.c).vault
        && st.borg.tr(BI_CURHP) < 500
        && !(!cfg!(feature = "vanilla-angband") && retreat && borg_adjacent_kill_in_one_blow(&st.borg, &st.items, &st.kills))
}
