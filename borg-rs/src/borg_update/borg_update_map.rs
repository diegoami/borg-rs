//! The Borg's map: forgotten on a new level, updated from the screen grid by grid.
//!
//! Moved from `borg_update.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Add (x, y) to a track list unless it is there already or the list is
/// full (the copied C loop). Returns whether it was added.
pub(super) fn track_add(t: &mut StairTrack, at: loc) -> bool {
    let (x, y) = (at.x, at.y);
    let mut i = 0;
    while i < i32::from(t.num) {
        if t.x[idx(i)] == x && t.y[idx(i)] == y {
            break;
        }
        i += 1;
    }
    if i == i32::from(t.num) && i < i32::from(t.size) {
        t.x[idx(i)] = x;
        t.y[idx(i)] = y;
        t.num += 1;
        true
    } else {
        false
    }
}

/// Forget the map (`borg_forget_map`).
pub(super) fn borg_forget_map(st: &mut BorgState) {
    // Clean up the grids
    for y in 0..AUTO_MAX_Y {
        for x in 0..AUTO_MAX_X {
            let ag = st.cave.grid_mut(loc { x: x, y: y });

            // Wipe it
            *ag = BorgGrid::default();

            // Lay down the outer walls
            ag.feat = FEAT_PERM as u8;
        }
    }

    // Clean up the grids
    for y in 1..AUTO_MAX_Y - 1 {
        for x in 1..AUTO_MAX_X - 1 {
            let town = st.borg.tr(BI_CDEPTH) == 0;
            let ag = st.cave.grid_mut(loc { x: x, y: y });

            // Forget the contents
            ag.feat = FEAT_NONE as u8;

            // Prepare the town
            if town {
                ag.feat = FEAT_FLOOR as u8;
            }
        }
    }

    let f = &mut st.flow;
    let w = st.work.get_mut();
    // Reset "borg_data_cost" (the latest flow map, see `FlowMap`)
    copy_data(&mut w.latest.borrow_mut().cost, &f.data_hard);
    // Reset "borg_data_flow"
    copy_data(&mut f.data_flow, &f.data_hard);
    // Clear "borg_data_know"
    zero_data(&mut w.data_know);
    // Clear "borg_data_icky"
    zero_data(&mut w.data_icky);

    // Forget the view
    borg_forget_view(st);
}

/// Update the "map" based on visual info on the screen
/// (`borg_update_map`).
///
/// The grid under the player is assumed to be what the game says it is.
/// `FEAT_NONE` marks grids never seen (or always seen with an object or
/// monster on them), `BORG_MARK` observed grids, `BORG_OKAY` grids on the
/// current panel. When a grid changes between blocking and not blocking
/// motion it is removed from any flow, and the view/light are redone.
pub(super) fn borg_update_map(st: &mut BorgState) {
    // Analyze the current map panel
    let mut dy = 0;
    while dy < screen_hgt(&st.game) {
        // Scan the row
        let mut dx = 0;
        while dx < screen_wid(&st.game) {
            update_map_grid(st, loc { x: st.core.w_x + dx, y: st.core.w_y + dy });
            dx += 1;
        }
        dy += 1;
    }
}

