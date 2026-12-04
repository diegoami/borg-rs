//! Port of `borg-escape.c`: various routines to help the borg run away.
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

use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_util::{
    borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid,
};
use crate::borg_danger::borg_danger;
use crate::borg_flow_kill::borg_shoot_scoot_safe;
use crate::borg_io::{borg_keypress, borg_note, ESCAPE};
use crate::borg_item_use::{
    borg_activate_item, borg_read_scroll, borg_use_staff, borg_use_staff_fail, borg_zap_rod,
};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::borg_projection::{borg_distance, borg_los, borg_target};
use crate::borg_update::Detect;
use crate::engine;
use crate::borg_headers::borg_h::BORG_PLAYS_RISKY;
use crate::borg_headers::borg_magic_h::{
    DIMENSION_DOOR, PHASE_DOOR, PORTAL, SHADOW_SHIFT, TELEPORT_LEVEL, TELEPORT_SELF,
    WORD_OF_RECALL,
};
use crate::borg_headers::borg_trait_h::{
    BI_AESCAPE, BI_AMISSILES, BI_APHASE, BI_ATELEPORT, BI_CDEPTH, BI_CLASS, BI_CLEVEL,
    BI_CRSNOTEL, BI_CURHP, BI_CURSP, BI_ISAFRAID, BI_ISCUT, BI_ISHEAVYSTUN, BI_ISPOISONED,
    BI_ISWEAK, BI_KING, BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXHP, BI_MAXSP,
};
use crate::headers::list_mon_race_flags_h::{RF_KILL_WALL, RF_PASS_WALL};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_terrain_h::{FEAT_LAVA, FEAT_LESS, FEAT_NONE};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::effects::{Effect, OrderedPairs};
use crate::track_r::escape_landing::{ATTEMPTS, Check as Landing, PHASE_RANGE, TELEPORT_RANGE, TRIALS};
use crate::track_r::escape_landing_check as check_landing;
use crate::track_r::escape_tiers::{Threat as EscapeThreat, Tier as EscapeTier};
use crate::track_r::escape_spacing::Check as Spacing;
use crate::track_r::escape_spacing_check as check_spacing;
use crate::track_r::level_escape::{
    Check as LevelEscape, FailedTier, Goal as EscapeGoal, Method as LevelMethod,
    Methods as LevelMethods,
};
use crate::track_r::level_escape_check as check_level_escape;
use crate::track_r::recall::{Answer, Check as RecallCheck, Depth, Method as RecallMethod, Stage as RecallStage};
use crate::track_r::targeted_escape::{Check as TargetedEscapeCheck, SEARCH_RANGE};
use crate::track_r::escape::{
    self, CastingRisk, CriticalEscapePlan, DirectEscape, EmergencyCast, EmergencyPlan, EscapeThreshold,
    LandingRisk, StandardEscapePlan, StandardEscapeStage,
};

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;

/// A literal key (`borg_keypress('y')` etc.).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `double_distance(Y1, X1, Y2, X2)`: "twice" the distance between two
/// points, so diagonals look further than adjacent grids.
fn double_distance(y1: i32, x1: i32, y2: i32, x2: i32) -> i32 {
    borg_distance(y1 << 1, x1 << 1, y2 << 1, x2 << 1)
}

/// `rand_spread(a, d)` (z-rand.h): `a + randint0(1 + d + d) - d`.
fn rand_spread(a: i32, d: i32) -> i32 {
    a.wrapping_add(engine::randint0((1 + d + d) as u32)).wrapping_sub(d)
}

/// "Reset timer if borg was in a anti-summon corridor".
fn reset_antisummon(st: &mut BorgState) {
    if borg_timer(st, st.borg.time.antisummon) < 50 {
        st.borg.time.antisummon = 0;
    }
}

/// `borg.escapes--` ("a phase isn't really an escape"), `int16_t`.
fn phase_not_escape(st: &mut BorgState) {
    st.borg.escapes = st.borg.escapes.wrapping_sub(1);
}

/// Attempt to induce WORD_OF_RECALL
/// artifact activations added throughout this code
pub fn borg_recall(st: &mut BorgState) -> bool {
    let pending = st.borg.goal.recalling;
    if crate::track_r::recall_check(RecallCheck::Pending(pending), || pending != 0) {
        return false;
    }

    use RecallMethod::{RecallActivation, RecallRod, RecallScroll, RecallSpell};
    let methods = crate::track_r::recall_order(
        RecallStage::Initiate,
        || &[RecallRod, RecallActivation, RecallSpell, RecallScroll],
    );
    if !methods.iter().any(|method| match method {
        RecallRod => borg_zap_rod(st, st.item_val.sv_rod_recall),
        RecallActivation => borg_activate_item(st, st.act.recall),
        RecallSpell => borg_spell_fail(st, WORD_OF_RECALL, 60),
        RecallScroll => borg_read_scroll(st, st.item_val.sv_scroll_word_of_recall),
        _ => unreachable!("Recall initiation method"),
    }) {
        return false;
    }

    let current = st.borg.tr(BI_CDEPTH);
    let maximum = st.borg.tr(BI_MAXDEPTH);
    let mut unique = 0;
    let mut king = false;
    let native = if current < maximum && current != 0 {
        unique = st.prepared.depth_hunted_unique;
        let diff_max = maximum - unique;
        let diff_cur = current - unique;
        if diff_max > 5 && diff_cur <= 5 && diff_cur > -5 {
            if current >= 80 && current < 100 && st.kills.race_death[st.borg.id.sauron as usize] != 0 {
                Answer::ResetDepth
            } else {
                king = current >= 100 && st.borg.tr(BI_KING) != 0;
                if current >= 100 && !king {
                    Answer::KeepEndgameDepth
                } else {
                    Answer::ResetDepth
                }
            }
        } else {
            Answer::KeepDepth
        }
    } else {
        Answer::NoPrompt
    };
    let answer = crate::track_r::recall_depth(Depth { current, maximum, unique, king }, native);
    crate::track_r::observe(Effect::RecallAnswer(answer));
    match answer {
        Answer::NoPrompt => {}
        Answer::KeepDepth => {
            borg_note(st, "# Not resetting recall depth.");
            borg_keypress(st, key(b'n'));
        }
        Answer::KeepEndgameDepth => {
            borg_note(st, "# Not Resetting recall depth.");
            borg_keypress(st, key(b'n'));
        }
        Answer::ResetDepth => {
            borg_note(st, "# Resetting recall depth.");
            borg_keypress(st, key(b'y'));
        }
    }

    borg_keypress(st, ESCAPE);
    true
}

