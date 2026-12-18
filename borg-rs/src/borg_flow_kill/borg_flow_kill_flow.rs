//! Flowing to a monster to attack it: in the open, along a corridor, digging to it.
//!
//! Moved from `borg_flow_kill.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Is the grid a wall for the "in a hall" counts (glyph or MAGMA..PERM)?
pub(super) fn hall_wall(cave: &crate::borg_cave::CaveState, at: loc) -> bool {
    let (x, y) = (at.x, at.y);
    let ag = cave.grid(loc { x: x, y: y });
    let f = u32::from(ag.feat);
    ag.glyph || (FEAT_MAGMA..=FEAT_PERM).contains(&f)
}

/// Prepare to "flow" towards monsters to "kill" (`borg_flow_kill`)
/// But in a few phases, viewable, near and far.
/// Note that monsters under the player are always deleted
pub fn borg_flow_kill(st: &mut BorgState, viewable: bool, nearness: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_kill_map(st, w, viewable, nearness)) else {
        return false;
    };
    // Attempt to Commit the flow
    if !borg_flow::borg_flow_commit(st, &map, c"kill", i32::from(GOAL_KILL)) {
        return false;
    }

    // Take one step
    if !borg_flow::borg_flow_old(st, i32::from(GOAL_KILL), rng) {
        return false;
    }

    // Success
    true
}

/// Start a monster flow as the final attempt in a dungeon check.
pub(crate) fn flow_kill_at_check_end(st: &BorgState, viewable: bool, nearness: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_kill_map(st, w, viewable, nearness)) else {
        return false;
    };
    borg_flow::flow_start(st, &map, c"kill", i32::from(GOAL_KILL), rng)
}

