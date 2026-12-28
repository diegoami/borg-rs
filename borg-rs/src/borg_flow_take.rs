//! Port of `borg-flow-take.c`: flow (move) to an object (take).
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
//! The object list (`borg_takes`, 256 entries, entry 0 unused) lives in
//! `TakeState`. A grid's `take` field indexes it. The `Vec` is only
//! reallocated by `borg_init_flow_take` / `borg_free_flow_take`. The flow
//! itself is `borg_flow`.

use crate::borg::BorgTime;
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_projection::borg_distance;
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_VERBOSE};
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_AMMO_TVAL, BI_CLEVEL, BI_FAST_SHOTS, BI_GOLD, BI_ISIMAGE, BI_LIGHT,
    BI_QUIVER_SLOTS,
};
use crate::headers::list_mon_race_flags_h::{RF_KILL_ITEM, RF_TAKE_ITEM};
use crate::headers::list_terrain_h::FEAT_FLOOR;
use crate::headers::list_tvals_h::{
    TV_ARROW, TV_BOLT, TV_GOLD, TV_SHOT,
};
use crate::state::BorgState;
use crate::track_r::{self, execution::execute_floor_item_flow};
use crate::track_r::floor_items::{Check, Purpose, StairChoice};
use crate::track_r::navigation::RouteLeash;
use crate::track_r::observations::{FloorObjectValue, ScreenGlyph};
use crate::{borg_flow, borg_flow_misc, borg_io, engine};

/// `GOAL_TAKE` (borg-flow.h): the goal of flowing towards an object.
pub const GOAL_TAKE: i16 = 2;

/// `BORG_OKAY` (borg-cave.h): the grid is on the screen.
const BORG_OKAY: u16 = 0x08;

/// The number of entries of the object list.
const MAX_TAKES: usize = 256;

/// An object the Borg has seen on the floor (`borg_take`).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BorgTake {
    /// Kind index (0 = a dead entry)
    pub kidx: u32,
    /// Verified kind
    pub known: bool,
    /// Assigned motion
    pub seen: bool,
    /// Unused
    pub extra: bool,
    /// Orb of Draining cast on it
    pub orbed: bool,
    /// Location
    pub x: u8,
    pub y: u8,
    /// When last seen
    pub when: BorgTime,
    /// Estimated value of the item
    pub value: i32,
    /// Its tval
    pub tval: i32,
}

/// borg-flow-take.c globals.
#[derive(Default)]
pub struct TakeState {
    /// `borg_takes`: the object list (empty = NULL, else 256 entries)
    pub takes: Vec<BorgTake>,
    /// `borg_takes_cnt`: live entries
    pub cnt: i16,
    /// `borg_takes_nxt`: the first never-used entry
    pub nxt: i16,
}

/// `PACK_SLOTS`
fn pack_slots(st: &BorgState) -> i32 {
    i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS)
}

fn note(st: &mut BorgState, parts: &[&[u8]]) {
    let v = parts.concat();
    borg_io::borg_note_bytes(st, &v);
}

/// Delete an old "object" record (`borg_delete_take`).
pub fn borg_delete_take(st: &mut BorgState, i: i32) {
    let take = st.takes.takes[i as usize];

    /* Paranoia -- Already wiped */
    if take.kidx == 0 {
        return;
    }

    /* Note */
    if st.cfg(BORG_VERBOSE) != 0 {
        if take.kidx >= u32::from(engine::z_info().k_max) {
            borg_io::borg_note(
                st,
                &format!("# Forgetting an object at ({},{})", take.y, take.x),
            );
        } else {
            note(
                st,
                &[
                    b"# Forgetting an object '",
                    engine::kind_name(take.kidx as usize),
                    format!("' at ({},{})", take.y, take.x).as_bytes(),
                ],
            );
        }
    }

    /* Forget it */
    st.cave.grid_mut(i32::from(take.x), i32::from(take.y)).take = 0;

    /* Kill the object */
    st.takes.takes[i as usize] = BorgTake::default();

    /* One less object */
    st.takes.cnt = st.takes.cnt.wrapping_sub(1);

    /* Wipe goals */
    if st.borg.goal.type_0 == GOAL_TAKE {
        st.borg.goal.type_0 = 0;
    }
}

