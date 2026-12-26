//! The kill records: a monster seen anew or again, asleep, followed as it moves, forgotten.
//!
//! Moved from `borg_flow_kill.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Update a "new" monster (`borg_update_kill_new`)
fn observed_speed(m: &crate::game_view::MonsterView) -> u8 {
    use crate::headers::list_mon_timed_h::MON_TMD_FAST;
    if cfg!(feature = "vanilla-angband") {
        return m.mspeed;
    }
    let haste = if m.m_timed[MON_TMD_FAST as usize] != 0 { 10 } else { 0 };
    // The highest shipped race speed is 140, so the C Borg’s u8 haste add cannot wrap.
    (i32::from(m.mspeed) + haste - 2 * m.slow_level).clamp(0, i32::from(u8::MAX)) as u8
}

pub(super) fn borg_update_kill_new(st: &mut BorgState, i: usize) {
    let mut kill = st.kills.kills[i];

    let m = engine::cave_monster(kill.m_idx);
    let r_idx = kill.r_idx;

    // Extract the monster speed
    kill.speed = observed_speed(&m);

    // Extract max hitpoints (a cheat, see the C comment: the Borg reads
    // the real hit points instead of the health bar)
    set_health(&mut kill, &m);

    // Extract the Level
    kill.level = crate::knowledge::race(r_idx).level as i16;

    // Some monsters never move
    if rf_has(kill.r_idx, RF_NEVER_MOVE) {
        kill.awake = true;
    }

    // Cheat in the game's index of the monster. Used in tracking monsters
    kill.m_idx = monster_at(kill.pos).midx;

    set_timed_flags(&mut kill, &m);

    load_spells(&mut kill);

    st.kills.kills[i] = kill;
    update_kill_tail(st, i);
}

/// Update a "old" monster (`borg_update_kill_old`)
///
/// We round the player speed down, and the monster speed up,
/// and we assume maximum racial speed for each monster.
pub(super) fn borg_update_kill_old(st: &mut BorgState, i: usize) {
    let mut kill = st.kills.kills[i];

    let m = monster_at(kill.pos);

    // Extract actual Hitpoints, this is a cheat.
    set_health(&mut kill, &m);

    set_timed_flags(&mut kill, &m);

    // Cheat in the game's index of the monster. Used in tracking monsters
    kill.m_idx = monster_at(kill.pos).midx;

    // Extract the monster speed
    kill.speed = observed_speed(&m);

    // Player energy per game turn
    let mut e = i32::from(crate::knowledge::extract_energy(st.borg.tr(BI_SPEED) as usize));

    // Game turns per player move
    let t = (100 + (e - 1)) / e;

    // Monster energy per game turn
    e = i32::from(crate::knowledge::extract_energy(usize::from(kill.speed)));

    // Monster moves (times ten)
    kill.moves = (t * e / 10) as u8;

    load_spells(&mut kill);

    st.kills.kills[i] = kill;

    // Special check on uniques, sometimes the death
    // is not caught so he thinks they are still running
    // around (patch 0122: index the death by the race,
    // not by the kill record)
    if rf_has(kill.r_idx, RF_UNIQUE) && engine::race_max_num(kill.r_idx.ix()) == 0 {
        /* (the stock Borg indexes by the kill record, 0122, #502) */
        let r = if cfg!(feature = "vanilla-angband") { i } else { kill.r_idx.ix() };
        st.kills.race_death[r] = 1;
    }

    update_kill_tail(st, i);
}

/// Delete an old "kill" record (`borg_delete_kill`)
pub fn borg_delete_kill(st: &mut BorgState, i: i32) {
    // Paranoia -- Already wiped
    if !note_forgetting(&st.log, &st.kills, i) {
        return;
    }
    forget_kill(&mut st.borg, &mut st.cave, &mut st.kills, &mut st.work, i);
}

/// The note of `borg_delete_kill`, if kill `i` is not already wiped; says
/// whether it is not (Track O3, O20: a decision notes it at the call and
/// hands the forgetting to the executor, `Record::ForgetKill`).
pub(crate) fn note_forgetting(log: &crate::borg_io::NoteLog, kills: &KillState, i: i32) -> bool {
    let kill = kills.kills[i as usize];

    // Paranoia -- Already wiped
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return false;
    }

    // Note
    note(
        log,
        &[
            b"# Forgetting a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
        ],
    );
    true
}