/// The map of [`borg_flow_kill`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_kill_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, viewable: bool, nearness: i32) -> Option<crate::borg_flow::FlowMap> {
    let mut b_j: i32 = -1;
    let mut b_stair: i32 = -1;

    let mut borg_in_hall = false;
    let mut hall_walls = 0;
    let mut skip_monster = false;

    // Efficiency -- Nothing to kill
    if st.kills.cnt == 0 {
        return None;
    }

    // Don't chase down town monsters when you are just starting out
    if st.borg.tr(BI_CDEPTH) == 0
        && st.borg.tr(BI_CLEVEL) < 20
        && st.cfg(BORG_MONEY_SCUM_AMOUNT) == 0
    {
        return None;
    }

    // YOU ARE NOT A WARRIOR!! DON'T ACT LIKE ONE!!
    if (st.borg.tr(BI_CLASS) == CLASS_MAGE || st.borg.tr(BI_CLASS) == CLASS_NECROMANCER)
        && st.borg.tr(BI_CLEVEL) < (if st.borg.tr(BI_CDEPTH) != 0 { 35 } else { 25 })
    {
        return None;
    }

    // Not if Weak from hunger or no food
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_FOOD) == 0 {
        return None;
    }

    // Not if sitting in a sea of runes
    if st.borg.morgoth_position {
        return None;
    }

    // Nothing found
    w.temp_n = 0;

    // check to see if in a hall, used later
    for hall_x in -1..=1 {
        for hall_y in -1..=1 {
            // Acquire location
            let x = hall_x + st.borg.c.x;
            let y = hall_y + st.borg.c.y;

            // track walls
            if hall_wall(&st.cave, loc { x: x, y: y }) {
                hall_walls += 1;
            }

            // addem up
            if hall_walls >= 5 {
                borg_in_hall = true;
            }
        }
    }

    // Check distance away from stairs, used later

    // Check for an existing "up stairs"
    for i in 0..i32::from(st.stairs.less.num) {
        let (y, x) = st.stairs.less.at(i as usize);

        // How far is the nearest up stairs
        let j = crate::knowledge::distance(st.borg.c, loc { x, y });

        // skip the further ones
        if b_j < j && b_j != -1 {
            continue;
        }

        // track it
        b_j = j;
        b_stair = i;
    }

    // Scan the monster list
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];
        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        // Upstream carries the skip flag from one candidate to the next.
        if !cfg!(feature = "vanilla-angband") {
            skip_monster = false;
        }

        // Skip dead monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Distance components
        let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
        let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

        // Distance
        let d = ax.max(ay);

        // don't bother flowing to an adjacent monster when I am afraid
        if d == 1 && (st.borg.tr(BI_ISAFRAID) != 0 || st.borg.tr(BI_CRSFEAR) != 0) {
            continue;
        }

        // Ignore multiplying monsters
        if st.borg.goal.ignoring
            && st.borg.tr(BI_ISAFRAID) == 0
            && rf_has(kill.r_idx, RF_MULTIPLY)
        {
            continue;
        }

        // Ignore molds when low level
        if st.borg.tr(BI_MAXCLEVEL) < 10 && rf_has(kill.r_idx, RF_NEVER_MOVE) {
            continue;
        }

        // Avoid flowing to a fight if a scary guy is on the level
        if st.borg.mon.scary {
            continue;
        }

        // Avoid multiplying monsters when low level
        if st.borg.tr(BI_CLEVEL) < 10 && rf_has(kill.r_idx, RF_MULTIPLY) {
            continue;
        }

        // Ignore Maggot until later.
        if rf_has(kill.r_idx, RF_UNIQUE)
            && st.borg.tr(BI_CDEPTH) == 0
            && st.borg.tr(BI_CLEVEL) < 5
        {
            continue;
        }

        // Access the location
        let x = kill.pos.x;
        let y = kill.pos.y;

        // Require line of sight if requested
        if viewable && st.cave.grid(loc { x: x, y: y }).info & BORG_VIEW == 0 {
            continue;
        }

        // Calculate danger
        let p = borg_danger(st, loc { y: y, x: x }, 1, true, false);

        // Skip "deadly" monsters unless uniques
        if st.borg.tr(BI_CLEVEL) > 25
            && !rf_has(kill.r_idx, RF_UNIQUE)
            && p > i32::from(st.borg.avoidance) / 2
        {
            continue;
        }
        if st.borg.tr(BI_CLEVEL) <= 15 && p > i32::from(st.borg.avoidance) / 3 {
            continue;
        }

        // Skip ones that make me wander too far
        if b_stair != -1 && st.borg.tr(BI_CLEVEL) < 10 {
            // Check the distance of this monster to the stair
            let (sy, sx) = st.stairs.less.at(b_stair as usize);
            let j = borg_distance(loc { y: sy, x: sx }, loc { y: y, x: x });
            // skip far away monsters while I am close to stair
            let leash = st.borg.tr(BI_CLEVEL) * 5 + 9;
            if b_j <= leash && j >= leash {
                continue;
            }
        }

        // Avoid getting surrounded
        if borg_in_hall && rf_has(kill.r_idx, RF_GROUP_AI) {
            // check to see if monster is in a hall
            if !cfg!(feature = "vanilla-angband") {
                hall_walls = 0;
            }
            for hall_x in -1..=1 {
                for hall_y in -1..=1 {
                    if !st.game.in_bounds_fully(loc { x: hall_x + x, y: hall_y + y }) {
                        continue;
                    }

                    // track walls
                    if hall_wall(&st.cave, loc { x: hall_x + x, y: hall_y + y }) {
                        hall_walls += 1;
                    }
                    if cfg!(feature = "vanilla-angband") && hall_walls < 4 {
                        skip_monster = true;
                    }
                }
            }

            // we want the monster to be in a hall also
            if hall_walls < 4 {
                // This monster is not in a hallway.
                // It may not be safe to fight.
                skip_monster = true;
            }
        }

        // Skip this one if it is just 2 grids from me and it can attack me
        // as soon as I move 1 grid closer to it.
        if d == 2 && kill.ranged_attack == 0 && !rf_has(kill.r_idx, RF_NEVER_MOVE) {
            skip_monster = true;
        }

        // skip certain ones
        if skip_monster {
            continue;
        }

        // don't go too far from the stairs
        if borg_flow_misc::borg_flow_far_from_stairs(st, w, loc { x: x, y: y }, b_stair) {
            continue;
        }

        // Careful -- Remember it
        w.temp_push(loc { y: y, x: x });
    }

    // Nothing to kill
    let n = w.temp_n;
    if n == 0 {
        return None;
    }

    // Clear the flow codes
    let mut map = borg_flow::borg_flow_clear(&st.flow, w);

    // Look for something to kill
    for i in 0..usize::from(n as u16) {
        // Enqueue the grid
        let (y, x) = w.temp_at(i);
        borg_flow::borg_flow_enqueue_grid(st, w, &mut map, loc { y: y, x: x });
    }

    // Spread the flow: if we are not flowing toward monsters that we can
    // see, make sure they are at least easily reachable.
    borg_flow::borg_flow_spread(st, w, &mut map, nearness, true, !viewable, false, None, false);

    Some(map)
}