/// Determine if an object should be "viewable" (`borg_follow_take_aux`).
fn borg_follow_take_aux(st: &BorgState, i: i32) -> bool {
    let take = &st.takes.takes[i as usize];

    /* Not on-screen */
    st.cave.grid(i32::from(take.x), i32::from(take.y)).info & BORG_OKAY != 0
}

/// Attempt to "follow" a missing object (`borg_follow_take`).
///
/// This routine is not called when the player is blind or hallucinating.
/// It just deletes objects which have disappeared. We assume that a
/// monster walking onto an object destroys the object if it has the
/// appropriate flags.
///
/// As in C, an object under the Borg is deleted first and the rest then
/// reads the wiped entry (location 0,0); see docs/c-bugs.md.
pub fn borg_follow_take(st: &mut BorgState, i: i32) {
    let take = st.takes.takes[i as usize];
    /* the grid of the object (`ag`), kept across a deletion */
    let (gx, gy) = (i32::from(take.x), i32::from(take.y));

    /* Paranoia */
    if take.kidx == 0 {
        return;
    }

    /* Old location */
    let ox = i32::from(take.x);
    let oy = i32::from(take.y);
    let old_kidx = take.kidx as usize;

    /* delete them if they are under me */
    if i32::from(take.y) == st.borg.c.y && i32::from(take.x) == st.borg.c.x {
        borg_delete_take(st, i);
    }

    /* Out of sight */
    if !borg_follow_take_aux(st, i) {
        return;
    }

    /* Some monsters won't take or crush items */
    let kill = st.cave.grid(gx, gy).kill;
    if kill != 0 {
        let r_idx = usize::from(st.kills.kills[usize::from(kill)].r_idx);
        if !engine::race_flag_has(r_idx, RF_TAKE_ITEM)
            && !engine::race_flag_has(r_idx, RF_KILL_ITEM)
        {
            return;
        }
    }

    /* Note */
    note(
        st,
        &[
            b"# There was an object '",
            engine::kind_name(old_kidx),
            format!("' at ({},{})", ox, oy).as_bytes(),
        ],
    );

    /* Kill the object */
    borg_delete_take(st, i);
}

/// Obtain a new "take" index (`borg_new_take`).
fn borg_new_take(st: &mut BorgState, kind: &engine::ObjectKind, y: i32, x: i32) -> i32 {
    /* Look for a "dead" object */
    let mut n: i32 = -1;
    let mut i: i32 = 1;
    while n < 0 && i < i32::from(st.takes.nxt) {
        /* Reuse "dead" objects */
        if st.takes.takes[i as usize].kidx == 0 {
            n = i;
        }
        i += 1;
    }

    /* Allocate a new object */
    if n < 0 && i32::from(st.takes.nxt) < MAX_TAKES as i32 {
        /* Acquire the entry, advance */
        n = i32::from(st.takes.nxt);
        st.takes.nxt += 1;
    }

    /* Steal an old object */
    if n < 0 {
        /* Note */
        borg_io::borg_note(st, "# Too many objects");

        /* Pick a random object */
        n = engine::randint0((i32::from(st.takes.nxt) - 1) as u32) + 1;

        /* Delete it */
        borg_delete_take(st, n);
    }

    /* Count new object */
    st.takes.cnt = st.takes.cnt.wrapping_add(1);

    /* Obtain the object */
    let now = st.borg.time.now;
    let take = &mut st.takes.takes[n as usize];

    /* Save the kind */
    take.kidx = kind.kidx;
    take.tval = kind.tval;

    /* Save the location */
    take.x = x as u8;
    take.y = y as u8;

    /* Timestamp */
    take.when = now;

    /* Not had Orb of Draining cast on it */
    take.orbed = false;

    let value = FloorObjectValue::estimate(kind.aware, kind.tval, kind.cost);
    // The donor gets this handle on entry and dereferences it unconditionally.
    // Rust borrows it after slot allocation because eviction only edits Borg memory.
    let object = engine::top_floor_object(&st.access, x, y)
        .expect("borg_new_take: no object on the grid");
    let bonuses = object.to_ahd();
    let fully_known = object.fully_known();
    let inscription = object.note();
    take.value = value.observed(fully_known, bonuses, inscription);
    let take = *take;

    /* Save the index */
    st.cave.grid_mut(x, y).take = n as u8;

    /* Note */
    note(
        st,
        &[
            b"# Creating an object '",
            engine::kind_name(take.kidx as usize),
            format!("' at ({},{})", take.x, take.y).as_bytes(),
        ],
    );

    /* Wipe goals only if I have some light source */
    if st.borg.tr(BI_LIGHT) != 0 {
        st.borg.goal.type_0 = 0;
    }

    /* Force the object to sit on a floor grid */
    st.cave.grid_mut(x, y).feat = FEAT_FLOOR as u8;

    /* Result */
    n
}