/// Evaluate the likelihood of the borg getting surrounded
/// by a bunch of monsters.  This is called from borg_danger() when
/// he looking for a strategic retreat.  It is hopeful that the borg
/// will see that several monsters are approaching him and he may
/// become surrounded then die.  This routine looks at near-by monsters
/// and determines the likelihood of him getting surrounded.
pub fn borg_surrounded(st: &mut BorgState) -> bool {
    let mut blocked = 0;
    let mut monsters = 0;
    let mut adjacent = 0;
    let limit = i32::from(engine::z_info().r_max);

    for i in 1..i32::from(st.kills.nxt) {
        let kill = &st.kills.kills[i as usize];
        let r_idx = kill.r_idx;
        let awake = kill.awake;
        let x = kill.pos.x;
        let y = kill.pos.y;
        let id = i32::from(r_idx);
        if !check_spacing(Spacing::Race { id, limit }, || id != 0 && id < limit - 1) {
            continue;
        }

        let c = st.borg.c;
        let ax = if x > c.x { x - c.x } else { c.x - x };
        let ay = if y > c.y { y - c.y } else { c.y - y };
        let distance = ax.max(ay);
        if !check_spacing(Spacing::Nearby(distance), || distance <= 3)
            || !borg_los(st, c.y, c.x, y, x)
            || !awake
        {
            continue;
        }

        let passes = engine::race_flag_has(usize::from(r_idx), RF_PASS_WALL);
        let digs = !passes && engine::race_flag_has(usize::from(r_idx), RF_KILL_WALL);
        if check_spacing(Spacing::WallWalker { passes, digs }, || passes || digs) {
            continue;
        }

        adjacent += i32::from(check_spacing(Spacing::Adjoins(distance), || distance == 1));
        monsters += 1;
    }

    for i in 0..8 {
        let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));
        if !engine::square_in_bounds_fully(x, y) {
            continue;
        }

        let grid = *st.cave.grid(x, y);
        let floor = borg_cave_floor_grid(&grid);
        let unknown = u32::from(grid.feat) == FEAT_NONE;
        let occupied = grid.kill != 0;
        if check_spacing(
            Spacing::Blocked { floor, unknown, occupied },
            || !floor || unknown || occupied,
        ) {
            blocked += 1;
            continue;
        }

        let shop = engine::feat_is_shop(i32::from(grid.feat));
        let trap = grid.trap;
        let glyph = grid.glyph;
        blocked += i32::from(check_spacing(Spacing::Unsafe { shop, trap, glyph }, || shop || (trap && !glyph)));
    }

    let safe = 8 - blocked;
    if check_spacing(
        Spacing::Crowded { blocked, adjacent, monsters },
        || !(safe == 1 && adjacent == 1) && monsters > safe,
    ) {
        borg_note(
            st,
            &format!("# Possibility of being surrounded (monsters/safegrids)({monsters}/{safe})"),
        );
        return !st.borg.goal.ignoring;
    }

    false
}

/// Mega-Hack -- evaluate the "freedom" of the given location
///
/// The theory is that often, two grids will have equal "danger",
/// but one will be "safer" than the other, perhaps because it
/// is closer to stairs, or because it is in a corridor, or has
/// some other characteristic that makes it "safer".
///
/// Then, if the Borg is in danger, say, from a normal speed monster
/// which is standing next to him, he will know that walking away from
/// the monster is "pointless", because the monster will follow him,
/// but if the resulting location is "safer" for some reason, then
/// he will consider it.  This will allow him to flee towards stairs
/// in the town, and perhaps towards corridors in the dungeon.
///
/// This method is used in town to chase the stairs.
///
/// XXX XXX XXX We should attempt to walk "around" buildings.
pub fn borg_freedom(st: &mut BorgState, y: i32, x: i32) -> i32 {
    let down = (st.borg.tr(BI_CDEPTH) == 0 && st.stairs.more.num != 0)
        .then(|| double_distance(y, x, st.stairs.more.y[0], st.stairs.more.x[0]));
    let up = (st.borg.tr(BI_CDEPTH) != 0 && st.stairs.less.num != 0)
        .then(|| double_distance(y, x, st.stairs.less.y[0], st.stairs.less.x[0]));
    let distance = down.or(up);
    let native = || {
        let mut score = 0;
        if let Some(distance) = distance {
            score += 1000 - distance;
            if distance < 4 {
                score += 2000 - distance * 500;
            }
        }
        score
    };
    crate::track_r::escape_stair_proximity(distance, native)
}

/// The common part of `borg_safe_to_phase` and `borg_caution_teleport`:
/// simulate 100 jumps of range `dis` and count the "scary" landing grids.
///
/// `skip_unknown` is the unknown-grid test for a candidate grid. As in C,
/// the grid checked after the search (`ag`) is the last one the search
/// looked at (it starts as the Borg's own grid and carries over from one
/// attempt to the next).
fn count_scary(
    st: &mut BorgState,
    dis: i32,
    turns: i32,
    mut skip_unknown: impl FnMut(&mut BorgState, i32, i32) -> bool,
) -> i32 {
    let min = dis / 2;

    // `ag` of C, as a position
    let mut ag = (st.borg.c.x, st.borg.c.y);

    let mut draws = crate::track_r::observing().then(OrderedPairs::new);

    // Simulate 100 attempts
    let mut n = 0;
    for _ in 0..TRIALS {
        let mut x = 0;
        let mut y = 0;

        // Pick a location
        let mut i = 0;
        while i < ATTEMPTS {
            // Pick a (possibly illegal) location
            loop {
                y = rand_spread(st.borg.c.y, dis);
                x = rand_spread(st.borg.c.x, dis);
                if let Some(draws) = &mut draws {
                    draws.record(y, x);
                }
                let d = engine::distance(st.borg.c, loc { x, y });
                if check_landing(Landing::Distance { distance: d, extent: dis }, || d >= min && d <= dis) {
                    break;
                }
            }

            // Ignore illegal locations
            if !check_landing(
                Landing::Interior { x, y, width: AUTO_MAX_X, height: AUTO_MAX_Y },
                || y > 0 && y < AUTO_MAX_Y - 1 && x > 0 && x < AUTO_MAX_X - 1,
            ) {
                i += 1;
                continue;
            }

            // Access
            ag = (x, y);
            let g = *st.cave.grid(x, y);

            // Skip unknown grids
            if skip_unknown(st, x, y) {
                i += 1;
                continue;
            }

            let floor = borg_cave_floor_bold(st, y, x);
            let occupied = g.kill != 0;
            let web = g.web;
            if check_landing(Landing::Blocked { floor, occupied, web }, || !floor || occupied || web) {
                i += 1;
                continue;
            }

            // Stop looking
            break;
        }

        // Preserve the final observed grid even if all attempts were rejected.
        let unknown = u32::from(st.cave.grid(ag.0, ag.1).feat) == FEAT_NONE;
        let max_hp = if unknown { st.borg.tr(BI_MAXHP) } else { 0 };
        if check_landing(
            Landing::Unreliable { unknown, max_hp, attempts: i },
            || (unknown && max_hp < 30) || i >= 100,
        ) {
            n += 1;
            continue;
        }

        // Examine
        let p = borg_danger(st, y, x, turns, true, false);

        // if *very* scary, do not allow jumps at all
        let hp = st.borg.tr(BI_CURHP);
        if check_landing(Landing::Fatal { danger: p, hp }, || p > hp) {
            n += 1;
        }
    }
    if let Some(draws) = draws {
        crate::track_r::observe(Effect::Landing { distance: dis, scary: n, draws });
    }
    n
}

