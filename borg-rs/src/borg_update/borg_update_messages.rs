//! The game's messages read into the Borg's records, now and after the turn.
//!
//! Moved from `borg_update.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Message `i` of the queue (`borg_msg_buf + borg_msg_pos[i]`), without
/// its NUL.
pub(super) fn msg_text(msgs: &crate::borg_messages_react::MsgState, i: i32) -> Vec<u8> {
    let start = usize::try_from(msgs.pos[idx(i)]).expect("message position");
    let rest = &msgs.buf[start..];
    let n = rest
        .iter()
        .position(|&c| c == 0)
        .expect("message without a NUL");
    rest[..n].to_vec()
}

/// `strchr(msg, ':') + 1`: the arguments of a message. `None` stands for
/// C's `NULL + 1`, which C only dereferences (and crashes on) for a
/// `SPELL_` message without a ':'; the callers panic then.
pub(super) fn msg_args(msg: &[u8]) -> Option<&[u8]> {
    msg.iter().position(|&c| c == b':').map(|p| &msg[p + 1..])
}

/// The arguments of a message that C dereferences.
pub(super) fn args(what: Option<&[u8]>) -> &[u8] {
    what.expect("message without ':' (C reads through NULL + 1)")
}

/// `borg_msg_use[i]`
pub(super) fn msg_used(msgs: &crate::borg_messages_react::MsgState, i: i32) -> bool {
    msgs.use_[idx(i)] != 0
}

/// `borg_msg_use[i] = v`
pub(super) fn set_msg_use(st: &mut BorgState, i: i32, v: i16) {
    st.msgs.use_[idx(i)] = v;
}

/// "Shooting through darkness worked": `if (successful_target < 0)
/// successful_target = 2;`
pub(super) fn target_worked(st: &mut BorgState) {
    if st.fight_attack.successful_target < 0 {
        st.fight_attack.successful_target = 2;
    }
}

/// A kill was found and killed: count it, delete it, mark the message
/// and reset the anti-bounce count.
pub(super) fn kill_found(st: &mut BorgState, k: i32, i: i32, used: i16, count: bool) {
    if count {
        borg_count_death(st, k);
    }
    borg_delete_kill(st, k);
    set_msg_use(st, i, used);
    // reset the anti-bounce count when doing things
    st.borg.antibounce_count = 1;
}

/// `borg_locate_kill(what, c, r) > 0`, marking the message as `used`.
pub(super) fn locate(st: &mut BorgState, what: &[u8], c: loc, r: i32, i: i32, used: i16, rng: &mut dyn crate::rng::Draw) -> i32 {
    let k = borg_locate_kill(st, what, c, r, rng);
    if k > 0 {
        set_msg_use(st, i, used);
    }
    k
}

/// One tracking pass over the wanks (`Pass 1` .. `Pass 5` of
/// `borg_update`), from the last to the first: `observe` is tried on the
/// monster (`kill`) or object part of each wank; an entry with neither
/// left is replaced by the last one.
pub(super) fn track_wanks(
    st: &mut BorgState,
    kill: bool,
    mut observe: impl FnMut(&mut BorgState, BorgWank) -> bool,
) {
    let mut i = st.update.wank_num - 1;
    while i >= 0 {
        let wank = st.update.wanks[idx(i)];
        let part = if kill { wank.is_kill } else { wank.is_take };
        if part && observe(st, wank) {
            // Excise the entry
            let w = &mut st.update.wanks[idx(i)];
            if kill {
                w.is_kill = false;
            } else {
                w.is_take = false;
            }
            if !w.is_take && !w.is_kill {
                st.update.wank_num -= 1;
                st.update.wanks[idx(i)] = st.update.wanks[idx(st.update.wank_num)];
            }
        }
        i -= 1;
    }
}