/// The borg can take a shot from a distance (`borg_has_distance_attack`)
pub(super) fn borg_has_distance_attack(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    let max_range = i32::from(crate::knowledge::z_info().max_range);

    /* Only score: the donor scored or acted depending on the simulate flag
     * the last fight decision left (borg-rs#251). */
    let mut sc = FightScratch::scoring(st);
    // line up Magic Missile shots (covers Mages)
    let found = borg_attack_aux_spell_bolt_score(st, &mut sc, MAGIC_MISSILE, 0, 10, BORG_ATTACK_MISSILE as i32, max_range, false, rng)
    .is_some_and(|(value, _)| value > 0)
        // line up Nether Bolt shots (covers Necromancers)
        || borg_attack_aux_spell_bolt_score(st, &mut sc, NETHER_BOLT, 0, 10, BORG_ATTACK_NETHER as i32, max_range, false, rng)
        .is_some_and(|(value, _)| value > 0)
        // or arrows (covers warrior/ranger/paladins/rogues)
        || borg_attack_aux_launch_score(st, &mut sc).is_some_and(|(value, _)| value > 0);
    sc.end_scoring(st);
    found
}

/// Take a couple of steps to line up a shot (`borg_flow_kill_aim`)
pub fn borg_flow_kill_aim(st: &mut BorgState, viewable: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    let s_c_y = st.borg.c.y;
    let s_c_x = st.borg.c.x;

    // Efficiency -- Nothing to kill
    if st.kills.cnt == 0 {
        return false;
    }

    // Sometimes we loop on this if we back up to a point where
    // the monster is out of site
    if st.borg.antibounce_count > 500 {
        return false;
    }

    // Not if Weak from hunger or no food
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_FOOD) == 0 {
        return false;
    }

    // If you can shoot from where you are, don't bother reaiming
    if borg_has_distance_attack(st, rng) {
        return false;
    }

    // Consider each adjacent spot
    for o_x in -2..=2 {
        for o_y in -2..=2 {
            // borg_attack would have already checked
            // for a shot from where I currently am
            if o_x == 0 && o_y == 0 {
                continue;
            }

            // XXX  Mess with where the program thinks the player is
            st.borg.c.x = s_c_x + o_x;
            st.borg.c.y = s_c_y + o_y;

            // avoid screen edges
            if st.borg.c.x > AUTO_MAX_X - 2
                || st.borg.c.x < 2
                || st.borg.c.y > AUTO_MAX_Y - 2
                || st.borg.c.y < 2
            {
                continue;
            }

            // Make sure we do not end up next to a monster (all slots
            // from 0, dead ones included, as in C)
            let nxt = i32::from(st.kills.nxt);
            let mut i = 0;
            while i < nxt {
                if crate::knowledge::distance(st.borg.c, st.kills.kills[i as usize].pos) == 1 {
                    break;
                }
                i += 1;
            }
            if i != nxt {
                continue;
            }

            // Check for a distance attack from here
            if borg_has_distance_attack(st, rng) {
                // Clear the flow codes
                let mut map = crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_clear(&st.flow, w));

                // Enqueue the grid
                let (cy, cx) = (st.borg.c.y, st.borg.c.x);
                crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_enqueue_grid(st, w, &mut map, loc { y: cy, x: cx }));

                // restore the saved player position
                st.borg.c.x = s_c_x;
                st.borg.c.y = s_c_y;

                // Spread the flow
                crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_spread(st, w, &mut map, 5, true, !viewable, false, None, false));

                // Attempt to Commit the flow
                if !borg_flow::borg_flow_commit(st, &map, c"targetable position", i32::from(GOAL_KILL)) {
                    return false;
                }

                // Take one step
                if !borg_flow::borg_flow_old(st, i32::from(GOAL_KILL), rng) {
                    return false;
                }

                return true;
            }
        }
    }

    // restore the saved player position
    st.borg.c.x = s_c_x;
    st.borg.c.y = s_c_y;

    false
}