/// Attempt to notice a changing "take" (`observe_take_diff`).
pub(crate) fn observe_take_diff(st: &mut BorgState, y: i32, x: i32) -> bool {
    /* Guess the kind (borg_guess_kind: the actual top object, a cheat) */
    let Some(o) = engine::top_floor_object(&st.access, x, y) else {
        /* Oops */
        return false;
    };
    let kind = o.kind();

    /* no new takes if hallucinations */
    if st.borg.tr(BI_ISIMAGE) != 0 {
        return false;
    }

    /* Make a new object */
    let i = borg_new_take(st, &kind, y, x);

    /* Timestamp */
    st.takes.takes[i as usize].when = st.borg.time.now;

    /* Okay */
    true
}

/// Attempt to "track" a "take" at the given location
/// (`observe_take_move`). Assume that the object has not moved more than
/// "d" grids.
pub(crate) fn observe_take_move(
    st: &mut BorgState,
    y: i32,
    x: i32,
    d: i32,
    glyph: ScreenGlyph,
) -> bool {
    /* Scan the objects */
    let mut i: i32 = 1;
    while i < i32::from(st.takes.nxt) {
        let iu = i as usize;
        i += 1;
        let take = st.takes.takes[iu];

        /* Skip dead objects */
        if take.kidx == 0 {
            continue;
        }

        /* Skip assigned objects */
        if take.seen {
            continue;
        }

        /* Extract old location */
        let ox = i32::from(take.x);
        let oy = i32::from(take.y);

        /* Calculate distance */
        let z = borg_distance(oy, ox, y, x);

        /* Possible match */
        if z > d {
            continue;
        }

        /* Access the kind */
        let k = engine::kind(take.kidx as usize);
        let image = st.borg.tr(BI_ISIMAGE) != 0;

        let kind_glyph = ScreenGlyph { attr: k.d_attr, ch: k.d_char };
        if !glyph.matches_kind(kind_glyph, !k.flavor.is_null(), image) {
            continue;
        }

        /* Actual movement (?) */
        if z != 0 {
            /* Update the grids */
            st.cave.grid_mut(ox, oy).take = 0;

            /* Track it */
            let t = &mut st.takes.takes[iu];
            t.x = x as u8;
            t.y = y as u8;
            let (tx, ty) = (t.x, t.y);

            /* Update the grids */
            st.cave.grid_mut(i32::from(tx), i32::from(ty)).take = iu as u8;

            /* Note */
            note(
                st,
                &[
                    b"# Tracking an object '",
                    engine::kind_name(take.kidx as usize),
                    format!("' at ({},{}) from ({},{})", ty, tx, ox, oy).as_bytes(),
                ],
            );

            /* Clear goals */
            if st.borg.goal.type_0 == GOAL_TAKE {
                st.borg.goal.type_0 = 0;
            }
        }

        let now = st.borg.time.now;
        let t = &mut st.takes.takes[iu];

        /* Timestamp */
        t.when = now;

        /* Mark as seen */
        t.seen = true;

        /* Mark floor underneath */
        let (tx, ty) = (t.x, t.y);
        st.cave.grid_mut(i32::from(tx), i32::from(ty)).feat = FEAT_FLOOR as u8;

        /* Done */
        return true;
    }

    /* Oops */
    false
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_object_tracking(
    st: &mut BorgState,
    kidx: u32,
    flavored: bool,
    screen_attr: u8,
) {
    let (x, y) = (18, 12);
    let next_x = x + 1;
    st.takes.nxt = 2;
    st.takes.cnt = 1;
    st.takes.takes[1] = BorgTake { kidx, x: x as u8, y: y as u8, ..BorgTake::default() };
    st.cave.grid_mut(x, y).take = 1;
    st.cave.grid_mut(next_x, y).take = 0;
    st.borg.goal.type_0 = GOAL_TAKE;
    st.borg.trait_[BI_ISIMAGE as usize] = 0;

    // The asymmetric color pair also detects swapping the kind and screen glyphs.
    let potion = ScreenGlyph { ch: b'!'.into(), attr: screen_attr };
    assert_eq!(observe_take_move(st, y, next_x, 1, potion), flavored);
    assert_eq!(st.cave.grid(x, y).take, u8::from(!flavored));
    assert_eq!(st.cave.grid(next_x, y).take, u8::from(flavored));
    assert_eq!(st.takes.takes[1].seen, flavored);
    assert_eq!(st.takes.takes[1].x, if flavored { next_x as u8 } else { x as u8 });
    assert_eq!(st.borg.goal.type_0, if flavored { 0 } else { GOAL_TAKE });

    if !flavored {
        let wrong_glyph = ScreenGlyph { ch: b'?'.into(), ..potion };
        assert!(!observe_take_move(st, y, next_x, 1, wrong_glyph));
        st.borg.trait_[BI_ISIMAGE as usize] = 1;
        assert!(observe_take_move(st, y, next_x, 1, wrong_glyph));
        assert_eq!(st.cave.grid(x, y).take, 0);
        assert_eq!(st.cave.grid(next_x, y).take, 1);
        assert_eq!(st.borg.goal.type_0, 0);
        st.borg.trait_[BI_ISIMAGE as usize] = 0;
    }
}

#[cfg(feature = "test-monster-follow")]
pub(crate) fn test_take_eviction(st: &mut BorgState) {
    let (x, y) = (25, 12);
    let kind = engine::top_floor_object(&st.access, x, y)
        .expect("native potion")
        .kind();
    st.takes.nxt = MAX_TAKES as i16;
    st.takes.cnt = st.takes.nxt - 1;
    for slot in 1..st.takes.nxt {
        let (old_x, old_y) = (2 + slot % 20, 2 + slot / 20);
        st.takes.takes[slot as usize] = BorgTake {
            kidx: kind.kidx,
            x: old_x as u8,
            y: old_y as u8,
            ..BorgTake::default()
        };
        st.cave.grid_mut(i32::from(old_x), i32::from(old_y)).take = slot as u8;
    }

    let saved_rng = engine::rand_state();
    let seed = 655;
    engine::set_rand_state(true, seed);
    let victim = engine::randint0((st.takes.nxt - 1) as u32) + 1;
    let after_one_draw = engine::rand_state();
    engine::set_rand_state(true, seed);
    let previous = st.takes.takes[victim as usize];

    assert!(observe_take_diff(st, y, x));
    assert_eq!(engine::rand_state(), after_one_draw);
    assert_eq!(st.takes.cnt, MAX_TAKES as i16 - 1);
    assert_eq!(
        st.cave
            .grid(i32::from(previous.x), i32::from(previous.y))
            .take,
        0
    );
    assert_eq!(st.cave.grid(x, y).take, victim as u8);
    let take = st.takes.takes[victim as usize];
    assert_eq!(
        (take.kidx, take.x, take.y, take.value),
        (kind.kidx, x as u8, y as u8, -10)
    );
    engine::set_rand_state(saved_rng.0, saved_rng.1);
}

/// The up-stair scan shared by the object and vein flows. Upstream picks the
/// farthest stair and the patched Borg picks the nearest. Ties keep the first.
/// `(-1, -1)` when there is none.
fn nearest_up_stair(st: &mut BorgState) -> (i32, i32) {
    let mut b_stair = -1;
    let mut b_j = -1;
    let mut i: i32 = 0;
    while i < i32::from(st.stairs.less.num) {
        let (y, x) = st.stairs.less.at(i as usize);

        /* How far is the nearest up stairs */
        let j = engine::distance(st.borg.c, crate::headers::z_type_h::loc { x, y });

        /* skip the farther ones */
        let vanilla = cfg!(feature = "vanilla-angband");
        if track_r::floor_item_stair(
            StairChoice { best: b_j, candidate: j, vanilla },
        ) {
            /* track it */
            b_j = j;
            b_stair = i;
        }
        i += 1;
    }
    (b_stair, b_j)
}

fn room_to_collect(st: &BorgState) -> bool {
    let has_targets = st.takes.cnt != 0;
    let pack_open = has_targets && st.items.items[(pack_slots(st) - 1) as usize].iqty == 0;
    track_r::floor_item_check(Check::Room { has_targets, pack_open })
}

fn floor_item_useful(st: &BorgState, value: i32, viewable: bool, x: i32, y: i32) -> bool {
    if !track_r::floor_item_check(Check::Value { value }) {
        return false;
    }
    let visible = viewable && st.cave.grid(x, y).info & BORG_VIEW != 0;
    track_r::floor_item_check(Check::View { requested: viewable, visible })
}

/// Prepare to "flow" towards objects to "take" (`borg_flow_take`).
///
/// Note that objects under the player are always deleted
pub fn borg_flow_take(st: &mut BorgState, viewable: bool, nearness: i32) -> bool {
    if !take_select(st, viewable, nearness) {
        return false;
    }
    run_item_flow(st, viewable, nearness, Purpose::Collect)
}

/// The object selection of `borg_flow_take`: fills `borg_temp_*`; false when
/// there is nothing to take.
fn take_select(st: &mut BorgState, viewable: bool, nearness: i32) -> bool {
    let leash = borg_flow_misc::borg_get_leash(st, true);

    /* Missile carry limit */
    /* allow shooters to two quiver slots full */
    let qss = i32::from(engine::z_info().quiver_slot_size);
    let fast_shots = st.borg.tr(BI_FAST_SHOTS) != 0;
    let full_quiver = track_r::floor_item_capacity(
        qss, fast_shots,
    );
    if !room_to_collect(st) {
        return false;
    }
    let scary = st.borg.mon.scary;
    let light = if scary { 0 } else { st.borg.tr(BI_LIGHT) };
    let rune_sea = !scary && light != 0 && st.borg.morgoth_position;
    if !track_r::floor_item_check(
        Check::Ready { scary, light, rune_sea },
    ) {
        return false;
    }

    /* Starting over on count */
    st.flow.temp_n = 0;

    /* Check distance away from stairs, used later */
    let (b_stair, b_j) = nearest_up_stair(st);

    /* Scan the object list */
    let mut i: i32 = 1;
    while i < i32::from(st.takes.nxt) {
        let take = st.takes.takes[i as usize];
        i += 1;

        /* Skip dead objects */
        if take.kidx == 0 {
            continue;
        }

        /* Access the location */
        let x = i32::from(take.x);
        let y = i32::from(take.y);

        let has_stair = b_stair != -1;
        let level = if has_stair { st.borg.tr(BI_CLEVEL) } else { 0 };
        if track_r::floor_item_check(
            Check::StraightLeashProbe { has_stair, level },
        ) {
            let (sy, sx) = st.stairs.less.at(b_stair as usize);
            let j = borg_distance(sy, sx, y, x);
            if !track_r::floor_item_check(
                Check::StraightLeash { player: b_j, target: j, leash },
            ) {
                continue;
            }
        }

        if !floor_item_useful(st, take.value, viewable, x, y) {
            continue;
        }
        let matching = take.tval == st.borg.tr(BI_AMMO_TVAL);
        let count = if matching { st.borg.tr(BI_AMISSILES) } else { 0 };
        if !track_r::floor_item_check(
            Check::Ammo { matching, count, capacity: full_quiver },
        ) {
            continue;
        }

        let gold = st.borg.tr(BI_GOLD);
        let scum_amount = if gold >= 500_000 { st.cfg(BORG_MONEY_SCUM_AMOUNT) } else { 0 };
        if track_r::floor_item_check(
            Check::FilterStock { gold, scum_amount },
        ) {
            let money = take.tval == TV_GOLD as i32;
            let kidx = take.kidx as usize;
            let foreign_book = !money && engine::tval_is_book_k(kidx) && !engine::obj_kind_can_browse(kidx);
            let spare_ammo = !money && !foreign_book
                && (take.tval == TV_SHOT as i32 || take.tval == TV_ARROW as i32 || take.tval == TV_BOLT as i32)
                && take.tval != st.borg.tr(BI_AMMO_TVAL);
            if !track_r::floor_item_check(
                Check::Stock { money, foreign_book, spare_ammo },
            ) {
                continue;
            }
        }

        // Clear the flow even when this target does not need a path estimate.
        borg_flow::borg_flow_clear(st);
        let level = if nearness > 5 { st.borg.tr(BI_CLEVEL) } else { 0 };
        if track_r::route_leash(RouteLeash::PickupProbe { nearness, level }) {
            let cost = crate::borg_flow_stairs::borg_flow_cost_stair(st, y, x, b_stair);
            if !track_r::route_leash(RouteLeash::InRange { cost, limit: leash }) {
                continue;
            }
        }

        /* Careful -- Remember it */
        st.flow.temp_push(y, x);
    }

    /* Nothing to take */
    st.flow.temp_n != 0
}

fn run_item_flow(st: &mut BorgState, viewable: bool, nearness: i32, purpose: Purpose) -> bool {
    let plan = track_r::floor_item_flow(purpose, viewable);
    execute_floor_item_flow(st, nearness, plan)
}

/// Prepare to "flow" towards special objects to "take"
/// (`borg_flow_take_scum`).
pub fn borg_flow_take_scum(st: &mut BorgState, viewable: bool, nearness: i32) -> bool {
    if !scum_select(st, viewable) {
        return false;
    }
    run_item_flow(st, viewable, nearness, Purpose::StairScum)
}

/// The object selection of `borg_flow_take_scum`: fills `borg_temp_*`; false when
/// there is nothing to take.
fn scum_select(st: &mut BorgState, viewable: bool) -> bool {
    if !room_to_collect(st) {
        return false;
    }

    /* Nothing yet */
    st.flow.temp_n = 0;

    /* Check for an existing "up stairs" */
    let (b_stair, _) = nearest_up_stair(st);

    /* Scan the object list -- set filter*/
    let mut i: i32 = 1;
    while i < i32::from(st.takes.nxt) {
        let take = st.takes.takes[i as usize];
        i += 1;

        /* Skip dead objects */
        if take.kidx == 0 {
            continue;
        }

        /* Access the location */
        let x = i32::from(take.x);
        let y = i32::from(take.y);

        if !floor_item_useful(st, take.value, viewable, x, y) {
            continue;
        }

        /* don't go too far from the stairs */
        if borg_flow_misc::borg_flow_far_from_stairs(st, x, y, b_stair) {
            continue;
        }

        /* Careful -- Remember it */
        st.flow.temp_push(y, x);
    }

    /* Nothing to take */
    st.flow.temp_n != 0
}

/// Allocate the object list (`borg_init_flow_take`).
pub fn borg_init_flow_take(st: &mut BorgState) {
    borg_free_flow_take(st);

    /*** Object tracking ***/

    /* No objects yet */
    st.takes.cnt = 0;
    st.takes.nxt = 1;

    /* Array of objects */
    st.takes.takes = vec![BorgTake::default(); MAX_TAKES];
}

/// Free the object list (`borg_free_flow_take`).
pub fn borg_free_flow_take(st: &mut BorgState) {
    st.takes.takes = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn init_and_free() {
        let mut st = BorgState::default();
        borg_init_flow_take(&mut st);
        assert_eq!(st.takes.takes.len(), MAX_TAKES);
        assert_eq!((st.takes.cnt, st.takes.nxt), (0, 1));
        borg_free_flow_take(&mut st);
        assert!(st.takes.takes.is_empty());
    }

    #[test]
    fn up_stair_selection_matches_reference() {
        let mut st = BorgState::default();
        st.borg.c.x = 0;
        st.borg.c.y = 0;
        st.stairs.less.init(3);
        st.stairs.less.num = 2;
        // Farther stair first: v11 keeps the nearer one.
        st.stairs.less.x[0] = 10;
        st.stairs.less.y[0] = 0;
        st.stairs.less.x[1] = 2;
        st.stairs.less.y[1] = 0;
        let expected = if cfg!(feature = "vanilla-angband") { (0, 10) } else { (1, 2) };
        assert_eq!(nearest_up_stair(&mut st), expected);

        // Equal distance: the first one wins.
        st.stairs.less.x[0] = 2;
        assert_eq!(nearest_up_stair(&mut st), (0, 2));
    }
}
