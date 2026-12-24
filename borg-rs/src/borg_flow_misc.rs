//! Port of `borg-flow-misc.c`: misc movement (flow) routines.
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
//! The store door locations (`track_shop_x/y`), the mineral veins with
//! treasure (`track_vein`) and the spastic search target (`spastic_x/y`)
//! live in `FlowMiscState`. The flow core is `borg_flow`.
//! C bugs kept are listed in `docs/c-bugs.md` (section 39).

use crate::borg_types::Dir;
use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::AUTO_LIGHT_MAX;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_danger::{borg_danger, borg_danger_one_kill};
use crate::borg_escape::{borg_allow_teleport, borg_safe_to_phase, borg_shadow_shift};
use crate::borg_flow::{
    borg_can_dig, borg_flow_clear, borg_flow_commit, borg_flow_enqueue_grid, borg_flow_old,
    borg_flow_spread,
};
use crate::borg_flow_stairs::{borg_flow_cost_stair, StairTrack};
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_goal::GoalChange;
use crate::borg_io::borg_note;
use crate::borg_item_use::{borg_activate_item, borg_read_scroll};
use crate::borg_magic::{borg_primarily_caster, borg_spell_fail};
use crate::borg_projection::{borg_distance, borg_los};
use crate::borg_update::Detect;
use crate::borg_headers::borg_magic_h::{PHASE_DOOR, PORTAL};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_GOLD, BI_IFIRE, BI_ISAFRAID, BI_ISCUT,
    BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISSTUN, BI_ISWEAK, BI_LIGHT, BI_MAXHP, BI_MAXSP,
};
use crate::headers::list_mon_race_flags_h::{RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_MOVE, RF_PASS_WALL};
use crate::headers::list_player_flags_h::PF_COMBAT_REGEN;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_GRANITE, FEAT_LAVA, FEAT_LESS, FEAT_MAGMA, FEAT_MAGMA_K,
    FEAT_MORE, FEAT_NONE, FEAT_OPEN, FEAT_PASS_RUBBLE, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE, FEAT_SECRET,
};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// Goals (borg-flow.h).
const GOAL_TAKE: i32 = 2;
const GOAL_MISC: i32 = 3;
const GOAL_XTRA: i32 = 5;
const GOAL_VAULT: i32 = 8;
pub(crate) const GOAL_RECOVER: i32 = 9;

/// `BORG_GLOW` (borg-cave.h grid info bit).
const BORG_GLOW: u16 = 0x02;

/// Number of store doors tracked (`borg_init_flow_misc()`).
const TRACK_SHOP_SIZE: usize = 9;

/// `track_vein` allocation size (`borg_init_flow_misc()`).
const TRACK_VEIN_SIZE: i16 = 100;