/// Count the grids of a pattern placed at the Borg plus (o_x, o_y) that
/// fit it (25 = a good spot). Out-of-bounds grids do not count.
pub(super) fn pattern_score(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState, game: &crate::game_view::LiveGame, p: &Pattern, o_at: loc) -> i32 {
    let (o_x, o_y) = (o_at.x, o_at.y);
    let mut walls = 0;
    for i in 0..25 {
        // Check grids near borg
        let m_y = borg.c.y + o_y + p.dy[i];
        let m_x = borg.c.x + o_x + p.dx[i];

        // avoid screen edges
        if !game.in_bounds_fully(loc { x: m_x, y: m_y }) {
            continue;
        }

        let f = u32::from(cave.grid(loc { x: m_x, y: m_y }).feat);
        let wall_like = (FEAT_MAGMA..=FEAT_QUARTZ_K).contains(&f) || f == FEAT_GRANITE;

        // Certain grids must not be floor types
        if p.array[i] == 0 && (f == FEAT_NONE || wall_like) {
            // This is a good grid
            walls += 1;
        }
        if p.array[i] == 1 && (f <= FEAT_MORE || wall_like) {
            // A good wall would score 25.
            walls += 1;
        }
    }
    walls
}

/// Enqueue a hiding grid, dig to it and take one step.
pub(super) fn dig_to(st: &mut BorgState, at: loc, depth: i32, who: &CStr, twice: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    let (y, x) = (at.y, at.x);
    // Clear the flow codes
    let mut map = crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_clear(&st.flow, w));

    // Enqueue the grid where I will hide
    st.borg.status.digging = true;
    crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_enqueue_grid(st, w, &mut map, loc { y: y, x: x }));

    // Spread the flow
    if twice {
        st.borg.status.digging = true;
    }
    crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_spread(st, w, &mut map, depth, true, false, true, None, false));

    // Attempt to Commit the flow
    if !borg_flow::borg_flow_commit(st, &map, who, GOAL_DIGGING) {
        return false;
    }

    // Take one step
    if !borg_flow::borg_flow_old(st, GOAL_DIGGING, rng) {
        return false;
    }

    true
}