/// The message passes before the map update: notes, self info and
/// feelings, then the monsters near the goal, then near the old location
/// (with a wider hit distance after teleports or a quake). Returns that
/// hit distance.
pub(super) fn handle_messages(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> i32 {
    // Process messages: note them
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        let mut note = b"# ".to_vec();
        note.extend_from_slice(pct_s(&msg_text(&st.msgs, i)));
        note.extend_from_slice(b" (+)");
        borg_note_bytes(&st.log, &note);
        i += 1;
    }

    // Process messages: self info and feelings
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        // Skip parsed messages
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);
            let what = msg_args(&msg);

            if msg.starts_with(b"SELF:") {
                // Handle "SELF" info
                borg_handle_self(st, args(what));
                set_msg_use(st, i, 1);
            } else if msg.starts_with(b"FEELING_DANGER:") {
                // Handle "You feel..."
                st.think_dungeon.feeling_danger = atoi(args(what));
                set_msg_use(st, i, 1);
            } else if msg.starts_with(b"FEELING_STUFF:") {
                // Handle "You feel..."
                st.think_dungeon.feeling_stuff = atoi(args(what));
                set_msg_use(st, i, 1);
            }
        }
        i += 1;
    }

    // Process messages: monsters at the goal
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);
            goal_message(st, i, &msg, rng);
        }
        i += 1;
    }

    // Process messages: getting distance to allow for 'hit's
    let mut hit_dist = 1;
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        // Skip parsed messages
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);

            // if you have been teleported then do not count the monsters
            // as unknown unless they are very far away
            if msg.starts_with(b"SPELL_") {
                let spell = atoi(&msg[6..]);
                if spell == RSF_TELE_AWAY as i32 || spell == RSF_TELE_TO as i32 {
                    hit_dist = 100;
                }
                break;
            }

            // monsters move from earthquake
            if msg.starts_with(b"QUAKE:") {
                hit_dist = 3;
                break;
            }
        }
        i += 1;
    }

    // Process messages: monsters near the old location. Once a monster
    // "cackles evilly" (creates traps), every later unparsed message
    // marks the traps again (C never resets the flag in this loop; C bug
    // 44).
    let mut created_traps = false;
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);
            if old_location_message(st, i, &msg, hit_dist, rng) {
                created_traps = true;
            }

            // Handle "cackles evilly"
            if created_traps {
                created_traps_here(st);
            }
        }
        i += 1;
    }

    // If we didn't successfully hit our target, mark the first unknown
    // grid in the path as a wall. Then reset our targeting count so the
    // borg can try it again. If no unknown grid is found, then allow the
    // borg to attempt another shot. A low number on successful_target
    // prohibits a ranged attack.
    if st.fight_attack.successful_target < 0 && st.fight_attack.successful_target > -10 {
        st.fight_attack.successful_target -= 10;
        if borg_target_unknown_wall(st, st.borg.goal.g) {
            st.fight_attack.successful_target = 2;
        }
    }

    hit_dist
}

/// One message of the "monsters at the goal" pass (use 2).
pub(super) fn goal_message(st: &mut BorgState, i: i32, msg: &[u8], rng: &mut dyn crate::rng::Draw) {
    let what = msg_args(msg);
    let g = st.borg.goal.g;

    if msg.starts_with(b"HIT:") || msg.starts_with(b"MISS:") {
        // Handle "You hit xxx." / "You miss xxx."
        locate(st, args(what), g, 0, i, 2, rng);
    } else if msg.starts_with(b"AFRAID:") {
        // Handle "You too afraid of xxx."
        if st.cave.grid(g).kill > 0 {
            set_msg_use(st, i, 2);
        } else {
            borg_create_kill(st, args(what), g, rng);
        }
    } else if msg.starts_with(b"KILL:") {
        // Handle "You have killed xxx."
        let k = borg_locate_kill(st, args(what), g, 0, rng);
        if k > 0 {
            kill_found(st, k, i, 2, true);
        }
        target_worked(st);
    } else if msg.starts_with(b"BLINK:") {
        // Handle "The xxx disappears!" via teleport other, and blinks away
        let k = borg_locate_kill(st, args(what), g, 0, rng);
        if k > 0 {
            kill_found(st, k, i, 2, false);
        }
        target_worked(st);
    } else if msg.starts_with(b"DIED:") {
        // Handle "xxx dies."
        let k = borg_locate_kill(st, args(what), g, 3, rng);
        if k > 0 {
            kill_found(st, k, i, 2, true);
        }
        target_worked(st);
    } else if msg.starts_with(b"PAIN:") {
        // Handle "xxx screams in pain."
        locate(st, args(what), g, 3, i, 2, rng);
        target_worked(st);
    } else if msg.starts_with(b"STATE__FEAR:") || msg.starts_with(b"STATE__BOLD:") {
        // Handle "sleep"
        locate(st, args(what), g, 0, i, 2, rng);
    } else if msg.starts_with(b"STATE_SLEEP:") || msg.starts_with(b"STATE_CONFUSED:") {
        // C tests "STATE__FEAR:" a second time between these two (never
        // reached, C bug 46)
        target_worked(st);
    }
}

