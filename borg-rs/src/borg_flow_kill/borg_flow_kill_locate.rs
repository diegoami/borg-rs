//! Which monster the Borg sees: its race guessed from the screen and the messages, its position located.
//!
//! Moved from `borg_flow_kill.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Attempt to guess what type of monster is at the given location
/// (`borg_guess_race`). This is a cheat: it reads the game's monster.
pub(super) fn borg_guess_race(at: loc) -> crate::borg_types::RaceIdx {
    let (y, x) = (at.y, at.x);
    match engine::square_monster(x, y) {
        // Actual monsters
        Some(m) => m.ridx.expect("a live monster has a race"),
        None => crate::borg_types::RaceIdx::default(),
    }
}

/// Attempt to notice a changing "kill" (`observe_kill_diff`)
pub fn observe_kill_diff(st: &mut BorgState, at: loc, rng: &mut dyn crate::rng::Draw) -> bool {
    let (y, x) = (at.y, at.x);
    // Guess the race
    let r_idx = borg_guess_race(loc { y: y, x: x });

    // Oops
    if r_idx == crate::borg_types::RaceIdx(0) {
        return false;
    }

    // no new monsters if hallucinations
    if st.borg.tr(BI_ISIMAGE) != 0 {
        return false;
    }

    // Create a new monster (never -1 here: the game has a monster there)
    let i = borg_new_kill(st, r_idx, loc { y: y, x: x }, rng);

    // Get the object (C indexes with -1 unchecked)
    let now = st.borg.time.now;
    let morgoth = st.borg.id.morgoth;
    let kill = &mut st.kills.kills[usize::try_from(i).expect("C indexes borg_kills[-1]")];

    // Timestamp
    kill.when = now;

    // Mark the Morgoth time stamp if needed
    if u32::from(kill.r_idx.0) == morgoth {
        st.borg.time.morgoth = now;
    }

    // Done
    true
}

/// Attempt to "track" a "kill" at the given location
/// (`observe_kill_move`). Assume that the monster moved at most 'd'
/// grids. If "flag" is true, allow monster "conversion".
pub fn observe_kill_move(
    st: &mut BorgState,
    at: loc,
    mut d: i32,
    a: u8,
    c: i32,
    flag: bool,
) -> bool {
    let (y, x) = (at.y, at.x);
    let mut flicker = false;

    // Look at the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let iu = i as usize;
        let kill = st.kills.kills[iu];

        // Skip dead monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Skip assigned monsters
        if kill.seen {
            continue;
        }

        // Old location
        let ox = kill.pos.x;
        let oy = kill.pos.y;

        // Calculate distance
        let z = borg_distance(loc { y: oy, x: ox }, loc { y: y, x: x });

        // Access the monster race
        let r = crate::knowledge::race(kill.r_idx);

        // Double the distance for uniques so the borg does not create 2 of
        // the same unique monster on the level (C bug 24: it stays doubled
        // for the rest of the scan)
        if rf_has(kill.r_idx, RF_UNIQUE) {
            d *= 2;
        }

        // Verify distance
        if z > d {
            continue;
        }

        // Verify that we are looking at the right one
        if kill.m_idx != monster_at(loc { x, y }).midx {
            continue;
        }

        // Verify "reasonable" motion, if allowed
        if !flag && z > i32::from(kill.moves) / 10 + 1 {
            continue;
        }

        // Verify matching char so long as not hallucinating
        if st.borg.tr(BI_ISIMAGE) == 0 && c != r.d_char {
            continue;
        }

        // Verify matching attr so long as not hallucinating
        if (a != r.d_attr || st.borg.tr(BI_ISIMAGE) != 0)
            // Require matching attr (for normal monsters)
            && !rf_has(kill.r_idx, RF_ATTR_MULTI)
            && !rf_has(kill.r_idx, RF_ATTR_CLEAR)
        {
            // Require flag
            if !flag {
                continue;
            }

            // Never flicker known monsters
            if kill.known {
                continue;
            }

            // Find a multi-hued monster
            let r_idx = borg_guess_race(loc { y: y, x: x });

            // Handle failure
            if r_idx == crate::borg_types::RaceIdx(0) {
                continue;
            }

            // Note
            note(
                &st.log,
                &[
                    b"# Flickering monster '",
                    crate::knowledge::race_name(r_idx),
                    format!("' at ({},{})", y, x).as_bytes(),
                ],
            );

            // Note
            note(
                &st.log,
                &[
                    b"# Converting a monster '",
                    race_name(kill.r_idx),
                    format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
                ],
            );

            // Change the race
            st.kills.kills[iu].r_idx = r_idx;

            // Monster flickers
            flicker = true;

            // Recalculate danger
            st.work.get_mut().wipe = true;

            // Clear monster flow goals
            st.borg.goal.forget();
        }

        // Actual movement
        if z != 0 {
            // Update the grids
            st.cave.grid_mut(kill.pos).kill = 0;

            let k = &mut st.kills.kills[iu];

            // Save the old Location
            k.ox = k.pos.x as u8;
            k.oy = k.pos.y as u8;

            // Save the Location
            k.pos.x = x;
            k.pos.y = y;
            let r_now = k.r_idx;

            // Update the grids
            st.cave.grid_mut(loc { x: x, y: y }).kill = i as u8;

            // Note
            note(
                &st.log,
                &[
                    b"# Tracking a monster '",
                    race_name(r_now),
                    format!("' at ({},{}) from ({},{})", y, x, oy, ox).as_bytes(),
                ],
            );

            // Recalculate danger
            st.work.get_mut().wipe = true;

            // Clear goals
            clear_goal_after_move(st, loc { x, y });
        }

        // Note when last seen
        st.kills.kills[iu].when = st.borg.time.now;

        // Mark the Morgoth time stamp if needed
        if u32::from(st.kills.kills[iu].r_idx.0) == st.borg.id.morgoth {
            st.borg.time.morgoth = st.borg.time.now;
        }

        // Monster flickered
        if flicker {
            // Update the monster
            borg_update_kill_new(st, iu);
        }

        // Update the monster
        borg_update_kill_old(st, iu);

        // Mark as seen
        st.kills.kills[iu].seen = true;

        // Done
        return true;
    }

    // Oops
    false
}