/// Dig an anti-summon corridor. Type I (`borg_flow_kill_corridor`)
///
/// We want the borg to dig a tunnel which limits the LOS of summoned
/// monsters; it works better in hallways. The Borg looks at the grids
/// near him for these patterns (N, S, W, E):
///
/// ```text
/// #####  ..@..  ####.  .####
/// ##.##  ##.##  ##.#.  .#.##
/// #.#.#  #.#.#  #.#.@  @.#.#
/// ##.##  ##.##  ##.#.  .#.##
/// ..@..  #####  ####.  .####
/// ```
pub fn borg_flow_kill_corridor(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut b_y = 0;
    let mut b_x = 0;
    let mut b_distance = 99;

    let mut b_n = false;
    let mut b_s = false;
    let mut b_e = false;
    let mut b_w = false;

    st.borg.status.digging = false;

    // Efficiency -- Nothing to kill
    if st.kills.cnt == 0 {
        return false;
    }

    // Only do this to summoners when they are close
    let Some(summoner) = st.borg.near.summoner_idx else {
        return false;
    };

    // Hungry,starving
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    // Sometimes we loop on this
    if st.borg.antibounce_count > 500 {
        return false;
    }

    // Do not dig when confused
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    // Not when darkened
    if st.borg.tr(BI_LIGHT) == 0 {
        return false;
    }

    // Not if sitting in a sea of runes
    if st.borg.morgoth_position {
        return false;
    }
    if st.borg.status.anti_summon {
        return false;
    }

    // get the summoning monster
    let kill = st.kills.kills[summoner.ix()];

    // Summoner must be mobile
    if rf_has(kill.r_idx, RF_NEVER_MOVE) {
        return false;
    }
    // Summoner must be able to pass through walls
    if rf_has(kill.r_idx, RF_PASS_WALL) {
        return false;
    }
    if rf_has(kill.r_idx, RF_KILL_WALL) {
        return false;
    }

    // Summoner has to be awake (so he will chase me
    if !kill.awake {
        return false;
    }

    // Must have Stone to Mud spell
    if !borg_spell_okay(&Means::of(st), TURN_STONE_TO_MUD)
        && !borg_spell_okay(&Means::of(st), SHATTER_STONE)
        && !crate::borg_item_use::borg_equips_ring(&Means::of(st), st.item_val.sv_ring_digging)
        && !crate::borg_item_use::borg_equips_item(&Means::of(st), st.act.stone_to_mud, true)
    {
        return false;
    }

    // Summoner needs to be able to follow me.
    // So I either need to be able to
    // 1) have LOS on him or
    // 2) this panel needs to have had Magic Map or Wizard light cast on it.
    // If Mapped, then the flow codes needs to be used.
    if !borg_los(&st.cave, &st.game, kill.pos, st.borg.c) {
        // Extract panel
        let q_x = st.core.w_x / borg_panel_wid(&st.game);
        let q_y = st.core.w_y / borg_panel_hgt(&st.game);

        let mapped = st.update.detect(Detect::Wall, loc { y: q_y, x: q_x })
            && st.update.detect(Detect::Wall, loc { y: q_y, x: q_x + 1 })
            && st.update.detect(Detect::Wall, loc { y: q_y + 1, x: q_x })
            && st.update.detect(Detect::Wall, loc { y: q_y + 1, x: q_x + 1 });
        let mut map = crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_clear(&st.flow, w));
        st.borg.status.digging = true;
        crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_enqueue_grid(st, w, &mut map, kill.pos));
        crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_spread(st, w, &mut map, 10, true, !mapped, false, None, false));
        if !borg_flow::borg_flow_commit(st, &map, c"Monster Path", i32::from(GOAL_KILL)) {
            return false;
        }
    }

    // NORTH -- Consider each area near the borg, looking for a good spot
    // to hide
    for o_y in -2..1 {
        // No E-W offset when looking North-South
        let o_x = 0;

        // If I found 25 grids, then that spot will work well
        if pattern_score(&st.borg, &st.cave, &st.game, &NORTH, loc { x: o_x, y: o_y }) == 25 {
            let spot = loc { x: st.borg.c.x + o_x + NORTH.dx[7], y: st.borg.c.y + o_y + NORTH.dy[7] };
            if crate::knowledge::distance(st.borg.c, spot) < b_distance {
                b_y = o_y;
                b_x = o_x;
                b_n = true;
                b_distance = crate::knowledge::distance(st.borg.c, spot);
            }
        }
    }

    // SOUTH -- Consider each area near the borg, looking for a good spot
    // to hide
    for o_y in -1..2 {
        // No lateral offset on South check
        let o_x = 0;

        // If I found 25 grids, then that spot will work well
        if pattern_score(&st.borg, &st.cave, &st.game, &SOUTH, loc { x: o_x, y: o_y }) == 25 {
            let (cy, cx) = (st.borg.c.y, st.borg.c.x);
            if borg_distance(loc { y: cy, x: cx }, loc { y: cy + o_y + SOUTH.dy[17], x: cx + o_x + SOUTH.dx[17] })
                < b_distance
            {
                b_y = o_y;
                b_x = o_x;
                b_s = true;
                b_n = false;
                b_distance =
                    borg_distance(loc { y: cy, x: cx }, loc { y: cy + b_y + SOUTH.dy[17], x: cx + b_x + SOUTH.dx[17] });
            }
        }
    }

    // EAST -- Consider each area near the borg, looking for a good spot to
    // hide
    for o_x in -1..2 {
        // No N-S offset check when looking E-W
        let o_y = 0;

        // If I found 25 grids, then that spot will work well
        if pattern_score(&st.borg, &st.cave, &st.game, &EAST, loc { x: o_x, y: o_y }) == 25 {
            let (cy, cx) = (st.borg.c.y, st.borg.c.x);
            if borg_distance(loc { y: cy, x: cx }, loc { y: cy + o_y + EAST.dy[13], x: cx + o_x + EAST.dx[13] }) < b_distance
            {
                b_y = o_y;
                b_x = o_x;
                b_e = true;
                b_s = false;
                b_n = false;
                b_distance =
                    borg_distance(loc { y: cy, x: cx }, loc { y: cy + b_y + EAST.dy[13], x: cx + b_x + EAST.dx[13] });
            }
        }
    }

    // WEST -- Consider each area near the borg, looking for a good spot to
    // hide
    for o_x in -2..1 {
        // No N-S offset check when looking E-W
        let o_y = 0;

        // If I found 25 grids, then that spot will work well
        if pattern_score(&st.borg, &st.cave, &st.game, &WEST, loc { x: o_x, y: o_y }) == 25 {
            let (cy, cx) = (st.borg.c.y, st.borg.c.x);
            if borg_distance(loc { y: cy, x: cx }, loc { y: cy + o_y + WEST.dy[11], x: cx + o_x + WEST.dx[11] }) < b_distance
            {
                b_y = o_y;
                b_x = o_x;
                b_w = true;
                b_e = false;
                b_s = false;
                b_n = false;
                b_distance =
                    borg_distance(loc { y: cy, x: cx }, loc { y: cy + o_y + WEST.dy[11], x: cx + o_x + WEST.dx[11] });
            }
        }
    }

    // Attempt to enqueue the grids that should be floor grids and have the
    // borg move onto those grids
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    if b_n {
        return dig_to(
            st,
            loc { y: cy + b_y + NORTH.dy[7], x: cx + b_x + NORTH.dx[7] },
            5,
            c"anti-summon corridor north type 1",
            false,
            rng,
        );
    }
    if b_s {
        return dig_to(
            st,
            loc { y: cy + b_y + SOUTH.dy[17], x: cx + b_x + SOUTH.dx[17] },
            6,
            c"anti-summon corridor south type 1",
            false,
            rng,
        );
    }
    if b_e {
        return dig_to(
            st,
            loc { y: cy + b_y + EAST.dy[13], x: cx + b_x + EAST.dx[13] },
            5,
            c"anti-summon corridor east type 1",
            true,
            rng,
        );
    }
    if b_w {
        return dig_to(
            st,
            loc { y: cy + b_y + WEST.dy[11], x: cx + b_x + WEST.dx[11] },
            5,
            c"anti-summon corridor west type 1",
            false,
            rng,
        );
    }

    false
}

