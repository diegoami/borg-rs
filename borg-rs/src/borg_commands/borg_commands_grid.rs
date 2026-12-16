//! The ^Z commands that show the map's grids: features, targets, monsters, objects, flows, fear, line of sight.
//!
//! Moved from `borg_commands.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Display an entry of the features menu (`get_feature_display`).
pub(super) fn get_feature_display(r: engine::MenuRow) {
    let attr = label_attr(r.cursor);

    // Clear the line
    engine::term_erase((r.col - 1).max(0), r.row, r.width);

    let feat_max = FEAT_MAX as i32;
    if r.oid < feat_max {
        engine::c_put_str(attr, engine::feat_name(r.oid), r.row, r.col);
    } else {
        let i = r.oid - feat_max - 2;
        if i >= 0 {
            if let Some(label) = GRID_INFO_LABELS.get(i as usize) {
                engine::c_put_str(attr, label.as_bytes(), r.row, r.col);
            }
        } else {
            if r.oid == feat_max {
                engine::c_put_str(attr, b"Traps", r.row, r.col);
            }
            if r.oid == feat_max + 1 {
                engine::c_put_str(attr, b"Glyphs", r.row, r.col);
            }
        }
    }
}

/// Is the grid one of those the features map shows for menu row
/// `cursor`?
pub(super) fn grid_feature_shown(cursor: i32, ag: &BorgGrid) -> bool {
    let feat_max = FEAT_MAX as i32;
    if cursor < feat_max {
        return i32::from(ag.feat) == cursor;
    }
    let i = cursor - feat_max - 2;
    if i >= 0 {
        match GRID_INFO_BITS.get(i as usize) {
            Some(&bit) => ag.info & bit != 0,
            None => true,
        }
    } else {
        // trap
        if cursor == feat_max && !ag.trap {
            return false;
        }
        // glyph
        if cursor == feat_max + 1 && !ag.glyph {
            return false;
        }
        true
    }
}

/// Show the map grids with a feature or info flag
/// (`borg_cmd_grid_feature`).
pub(super) fn borg_cmd_grid_feature(st: &mut BorgState) {
    let mut m = engine::Menu::new_scroll();
    m.setpriv(FEAT_MAX as i32 + 9 + 2);
    m.layout(MENU_AREA);

    // Set up the screen
    engine::screen_save(st);
    engine::window_make(19, 4, 58, 15);

    let result = m.select(st, 0, true, &mut get_feature_display);

    engine::screen_load(st);

    if result == EVT_ESCAPE {
        return;
    }

    // Scan map
    for y in 1..=AUTO_MAX_Y - 1 {
        for x in 1..=AUTO_MAX_X - 1 {
            let mut a = COLOUR_RED;

            // Show only those grids
            if !grid_feature_shown(m.cursor(), st.cave.grid(loc { x: x, y: y })) {
                continue;
            }

            // Color
            if borg_cave_floor_bold(&st.cave, &st.game, loc { y: y, x: x }) {
                a = COLOUR_YELLOW;
            }

            // Display
            engine::print_rel(b'*', a, y, x);
        }
    }

    // Get keypress
    msg(st, "Press any key.");
    message_flush(st);

    // Redraw map
    engine::prt_map();
}

/// Display the feature of a targeted grid
/// (`borg_cmd_grid_target_feature`).
pub(super) fn borg_cmd_grid_target_feature(st: &mut BorgState) {
    if !borg_cmd_target(st) {
        return;
    }

    let l = engine::target_get();
    let (y, x) = (l.y, l.x);

    let mask = u16::from(st.cave.grid(loc { x: x, y: y }).feat);

    // The game's feature under the Borg, not at the target (C bug 41)
    let feat = engine::square_feat(st.borg.c.x, st.borg.c.y);

    let text = format!("Borg's Feat for grid ({y}, {x}) is {mask}, game Feat is {feat}");
    borg_note(&st.log, &text);
    engine::prt_map();
}