/// Binary search for the last entry `<= who` (C's search loop): returns
/// `m` (0 for an empty table, as in C).
pub(super) fn search_last_le(text: &[Vec<u8>], who: &[u8]) -> usize {
    let mut m: i32 = 0;
    let mut n: i32 = text.len() as i32;
    while m < n - 1 {
        // Pick a "middle" entry
        let i = (m + n) / 2;

        // Search to the right (or here); strcmp is a byte comparison
        if text[i as usize].as_slice() <= who {
            m = i;
        }
        // Search to the left
        else {
            n = i;
        }
    }
    m as usize
}

/// Attempt to convert a monster name into a race index
/// (`borg_guess_race_name`).
///
/// First we check for all possible "unique" monsters, including ones we
/// have killed, and even if the monster name is "prefixed" (as in "The
/// Tarrasque" and "The Lernean Hydra"). Otherwise, if the monster is NOT
/// named "The xxx", we assume it must be a "player ghost". Then we search
/// the "normal" names (the search finds the last matching entry, and we
/// scan backwards over the matches). Finally, we assume a "player ghost".
pub(super) fn borg_guess_race_name(borg: &crate::borg::Borg, kills: &crate::borg_flow_kill::KillState, log: &crate::borg_io::NoteLog, who: &[u8]) -> u32 {
    let ghost = u32::from(crate::knowledge::z_info().r_max) - 1;
    let cdepth = borg.tr(BI_CDEPTH);
    let score = |i: u32| 1000 - (crate::knowledge::race(crate::borg_types::RaceIdx(i as u16)).level - cdepth).abs();
    let lookup_group = |subject: &[u8]| {
        if cfg!(feature = "vanilla-angband") {
            return None;
        }
        let digits = subject.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let name = &subject[digits..];
        let name = name.strip_prefix(b" ").unwrap_or(name);
        let mut best = None;
        for idx in 1..ghost {
            let race_id = crate::borg_types::RaceIdx(idx as u16);
            let race = crate::knowledge::race(race_id);
            if race.name.is_none() || crate::knowledge::race_flag_has(race_id, RF_UNIQUE) {
                continue;
            }
            let plural = race.plural.as_deref()
                .map(|name| &name[..name.len().min(79)])
                .or(race.generated_plural.as_deref());
            if plural == Some(name) && best.is_none_or(|prior| score(idx) > score(prior)) {
                best = Some(idx);
            }
        }
        best
    };
    let (r_idx, notes) = guess_race_name(kills, who, ghost, &score, lookup_group);
    for n in notes {
        borg_note_bytes(&log, &n);
    }
    r_idx
}