/// borg-flow-misc.c globals and file statics.
#[derive(Default)]
pub struct FlowMiscState {
    /// `track_shop_x`: the store doors (9 entries, empty = NULL)
    pub track_shop_x: Vec<i32>,
    /// `track_shop_y`
    pub track_shop_y: Vec<i32>,
    /// `track_vein`: the mineral veins with treasure (the same
    /// `struct borg_track` as the stair lists; C `num`/`size` semantics)
    pub track_vein: StairTrack,
    /// `spastic_x`: the grid the Borg flows to, to search (0 = none)
    pub spastic_x: u8,
    /// `spastic_y`
    pub spastic_y: u8,
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `SCREEN_HGT`, `SCREEN_WID` (ui-term.h)
fn screen_hgt_wid(game: &crate::game_view::GameView) -> (i32, i32) {
    let t = game.term();
    (
        (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height,
        (t.wid - t.col_map - 1) / t.tile_width,
    )
}

/// The index of the farthest up staircase in `track_less` (the first of
/// equally far ones), or -1 (the "Check distance away from stairs" loop).
fn farthest_up_stair(borg: &crate::borg::Borg, stairs: &crate::borg_flow_stairs::StairsState) -> i32 {
    let mut b_j = -1;
    let mut b_stair = -1;

    /* Check for an existing "up stairs" */
    let mut i = 0;
    while i < i32::from(stairs.less.num) {
        let x = stairs.less.x[i as usize];
        let y = stairs.less.y[i as usize];

        /* How far is the nearest up stairs */
        let j = crate::knowledge::distance(borg.c, loc { x, y });

        /* skip the closer ones */
        if b_j >= j {
            i += 1;
            continue;
        }

        /* track it */
        b_j = j;
        b_stair = i;
        i += 1;
    }
    b_stair
}

/// Commit the flow and take one step (the common end of the flows).
fn commit_and_step(st: &mut BorgState, map: &crate::borg_flow::FlowMap, who: &std::ffi::CStr, why: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to Commit the flow */
    if !borg_flow_commit(st, map, who, why) {
        return false;
    }

    /* Take one step */
    if !borg_flow_old(st, why, rng) {
        return false;
    }

    /* Success */
    true
}

/// Enqueue the `borg_temp_*` grids in list order.
fn enqueue_temp(st: &BorgState, w: &mut crate::borg_flow::FlowWork, map: &mut crate::borg_flow::FlowMap) {
    let mut i = 0;
    while i < i32::from(w.temp_n) {
        /* Enqueue the grid */
        let (y, x) = w.temp_at(i as usize);
        borg_flow_enqueue_grid(st, w, map, loc { y: y, x: x });
        i += 1;
    }
}

/// Do a "reverse" flow from the player outwards
pub fn borg_flow_reverse(
    st: &BorgState, w: &mut crate::borg_flow::FlowWork,
    depth: i32,
    optimize: bool,
    avoid: bool,
    tunneling: bool,
    stair_idx: Option<crate::borg_types::StairIdx>,
    sneak: bool,
) -> crate::borg_flow::FlowMap {
    /* Clear the flow codes */
    let mut map = borg_flow_clear(&st.flow, w);

    /* Enqueue the player's grid */
    borg_flow_enqueue_grid(st, w, &mut map, st.borg.c);

    /* Spread, but do NOT optimize */
    borg_flow_spread(st, w, &mut map, depth, optimize, avoid, tunneling, stair_idx, sneak);
    map
}

/// Get the borgs "leash"
/// This is the distance from the stairs the borg can explore before
/// returning to the stairs and trying to explore in anohter direction.
/// The leash is different for exploring vs trying to get something.
pub fn borg_get_leash(borg: &crate::borg::Borg, pick_up: bool) -> i32 {
    let mut leash = 250;

    if pick_up && borg.tr(BI_CLEVEL) < 20 {
        leash = borg.tr(BI_CLEVEL) * 3 + 9;
    }

    if !pick_up && borg.tr(BI_CDEPTH) >= borg.tr(BI_CLEVEL) - 5 {
        leash = borg.tr(BI_CLEVEL) * 3 + 9;
    }

    /* if the borg has run out of things to do, allow him to go a */
    /* little further afield */
    if borg.times_twitch > 21 {
        leash += i32::from(borg.times_twitch);
    }

    leash
}

/// Check a floor grid for "happy" status
///
/// These grids are floor grids which contain stairs, or which
/// are non-corners in corridors, or which are directly adjacent
/// to pillars, or grids which we have stepped on before.
///  Stairs are good because they can be used to leave
/// the level.  Corridors are good because you can back into them
/// to avoid groups of monsters and because they can be used for
/// escaping.  Pillars are good because while standing next to a
/// pillar, you can walk "around" it in two different directions,
/// allowing you to retreat from a single normal monster forever.
/// Stepped on grids are good because they likely stem from an area
/// which has been cleared of monsters.
pub fn borg_happy_grid_bold(st: &BorgState, at: loc) -> bool {
    let (y, x) = (at.y, at.x);
    /* Bounds Check */
    if y >= AUTO_MAX_Y - 2 || y <= 2 || x >= AUTO_MAX_X - 2 || x <= 2 {
        return false;
    }

    let ag = st.cave.grid(loc { x: x, y: y });
    let feat = u32::from(ag.feat);

    /* Accept stairs */
    if feat == FEAT_LESS {
        return true;
    }
    if feat == FEAT_MORE {
        return true;
    }
    if ag.glyph {
        return true;
    }
    if feat == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0 {
        return false;
    }

    /* Weak/dark is very unhappy */
    if st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_LIGHT) == 0 {
        return false;
    }

    /* Apply a control effect so that he does not get stuck in a loop */
    if borg_timer(&st.borg, st.borg.time.level) >= 2000 {
        return false;
    }

    let fl = |dy: i32, dx: i32| borg_cave_floor_bold(&st.cave, &st.game, loc { y: y + dy, x: x + dx });

    /* Case 1a: north-south corridor */
    if fl(-1, 0)
        && fl(1, 0)
        && !fl(0, -1)
        && !fl(0, 1)
        && !fl(1, -1)
        && !fl(1, 1)
        && !fl(-1, -1)
        && !fl(-1, 1)
    {
        /* Happy */
        return true;
    }

    /* Case 1b: east-west corridor */
    if fl(0, -1)
        && fl(0, 1)
        && !fl(-1, 0)
        && !fl(1, 0)
        && !fl(1, -1)
        && !fl(1, 1)
        && !fl(-1, -1)
        && !fl(-1, 1)
    {
        /* Happy */
        return true;
    }

    /* Case 1aa: north-south doorway */
    if fl(-1, 0) && fl(1, 0) && !fl(0, -1) && !fl(0, 1) {
        /* Happy */
        return true;
    }

    /* Case 1ba: east-west doorway */
    if fl(0, -1) && fl(0, 1) && !fl(-1, 0) && !fl(1, 0) {
        /* Happy */
        return true;
    }

    /* Case 2a: north pillar */
    if !fl(-1, 0) && fl(-1, -1) && fl(-1, 1) && fl(-2, 0) {
        /* Happy */
        return true;
    }

    /* Case 2b: south pillar */
    if !fl(1, 0) && fl(1, -1) && fl(1, 1) && fl(2, 0) {
        /* Happy */
        return true;
    }

    /* Case 2c: east pillar */
    if !fl(0, 1) && fl(-1, 1) && fl(1, 1) && fl(0, 2) {
        /* Happy */
        return true;
    }

    /* Case 2d: west pillar */
    if !fl(0, -1) && fl(-1, -1) && fl(1, -1) && fl(0, -2) {
        /* Happy */
        return true;
    }

    /* check for grids that have been stepped on before */
    let t = &st.flow.track_step;
    let mut i = 0;
    while i < i32::from(t.num) {
        /* Enqueue the grid */
        if t.y[i as usize] == y && t.x[i as usize] == x {
            /* Recent step is good */
            if i < 25 {
                return true;
            }
        }
        i += 1;
    }

    /* Not happy */
    false
}

/// Is the grid a wall the Borg must not twitch into (`FEAT_SECRET` to
/// `FEAT_PERM`)?
fn is_wall(g: &BorgGrid) -> bool {
    (FEAT_SECRET..=FEAT_PERM).contains(&u32::from(g.feat))
}

/// Act twitchy
pub fn borg_twitchy(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut dir;

    /* This is a bad thing */
    borg_note(&st.log, "# Twitchy!");

    /* try to phase out of it */
    if borg_allow_teleport(&st.borg, &st.game)
        && borg_safe_to_phase(st, 15, 2, rng)
        && (borg_spell_fail(st, PHASE_DOOR, 40)
            || borg_spell_fail(st, PORTAL, 40)
            || borg_shadow_shift(st, 40)
            || borg_activate_item(st, st.act.tele_phase)
            || borg_activate_item(st, st.act.tele_long)
            || borg_read_scroll(st, st.item_val.sv_scroll_phase_door))
    {
        /* We did something */
        return true;
    }

    let afraid = |st: &BorgState| st.borg.tr(BI_ISAFRAID) != 0;

    /* Pick a random direction; the goal's grid is the last one tried */
    let mut g = st.borg.goal.g;
    let mut count = 20;
    loop {
        dir = rng.randint0(10);
        if dir == 5 || dir == 0 {
            continue;
        }

        if count == 0 {
            break;
        }

        count -= 1;

        /* Set goal (recorded with the action below, O18) */
        g = loc { x: st.borg.c.x + Dir(dir).dx(), y: st.borg.c.y + Dir(dir).dy() };

        if !st.game.in_bounds_fully(g) {
            continue;
        }

        let grid = *st.cave.grid(g);

        /* don't twitch into walls */
        if is_wall(&grid) {
            continue;
        }

        /* monsters count as walls if afraid */
        if grid.kill != 0 && afraid(st) {
            continue;
        }

        break;
    }

    /* if we can't find a direction, maybe we are surrounded by walls
     * (C bug 39: also after a good 20th pick) */
    if count == 0 {
        let mut all_walls = true;
        dir = 1;
        while dir < 10 {
            if dir == 5 {
                dir += 1;
                continue;
            }

            /* get the location of position + direction */
            let lx = st.borg.c.x + Dir(dir).dx();
            let ly = st.borg.c.y + Dir(dir).dy();

            if !st.game.in_bounds_fully(loc { x: lx, y: ly }) {
                dir += 1;
                continue;
            }

            let grid = *st.cave.grid(loc { x: lx, y: ly });

            /* don't twitch into walls */
            /* unless afraid (and even then, not perm walls) */
            if is_wall(&grid) && (!afraid(st) || u32::from(grid.feat) == FEAT_PERM) {
                dir += 1;
                continue;
            }

            /* monsters count as walls if afraid */
            if grid.kill != 0 && afraid(st) {
                dir += 1;
                continue;
            }

            all_walls = false;
            break;
        }
        if all_walls {
            /* Rest until done */
            borg_execute(&st.cmds, Command::RestTurns(100));
            borg_record(&st.cmds, Record::Goal(GoalChange::AimX(g.x)));
            borg_record(&st.cmds, Record::Goal(GoalChange::AimY(g.y)));
            /* We did something */
            return true;
        }
    }

    /* Normally move */

    /* if afraid, we need to try to dig. We have tried everything else */
    /* digging will at least take an action so maybe give time to not be */
    /* afraid */
    let alter = afraid(st);

    /* Send direction */
    borg_execute(&st.cmds, if alter { Command::Alter(Dir(dir)) } else { Command::Move(Dir(dir)) });
    borg_record(&st.cmds, Record::Goal(GoalChange::AimX(g.x)));
    borg_record(&st.cmds, Record::Goal(GoalChange::AimY(g.y)));

    /* We did something */
    true
}

/// Given a "source" and "target" locations, extract a "direction",
/// which will move one step from the "source" towards the "target".
///
/// Note that we use "diagonal" motion whenever possible.
///
/// We return "5" if no motion is needed.
pub fn borg_extract_dir(at1: loc, at2: loc) -> Dir {
    let (y1, x1) = (at1.y, at1.x);
    let (y2, x2) = (at2.y, at2.x);
    /* No movement required */
    if y1 == y2 && x1 == x2 {
        return Dir(5);
    }

    /* South or North */
    if x1 == x2 {
        return Dir(if y1 < y2 { 2 } else { 8 });
    }

    /* East or West */
    if y1 == y2 {
        return Dir(if x1 < x2 { 6 } else { 4 });
    }

    /* South-east or South-west */
    if y1 < y2 {
        return Dir(if x1 < x2 { 3 } else { 1 });
    }

    /* North-east or North-west */
    if y1 > y2 {
        return Dir(if x1 < x2 { 9 } else { 7 });
    }

    /* Paranoia */
    Dir(5)
}

/// Given a "source" and "target" locations, travel in a "direction",
/// which will move one step from the "source" towards the "target".
///
/// We prefer "non-diagonal" motion, which allows us to save the
/// "diagonal" moves for avoiding pillars and other obstacles.
///
/// If no "obvious" path is available, we use "borg_extract_dir()".
///
/// We return "5" if no motion is needed.
pub fn borg_goto_dir(cave: &crate::borg_cave::CaveState, game: &crate::game_view::LiveGame, at1: loc, at2: loc) -> Dir {
    let (y1, x1) = (at1.y, at1.x);
    let (y2, x2) = (at2.y, at2.x);
    let ay = if y2 > y1 { y2 - y1 } else { y1 - y2 };
    let ax = if x2 > x1 { x2 - x1 } else { x1 - x2 };

    /* Is the grid one step in direction d a floor? */
    let open = |d: Dir| borg_cave_floor_bold(&cave, &game, loc { y: y1 + d.dy(), x: x1 + d.dx() });

    /* Default direction */
    let e = borg_extract_dir(loc { y: y1, x: x1 }, loc { y: y2, x: x2 });

    /* Adjacent location, use default */
    if ax <= 1 && ay <= 1 {
        return e;
    }

    /* Try south/north (primary) */
    if ay > ax {
        let d = Dir(if y1 < y2 { 2 } else { 8 });
        if open(d) {
            return d;
        }
    }

    /* Try east/west (primary) */
    if ay < ax {
        let d = Dir(if x1 < x2 { 6 } else { 4 });
        if open(d) {
            return d;
        }
    }

    /* Try diagonal */
    let d = borg_extract_dir(loc { y: y1, x: x1 }, loc { y: y2, x: x2 });

    /* Check for walls */
    if open(d) {
        return d;
    }

    /* Try south/north (secondary) */
    if ay <= ax {
        let d = Dir(if y1 < y2 { 2 } else { 8 });
        if open(d) {
            return d;
        }
    }

    /* Try east/west (secondary) */
    if ay >= ax {
        let d = Dir(if x1 < x2 { 6 } else { 4 });
        if open(d) {
            return d;
        }
    }

    /* Circle obstacles */
    if ay == 0 {
        /* Circle to the south */
        let d = Dir(if x1 < x2 { 3 } else { 1 });
        if open(d) {
            return d;
        }

        /* Circle to the north */
        let d = Dir(if x1 < x2 { 9 } else { 7 });
        if open(d) {
            return d;
        }
    }

    /* Circle obstacles */
    if ax == 0 {
        /* Circle to the east */
        let d = Dir(if y1 < y2 { 3 } else { 9 });
        if open(d) {
            return d;
        }

        /* Circle to the west */
        let d = Dir(if y1 < y2 { 1 } else { 7 });
        if open(d) {
            return d;
        }
    }

    /* Oops */
    e
}

/// check to make sure there are no monsters around that should prevent resting
pub fn borg_check_rest(st: &BorgState, at: loc) -> bool {
    let (y, x) = (at.y, at.x);
    let mut borg_in_vault = false;

    /* never rest to recover SP (if HP at max) if you only recover */
    /* sp in combat */
    if st.borg.tr(BI_CURHP) == st.borg.tr(BI_MAXHP) && st.game.has(PF_COMBAT_REGEN) {
        return false;
    }

    /* Do not rest recently after killing a multiplier */
    /* This will avoid the problem of resting next to */
    /* an unkown area full of breeders */
    if borg_timer(&st.borg, st.borg.time.last_kill_mult) < 4 && borg_timer(&st.borg, st.borg.time.last_kill_mult) > 0 {
        return false;
    }

    /* No resting if Blessed and good HP and good SP */
    /* don't rest for SP if you do combat regen */
    let b = &st.borg;
    let t = &b.temp;
    if (t.bless || t.hero || t.berserk || t.fastcast || t.regen || t.smite_evil)
        && b.tr(BI_CURHP) >= b.tr(BI_MAXHP) * 8 / 10
        && b.tr(BI_CURSP) >= b.tr(BI_MAXSP) * 7 / 10
    {
        return false;
    }

    /* The stock Borg forgets the multiplier kill here (0079, #502). The
     * executor writes it after this check: a later call in the same think
     * has already passed the test above with the old value, at the same
     * time, so it decides the same way. */
    if cfg!(feature = "vanilla-angband") {
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::ForgetMultiplierKill);
    }