/// Forget kill `i`: the rest of `borg_delete_kill`, after its note. It
/// takes the parts it writes: the goal and the clock, the grids, the kill
/// records and the flow work (whose danger it wipes).
pub(crate) fn forget_kill(
    borg: &mut crate::borg::Borg,
    cave: &mut crate::borg_cave::CaveState,
    kills: &mut KillState,
    work: &mut crate::borg_flow::WorkSlot,
    i: i32,
) {
    let i = i as usize;
    let kill = kills.kills[i];

    // Paranoia -- Already wiped
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return;
    }

    // Clear goals if I am flowing to this monster.
    let (fy, fx) = work.get().first();
    if borg.goal.type_0 == GOAL_KILL && fy == kill.pos.y && fx == kill.pos.x {
        borg.goal.forget();
    }

    // Update the grids
    cave.grid_mut(kill.pos).kill = 0;

    // save a time stamp of when the last multiplier was killed
    if rf_has(kill.r_idx, RF_MULTIPLY) {
        borg.time.last_kill_mult = borg.time.now;
    }

    // Kill the monster
    kills.kills[i] = BorgKill::BLANK;

    // One less monster
    kills.cnt = kills.cnt.wrapping_sub(1);

    // Recalculate danger
    work.get_mut().wipe = true;
}

/// `borg_delete_kill` from a decision (Track O3, O20): the note now, the
/// forgetting by the executor after the check (`Record::ForgetKill`).
pub(crate) fn forget_after_check(log: &crate::borg_io::NoteLog, cmds: &crate::borg_execute::CommandLog, kills: &KillState, i: i32) {
    if note_forgetting(log, kills, i) {
        crate::borg_execute::borg_record(cmds, crate::borg_execute::Record::ForgetKill(i));
    }
}

/// Force sleep onto a "kill" record (`borg_sleep_kill`)
pub fn borg_sleep_kill(st: &mut BorgState, i: i32) {
    let i = i as usize;
    let kill = st.kills.kills[i];

    // Paranoia -- Already wiped
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return;
    }

    // Note
    note(
        &st.log,
        &[
            b"# Noting sleep on a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", kill.pos.y, kill.pos.x).as_bytes(),
        ],
    );

    // note sleep
    st.kills.kills[i].awake = false;

    // Wipe flow goals
    st.borg.goal.forget();

    // Recalculate danger
    st.work.get_mut().wipe = true;
}

/// Determine if a monster should be "viewable" (`borg_follow_kill_aux`)
pub(super) fn borg_follow_kill_aux(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState, kills: &crate::borg_flow_kill::KillState, i: usize, at: loc) -> bool {
    let (y, x) = (at.y, at.x);
    let r_idx = kills.kills[i].r_idx;

    // Distance to player
    let d = crate::knowledge::distance(borg.c, loc { x, y });

    // Too far away
    if d > i32::from(crate::knowledge::z_info().max_sight) {
        return false;
    }

    // Access the grid
    let ag = cave.grid(loc { x: x, y: y });

    // Not on-screen
    if ag.info & BORG_OKAY == 0 {
        return false;
    }

    // Line of sight
    if ag.info & BORG_VIEW != 0 {
        // Use "illumination"
        if ag.info & (BORG_LIGHT | BORG_GLOW) != 0 {
            // We can see invisible
            if borg.tr(BI_SINV) != 0 || borg.see_inv != 0 {
                return true;
            }

            // Monster is not invisible
            if !rf_has(r_idx, RF_INVISIBLE) {
                return true;
            }
        }

        // Use "infravision"
        if d <= borg.tr(BI_INFRA) {
            // Infravision works on "warm" creatures
            if !rf_has(r_idx, RF_COLD_BLOOD) {
                return true;
            }
        }
    }

    // Telepathy requires "telepathy"
    if borg.tr(BI_ESP) != 0 {
        // Telepathy fails on "strange" monsters
        if rf_has(r_idx, RF_EMPTY_MIND) {
            return false;
        }
        if rf_has(r_idx, RF_WEIRD_MIND) {
            return false;
        }

        // Success
        return true;
    }

    // Nope
    false
}