/// Display the info flags of a targeted grid (`borg_cmd_grid_target_info`).
pub(super) fn borg_cmd_grid_target_info(st: &mut BorgState) {
    if !borg_cmd_target(st) {
        return;
    }

    let l = engine::target_get();
    let (y, x) = (l.y, l.x);

    // MARK GLOW DARK OKAY LITE VIEW TEMP XTRA, read before each test
    const NAMES: [&str; 8] = ["MARK", "GLOW", "DARK", "OKAY", "LITE", "VIEW", "TEMP", "XTRA"];
    for (name, bit) in NAMES.iter().zip(GRID_INFO_BITS) {
        if st.cave.grid(loc { x: x, y: y }).info & bit != 0 {
            msg(st, format!("Borg Info for grid ({y}, {x}) is {name}"));
        }
    }

    for i in 0..SQUARE_MAX as i32 {
        if crate::knowledge::flag_has(&engine::square_info(l.x, l.y), i) {
            // C passes the text as the format of `msg` (it has no '%')
            msg(st, format!("Sys Info for grid ({y}, {x}) is {i}"));
        }
    }
    engine::prt_map();
}

/// Display the Borg's danger of a targeted grid
/// (`borg_cmd_grid_target_danger`).
pub(super) fn borg_cmd_grid_target_danger(st: &mut BorgState) {
    if !borg_cmd_target(st) {
        return;
    }

    let l = engine::target_get();

    // Turns
    let n = engine::get_quantity(st, c"Time on square? ", 1000);

    // Danger of grid
    let p = borg_danger(st, l, n, true, false);
    msg(st, format!("Danger({},{},{}) is {}", l.x, l.y, n, p));
    engine::prt_map();
}

/// List the previous steps (`borg_cmd_steps`).
pub(super) fn borg_cmd_steps(st: &mut BorgState) {
    let a = COLOUR_RED;

    // Check for an existing step: entries num .. 1 (C bug 41: one past
    // the newest, entry 0 never)
    let mut i = 0;
    while i < i32::from(st.flow.track_step.num) {
        let k = (i32::from(st.flow.track_step.num) - i) as usize;

        // Display
        engine::print_rel(b'*', a, st.flow.track_step.y[k], st.flow.track_step.x[k]);
        let text = format!("(-{}) Steps noted {},{}", i, st.flow.track_step.y[k], st.flow.track_step.x[k]);
        msg(st, text);
        message_flush(st);
        let k = (i32::from(st.flow.track_step.num) - i) as usize;
        engine::print_rel(b'*', COLOUR_ORANGE, st.flow.track_step.y[k], st.flow.track_step.x[k]);
        i += 1;
    }

    // Redraw map
    engine::prt_map();
}

/// Highlight where the Borg thinks there are monsters
/// (`borg_cmd_grid_monsters`).
pub(super) fn borg_cmd_grid_monsters(st: &mut BorgState) {
    let mut n = 0;

    // Scan the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = &st.kills.kills[i as usize];

        // Still alive
        if kill.r_idx != crate::borg_types::RaceIdx(0) {
            // Display
            engine::print_rel(b'*', COLOUR_RED, kill.pos.y, kill.pos.x);

            // Count
            n += 1;
        }
    }

    // Get keypress
    msg(st, format!("There are {n} known monsters."));
    message_flush(st);

    // Redraw map
    engine::prt_map();
}

/// Highlight where the Borg thinks there are objects
/// (`borg_cmd_grid_objects`).
pub(super) fn borg_cmd_grid_objects(st: &mut BorgState) {
    let mut n = 0;

    // Scan the objects
    for i in 1..i32::from(st.takes.nxt) {
        let take = &st.takes.takes[i as usize];

        // Still alive
        if take.kidx != crate::borg_types::KindIdx(0) {
            // Display
            engine::print_rel(b'*', COLOUR_RED, i32::from(take.y), i32::from(take.x));

            // Count
            n += 1;
        }
    }

    // Get keypress
    msg(st, format!("There are {n} known objects."));
    message_flush(st);

    // Redraw map
    engine::prt_map();
}