    /* Most of the time, its ok to rest in a vault
     * (C bug 39: only the 2x2 grids up and left of the Borg) */
    if st.borg.status.vault {
        for i in -1..1 {
            for ii in -1..1 {
                let (gx, gy) = (st.borg.c.x + ii, st.borg.c.y + i);

                /* check bounds */
                if !st.game.in_bounds_fully(loc { x: gx, y: gy }) {
                    continue;
                }

                if u32::from(st.cave.grid(loc { x: gx, y: gy }).feat) == FEAT_PERM {
                    borg_in_vault = true;
                }
            }
        }
    }

    let b = &st.borg;

    /* No resting to recover if I just cast a prepatory spell
     * which is what I like to do right before I take a stair,
     * Unless I am down by three quarters of my SP.
     */
    if b.no_rest_prep >= 1 && b.tr(BI_CURSP) > b.tr(BI_MAXSP) / 4 && b.tr(BI_CDEPTH) < 85 {
        return false;
    }

    /* Don't rest on lava unless we are immune to fire */
    if u32::from(st.cave.grid(loc { x: x, y: y }).feat) == FEAT_LAVA && b.tr(BI_IFIRE) == 0 {
        return false;
    }

    /* Dont worry about fears if in a vault */
    if !borg_in_vault {
        /* Be concerned about the Regional Fear. */
        if i32::from(st.danger.fear_region[(y / 11) as usize][(x / 11) as usize]) > b.tr(BI_CURHP) / 20
            && b.tr(BI_CDEPTH) != 100
        {
            return false;
        }

        /* Be concerned about the Monster Fear. */
        if i32::from(st.danger.fear_monsters[y as usize][x as usize]) > b.tr(BI_CURHP) / 10
            && b.tr(BI_CDEPTH) != 100
        {
            return false;
        }

        /* Be concerned about the Monster Danger. */
        if borg_danger(st, loc { y: y, x: x }, 1, true, false) > st.borg.tr(BI_CURHP) / 40 && st.borg.tr(BI_CDEPTH) >= 85 {
            return false;
        }

        let b = &st.borg;

        /* Be concerned if low on food */
        if b.tr(BI_LIGHT) == 0 || b.tr(BI_ISWEAK) != 0 || b.tr(BI_FOOD) < 2 {
            return false;
        }
    }