/// Help determine if PHASE_DOOR seems like a good idea
pub fn borg_safe_to_phase(st: &mut BorgState, emergency: i32, turns: i32) -> bool {
    // must have the ability
    let phase_or_teleport = st.borg.tr(BI_APHASE);
    if !check_landing(Landing::Supplies { phase_or_teleport, escape: 0 }, || phase_or_teleport != 0) {
        return false;
    }

    // Skip unknown grids
    let n = count_scary(st, PHASE_RANGE, turns, |st, x, y| {
        u32::from(st.cave.grid(x, y).feat) == FEAT_NONE
    });

    // Too much danger
    // in an emergency try with extra danger allowed
    let risk = LandingRisk { scary_squares: n, tolerance: emergency };
    if crate::track_r::landing_is_scary(risk, native_landing_is_scary) {
        borg_note(st, &format!("# No Phase. scary squares: {n}"));
        return false;
    } else {
        borg_note(st, &format!("# Safe to Phase. scary squares: {n}"));
    }

    // Okay
    true
}

/// Help determine if "Teleport" seems like a good idea
pub fn borg_caution_teleport(st: &mut BorgState, emergency: i32, turns: i32) -> bool {
    // Extract panel
    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();

    // must have the ability
    let phase_or_teleport = st.borg.tr(BI_ATELEPORT);
    let escape = if phase_or_teleport == 0 { st.borg.tr(BI_AESCAPE) } else { 0 };
    if !check_landing(
        Landing::Supplies { phase_or_teleport, escape },
        || phase_or_teleport != 0 || escape != 0,
    ) {
        return false;
    }

    // Skip unknown grids if explored, or been on level for a while,
    // otherwise, consider ok
    let n = count_scary(st, TELEPORT_RANGE, turns, |st, x, y| {
        if u32::from(st.cave.grid(x, y).feat) != FEAT_NONE {
            return false;
        }
        let detected = detect_wall(st, q_y, q_x)
            && detect_wall(st, q_y, q_x + 1)
            && detect_wall(st, q_y + 1, q_x)
            && detect_wall(st, q_y + 1, q_x + 1);
        let age = if detected { 0 } else { borg_timer(st, st.borg.time.level) };
        check_landing(Landing::TeleportUnknown { detected, age }, || detected || age > 2000)
    });

    // Too much danger
    // in an emergency try with extra danger allowed
    let risk = LandingRisk { scary_squares: n, tolerance: emergency };
    if crate::track_r::landing_is_scary(risk, native_landing_is_scary) {
        borg_note(st, &format!("# No Teleport. scary squares: {n}"));
        return false;
    }

    // Okay
    true
}

fn native_landing_is_scary(risk: LandingRisk) -> bool {
    risk.scary_squares > risk.tolerance
}

/// `borg_detect_wall[y][x] == true` (borg-update.c's detection map).
fn detect_wall(st: &mut BorgState, y: i32, x: i32) -> bool {
    st.update.detect(Detect::Wall, y, x)
}

/// If the borg is standing on a stair and is in some danger, just leave
/// the level. No need to hang around on that level, try conserving the
/// teleport scrolls
fn borg_escape_stair(st: &mut BorgState) -> bool {
    let on_stair = u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_LESS;
    let forced_down = on_stair && engine::player_opt(OPT_birth_force_descend);
    if check_level_escape(
        LevelEscape::Ascending { on_stair, forced_down },
        || on_stair && !forced_down,
    ) {
        borg_note(st, "# Escaping level via stairs.");
        borg_keypress(st, key(b'<'));
        return true;
    }
    false
}

/// Is teleport currently allowed
pub fn borg_allow_teleport(st: &mut BorgState) -> bool {
    let arena = engine::player_arena_level();
    let forbidden_grid = !arena && engine::square_isno_teleport(st.borg.c.x, st.borg.c.y);
    let cursed = !arena && !forbidden_grid && st.borg.tr(BI_CRSNOTEL) != 0;
    crate::track_r::targeted_escape_check(
        TargetedEscapeCheck::Teleport { arena, forbidden_grid, cursed },
        || !arena && !forbidden_grid && !cursed,
    )
}

/// short range teleport + pain
pub fn borg_shadow_shift(st: &mut BorgState, allow_fail: i32) -> bool {
    // disallow if hp too low
    let hp = st.borg.tr(BI_CURHP);
    if !crate::track_r::targeted_escape_check(TargetedEscapeCheck::ShadowShift { hp }, || hp >= 12) {
        return false;
    }
    borg_spell_fail(st, SHADOW_SHIFT, allow_fail)
}

/// medium range teleport
pub fn borg_dimension_door(st: &mut BorgState, allow_fail: i32) -> bool {
    // Require ability (right now)
    if !borg_spell_okay_fail(st, DIMENSION_DOOR, allow_fail) {
        return false;
    }

    // if we are attacking, calculate gains, but if this is just a teleport
    // the current danger is the starting point
    let region = |st: &BorgState| {
        i32::from(
            st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize],
        )
    };
    let mut best_d = region(st);
    let mut best = loc { x: 0, y: 0 };

    // Pick a location
    for x_off in -SEARCH_RANGE..SEARCH_RANGE {
        for y_off in -SEARCH_RANGE..SEARCH_RANGE {
            let t_x = st.borg.c.x + x_off;
            let t_y = st.borg.c.y + y_off;

            if t_x < 0 || t_y < 0 {
                continue;
            }

            if !engine::square_in_bounds_fully(t_x, t_y) {
                continue;
            }

            /* Only aim at a known floor grid without a monster, as the
             * game moves the player elsewhere when the target is not a
             * legal landing grid (better-borg-c milestone8 patch 0086) */
            let ag = st.cave.grid(t_x, t_y);
            let feat = u32::from(ag.feat);
            let lava = feat == FEAT_LAVA;
            let known_floor = feat != FEAT_NONE && !lava && borg_cave_floor_grid(ag);
            let occupied = known_floor && ag.kill != 0;
            if !crate::track_r::targeted_escape_check(
                TargetedEscapeCheck::Landing { known_floor, lava, occupied },
                || known_floor && !occupied,
            ) {
                continue;
            }

            let d = borg_danger(st, t_y, t_x, 2, true, false);
            if crate::track_r::targeted_escape_check(
                TargetedEscapeCheck::Improves { danger: d, best_danger: best_d },
                || d < best_d,
            ) {
                best_d = d;
                best.x = t_x;
                best.y = t_y;
            }
        }
    }

    let best_danger = region(st);
    if crate::track_r::targeted_escape_check(
        TargetedEscapeCheck::Improves { danger: best_d, best_danger },
        || best_d < best_danger,
    ) {
        borg_target(st, best, false);
        borg_spell(st, DIMENSION_DOOR);

        let position = crate::track_r::observing().then(|| st.io.queued_position());
        let key = key(b'5');
        borg_keypress(st, key);
        if let Some(position) = position {
            let queue_matches = st.io.queued_since(position).eq([key]);
            crate::track_r::observe(Effect::TargetedEscape { x: best.x, y: best.y, queue_matches });
        }
        return true;
    }
    false
}