/// The search of `borg_guess_race_name`, without side effects: returns the
/// race and the notes to show. `ghost` is the player ghost race
/// (`r_max - 1`); `score(i)` is `1000 - ABS(r_info[i].level - depth)`.
pub(super) fn guess_race_name(
    kills: &KillState,
    who_in: &[u8],
    ghost: u32,
    score: &dyn Fn(u32) -> i32,
    lookup_group: impl FnOnce(&[u8]) -> Option<u32>,
) -> (u32, Vec<Vec<u8>>) {
    let mut notes = Vec::new();
    let mut who: &[u8] = who_in;
    let len = who.len();
    let partial: Vec<u8>;

    // Binary search over the uniques (C reads entry 0 of an empty table)
    let m = search_last_le(&kills.unique_text, who);

    // Check for equality
    if kills.unique_text.get(m).is_some_and(|name| who == name.as_slice()) {
        // Use this monster
        return (kills.unique_what[m], notes);
    }

    // Handle "offscreen"
    if suffix(who, b" (offscreen)") {
        // Remove the suffix (my_strcpy into char[160], then cut)
        let mut p = who[..len.min(159)].to_vec();
        p.truncate(len - 12);
        partial = p;
        who = &partial;

        // Message
        notes.push([b"# Handling offscreen monster (", who, b")"].concat());
    }

    if who.first().is_some_and(u8::is_ascii_digit) {
        if let Some(race) = lookup_group(who) {
            return (race, notes);
        }
    }

    // Assume player ghost
    if !prefix(who, b"The ") && !prefix(who, b"the ") {
        // Message
        notes.push([b"# Assuming player ghost (", who, b") (a)"].concat());

        // Oops
        return (ghost, notes);
    }

    // Skip the prefix
    let who = &who[4..];

    // Binary search over the normal names
    let m = search_last_le(&kills.normal_text, who);

    let mut b_i: i32 = 0;
    let mut b_s: i32 = 0;

    // Scan possibilities
    for k in (0..=m).rev() {
        // Stop when done
        if who != kills.normal_text[k].as_slice() {
            break;
        }

        // Extract the monster
        let i = kills.normal_what[k] as i32;

        // Basic score, penalize "depth miss"
        let s = score(i as u32);

        // Track best
        if b_i != 0 && s < b_s {
            continue;
        }

        // Track it
        b_i = i;
        b_s = s;
    }

    // Success
    if b_i != 0 {
        return (b_i as u32, notes);
    }

    // No match found
    notes.push([b"# Assuming player ghost (", who, b")(b)"].concat());

    // Oops
    (ghost, notes)
}

pub(super) fn is_invisible_group(who: &[u8]) -> bool {
    who.first().is_some_and(u8::is_ascii_digit)
        && who.windows(b" monsters".len()).any(|part| part == b" monsters")
}