    /* Examine all the monsters */
    let max_range = i32::from(crate::knowledge::z_info().max_range);
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];
        let r_idx = kill.r_idx;

        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            i += 1;
            continue;
        }

        /* Distance components */
        let ax = if x9 > x { x9 - x } else { x - x9 };
        let ay = if y9 > y { y9 - y } else { y - y9 };

        /* Distance */
        let d = ax.max(ay);

        /* Minimal distance */
        if d > max_range {
            i += 1;
            continue;
        }

        /* if too close to a Mold or other Never-Mover, don't rest */
        if d < 2 && !crate::knowledge::race_flag_has(r_idx, RF_NEVER_MOVE) {
            return false;
        }
        if d == 1 {
            return false;
        }

        /* if too close to a Multiplier, don't rest */
        if d < 10 && crate::knowledge::race_flag_has(r_idx, RF_MULTIPLY) {
            return false;
        }

        /* If monster is asleep, dont worry */
        if !kill.awake && d > 8 {
            i += 1;
            continue;
        }

        /* Rate the monster at its own grid, not at (y, x): this is the
         * danger it poses once it has closed in, so a melee monster a few
         * grids away still counts against resting here. (patch 0130) */
        let p = borg_danger_one_kill(st, loc { y: y9, x: x9 }, 1, i, true, true);

        /* Ignore proximity checks while inside a vault */
        if !borg_in_vault {
            /* Real scary guys pretty close */
            if d < 5 && p > i32::from(st.borg.avoidance) / 3 {
                return false;
            }

            /* scary guys far away */
            /*if (d < 17 && d > 5 && (p > borg.avoidance/3)) return false; */
        }

        /* should check LOS... monster to me concerned for Ranged Attacks */
        if borg_los(&st.cave, &st.game, loc { y: y9, x: x9 }, loc { y: y, x: x }) && kill.ranged_attack != 0 {
            return false;
        }

        /* if it walks through walls, not safe */
        if crate::knowledge::race_flag_has(r_idx, RF_PASS_WALL) && !borg_in_vault {
            return false;
        }
        if crate::knowledge::race_flag_has(r_idx, RF_KILL_WALL) && !borg_in_vault {
            return false;
        }
        i += 1;
    }
    true
}