/// Clear the goal after a tracked monster moved: kill goals aimed at its
/// new grid (without ESP).
pub(super) fn clear_goal_after_move(st: &mut BorgState, pos: loc) {
    let (fy, fx) = st.work.get().first();
    if st.borg.tr(BI_ESP) == 0
        && st.borg.goal.type_0 == GOAL_KILL
        && (fy == pos.y && fx == pos.x)
    {
        st.borg.goal.forget();
    }
}

/// Attempt to "follow" a missing monster (`borg_follow_kill`)
///
/// This routine is not called when the player is blind or hallucinating.
///
/// Currently this function is a total hack, but handles the case of only
/// one possible location (taking it), two adjacent possible locations
/// (taking the diagonal one), and three adjacent locations with the
/// central one being a diagonal (taking the diagonal one).
///
/// C bug 24: every path that gets past the checks deletes the monster
/// (the "did not really move" test compares the unchanged position), so
/// the tail that moves it is dead code. Kept.
pub fn borg_follow_kill(st: &mut BorgState, i: i32, rng: &mut dyn crate::rng::Draw) {
    let iu = i as usize;
    let kill = st.kills.kills[iu];

    // Paranoia
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return;
    }

    // Old location
    let ox = kill.pos.x;
    let oy = kill.pos.y;

    // Out of sight
    // Standing on the square rules out a monster there, even out of sight.
    if !cfg!(feature = "vanilla-angband") && (loc { x: ox, y: oy }) == st.borg.c {
        borg_delete_kill(st, i);
        return;
    }

    if !borg_follow_kill_aux(&st.borg, &st.cave, &st.kills, iu, loc { y: oy, x: ox }) {
        return;
    }

    // Note
    note(
        &st.log,
        &[
            b"# There was a monster '",
            race_name(kill.r_idx),
            format!("' at ({},{})", oy, ox).as_bytes(),
        ],
    );

    // Prevent silliness
    if !borg_cave_floor_bold(&st.cave, &st.game, loc { y: oy, x: ox }) {
        // Delete the monster
        borg_delete_kill(st, i);
        return;
    }

    // Prevent loops (never true, but it draws a random number)
    if rng.randint0(100) + 1 < 1 {
        // Just delete the monster
        borg_delete_kill(st, i);
        return;
    }

    // Some never move, no reason to follow them
    if rf_has(kill.r_idx, RF_NEVER_MOVE)
        // Some are sleeping and don't move, no reason to follow them
        || !kill.awake
    {
        // delete them if they are under me
        if kill.pos.y == st.borg.c.y && kill.pos.x == st.borg.c.x {
            borg_delete_kill(st, i);
        }
        // Don't 'forget' certain ones
        return;
    }

    let mut b_dx = 0;
    let mut b_dy = 0;

    // Scan locations
    for j in 0..8 {
        // Access offset
        let dx = i32::from(crate::knowledge::ddx_ddd(j));
        let dy = i32::from(crate::knowledge::ddy_ddd(j));

        // Access location
        let x = ox + dx;
        let y = oy + dy;

        // legal
        if !st.game.in_bounds_fully(loc { x: x, y: y }) {
            continue;
        }

        // Access the grid
        let ag = st.cave.grid(loc { x: x, y: y });

        // Skip known walls and doors
        if !borg_cave_floor_grid(ag) {
            continue;
        }

        // Skip known monsters
        if ag.kill != 0 {
            continue;
        }

        // Skip visible grids
        if borg_follow_kill_aux(&st.borg, &st.cave, &st.kills, iu, loc { y: y, x: x }) {
            continue;
        }

        // Collect the offsets
        b_dx += dx;
        b_dy += dy;
    }

    // Don't go too far
    b_dx = b_dx.clamp(-1, 1);
    b_dy = b_dy.clamp(-1, 1);

    // Access location
    let x = ox + b_dx;
    let y = oy + b_dy;

    // Access the grid
    let ag = *st.cave.grid(loc { x: x, y: y });

    // Avoid walls and doors
    if !borg_cave_floor_grid(&ag) {
        // Just delete the monster
        borg_delete_kill(st, i);
        return;
    }

    // Avoid monsters
    if i32::from(ag.kill) != i {
        // Just delete the monster
        borg_delete_kill(st, i);
        return;
    }

    // Delete monsters that did not really move
    if kill.pos.y == oy && kill.pos.x == ox {
        borg_delete_kill(st, i);
        return;
    }

    // Update the grids
    st.cave.grid_mut(kill.pos).kill = 0;

    let k = &mut st.kills.kills[iu];

    // Save the old Location
    k.ox = ox as u8;
    k.oy = oy as u8;

    // Save the Location
    k.pos.x = ox + b_dx;
    k.pos.y = oy + b_dy;
    let pos = k.pos;

    // Update the grids
    st.cave.grid_mut(pos).kill = i as u8;

    // Note
    note(
        &st.log,
        &[
            b"# Following a monster '",
            race_name(kill.r_idx),
            format!("' to ({},{}) from ({},{})", pos.y, pos.x, oy, ox).as_bytes(),
        ],
    );

    // Recalculate danger
    st.work.get_mut().wipe = true;

    // Clear goals
    clear_goal_after_move(st, pos);
}