/// Show the Borg's path to the current target (`borg_cmd_targeting`).
pub(super) fn borg_cmd_targeting(st: &mut BorgState) {
    let sv_delay = st.game.delay_factor;
    engine::set_player_delay_factor(200);

    // Determine "path"
    let mut n_x = st.borg.c.x;
    let mut n_y = st.borg.c.y;
    let l = engine::target_get();
    let (x, y) = (l.x, l.y);

    // Borg's pathway
    loop {
        // Display
        engine::print_rel(b'*', COLOUR_RED, n_y, n_x);

        if n_x == x && n_y == y {
            break;
        }

        // Calculate the new location
        borg_inc_motion(&mut n_y, &mut n_x, st.borg.c, loc { y: y, x: x });
    }

    msg(st, "Borg's Targeting Path");
    message_flush(st);

    let (x, y) = (l.x, l.y);

    // Get a "Borg command", or abort (C bug 41: the delay is not restored)
    let (ok, ch) = engine::get_com(st, c"Borg command: Show Arc (Y/y): ");
    if !ok {
        return;
    }

    msg(st, "Actual Targeting Path");
    message_flush(st);

    if ch != b'Y' && ch != b'y' {
        // Real LOS - beam
        engine::project_from_player(st, engine::Projection::Beam, x, y);
    } else {
        // Real LOS - arc
        engine::project_from_player(st, engine::Projection::Arc, x, y);
    }

    engine::set_player_delay_factor(sv_delay);

    // Redraw map
    engine::prt_map();
}

/// Show the probable flow path (`borg_cmd_flow`).
pub(super) fn borg_cmd_flow(st: &mut BorgState) {
    let mut false_y = st.borg.c.y;
    let mut false_x = st.borg.c.x;

    // Continue
    for _ in 0..250 {
        let mut b_n = 0;
        let mut b_i: i32 = -1;

        // Flow cost of the current grid: the Borg's own, not the simulated
        // one (C bug 41)
        let mut b_c = i32::from(st.flow.data_flow[st.borg.c.y as usize][st.borg.c.x as usize]) * 10;

        // Prevent loops
        b_c -= 5;

        // Look around
        for i in 0..8 {
            // Grid in that direction
            let x = false_x + i32::from(crate::knowledge::ddx_ddd(i));
            let y = false_y + i32::from(crate::knowledge::ddy_ddd(i));

            // Flow cost at that grid (panics off the map, where C reads
            // outside the array)
            let c = i32::from(st.flow.data_flow[y as usize][x as usize]) * 10;

            // Never backtrack
            if c > b_c {
                continue;
            }

            // Notice new best value
            if c < b_c {
                b_n = 0;
            }

            // Apply the randomizer to equivalent values
            b_n += 1;
            if b_n >= 2 && engine::randint0(b_n as u32) != 0 {
                continue;
            }

            // Track it
            b_i = i as i32;
            b_c = c;
        }

        // Try it
        if b_i >= 0 {
            // Access the location
            let x = false_x + i32::from(crate::knowledge::ddx_ddd(b_i as usize));
            let y = false_y + i32::from(crate::knowledge::ddy_ddd(b_i as usize));

            // Display
            engine::print_rel(b'*', COLOUR_RED, y, x);

            // Simulate motion
            false_y = y;
            false_x = x;
        }
    }
    engine::print_rel(b'*', COLOUR_YELLOW, i32::from(st.work.get().queue_first.0), i32::from(st.work.get().queue_first.1));
    msg(st, "Probable Flow Path");
    message_flush(st);

    // Redraw map
    engine::prt_map();
}