/// check if this spot is too far from the stairs
pub fn borg_flow_far_from_stairs(st: &BorgState, w: &mut crate::borg_flow::FlowWork, at: loc, b_stair: i32) -> bool {
    let (x, y) = (at.x, at.y);
    let leash = borg_get_leash(&st.borg, false);
    borg_flow_far_from_stairs_dist(st, w, loc { x: x, y: y }, b_stair, leash)
}

/// check if this spot is too far from the stairs
pub fn borg_flow_far_from_stairs_dist(
    st: &BorgState, w: &mut crate::borg_flow::FlowWork,
    at: loc,
    b_stair: i32,
    distance: i32,
) -> bool {
    let (x, y) = (at.x, at.y);
    if st.borg.tr(BI_CDEPTH) >= st.borg.tr(BI_CLEVEL) - 5 && st.borg.tr(BI_CLEVEL) < 20 {
        /* obtain the number of steps from this take to the stairs */
        let cost = borg_flow_cost_stair(st, w, loc { y: y, x: x }, b_stair);

        /* Check the distance to stair for this proposed grid */
        if cost > distance {
            return true;
        }
    }

    false
}

/// `borg_init_flow_misc()`.
pub fn borg_init_flow_misc(st: &mut BorgState) {
    let m = &mut st.flow_misc;

    /* Track the shop locations */
    m.track_shop_x = vec![0; TRACK_SHOP_SIZE];
    m.track_shop_y = vec![0; TRACK_SHOP_SIZE];

    /* Track mineral veins with treasure. */
    m.track_vein.init(TRACK_VEIN_SIZE);
}