/// The slot `borg_new_kill` steals when the table is full (`nxt` is 255 and
/// the active slots are 1..=254): the tracking scans visit exactly those.
/// Patched carry 0149 (patched-borg-c; neo-angband-tracker#656) draws
/// `randint0(nxt - 1) + 1`, 1..=254. The stock Borg drew
/// `randint1(nxt - 1) + 1`, 2..=255: slot 255 is outside the scans, so a monster put there is
/// never refreshed or forgotten, and slot 1 was never chosen.
pub(super) fn full_table_victim(nxt: i16, rng: &mut dyn crate::rng::Draw) -> i32 {
    let n = rng.randint0((nxt - 1) as u32) + 1;
    if cfg!(feature = "vanilla-angband") {
        n + 1
    } else {
        n
    }
}

/// Obtain a new "kill" index (`borg_new_kill`); -1 when the game has no
/// monster at the grid.
pub(super) fn borg_new_kill(st: &mut BorgState, r_idx: crate::borg_types::RaceIdx, at: loc, rng: &mut dyn crate::rng::Draw) -> i32 {
    let (y, x) = (at.y, at.x);
    let mut n: i32 = -1;

    // Look for a "dead" monster
    let mut i = 1;
    while n < 0 && i < i32::from(st.kills.nxt) {
        // Skip real entries
        if st.kills.kills[i as usize].r_idx == crate::borg_types::RaceIdx(0) {
            n = i;
        }
        i += 1;
    }

    // Allocate a new monster
    if n < 0 && st.kills.nxt < 255 {
        // Acquire the entry, advance
        n = i32::from(st.kills.nxt);
        st.kills.nxt += 1;
    }

    // Steal an old monster
    if n < 0 {
        // Note
        note(&st.log, &[b"# Too many monsters"]);

        // The tracking scans visit active slots 1..nxt.
        n = full_table_victim(st.kills.nxt, rng);

        // Kill it
        borg_delete_kill(st, n);
    }

    // it might be that it can't be found
    let Some(m) = engine::square_monster(x, y) else {
        return -1;
    };

    // Count the monsters
    st.kills.cnt = st.kills.cnt.wrapping_add(1);

    let nu = n as usize;
    #[cfg(feature = "vanilla-angband")]
    let previous_race = st.kills.kills[nu].r_idx;

    {
        let kill = &mut st.kills.kills[nu];

        // Save the race
        kill.r_idx = r_idx;

        // Location
        kill.pos.x = x;
        kill.ox = x as u8;
        kill.pos.y = y;
        kill.oy = y as u8;

        // Games Index of the monster
        kill.m_idx = m.midx;
    }

    // Update the grids
    st.cave.grid_mut(loc { x: x, y: y }).kill = n as u8;

    // Timestamp
    st.kills.kills[nu].when = st.borg.time.now;

    // Mark the Morgoth time stamp if needed
    if u32::from(st.kills.kills[nu].r_idx.0) == st.borg.id.morgoth {
        st.borg.time.morgoth = st.borg.time.now;
    }

    // Update the monster
    borg_update_kill_new(st, nu);

    // Update the monster
    borg_update_kill_old(st, nu);

    let kill = st.kills.kills[nu];

    // Note
    note(
        &st.log,
        &[
            b"# Creating a monster '",
            race_name(kill.r_idx),
            format!(
                "' at ({},{}), HP: {}, Index: {}",
                kill.pos.y, kill.pos.x, kill.power, kill.r_idx
            )
            .as_bytes(),
        ],
    );

    // Recalculate danger
    st.work.get_mut().wipe = true;

    // Remove Regional Fear which may have been induced from a non-LOS
    // monster. We assume this newly created monster is the one which
    // induced our Regional Fear.
    if borg_timer(&st.borg, st.borg.need_see_invis) > 45 {
        let y0 = st.borg.c.y / 11;
        let x0 = st.borg.c.x / 11;

        // Nearby regions
        let y1 = if y0 > 0 { y0 - 1 } else { 0 };
        let x1 = if x0 > 0 { x0 - 1 } else { 0 };
        let y2 = if y0 < 5 { y0 + 1 } else { 5 };
        let x2 = if x0 < 17 { x0 + 1 } else { 17 };

        // Remove "fear", spread around
        for (ry, rx) in [
            (y0, x0),
            (y0, x1),
            (y0, x2),
            (y1, x0),
            (y2, x0),
            (y1, x1),
            (y1, x2),
            (y2, x1),
            (y2, x2),
        ] {
            st.danger.fear_region[ry as usize][rx as usize] = 0;
        }
        note(
            &st.log,
            &[
                format!("# Removing Regional Fear ({},{}) because of a LOS ", y, x).as_bytes(),
                race_name(kill.r_idx),
            ],
        );
    }

    // Wipe goals only if I have some light source
    if st.borg.tr(BI_LIGHT) != 0 && borg_los(&st.cave, &st.game, kill.pos, st.borg.c)
    {
        st.borg.goal.forget();
    }

    #[cfg(feature = "vanilla-angband")]
    {
        // Upstream uses the race from the slot before assigning the new race.
        st.cave.grid_mut(loc { x: x, y: y }).feat = if rf_has(previous_race, RF_PASS_WALL) {
            FEAT_GRANITE as u8
        } else {
            FEAT_FLOOR as u8
        };
    }

    // Count up out list of Nasties
    let d_char = crate::knowledge::race(kill.r_idx).d_char;
    for k in 0..usize::from(st.kills.nasties_num) {
        // Count them up
        if d_char == i32::from(st.kills.nasties[k]) {
            st.kills.nasties_count[k] = st.kills.nasties_count[k].wrapping_add(1);
        }
    }

    // Return the monster
    n
}