/// One message of the "monsters near the old location" pass (use 3).
/// Returns whether it was a monster creating traps.
pub(super) fn old_location_message(st: &mut BorgState, i: i32, msg: &[u8], hit_dist: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let what = msg_args(msg);
    let g = st.borg.goal.g;
    let old_c = st.update.old_c;

    if msg.starts_with(b"HIT:") || msg.starts_with(b"MISS:") {
        // Handle "You hit xxx." / "You miss xxx."
        locate(st, args(what), g, hit_dist, i, 3, rng);
    } else if msg.starts_with(b"KILL:") {
        // Handle "You have killed xxx."
        let k = borg_locate_kill(st, args(what), g, 1, rng);
        if k > 0 {
            kill_found(st, k, i, 3, true);
        }
        target_worked(st);
    } else if msg.starts_with(b"BLINK:") {
        // Handle "The xxx disappears!" via teleport other, and blinks away
        let k = borg_locate_kill(st, args(what), g, 1, rng);
        if k > 0 {
            kill_found(st, k, i, 3, false);
        }
        // Shooting through darkness worked
        if st.fight_attack.successful_target == -1 {
            st.fight_attack.successful_target = 2;
        }
    } else if msg.starts_with(b"DIED:") {
        // Handle "xxx dies."
        let k = borg_locate_kill(st, args(what), old_c, 20, rng);
        if k > 0 {
            kill_found(st, k, i, 3, true);
        }
        target_worked(st);
    } else if msg.starts_with(b"PAIN:") {
        // Handle "xxx screams in pain."
        locate(st, args(what), old_c, 20, i, 3, rng);
        target_worked(st);
    } else if msg.starts_with(b"HIT_BY:") || msg.starts_with(b"MISS_BY:") {
        // Handle "xxx hits you." / "xxx misses you."
        locate(st, args(what), old_c, 1, i, 3, rng);
    } else if msg.starts_with(b"STATE_SLEEP:") {
        // Handle "sleep"
        let k = borg_locate_kill(st, args(what), old_c, 20, rng);
        if k > 0 {
            borg_sleep_kill(st, k);
            set_msg_use(st, i, 3);
        }
    } else if msg.starts_with(b"STATE_AWAKE:")
        || msg.starts_with(b"STATE__FEAR:")
        || msg.starts_with(b"STATE__BOLD:")
    {
        // Handle "awake", "afraid", "bold"
        locate(st, args(what), old_c, 20, i, 3, rng);
    } else if msg.starts_with(b"SPELL_") {
        // Handle "spell"
        locate(st, args(what), old_c, 20, i, 3, rng);
        if atoi(&msg[6..]) == RSF_TRAPS as i32 {
            return true;
        }

        // M13 patch 0120 clears lunal state after teleportation in C.
        // The Rust trip-policy branch retired that mode and its state.
    }
    false
}