fn borg_teleport_off_level(st: &mut BorgState, allow_delayed: bool) -> bool {
    let recall = st.borg.goal.recalling;
    let descent = st.borg.goal.descending;
    if check_level_escape(LevelEscape::Pending { recall, descent }, || recall != 0 || descent != 0) {
        return false;
    }

    use LevelMethod::*;
    let native = || if allow_delayed {
        LevelMethods(&[TeleportScroll, TeleportActivation, DescentActivation, DescentScroll])
    } else {
        LevelMethods(&[TeleportScroll, TeleportActivation])
    };
    crate::track_r::level_escape_methods(allow_delayed, native).0.iter().any(|method| match method {
        TeleportScroll => borg_read_scroll(st, st.item_val.sv_scroll_teleport_level),
        TeleportActivation => borg_activate_item(st, st.act.tele_level),
        DescentActivation => borg_activate_item(st, st.act.deep_descent),
        DescentScroll => borg_read_scroll(st, st.item_val.sv_scroll_deep_descent),
    })
}

/// `borg.avoidance * (tenths + risky_boost) / 10`
fn avoid(st: &BorgState, tenths: i32, risky_boost: i32) -> i32 {
    let input = EscapeThreshold {
        avoidance: i32::from(st.borg.avoidance),
        tenths,
        risky_boost,
    };
    crate::track_r::escape_threshold(input, native_escape_threshold)
}

fn native_escape_threshold(input: EscapeThreshold) -> i32 {
    input.avoidance * (input.tenths + input.risky_boost) / 10
}

fn native_escape_casting_risk(input: CastingRisk) -> i32 {
    let mut allow_fail = 25;
    if input.hp_percent > 70 {
        allow_fail = 10;
    }
    if input.heavy_stun {
        allow_fail = 35;
    }
    allow_fail
}

/// `borg.near.unique >= 1 && borg.near.unique <= 8`
fn near_unique_1_8(st: &BorgState) -> bool {
    st.borg.near.unique >= 1 && st.borg.near.unique <= 8
}

fn native_critical_escape_plan() -> CriticalEscapePlan {
    use DirectEscape::*;
    let allow_fail = 15;
    CriticalEscapePlan {
        teleport: [
            DimensionDoor(allow_fail - 10),
            TeleportSelf(allow_fail - 10),
            Portal(allow_fail - 10),
            ShadowShift(allow_fail - 10),
            ReadTeleport,
            StaffTeleportChecked,
            ActivateTeleport,
            LeaveLevel,
            DimensionDoor(allow_fail + 9),
            TeleportSelf(allow_fail + 9),
            Portal(allow_fail + 9),
            ShadowShift(allow_fail + 9),
            StaffTeleport,
            TeleportLevel(allow_fail + 9),
        ],
        phase: [ReadPhase, ActivatePhase, PhaseDoor(allow_fail), Portal(allow_fail)],
    }
}

fn try_direct_escape(st: &mut BorgState, phase: bool, attempts: &[DirectEscape]) -> bool {
    attempts.iter().copied().any(|attempt| {
        let succeeded = attempt_direct_escape(st, attempt);
        crate::track_r::observe(Effect::DirectEscapeAttempt { phase, attempt, succeeded });
        succeeded
    })
}

fn attempt_direct_escape(st: &mut BorgState, attempt: DirectEscape) -> bool {
    match attempt {
        DirectEscape::DimensionDoor(fail) => borg_dimension_door(st, fail),
        DirectEscape::TeleportSelf(fail) => borg_spell_fail(st, TELEPORT_SELF, fail),
        DirectEscape::Portal(fail) => borg_spell_fail(st, PORTAL, fail),
        DirectEscape::ShadowShift(fail) => borg_shadow_shift(st, fail),
        DirectEscape::ReadTeleport => borg_read_scroll(st, st.item_val.sv_scroll_teleport),
        DirectEscape::StaffTeleportChecked => borg_use_staff_fail(st, st.item_val.sv_staff_teleportation),
        DirectEscape::ActivateTeleport => borg_activate_item(st, st.act.tele_long),
        DirectEscape::LeaveLevel => borg_teleport_off_level(st, false),
        DirectEscape::StaffTeleport => borg_use_staff(st, st.item_val.sv_staff_teleportation),
        DirectEscape::TeleportLevel(fail) => borg_spell_fail(st, TELEPORT_LEVEL, fail),
        DirectEscape::ReadPhase => borg_read_scroll(st, st.item_val.sv_scroll_phase_door),
        DirectEscape::ActivatePhase => borg_activate_item(st, st.act.tele_phase),
        DirectEscape::PhaseDoor(fail) => borg_spell_fail(st, PHASE_DOOR, fail),
        DirectEscape::PhaseDoorUnchecked => borg_spell(st, PHASE_DOOR),
        DirectEscape::PortalUnchecked => borg_spell(st, PORTAL),
    }
}

fn try_critical_escape(st: &mut BorgState) -> bool {
    if !borg_allow_teleport(st) {
        return false;
    }
    let plan = crate::track_r::critical_escape_plan(native_critical_escape_plan);
    try_direct_escape(st, false, &plan.teleport)
        || (borg_safe_to_phase(st, 75, 2) && try_direct_escape(st, true, &plan.phase))
}

fn native_tier_two_teleport(allow_fail: i32) -> StandardEscapePlan<12> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail - 10),
        TeleportSelf(allow_fail - 10),
        Portal(allow_fail - 10),
        ShadowShift(allow_fail - 10),
        StaffTeleportChecked,
        ActivateTeleport,
        ReadTeleport,
        DimensionDoor(allow_fail),
        TeleportSelf(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        StaffTeleport,
    ])
}

fn native_tier_two_phase(_allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoorUnchecked,
        PortalUnchecked,
        ReadPhase,
        ActivatePhase,
    ])
}

fn native_tier_three_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail),
        Portal(allow_fail),
        ActivatePhase,
        ReadPhase,
    ])
}

fn native_tier_three_teleport(allow_fail: i32) -> StandardEscapePlan<8> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail),
        TeleportSelf(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        ActivateTeleport,
        StaffTeleportChecked,
        ReadTeleport,
        ActivatePhase,
    ])
}

fn native_tier_three_fallback_phase(allow_fail: i32) -> StandardEscapePlan<5> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail),
        Portal(allow_fail),
        ShadowShift(allow_fail),
        ActivatePhase,
        ReadPhase,
    ])
}

fn native_phase_then_shadow(allow_fail: i32) -> StandardEscapePlan<5> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), Portal(allow_fail),
        ActivatePhase, ShadowShift(allow_fail),
        ReadPhase,
    ])
}

fn native_tier_four_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ShadowShift(allow_fail), ReadTeleport,
        StaffTeleportChecked,
    ])
}

fn native_tier_four_fallback_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), ActivatePhase,
        ActivateTeleport, ReadPhase,
    ])
}

fn native_tier_five_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ShadowShift(allow_fail),
        ActivateTeleport, ReadTeleport,
        StaffTeleportChecked,
    ])
}

fn native_tier_five_fallback_phase(allow_fail: i32) -> StandardEscapePlan<4> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), ActivatePhase,
        ReadPhase, ActivateTeleport,
    ])
}

fn native_tier_six_teleport(allow_fail: i32) -> StandardEscapePlan<6> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ReadTeleport, StaffTeleportChecked,
    ])
}

fn native_shoot_and_scoot(allow_fail: i32) -> StandardEscapePlan<2> {
    use DirectEscape::*;
    StandardEscapePlan([
        PhaseDoor(allow_fail), Portal(allow_fail),
    ])
}