/// One grid of `borg_update_map` (the body of its loop; a C `continue` is
/// a `return`).
pub(super) fn update_map_grid(st: &mut BorgState, at: loc) {
    let (x, y) = (at.x, at.y);
    // Since the map is now dynamically sized, double check we are in
    // bounds
    if !st.game.in_bounds(loc { x: x, y: y }) {
        return;
    }

    // Cheat the exact information from the screen
    let g = engine::map_info(x, y);

    let ag = st.cave.grid_mut(loc { x: x, y: y });

    // Notice "on-screen"
    ag.info |= BORG_OKAY;

    // Save the old "wall" or "door", before the feature below is
    // overwritten with what the game shows now
    let old_wall = !borg_cave_floor_grid(ag);

    // Notice "knowledge": if this square is not in view and the borg
    // previously cast stone to mud here, ignore the map info so repeated
    // stone to mud aren't cast
    if g.f_idx != FEAT_NONE && (g.in_view || ag.info & BORG_IGNORE_MAP == 0) {
        if g.in_view {
            ag.info &= !BORG_IGNORE_MAP;
        }
        ag.info |= BORG_MARK;
        ag.feat = g.f_idx as u8;
    }

    // default store to HOME
    ag.store = BORG_HOME;

    // Notice the player
    if g.is_player {
        // Memorize player location
        st.borg.c.x = x;
        st.borg.c.y = y;
    }

    // Upstream samples this after applying map knowledge.
    let old_wall = if cfg!(feature = "vanilla-angband") {
        !borg_cave_floor_grid(ag)
    } else {
        old_wall
    };

    // Analyze know information about grid
    if crate::knowledge::feat_is_shop(g.f_idx as i32) {
        // Shop Doors
        let i = engine::square_shopnum(x, y);
        let ag = st.cave.grid_mut(loc { x: x, y: y });
        ag.feat = g.f_idx as u8;
        ag.store = i as u8;

        // Save new information
        st.flow_misc.track_shop_x[idx(i)] = x;
        st.flow_misc.track_shop_y[idx(i)] = y;
    } else if engine::square_isdisarmabletrap(x, y)
        || (!cfg!(feature = "vanilla-angband") && g.glyph)
    {
        // This checks that the trap is visible so it isn't really a cheat
        // of any information the borg couldn't get another way. A glyph
        // (rune of protection) is not a player trap, so it is taken from
        // the trap the player remembers on this grid (better-borg-c
        // milestone9 patch 0098). Minor cheat: in graphics mode he would
        // mis-id the glyph of warding as a trap.
        if engine::square_isdisarmabletrap(x, y) {
            st.cave.grid_mut(loc { x: x, y: y }).trap = true;
        }
        // FORK (0098 guard): a remembered rune may be gone from the cave
        // (broken out of view), leaving no trap to read.
        if engine::square_trap_is_glyph(x, y) {
            st.cave.grid_mut(loc { x: x, y: y }).glyph = true;

            // Track the newly discovered glyph
            track_add(&mut st.glyph.track, loc { x: x, y: y });
        }
    } else if g.f_idx == FEAT_NONE {
        // Darkness
        let ag = st.cave.grid_mut(loc { x: x, y: y });

        // The grid is not lit
        ag.info &= !BORG_GLOW;

        // Known grids must be dark floors
        if u32::from(ag.feat) != FEAT_NONE {
            ag.info |= BORG_DARK;
        }
    }
    else if !cfg!(feature = "vanilla-angband") && g.f_idx == FEAT_FLOOR {
        // Floors (blind: nothing special)

        // Handle "dark" floors
        let glow = engine::square_isglow(x, y);
        let lit = engine::square_islit(x, y);
        let ag = st.cave.grid_mut(loc { x: x, y: y });
        if !glow && !lit {
            // Dark floor grid
            ag.info |= BORG_DARK;
            ag.info &= !BORG_GLOW;
        } else if glow {
            // Perma Glowing Grid
            ag.info |= BORG_GLOW;

            // Assume not dark
            ag.info &= !BORG_DARK;
        } else {
            // torch-lit or line of sight grids
            ag.info |= BORG_LIGHT;

            // Assume not dark
            ag.info &= !BORG_DARK;
        }
    } else if g.f_idx == FEAT_OPEN || g.f_idx == FEAT_BROKEN {
        // Open doors
    } else if g.f_idx == FEAT_GRANITE || g.f_idx == FEAT_PERM {
        // Walls. A humongo cheat: is it a perma grid? Only counts for
        // being a vault if not in town and not on the edge of the map.
        let (width, height) = st.game.cave_size();
        if u32::from(st.cave.grid(loc { x: x, y: y }).feat) == FEAT_PERM
            && st.borg.tr(BI_CDEPTH) != 0
            && x != 0
            && y != 0
            && x != width - 1
            && y != height - 1
        {
            st.borg.status.vault = true;
        }
    } else if g.f_idx == FEAT_LAVA {
        // lava
    } else if g.f_idx == FEAT_MAGMA || g.f_idx == FEAT_QUARTZ || g.f_idx == FEAT_RUBBLE {
        // Seams and rubble. If we are twitching around unable to go
        // anywhere, count regular veins as worth digging out
        if st.borg.times_twitch > 21 {
            // but only quartz if we can dig it
            if !borg_can_dig(&Means::of(st), true, FEAT_QUARTZ_K as u8) && g.f_idx == FEAT_QUARTZ {
                return;
            }

            // Track the newly discovered vein (do not overflow)
            if track_add(&mut st.flow_misc.track_vein, loc { x: x, y: y }) && st.flow_misc.track_vein.num > 99 {
                st.flow_misc.track_vein.num = 99;
            }
        }
    } else if g.f_idx == FEAT_MAGMA_K || g.f_idx == FEAT_QUARTZ_K {
        // Hidden: track the newly discovered vein (do not overflow)
        if track_add(&mut st.flow_misc.track_vein, loc { x: x, y: y }) && st.flow_misc.track_vein.num > 99 {
            st.flow_misc.track_vein.num = 99;
        }
    } else if g.f_idx == FEAT_CLOSED {
        // Doors, only while low level (do not overflow)
        if st.borg.tr(BI_CLEVEL) <= 5
            && track_add(&mut st.flow.track_closed, loc { x: x, y: y })
            && st.flow.track_closed.num > 254
        {
            st.flow.track_closed.num = 254;
        }
    } else if g.f_idx == FEAT_LESS {
        // Up stairs
        track_add(&mut st.stairs.less, loc { x: x, y: y });
    } else if g.f_idx == FEAT_MORE {
        // Down stairs
        track_add(&mut st.stairs.more, loc { x: x, y: y });
    }

    let web = u32::from(st.cave.grid(loc { x: x, y: y }).feat) == FEAT_FLOOR && engine::square_iswebbed(x, y);
    st.cave.grid_mut(loc { x: x, y: y }).web = web;

    // Now do non-feature stuff: monsters/objects
    if (g.first_kind.is_some() || g.m_idx != 0) && st.borg.tr(BI_ISIMAGE) == 0 {
        let mut is_mimic = false;

        // Check for memory overflow
        if st.update.wank_num == AUTO_VIEW_MAX {
            let note = format!(
                "# Wank problem at grid ({},{}) m:{} o:{}, borg at ({},{})",
                y,
                x,
                g.m_idx,
                g.first_kind.map_or(0, |k| k.0),
                st.borg.c.y,
                st.borg.c.x
            );
            borg_note(&st.log, &note);
            crate::borg_think::borg_oops(st, "too many objects...");
        }

        // Access next wank, advance
        let n = st.update.wank_num;
        st.update.wank_num += 1;

        let mut wank = BorgWank {
            x: x as u8,
            y: y as u8,
            ..BorgWank::default()
        };
        // Monster symbol takes priority
        if g.m_idx != 0 {
            let m = engine::cave_monster(crate::borg_types::MonIdx(g.m_idx as i32));
            wank.t_a = m.attr;
            let ridx = m
                .ridx
                .expect("visible monster without a race (C NULL dereference)");
            wank.t_c = crate::knowledge::race(ridx).d_char;

            // HACK Check if the monster is a mimic. The borg shouldn't
            // auto-know what is and isn't a mimic
            if m.mimics && m.m_timed[MON_TMD_SLEEP as usize] != 0 {
                is_mimic = true;
            }
        } else if let Some((_, d_attr, d_char)) = g.first_kind {
            wank.t_a = d_attr;
            wank.t_c = d_char;
        }
        wank.is_take = g.first_kind.is_some() || is_mimic;
        wank.is_kill = g.m_idx != 0 && !is_mimic;
        st.update.wanks[idx(n)] = wank;
    }

    // Save the new "wall" or "door"
    let ag = *st.cave.grid(loc { x: x, y: y });
    let new_wall = !borg_cave_floor_grid(&ag);

    // Notice wall changes
    if old_wall != new_wall {
        // Remove this grid from any flow
        if new_wall {
            st.flow.data_flow[idx(y)][idx(x)] = 255;
        }
        st.work.get_mut().data_know[idx(y)][idx(x)] = 0;
        st.work.get_mut().data_icky[idx(y)][idx(x)] = 0;

        // Recalculate the view (if needed)
        if ag.info & BORG_VIEW != 0 {
            st.update.do_update_view = true;
        }

        // Recalculate the lite (if needed)
        if ag.info & BORG_LIGHT != 0 {
            st.update.do_update_lite = true;
        }

        // if the walls have changed we should detect again
        st.borg.time.wizard_light = 0;
        st.borg.time.detect_walls = 0;
    }
}