#[cfg(test)]
mod full_table_tests {
    use super::full_table_victim;

    /// A generator whose next draw is pinned (the endpoints of the range).
    struct Pinned(i32);
    impl crate::rng::Draw for Pinned {
        fn randint0(&mut self, m: u32) -> i32 {
            assert!((self.0 as u32) < m, "the pinned draw is out of range for randint0({m})");
            self.0
        }
    }

    /// Patched carry 0149: the table is full (`nxt` 255, active slots 1 to
    /// 254) and the draw is pinned at each end of its range: the lowest
    /// draw takes slot 1, the highest slot 254. The stock Borg took 2 and
    /// 255, an unscanned slot.
    #[test]
    fn a_full_table_steals_inside_the_active_slots() {
        let at = |draw: i32| full_table_victim(255, &mut Pinned(draw));
        let (lowest, highest) = (at(0), at(253));
        if cfg!(feature = "vanilla-angband") {
            assert_eq!((lowest, highest), (2, 255));
        } else {
            assert_eq!((lowest, highest), (1, 254));
        }
        // every draw names a scanned slot (the stock draw could name 255)
        for draw in 0..254 {
            let n = at(draw);
            assert!(cfg!(feature = "vanilla-angband") || (1..255).contains(&n), "draw {draw} chose slot {n}");
        }
    }
}