/// A monster created traps: forget the trap detection of the old panel
/// and assume the known floor grids next to the Borg are traps.
pub(super) fn created_traps_here(st: &mut BorgState) {
    // Remove the flag which tells borg that Trap Detection was done here.
    // The old offsets can address a panel outside the arrays resized for
    // a new cave.
    let q_y = st.update.o_w_y / borg_panel_hgt(&st.game);
    let q_x = st.update.o_w_x / borg_panel_wid(&st.game);
    if detect_panel_ok(&st.borg, loc { y: q_y, x: q_x }) {
        st.update.mark4(Detect::Trap, loc { y: q_y, x: q_x }, false);
    }

    // Leave a note
    borg_note(&st.log, "# Logging need for use of Detect Traps.");

    // Mark Adjacent grids to borg as Traps
    for ii in 0..8 {
        // Grid in that direction
        let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(ii));
        let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(ii));

        let ag = *st.cave.grid(loc { x: x, y: y });

        // Skip unknown grids (important)
        if u32::from(ag.feat) == FEAT_NONE {
            continue;
        }

        // Mark known floor grids as trap
        if borg_cave_floor_grid(&ag) {
            st.cave.grid_mut(loc { x: x, y: y }).trap = true;

            // Leave a note
            borg_note(&st.log, &format!("# Assuming a Traps at ({y},{x})."));
        }
    }
}

/// The message passes after the monster tracking: monsters near the Borg
/// (use 4), then regional fear for unseen attackers (use 5), then the
/// final notes.
pub(super) fn handle_late_messages(st: &mut BorgState, hit_dist: i32, rng: &mut dyn crate::rng::Draw) {
    // Process messages
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);
            let what = msg_args(&msg);
            let c = st.borg.c;

            if msg.starts_with(b"DIED:") {
                // Handle "xxx dies."
                let k = borg_locate_kill(st, args(what), c, 20, rng);
                if k > 0 {
                    borg_count_death(st, k);
                    borg_delete_kill(st, k);
                    set_msg_use(st, i, 4);
                }
            } else if msg.starts_with(b"PAIN:") {
                // Handle "xxx screams in pain."
                locate(st, args(what), c, 20, i, 4, rng);
            } else if msg.starts_with(b"HIT_BY:") || msg.starts_with(b"MISS_BY:") {
                // Handle "xxx hits you." / "xxx misses you."
                locate(st, args(what), c, hit_dist, i, 4, rng);
            } else if msg.starts_with(b"STATE_SLEEP:") {
                // Handle "sleep"
                let k = borg_locate_kill(st, args(what), c, 20, rng);
                if k > 0 {
                    borg_sleep_kill(st, k);
                    set_msg_use(st, i, 4);
                }
            } else if msg.starts_with(b"STATE_AWAKE:")
                || msg.starts_with(b"STATE__FEAR:")
                || msg.starts_with(b"STATE__BOLD:")
                || msg.starts_with(b"SPELL_")
            {
                // Handle "awake", "afraid", "bold", "spell"
                locate(st, args(what), c, 20, i, 4, rng);
            }
        }
        i += 1;
    }

    // Process messages
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        if !msg_used(&st.msgs, i) {
            let msg = msg_text(&st.msgs, i);
            let what = msg_args(&msg);
            let depth = st.borg.tr(BI_CDEPTH);

            if msg.starts_with(b"HIT_BY:") {
                // Handle "xxx hits you."
                let (y, x) = (st.borg.c.y, st.borg.c.x);
                borg_fear_regional(st, what, loc { y: y, x: x }, 4 * ((depth / 5) + 1), false);
                set_msg_use(st, i, 5);
            } else if msg.starts_with(b"MISS_BY:") {
                // Handle "xxx misses you."
                let (y, x) = (st.borg.c.y, st.borg.c.x);
                borg_fear_regional(st, what, loc { y: y, x: x }, 2 * ((depth / 5) + 1), false);
                set_msg_use(st, i, 5);
            } else if msg.starts_with(b"SPELL_") {
                // Handle "spell"
                let (y, x) = (st.borg.c.y, st.borg.c.x);
                let k = borg_fear_spell(st, atoi(&msg[6..]));
                borg_fear_regional(st, what, loc { y: y, x: x }, k, false);
                set_msg_use(st, i, 5);
            }
        }
        i += 1;
    }

    // Display messages
    let mut i = 0;
    while i < i32::from(st.msgs.num) {
        let mut note = b"# ".to_vec();
        note.extend_from_slice(pct_s(&msg_text(&st.msgs, i)));
        note.extend_from_slice(format!(" ({})", st.msgs.use_[idx(i)]).as_bytes());
        borg_note_bytes(&st.log, &note);
        i += 1;
    }
}