/// `borg_free_flow_misc()`.
pub fn borg_free_flow_misc(st: &mut BorgState) {
    let m = &mut st.flow_misc;
    m.track_vein.free();
    m.track_shop_y = Vec::new();
    m.track_shop_x = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shop_entry_records_the_flow_before_its_first_step() {
        use crate::headers::list_terrain_h::FEAT_STORE_GENERAL;

        let mut st = crate::test_state::warrior_in_a_room_knowing(
            |knowledge| {
                knowledge.store_feat_names = vec![b"General Store".to_vec()];
                knowledge.feat_shop[FEAT_STORE_GENERAL as usize] = true;
            },
            |_| {},
        );
        let entrance = loc { x: 51, y: 30 };
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        st.flow_misc.track_shop_x[0] = entrance.x;
        st.flow_misc.track_shop_y[0] = entrance.y;
        st.cave.grid_mut(entrance).feat = FEAT_STORE_GENERAL as u8;
        let previous_cost = st.flow.data_flow[30][50];
        let previous_goal = st.borg.goal.type_0;
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(borg_flow_shop_entry(&st, 0, &mut rng));
        assert_eq!(st.borg.goal.type_0, previous_goal);
        assert_eq!(st.flow.data_flow[30][50], previous_cost);
        let records = st.cmds.records();
        assert!(matches!(
            &records[0],
            Record::FlowCommit { costs, kind }
                if *kind == GOAL_MISC as i16 && costs[30][50] == 1 && costs[30][51] == 0
        ));
        assert_eq!(records[1..], [Record::Goal(GoalChange::Aim(entrance))]);
        assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))]);
        assert_eq!(&st.log.pending()[before..], [
            "# Flowing toward General Store at cost 1",
            "# Entering a '0' shop",
        ]);

        crate::borg_execute::apply_records(&mut st);
        assert_eq!(st.borg.goal.type_0, GOAL_MISC as i16);
        assert_eq!(st.borg.goal.g, entrance);
        assert_eq!(st.flow.data_flow[30][50], 1);
        assert_eq!(st.flow.data_flow[30][51], 0);
    }

    #[test]
    fn shop_reentry_queues_staying_in_place_without_a_flow_commit() {
        let mut st = crate::test_state::warrior_in_a_room();
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        st.flow_misc.track_shop_x[0] = st.borg.c.x;
        st.flow_misc.track_shop_y[0] = st.borg.c.y;
        let before = st.log.pending().len();
        let mut rng = crate::rng::QuickRng { value: 7 };

        assert!(borg_flow_shop_entry(&st, 0, &mut rng));
        assert!(st.cmds.records().is_empty());
        assert_eq!(st.cmds.recorded(), [Command::StayInPlace]);
        assert_eq!(&st.log.pending()[before..], ["# Re-entering a shop"]);
    }

    #[test]
    fn extract_dir_matches_c() {
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 5, x: 5 }), Dir(5));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 9, x: 5 }), Dir(2));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 1, x: 5 }), Dir(8));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 5, x: 9 }), Dir(6));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 5, x: 1 }), Dir(4));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 9, x: 9 }), Dir(3));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 9, x: 1 }), Dir(1));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 1, x: 9 }), Dir(9));
        assert_eq!(borg_extract_dir(loc { y: 5, x: 5 }, loc { y: 1, x: 1 }), Dir(7));
    }

    #[test]
    fn leash() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; 300];
        st.borg.trait_[BI_CLEVEL as usize] = 10;
        st.borg.trait_[BI_CDEPTH as usize] = 2;
        assert_eq!(borg_get_leash(&st.borg, true), 39);
        assert_eq!(borg_get_leash(&st.borg, false), 250);
        st.borg.trait_[BI_CDEPTH as usize] = 5;
        assert_eq!(borg_get_leash(&st.borg, false), 39);
        st.borg.times_twitch = 22;
        assert_eq!(borg_get_leash(&st.borg, false), 61);
        st.borg.trait_[BI_CLEVEL as usize] = 20;
        assert_eq!(borg_get_leash(&st.borg, true), 272);
    }

    #[test]
    fn init_free() {
        let mut st = BorgState::default();
        borg_init_flow_misc(&mut st);
        assert_eq!((st.flow_misc.track_shop_x.len(), st.flow_misc.track_vein.size), (9, 100));
        assert_eq!(st.flow_misc.track_vein.x.len(), 100);
        borg_free_flow_misc(&mut st);
        assert!(st.flow_misc.track_shop_x.is_empty() && st.flow_misc.track_vein.x.is_empty());
    }
}

// The parts of this module (Track O2, O14).
mod borg_flow_misc_flows;
#[allow(unused_imports)]
pub use borg_flow_misc_flows::*;