/// Show a heat map of the Borg's fear levels (`borg_cmd_fear`).
pub(super) fn borg_cmd_fear(st: &mut BorgState) {
    // Scan map
    for y in 1..=AUTO_MAX_Y - 1 {
        for x in 1..=AUTO_MAX_X - 1 {
            // Obtain danger
            let p = i32::from(st.danger.fear_region[(y / 11) as usize][(x / 11) as usize]);

            if let Some(a) = avoidance_colour(p, i32::from(st.borg.avoidance)) {
                // Display
                engine::print_rel(b'*', a, y, x);
            }
        }
    }

    // Get keypress
    msg(st, format!("{} Regional Fear.", panel_text(&st.borg, &st.game)));
    message_flush(st);

    // Redraw map
    engine::prt_map();

    // Scan map
    for y in 1..=AUTO_MAX_Y {
        for x in 1..=AUTO_MAX_X {
            let mut a = COLOUR_BLUE;
            let avoidance = i32::from(st.borg.avoidance);

            // Obtain danger
            let p = i32::from(st.danger.fear_monsters[y as usize][x as usize]);

            // Skip non-fears
            if p <= 0 {
                continue;
            }

            // Color Defines
            if p == 1 {
                a = COLOUR_L_BLUE;
            }
            if p < avoidance / 20 && p > 1 {
                a = COLOUR_BLUE;
            }
            if p < avoidance / 10 && p > avoidance / 20 {
                a = COLOUR_GREEN;
            }
            if p < avoidance / 4 && p > avoidance / 10 {
                a = COLOUR_YELLOW;
            }
            if p < avoidance / 2 && p > avoidance / 4 {
                a = COLOUR_ORANGE;
            }
            if p > avoidance / 2 {
                a = COLOUR_RED;
            }

            // Display
            engine::print_rel(b'*', a, y, x);
        }
    }

    // Get keypress
    msg(st, format!("{} Monster Fear.", panel_text(&st.borg, &st.game)));
    message_flush(st);

    // Redraw map
    engine::prt_map();
}

/// Display the time flags the Borg keeps (`borg_cmd_time`).
pub(super) fn borg_cmd_time(st: &mut BorgState) {
    msg(st, format!("time: ({}) ", st.borg.time.now));
    // borg_timer(t) = now - t
    msg(st, format!("; from town ({})", st.borg.time.now.wrapping_sub(st.borg.time.town)));
    msg(st, format!("; bounciness ({})", st.borg.antibounce_count));
    msg(st, format!("; when inviso ({})", st.borg.need_see_invis));
}

/// `SCREEN_HGT`, read from the term at each use.
pub(super) fn screen_hgt(game: &crate::game_view::GameView) -> i32 {
    let t = game.term();
    (t.hgt - t.row_top_map - t.row_bottom_map) / t.tile_height
}

/// `SCREEN_WID`, read from the term at each use.
pub(super) fn screen_wid(game: &crate::game_view::GameView) -> i32 {
    let t = game.term();
    (t.wid - t.col_map - 1) / t.tile_width
}

/// Display the Borg's line of sight (`borg_cmd_grid_line_of_sight`).
pub(super) fn borg_cmd_grid_line_of_sight(st: &mut BorgState) {
    // Scan map
    let mut y = st.core.w_y;
    while y < st.core.w_y + screen_hgt(&st.game) {
        let mut x = st.core.w_x;
        while x < st.core.w_x + screen_wid(&st.game) {
            if borg_los(&st.cave, &st.game, st.borg.c, loc { y: y, x: x }) {
                engine::print_rel(b'*', COLOUR_RED, y, x);
            }
            x += 1;
        }
        y += 1;
    }

    // Get keypress
    msg(st, "Borg has Projectable to these places.");
    message_flush(st);

    // Scan map
    let mut y = st.core.w_y;
    while y < st.core.w_y + screen_hgt(&st.game) {
        let mut x = st.core.w_x;
        while x < st.core.w_x + screen_wid(&st.game) {
            if st.game.in_bounds(loc { x: x, y: y }) && borg_projectable_dark(&st.cave, st.borg.c, loc { y: y, x: x }) {
                engine::print_rel(b'*', COLOUR_YELLOW, y, x);
            }
            x += 1;
        }
        y += 1;
    }
    msg(st, "Borg has Projectable Dark to these places.");
    message_flush(st);

    // Scan map
    let mut y = st.core.w_y;
    while y < st.core.w_y + screen_hgt(&st.game) {
        let mut x = st.core.w_x;
        while x < st.core.w_x + screen_wid(&st.game) {
            if borg_los(&st.cave, &st.game, st.borg.c, loc { y: y, x: x }) {
                engine::print_rel(b'*', COLOUR_GREEN, y, x);
            }
            x += 1;
        }
        y += 1;
    }
    msg(st, "Borg has LOS to these places.");
    message_flush(st);

    // Redraw map
    engine::prt_map();
}