/// Dig a straight Tunnel to a close monster (`borg_flow_kill_direct`)
pub fn borg_flow_kill_direct(st: &mut BorgState, twitchy: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut b_i: i32 = -1;
    let mut b_d = i32::from(crate::knowledge::z_info().max_sight);

    // Assume we need to dig granite
    if !borg_flow::borg_can_dig(&Means::of(st), false, FEAT_GRANITE as u8) {
        return false;
    }

    // Not if Weak from hunger or no food
    if !twitchy
        && (st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_FOOD) == 0)
    {
        return false;
    }

    // Only when sitting for too long or twitchy
    if !twitchy && borg_timer(&st.borg, st.borg.time.level) < 3000 && st.borg.times_twitch < 5 {
        return false;
    }

    // Do not dig when confused
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    // Not when darkened
    if st.borg.tr(BI_LIGHT) == 0 {
        return false;
    }

    // Efficiency -- Nothing to kill
    if st.kills.cnt != 0 {
        // Scan the monsters
        for i in 1..i32::from(st.kills.nxt) {
            let kill = st.kills.kills[i as usize];

            // Skip "dead" monsters
            if kill.r_idx == crate::borg_types::RaceIdx(0) {
                continue;
            }

            // Distance away
            let d = crate::knowledge::distance(kill.pos, st.borg.c);

            // Track closest one
            if d > b_d {
                continue;
            }

            // Track it
            b_i = i;
            b_d = d;
        }
    }

    // If no Kill, then pick the center of the map
    if b_i == -1 {
        return dig_to_direct(st, loc { y: AUTO_MAX_Y / 2, x: AUTO_MAX_X / 2 }, 150, c"center direct", rng);
    }

    // don't want it near permawall
    if b_i != 0 {
        // get the closest monster
        let kill = st.kills.kills[b_i as usize];
        return dig_to_direct(st, kill.pos, 15, c"kill direct", rng);
    }

    false
}

/// The flow of `borg_flow_kill_direct` (no `digging` flag).
pub(super) fn dig_to_direct(st: &mut BorgState, at: loc, depth: i32, who: &CStr, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| dig_to_direct_map(st, w, at, depth)) else {
        return false;
    };
    // Attempt to Commit the flow
    if !borg_flow::borg_flow_commit(st, &map, who, GOAL_DIGGING) {
        return false;
    }

    // Take one step
    if !borg_flow::borg_flow_old(st, GOAL_DIGGING, rng) {
        return false;
    }

    true
}

/// The map of [`dig_to_direct`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn dig_to_direct_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, at: loc, depth: i32) -> Option<crate::borg_flow::FlowMap> {
    let (y, x) = (at.y, at.x);
    // Clear the flow codes
    let mut map = borg_flow::borg_flow_clear(&st.flow, w);

    // Enqueue the grid
    borg_flow::borg_flow_enqueue_grid(st, w, &mut map, loc { y: y, x: x });

    // Spread the flow
    borg_flow::borg_flow_spread(st, w, &mut map, depth, true, false, true, None, false);

    Some(map)
}