fn native_tier_eight_teleport(allow_fail: i32) -> StandardEscapePlan<7> {
    use DirectEscape::*;
    StandardEscapePlan([
        DimensionDoor(allow_fail), TeleportSelf(allow_fail),
        Portal(allow_fail), ActivateTeleport,
        ReadTeleport, StaffTeleportChecked,
        LeaveLevel,
    ])
}

fn try_standard_escape<const N: usize>(
    st: &mut BorgState,
    stage: StandardEscapeStage,
    allow_fail: i32,
    native: fn(i32) -> StandardEscapePlan<N>,
    policy: fn(i32) -> StandardEscapePlan<N>,
) -> bool {
    let plan = crate::track_r::standard_escape_plan(stage, allow_fail, native, policy);
    crate::track_r::observe(Effect::BeginStandardEscape { stage, allow_fail });
    try_escape_attempts(plan, |attempt| {
        let succeeded = attempt_direct_escape(st, attempt);
        crate::track_r::observe(Effect::StandardEscapeAttempt { attempt, succeeded });
        succeeded
    })
}

fn try_escape_attempts<const N: usize>(
    plan: StandardEscapePlan<N>,
    attempt: impl FnMut(DirectEscape) -> bool,
) -> bool {
    plan.0.into_iter().any(attempt)
}

fn native_emergency_plan() -> EmergencyPlan {
    use EmergencyCast::*;
    EmergencyPlan {
        teleport: [DimensionDoor(90), TeleportSelf, Portal],
        phase_item: [ActivatePhase, ReadPhase],
        phase_spell: [PhaseDoor(15), Portal],
    }
}

fn try_emergency_casts(st: &mut BorgState, stage: u8, casts: &[EmergencyCast]) -> bool {
    casts.iter().copied().any(|cast| {
        let succeeded = match cast {
            EmergencyCast::DimensionDoor(fail) => borg_dimension_door(st, fail),
            EmergencyCast::TeleportSelf => borg_spell(st, TELEPORT_SELF),
            EmergencyCast::Portal => borg_spell(st, PORTAL),
            EmergencyCast::ActivatePhase => borg_activate_item(st, st.act.tele_phase),
            EmergencyCast::ReadPhase => borg_read_scroll(st, st.item_val.sv_scroll_phase_door),
            EmergencyCast::PhaseDoor(fail) => borg_spell_fail(st, PHASE_DOOR, fail),
        };
        crate::track_r::observe(Effect::EmergencyAttempt { stage, cast, succeeded });
        succeeded
    })
}

fn try_emergency_escape(st: &mut BorgState, danger: i32, risky_boost: i32, saved_mana: i32) -> bool {
    let plan = crate::track_r::emergency_plan(native_emergency_plan);

    // The donor leaves the borrowed mana in place when an attempt succeeds.
    let full_mana = st.borg.tr(BI_MAXSP);
    st.borg.trait_[BI_CURSP as usize] = full_mana;
    crate::track_r::observe(Effect::BorrowMana { saved: saved_mana, full: full_mana });

    // Try to get far away from here.
    if st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < 10
        && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 10
        && borg_allow_teleport(st)
        && try_emergency_casts(st, 1, &plan.teleport)
    {
        borg_note(st, "# Danger Level 1.1  Critical Attempt");
        reset_antisummon(st);
    } else if st.borg.tr(BI_CDEPTH) != 0
        && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 10 || danger > avoid(st, 45, risky_boost))
        && try_emergency_casts(st, 2, &plan.phase_item)
    {
        // Phase without checking landing safety in this emergency.
        phase_not_escape(st);
        borg_note(st, "# Danger Level 1.2  Critical Phase");
        reset_antisummon(st);
    } else if st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < 10
        && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 10
        && try_emergency_casts(st, 3, &plan.phase_spell)
    {
        borg_note(st, "# Danger Level 1.3  Critical Attempt");
        reset_antisummon(st);
    } else {
        st.borg.trait_[BI_CURSP as usize] = saved_mana;
        crate::track_r::observe(Effect::FinishMana { succeeded: false, value: saved_mana });
        return false;
    }

    crate::track_r::observe(Effect::FinishMana { succeeded: true, value: st.borg.tr(BI_CURSP) });
    true
}

fn escape_tier(st: &BorgState, danger: i32, risky_boost: i32, tier: EscapeTier, native: bool) -> bool {
    if !crate::track_r::observing() {
        return native;
    }
    let class = st.borg.tr(BI_CLASS);
    let threat = EscapeThreat {
        danger,
        avoidance: i32::from(st.borg.avoidance),
        risky_boost,
        heavy_stun: st.borg.tr(BI_ISHEAVYSTUN) != 0,
        unique: i32::from(st.borg.near.unique),
        depth: st.borg.tr(BI_CDEPTH),
        hp: st.borg.tr(BI_CURHP),
        max_hp: st.borg.tr(BI_MAXHP),
        level: st.borg.tr(BI_CLEVEL),
        max_level: st.borg.tr(BI_MAXCLEVEL),
        mana: st.borg.tr(BI_CURSP),
        max_mana: st.borg.tr(BI_MAXSP),
        mage: class == CLASS_MAGE,
        priest: class == CLASS_PRIEST,
        necromancer: class == CLASS_NECROMANCER,
        warrior: class == CLASS_WARRIOR,
        afraid: st.borg.tr(BI_ISAFRAID) != 0,
        missiles: st.borg.tr(BI_AMISSILES),
        twitch: i32::from(st.borg.times_twitch),
    };
    crate::track_r::escape_tier(threat, tier, native)
}

fn phase_after_antisummon(st: &BorgState) -> bool {
    let age = borg_timer(st, st.borg.time.antisummon);
    check_level_escape(LevelEscape::PhaseAfterAntisummon(age), || age > 50)
}

fn weak_phase_caster(st: &BorgState, limit: i32) -> bool {
    let caster = matches!(st.borg.tr(BI_CLASS), CLASS_MAGE | CLASS_NECROMANCER);
    let level = if caster { st.borg.tr(BI_CLEVEL) } else { 0 };
    check_level_escape(LevelEscape::WeakCaster { caster, level, limit }, || caster && level <= limit)
}

fn apply_failed_teleport(st: &mut BorgState, tier: FailedTier) {
    for goal in [EscapeGoal::Flee, EscapeGoal::Leave] {
        let already_set = match goal {
            EscapeGoal::Flee => st.borg.goal.fleeing,
            EscapeGoal::Leave => st.borg.goal.leaving,
        };
        let unique = !already_set && st.borg.near.unique != 0;
        let reads_level = match (tier, goal) {
            (FailedTier::StunOrFear, _) => unique,
            (FailedTier::Compromised, EscapeGoal::Flee) => !unique,
            _ => false,
        };
        let level = if !already_set && reads_level { st.borg.tr(BI_CLEVEL) } else { 0 };
        let vault = st.borg.status.vault;
        let native = || !already_set && match (tier, goal) {
            (FailedTier::StunOrFear, _) => (!unique || level < 35) && !vault,
            (FailedTier::Compromised, EscapeGoal::Flee) => !unique && level < 25 && !vault,
            (FailedTier::Compromised, EscapeGoal::Leave) => !unique && !vault,
            (FailedTier::NewCharacter, _) => !unique,
        };
        if check_level_escape(
            LevelEscape::AfterFailedTeleport { tier, goal, already_set, unique, level, vault },
            native,
        ) {
            match goal {
                EscapeGoal::Flee => {
                    borg_note(st, "# Fleeing (failed to teleport)");
                    st.borg.goal.fleeing = true;
                }
                EscapeGoal::Leave => {
                    borg_note(st, "# Leaving (failed to teleport)");
                    st.borg.goal.leaving = true;
                }
            }
        }
    }
}