/// Attempt to locate a monster which could explain a message involving
/// the given monster name, near the given location, up to the given
/// distance from the given location (`borg_locate_kill`).
///
/// First, we attempt to convert "similar" objects into the desired
/// monster, then we attempt to convert "similar" monsters into the desired
/// monster, then we attempt to match an existing monster, and finally, we
/// give up.
pub fn borg_locate_kill(st: &mut BorgState, who: &[u8], mut c: loc, r: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    // Handle invisible monsters
    // Stock matches any "It" prefix (0007, #502).
    if strnieq(who, b"Something", 9) || strnieq(who, b"It", if cfg!(feature = "vanilla-angband") { 2 } else { 3 })
        || (!cfg!(feature = "vanilla-angband") && is_invisible_group(who))
    {
        // Note
        note(&st.log, &[b"# Invisible monster nearby."]);
        // if I can, cast detect inviso--time stamp it
        if borg_timer(&st.borg, st.borg.need_see_invis) > 50 {
            st.borg.need_see_invis = st.borg.time.now;
        }

        // Ignore
        return 0;
    }

    // Handle offsreen monsters
    if suffix(who, b" (offscreen)") {
        // Note
        note(&st.log, &[b"# Offscreen monster nearby"]);

        // Shift the panel
        st.borg.need_shift_panel = true;

        // Ignore
        return 0;
    }

    // Guess the monster race
    let r_idx = borg_guess_race_name(&st.borg, &st.kills, &st.log, who);

    // Access the monster race
    let rr = crate::knowledge::race(crate::borg_types::RaceIdx(r_idx as u16));

    // Note
    if st.cfg(BORG_VERBOSE) != 0 {
        note(
            &st.log,
            &[
                b"# There is a monster '",
                race_name(crate::borg_types::RaceIdx(r_idx as u16)),
                format!("' within {} grids of {},{}", r, c.y, c.x).as_bytes(),
            ],
        );
    }

    // Count racial appearances
    if st.kills.race_count[r_idx as usize] < SHRT_MAX {
        st.kills.race_count[r_idx as usize] += 1;
    }

    // Handle trappers and lurkers and mimics
    if rf_has(crate::borg_types::RaceIdx(r_idx as u16), RF_CHAR_CLEAR) {
        // Note
        note(&st.log, &[b"# Bizarre monster nearby"]);
    }

    let attr_free = rf_has(crate::borg_types::RaceIdx(r_idx as u16), RF_ATTR_MULTI) || rf_has(crate::borg_types::RaceIdx(r_idx as u16), RF_ATTR_CLEAR);

    // *** Find a similar object ***

    // Nothing yet
    let mut b_i: i32 = -1;
    let mut b_d: i32 = 999;

    // Scan the objects
    for i in 1..i32::from(st.takes.nxt) {
        let take = st.takes.takes[i as usize];

        // Skip "dead" objects
        if take.kidx == crate::borg_types::KindIdx(0) {
            continue;
        }

        // Access kind
        let k_ptr = crate::knowledge::kind(take.kidx);

        // Verify char
        if k_ptr.d_char != rr.d_char {
            continue;
        }

        // Verify attr (unless clear or multi-hued), unless flavored
        if !attr_free && !k_ptr.has_flavor && k_ptr.d_attr != rr.d_attr {
            continue;
        }

        // Calculate distance
        let d = crate::knowledge::distance(loc { x: i32::from(take.x), y: i32::from(take.y) }, c);

        // Skip "wrong" objects
        if d > r {
            continue;
        }

        // Track closest one
        if d > b_d {
            continue;
        }

        // Track it
        b_i = i;
        b_d = d;
    }

    // Found one
    if b_i >= 0 {
        let take = st.takes.takes[b_i as usize];

        // Note
        note(
            &st.log,
            &[
                b"# Converting an object '",
                crate::knowledge::kind_name(take.kidx),
                format!("' at ({},{})", take.y, take.x).as_bytes(),
            ],
        );

        // Save location
        c.x = i32::from(take.x);
        c.y = i32::from(take.y);

        // Delete the object
        crate::borg_flow_take::borg_delete_take(st, b_i);

        // Make a new monster
        let b_i = borg_new_kill(st, crate::borg_types::RaceIdx(r_idx as u16), c, rng);
        if b_i < 0 {
            return b_i;
        }

        // Get the monster
        let now = st.borg.time.now;
        let kill = &mut st.kills.kills[b_i as usize];

        // Timestamp
        kill.when = now;

        // Mark the Morgoth time stamp if needed
        if u32::from(kill.r_idx.0) == st.borg.id.morgoth {
            st.borg.time.morgoth = now;
        }

        // Known identity
        if r == 0 {
            st.kills.kills[b_i as usize].known = true;
        }

        // Return the index
        return b_i;
    }

    // *** Find a similar monster ***

    // Nothing yet
    let mut b_i: i32 = -1;
    let mut b_d: i32 = 999;

    // Scan the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip "dead" monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Skip "matching" monsters
        if u32::from(kill.r_idx.0) == r_idx {
            continue;
        }

        // check the position is the same
        let m = engine::cave_monster(kill.m_idx);
        if m.grid.x != kill.pos.x || m.grid.y != kill.pos.y {
            continue;
        }

        let kr = crate::knowledge::race(kill.r_idx);

        // Verify char
        if kr.d_char != rr.d_char {
            continue;
        }

        // Verify attr (unless clear or multi-hued)
        if !attr_free && kr.d_attr != rr.d_attr {
            continue;
        }

        // Distance away
        let d = crate::knowledge::distance(kill.pos, c);

        // Check distance
        if d > r {
            continue;
        }

        // Track closest one
        if d > b_d {
            continue;
        }

        // Track it
        b_i = i;
        b_d = d;
    }

    // Found one
    if b_i >= 0 {
        let bu = b_i as usize;
        let kill = st.kills.kills[bu];

        // Note
        note(
            &st.log,
            &[
                b"# Converting a monster '",
                race_name(kill.r_idx),
                format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
            ],
        );

        // Change the race
        st.kills.kills[bu].r_idx = crate::borg_types::RaceIdx(r_idx as u16);

        // Update the monster
        borg_update_kill_new(st, bu);

        // Update the monster
        borg_update_kill_old(st, bu);

        // Known identity
        if r == 0 {
            st.kills.kills[bu].known = true;
        }

        // Recalculate danger
        st.work.get_mut().wipe = true;

        // Clear goals
        st.borg.goal.forget();

        // Index
        return b_i;
    }

    // *** Find an existing monster ***

    // Nothing yet
    let mut b_i: i32 = -1;
    let mut b_d: i32 = 999;

    // Scan the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip "dead" monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Skip "different" monsters
        if u32::from(kill.r_idx.0) != r_idx {
            continue;
        }

        // Distance away
        let d = crate::knowledge::distance(kill.pos, c);

        // Check distance
        if d > r + 3 {
            continue;
        }

        // Hopefully this will add fear to our grid
        if !borg_projectable(st, kill.pos, c) {
            continue;
        }

        // Track closest one
        if d > b_d {
            continue;
        }

        // Track it
        b_i = i;
        b_d = d;
    }

    // *** Find an existing monster Last Chance ***
    // There can be some problems with monsters that use melee attack.
    // The range (r) will be 1, but the known monster may be a few paces
    // further and moved closely and attacked in the same round, so we
    // extend the range of the search.
    if b_i == -1 {
        // Nothing yet
        b_i = -1;
        b_d = 999;

        // Scan the monsters
        for i in 1..i32::from(st.kills.nxt) {
            let kill = st.kills.kills[i as usize];

            // Skip "dead" monsters
            if kill.r_idx == crate::borg_types::RaceIdx(0) {
                continue;
            }

            // Skip "different" monsters
            if u32::from(kill.r_idx.0) != r_idx {
                continue;
            }

            // Distance away
            let d = crate::knowledge::distance(kill.pos, c);

            // Check distance
            if d > r + 20 {
                continue;
            }

            // Track closest one
            if d > b_d {
                continue;
            }

            // Track it
            b_i = i;
            b_d = d;
        }
    }

    // Found one
    if b_i >= 0 {
        let kill = st.kills.kills[b_i as usize];

        // Note
        if st.cfg(BORG_VERBOSE) != 0 {
            note(
                &st.log,
                &[
                    b"# Matched a monster '",
                    race_name(kill.r_idx),
                    format!("' at ({},{}) for the parsed msg.", kill.pos.y, kill.pos.x).as_bytes(),
                ],
            );
        }

        // Known identity
        if r == 0 {
            st.kills.kills[b_i as usize].known = true;
        }

        // Index
        return b_i;
    }

    // *** Oops ***

    // Note
    if st.cfg(BORG_VERBOSE) != 0 {
        note(
            &st.log,
            &[
                b"# Unable to locate monster '",
                race_name(crate::borg_types::RaceIdx(r_idx as u16)),
                format!("' near ({},{}), which generated the msg (", c.y, c.x).as_bytes(),
                who,
                b").",
            ],
        );
    }

    // Oops: this is the case where we know the name of the monster but
    // cannot locate it on the monster list.
    -1
}

/// Notice the "death" of a monster (`borg_count_death`)
pub fn borg_count_death(st: &mut BorgState, i: i32) {
    let kill = st.kills.kills[i as usize];

    if kill.r_idx != crate::borg_types::RaceIdx(0) {
        let r = kill.r_idx;

        // Count racial deaths
        if st.kills.race_death[r.ix()] < SHRT_MAX {
            st.kills.race_death[r.ix()] += 1;
        }

        // if it was a unique then remove the borg.mon.unique flag
        if rf_has(kill.r_idx, RF_UNIQUE) {
            st.borg.mon.unique = 0;
        }
    }
}