/// Try to phase door or teleport
/// b_q is the danger of the least dangerous square around us.
pub fn borg_escape(st: &mut BorgState, b_q: i32) -> bool {
    let mut risky_boost = 0;

    // Observe HP before stun, then apply the spell failure limit.
    let casting = CastingRisk {
        hp_percent: st.borg.tr(BI_CURHP) * 100 / st.borg.tr(BI_MAXHP),
        heavy_stun: st.borg.tr(BI_ISHEAVYSTUN) != 0,
    };
    let allow_fail = crate::track_r::escape_casting_risk(casting, native_escape_casting_risk);

    // for emergencies
    let sv_mana = st.borg.tr(BI_CURSP);

    // Borgs who are bleeding to death or dying of poison may sometimes
    // phase around the last two hit points right before they enter a
    // shop.  He knows to make a bee-line for the temple but the danger
    // trips this routine.  So we must bypass this routine for some
    // particular circumstances.
    let depth = st.borg.tr(BI_CDEPTH);
    let needs_shop = depth == 0 && (st.borg.tr(BI_ISPOISONED) != 0
        || st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_ISCUT) != 0);
    if check_level_escape(LevelEscape::TownAilment { depth, needs_shop }, || depth == 0 && needs_shop) {
        return false;
    }

    // Borgs who are in a sea of runes or trying to build one
    // and mostly healthy stay put
    let depth = st.borg.tr(BI_CDEPTH);
    let (hp, max_hp) = if depth == 100 { (st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP)) } else { (0, 0) };
    if check_level_escape(LevelEscape::SeaOfRunes { depth, hp, max_hp }, || depth == 100 && hp >= max_hp * 5 / 10) {
        // In a sea of runes
        if st.borg.morgoth_position {
            return false;
        }

        // Scan neighbors
        let mut glyphs = 0;
        for j in 0..8 {
            let y = st.borg.c.y + i32::from(engine::ddy_ddd(j));
            let x = st.borg.c.x + i32::from(engine::ddx_ddd(j));

            // Skip unknown grids (important)
            if st.cave.grid(x, y).glyph {
                glyphs += 1;
            }
        }
        // Touching at least 3 glyphs
        if check_level_escape(LevelEscape::EnoughGlyphs(glyphs), || glyphs >= 3) {
            return false;
        }
    }

    // If the borg is weak (no food, starving) on depth 1 and he has no
    // idea where the stairs may be, run the risk of diving deeper against
    // the benefit of rising to town.
    let weak = st.borg.tr(BI_ISWEAK) != 0;
    let depth = if weak { st.borg.tr(BI_CDEPTH) } else { 0 };
    if check_level_escape(LevelEscape::StarvingAtOne { weak, depth }, || weak && depth == 1)
        && borg_teleport_off_level(st, true)
    {
        borg_note(st, "# Attempting to leave via teleport level/deep descent");
        return true;
    }

    // Risky borgs are more likely to stay in a fight
    if st.cfg(BORG_PLAYS_RISKY) != 0 {
        risky_boost = 3;
    }

    let rb = risky_boost;

    // 1. really scary, I'm about to die
    // Try an emergency teleport, or phase door as last resort
    if escape_tier(st, b_q, rb, EscapeTier::ImminentDeath, st.borg.tr(BI_ISHEAVYSTUN) != 0
        || b_q > avoid(st, 45, rb)
        || (b_q > avoid(st, 40, rb)
            && st.borg.near.unique >= 10
            && st.borg.tr(BI_CDEPTH) == 100
            && st.borg.tr(BI_CURHP) < 600)
        || (b_q > avoid(st, 30, rb)
            && st.borg.near.unique >= 10
            && st.borg.tr(BI_CDEPTH) == 99
            && st.borg.tr(BI_CURHP) < 600)
        || (b_q > avoid(st, 25, rb)
            && near_unique_1_8(st)
            && st.borg.tr(BI_CDEPTH) >= 95
            && st.borg.tr(BI_CURHP) < 550)
        || (b_q > avoid(st, 17, rb) && near_unique_1_8(st) && st.borg.tr(BI_CDEPTH) < 95)
        || (b_q > avoid(st, 15, rb) && st.borg.near.unique == 0))
    {
        if borg_escape_stair(st) || try_critical_escape(st) {
            // Flee!
            borg_note(st, "# Danger Level 1.");
            reset_antisummon(st);
            return true;
        }

        if try_emergency_escape(st, b_q, rb, sv_mana) {
            return true;
        }
    }

    // If fighting a unique and at the end of the game try to stay and
    // finish the fight.  Only bail out in extreme danger as above.
    if escape_tier(st, b_q, rb, EscapeTier::StayWithUnique, b_q < avoid(st, 25, rb)
        && st.borg.near.unique >= 1
        && st.borg.near.unique <= 3
        && st.borg.tr(BI_CDEPTH) >= 97)
    {
        return false;
    }

    // 2 - a bit more scary/
    // Attempt to teleport (usually)
    // do not escape from uniques so quick
    if escape_tier(st, b_q, rb, EscapeTier::Teleport, st.borg.tr(BI_ISHEAVYSTUN) != 0
        || (b_q > avoid(st, 3, rb)
            && st.borg.tr(BI_CLASS) == CLASS_MAGE
            && st.borg.tr(BI_CURSP) <= 20
            && st.borg.tr(BI_MAXCLEVEL) >= 45)
        || (b_q > avoid(st, 13, rb) && near_unique_1_8(st) && st.borg.tr(BI_CDEPTH) != 99)
        || (b_q > avoid(st, 11, rb) && st.borg.near.unique == 0))
    {
        // Try teleportation
        if borg_escape_stair(st)
            || (borg_allow_teleport(st)
                && try_standard_escape(
                    st, StandardEscapeStage::TierTwoTeleport, allow_fail,
                    native_tier_two_teleport, escape::tier_two_teleport,
                ))
        {
            // Flee!
            borg_note(st, "# Danger Level 2.1");

            // Success
            reset_antisummon(st);
            return true;
        }
        // Phase door, if useful
        if borg_safe_to_phase(st, 50, 2)
            && phase_after_antisummon(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierTwoPhase, allow_fail,
                native_tier_two_phase, escape::tier_two_phase,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 2.2");
            reset_antisummon(st);
            // Success
            return true;
        }
    }

    // 3- not too bad
    // also run if stunned or it is scary here
    if escape_tier(st, b_q, rb, EscapeTier::StunOrFear, st.borg.tr(BI_ISHEAVYSTUN) != 0
        || (b_q > avoid(st, 13, rb) && st.borg.near.unique >= 2 && st.borg.near.unique <= 8)
        || (b_q > avoid(st, 10, rb) && st.borg.near.unique == 0)
        || (b_q > avoid(st, 10, rb)
            && st.borg.tr(BI_ISAFRAID) != 0
            && (st.borg.tr(BI_AMISSILES) <= 0 && st.borg.tr(BI_CLASS) == CLASS_WARRIOR)))
    {
        // Phase door, if useful
        if borg_escape_stair(st)
            || (borg_safe_to_phase(st, 25, 2)
                && phase_after_antisummon(st)
                && try_standard_escape(
                    st, StandardEscapeStage::TierThreePhase, allow_fail,
                    native_tier_three_phase, escape::tier_three_phase,
                ))
        {
            // Flee!
            phase_not_escape(st);
            borg_note(st, "# Danger Level 3.1");
            reset_antisummon(st);

            // Success
            return true;
        }

        // Teleport via spell
        if borg_allow_teleport(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierThreeTeleport, allow_fail,
                native_tier_three_teleport, escape::tier_three_teleport,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 3.2");
            reset_antisummon(st);

            // Success
            return true;
        }
        // Phase door, if useful
        if borg_safe_to_phase(st, 75, 2)
            && phase_after_antisummon(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierThreeFallbackPhase, allow_fail,
                native_tier_three_fallback_phase, escape::tier_three_fallback_phase,
            )
        {
            // Flee!
            phase_not_escape(st);
            borg_note(st, "# Danger Level 3.3");
            reset_antisummon(st);

            // Success
            return true;
        }

        // Use Tport Level after the above attempts failed.
        if borg_teleport_off_level(st, false) {
            // Flee!
            borg_note(st, "# Danger Level 3.4");
            reset_antisummon(st);

            // Success
            return true;
        }

        apply_failed_teleport(st, FailedTier::StunOrFear);
    }

    // 4- not too scary but I'm compromised
    if escape_tier(st, b_q, rb, EscapeTier::Compromised, (b_q > avoid(st, 8, rb)
        && (st.borg.tr(BI_CLEVEL) < 35 || st.borg.tr(BI_CURHP) <= st.borg.tr(BI_MAXHP) / 3))
        || (b_q > avoid(st, 9, rb)
            && near_unique_1_8(st)
            && (st.borg.tr(BI_CLEVEL) < 35 || st.borg.tr(BI_CURHP) <= st.borg.tr(BI_MAXHP) / 3))
        || (b_q > avoid(st, 6, rb) && st.borg.tr(BI_CLEVEL) <= 20 && st.borg.near.unique == 0)
        || (b_q > avoid(st, 6, rb) && st.borg.tr(BI_CLEVEL) <= 35))
    {
        // Phase door, if useful
        if borg_escape_stair(st)
            || (borg_safe_to_phase(st, 20, 2)
                && phase_after_antisummon(st)
                && try_standard_escape(
                    st, StandardEscapeStage::TierFourPhase, allow_fail,
                    native_phase_then_shadow, escape::phase_then_shadow,
                ))
        {
            // Flee!
            phase_not_escape(st);
            borg_note(st, "# Danger Level 4.1");
            reset_antisummon(st);

            // Success
            return true;
        }

        // Teleport via spell
        if borg_allow_teleport(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierFourTeleport, allow_fail,
                native_tier_four_teleport, escape::tier_four_teleport,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 4.2");
            reset_antisummon(st);

            // Success
            return true;
        }

        apply_failed_teleport(st, FailedTier::Compromised);
        // Emergency Phase door if a weak mage
        if weak_phase_caster(st, 35)
            && borg_safe_to_phase(st, 65, 2)
            && phase_after_antisummon(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierFourFallbackPhase, allow_fail,
                native_tier_four_fallback_phase, escape::tier_four_fallback_phase,
            )
        {
            // Flee!
            phase_not_escape(st);
            borg_note(st, "# Danger Level 4.3");
            reset_antisummon(st);

            // Success
            return true;
        }
    }

    // 5- not too scary but I'm very low level
    if escape_tier(st, b_q, rb, EscapeTier::NewCharacter, st.borg.tr(BI_CLEVEL) < 10
        && (b_q > avoid(st, 5, rb) || (b_q > avoid(st, 7, rb) && near_unique_1_8(st))))
    {
        // Phase door, if useful
        if borg_escape_stair(st)
            || (borg_safe_to_phase(st, 20, 2)
                && try_standard_escape(
                    st, StandardEscapeStage::TierFivePhase, allow_fail,
                    native_phase_then_shadow, escape::phase_then_shadow,
                ))
        {
            // Flee!
            borg_note(st, "# Danger Level 5.1");
            reset_antisummon(st);

            // Success
            return true;
        }

        // Teleport via spell
        if borg_allow_teleport(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierFiveTeleport, allow_fail,
                native_tier_five_teleport, escape::tier_five_teleport,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 5.2");
            reset_antisummon(st);

            // Success
            return true;
        }

        apply_failed_teleport(st, FailedTier::NewCharacter);
        // Emergency Phase door if a weak mage
        if weak_phase_caster(st, 8)
            && borg_safe_to_phase(st, 65, 2)
            && try_standard_escape(
                st, StandardEscapeStage::TierFiveFallbackPhase, allow_fail,
                native_tier_five_fallback_phase, escape::tier_five_fallback_phase,
            )
        {
            // Flee!
            phase_not_escape(st);
            borg_note(st, "# Danger Level 5.3");
            reset_antisummon(st);

            // Success
            return true;
        }
    }

    // 6- not too scary but I'm out of mana
    if escape_tier(st, b_q, rb, EscapeTier::LowMana, (st.borg.tr(BI_CLASS) == CLASS_MAGE
        || st.borg.tr(BI_CLASS) == CLASS_PRIEST
        || st.borg.tr(BI_CLASS) == CLASS_NECROMANCER)
        && (b_q > avoid(st, 6, rb) || (b_q > avoid(st, 8, rb) && near_unique_1_8(st)))
        && (st.borg.tr(BI_CURSP) <= st.borg.tr(BI_MAXSP) / 10 && st.borg.tr(BI_MAXSP) >= 100))
    {
        // Phase door, if useful
        if borg_escape_stair(st)
            || (borg_safe_to_phase(st, 20, 2)
                && phase_after_antisummon(st)
                && try_standard_escape(
                    st, StandardEscapeStage::TierSixPhase, allow_fail,
                    native_tier_three_phase, escape::tier_three_phase,
                ))
        {
            // Flee!
            borg_note(st, "# Danger Level 6.1");
            reset_antisummon(st);

            // Success
            return true;
        }

        // Teleport via spell
        if borg_allow_teleport(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierSixTeleport, allow_fail,
                native_tier_six_teleport, escape::tier_six_teleport,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 6.2");
            reset_antisummon(st);

            // Success
            return true;
        }
    }

    // 7- Shoot N Scoot
    if (borg_spell_okay_fail(st, PHASE_DOOR, allow_fail)
        || borg_spell_okay_fail(st, PORTAL, allow_fail))
        && borg_shoot_scoot_safe(st, 20, 2, b_q)
        // Phase door
        && try_standard_escape(
            st, StandardEscapeStage::ShootAndScoot, allow_fail,
            native_shoot_and_scoot, escape::shoot_and_scoot,
        )
    {
        // Flee!
        borg_note(st, "# Shoot N Scoot. (Danger Level 7.1)");
        phase_not_escape(st);
        reset_antisummon(st);

        // Success
        return true;
    }

    // 8- not too scary but twitching
    if escape_tier(st, b_q, rb, EscapeTier::Twitching, st.borg.times_twitch > 50) {
        // Phase door, if useful
        if borg_escape_stair(st)
            || (borg_safe_to_phase(st, 20, 2)
                && phase_after_antisummon(st)
                && try_standard_escape(
                    st, StandardEscapeStage::TierEightPhase, allow_fail,
                    native_tier_three_phase, escape::tier_three_phase,
                ))
        {
            // Flee!
            borg_note(st, "# Danger Level 8");
            reset_antisummon(st);

            // no longer twitchy
            st.borg.times_twitch = 0;

            // Success
            return true;
        }

        // Teleport via spell
        if borg_allow_teleport(st)
            && try_standard_escape(
                st, StandardEscapeStage::TierEightTeleport, allow_fail,
                native_tier_eight_teleport, escape::tier_eight_teleport,
            )
        {
            // Flee!
            borg_note(st, "# Danger Level 8");
            reset_antisummon(st);

            // no longer twitchy
            st.borg.times_twitch = 0;

            // Success
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_twitch_escape_exhausts_phase_and_reaches_level_exit() {
        use DirectEscape::*;

        for plan in [native_tier_three_phase(25), escape::tier_three_phase(25)] {
            let mut observed = Vec::new();
            assert!(!try_escape_attempts(plan, |attempt| {
                observed.push(attempt);
                false
            }));
            assert_eq!(observed, [PhaseDoor(25), Portal(25), ActivatePhase, ReadPhase]);
        }
        for plan in [native_tier_eight_teleport(25), escape::tier_eight_teleport(25)] {
            let mut observed = Vec::new();
            assert!(try_escape_attempts(plan, |attempt| {
                observed.push(attempt);
                attempt == LeaveLevel
            }));
            assert_eq!(observed, [
                DimensionDoor(25), TeleportSelf(25), Portal(25), ActivateTeleport, ReadTeleport,
                StaffTeleportChecked, LeaveLevel,
            ]);
            let mut observed = Vec::new();
            assert!(try_escape_attempts(plan, |attempt| {
                observed.push(attempt);
                attempt == Portal(25)
            }));
            assert_eq!(observed, [DimensionDoor(25), TeleportSelf(25), Portal(25)]);
        }
    }

    #[test]
    fn track_r_standard_escape_keeps_each_tier_two_and_three_order() {
        for allow_fail in [10, 25, 35] {
            assert_eq!(native_tier_two_teleport(allow_fail), escape::tier_two_teleport(allow_fail));
            assert_eq!(native_tier_two_phase(allow_fail), escape::tier_two_phase(allow_fail));
            assert_eq!(native_tier_three_phase(allow_fail), escape::tier_three_phase(allow_fail));
            assert_eq!(native_tier_three_teleport(allow_fail), escape::tier_three_teleport(allow_fail));
            assert_eq!(native_tier_three_fallback_phase(allow_fail), escape::tier_three_fallback_phase(allow_fail));
        }
        assert_eq!(escape::tier_two_teleport(10).0[0], DirectEscape::DimensionDoor(0));
        assert_eq!(escape::tier_two_phase(10).0[0], DirectEscape::PhaseDoorUnchecked);
        assert_eq!(escape::tier_three_phase(10).0[0], DirectEscape::PhaseDoor(10));
    }

    #[test]
    fn track_r_standard_escape_keeps_each_lower_tier_order() {
        for allow_fail in [10, 25, 35] {
            assert_eq!(native_phase_then_shadow(allow_fail), escape::phase_then_shadow(allow_fail));
            assert_eq!(native_tier_four_teleport(allow_fail), escape::tier_four_teleport(allow_fail));
            assert_eq!(native_tier_four_fallback_phase(allow_fail), escape::tier_four_fallback_phase(allow_fail));
            assert_eq!(native_tier_five_teleport(allow_fail), escape::tier_five_teleport(allow_fail));
            assert_eq!(native_tier_five_fallback_phase(allow_fail), escape::tier_five_fallback_phase(allow_fail));
            assert_eq!(native_tier_six_teleport(allow_fail), escape::tier_six_teleport(allow_fail));
            assert_eq!(native_shoot_and_scoot(allow_fail), escape::shoot_and_scoot(allow_fail));
            assert_eq!(native_tier_eight_teleport(allow_fail), escape::tier_eight_teleport(allow_fail));
        }
        assert_eq!(escape::tier_four_teleport(10).0[3], DirectEscape::ActivateTeleport);
        assert_eq!(escape::tier_five_teleport(10).0[3], DirectEscape::ShadowShift(10));
        assert_eq!(escape::tier_eight_teleport(10).0[6], DirectEscape::LeaveLevel);
    }

    #[test]
    fn track_r_critical_escape_keeps_strict_relaxed_and_phase_attempts() {
        use DirectEscape::*;
        let plan = CriticalEscapePlan::new();
        assert_eq!(native_critical_escape_plan(), plan);
        assert_eq!(plan.teleport, [
            DimensionDoor(5), TeleportSelf(5), Portal(5), ShadowShift(5), ReadTeleport,
            StaffTeleportChecked, ActivateTeleport, LeaveLevel, DimensionDoor(24),
            TeleportSelf(24), Portal(24), ShadowShift(24), StaffTeleport, TeleportLevel(24),
        ]);
        assert_eq!(plan.phase, [ReadPhase, ActivatePhase, PhaseDoor(15), Portal(15)]);
    }

    #[test]
    fn track_r_emergency_plan_preserves_cast_and_item_attempt_order() {
        use EmergencyCast::*;

        let expected = EmergencyPlan {
            teleport: [DimensionDoor(90), TeleportSelf, Portal],
            phase_item: [ActivatePhase, ReadPhase],
            phase_spell: [PhaseDoor(15), Portal],
        };
        assert_eq!(native_emergency_plan(), expected);
        assert_eq!(EmergencyPlan::new(), expected);
    }

    #[test]
    fn track_r_escape_failure_limit_keeps_health_and_stun_precedence() {
        for (hp_percent, heavy_stun, allowed_failure) in [
            (69, false, 25),
            (70, false, 25),
            (71, false, 10),
            (71, true, 35),
            (70, true, 35),
        ] {
            let input = CastingRisk { hp_percent, heavy_stun };
            assert_eq!(input.allowed_failure(), allowed_failure);
            assert_eq!(native_escape_casting_risk(input), allowed_failure);
        }
    }

    #[test]
    fn track_r_escape_risk_preserves_signed_truncation_and_landing_tolerance() {
        for (avoidance, tenths, risky_boost, danger) in [
            (17, 15, 0, 25),
            (17, 15, 3, 30),
            (-17, 15, 0, -25),
            (17, 40, 3, 73),
        ] {
            let input = EscapeThreshold { avoidance, tenths, risky_boost };
            assert_eq!(input.danger(), danger);
            assert_eq!(native_escape_threshold(input), danger);
        }

        for (scary_squares, tolerance, allowed) in [(2, 3, true), (3, 3, true), (4, 3, false)] {
            let input = LandingRisk { scary_squares, tolerance };
            assert_eq!(input.allowed(), allowed);
            assert_eq!(!native_landing_is_scary(input), allowed);
        }
    }
}
