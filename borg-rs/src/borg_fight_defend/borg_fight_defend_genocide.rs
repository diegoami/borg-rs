//! Removing monsters: mass genocide, genocide, banishment; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// This will simulate and cast the mass genocide spell
/// (`borg_defend_aux_mass_genocide`).
pub(super) fn borg_defend_aux_mass_genocide(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, ))) = borg_defend_aux_mass_genocide_score(st, p1) else {
        return 0;
    };

    /* Cast the spell */
    if borg_read_scroll(st, st.item_val.sv_scroll_mass_banishment)
        || borg_activate_item(st, st.act.banishment)
        || borg_spell(st, MASS_BANISHMENT)
    {
        /* Remove monsters from the borg_kill */
        for i in 1..i32::from(st.kills.nxt) {
            /* Monster */
            let r_idx = st.kills.kills[i as usize].r_idx;

            /* dead monsters */
            if r_idx == crate::borg_types::RaceIdx(0) {
                continue;
            }

            /* "player ghosts" */
            if is_ghost(r_idx) {
                continue;
            }

            /* Cant kill uniques like this */
            if rf(r_idx, RF_UNIQUE) {
                continue;
            }

            /* remove this monster (after the check, O20) */
            crate::borg_flow_kill::forget_after_check(&st.log, &st.cmds, &st.kills, i);
        }

        /* Value */
        return p1 - p2;
    }

    0
}

/// The score of `borg_defend_aux_mass_genocide` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_mass_genocide_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, ))> {
    let mut hit = 0;
    let mut b_p = 0;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* see if prayer is legal */
    if !borg_spell_okay_fail(&Means::of(st), MASS_BANISHMENT, 40)
        && !borg_equips_item(&Means::of(st), st.act.banishment, true)
        && tr(&st.borg, BI_AMASSBAN) == 0
    {
        /* Mass Banishment scroll */
        return None;
    }

    /* See if he is in real danger (the donor tested this only while
     * simulating; a performed choice passed it) */
    if p1 < avoid(&st.borg) * 12 / 10 {
        return None;
    }

    /* Find a monster and calculate its danger */
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(kill.r_idx) {
            continue;
        }

        /* Check the distance */
        if crate::knowledge::distance(st.borg.c, kill.pos) > 20 {
            continue;
        }

        /* we try not to genocide uniques */
        if rf(kill.r_idx, RF_UNIQUE) {
            continue;
        }

        /* Calculate danger */
        let p = danger_one_here(st, i, true);

        /* store the danger for this type of monster */
        b_p += p;
        hit += 3;
    }

    /* normalize the value */
    let mut p2 = p1 - b_p;
    if p2 < 0 {
        p2 = 0;
    }

    /* if strain (plus a pad in case we did not know about some monsters)
     * is greater than hp, don't cast it
     */
    if (hit * 12 / 10) >= tr(&st.borg, BI_CURHP) {
        return None;
    }

    /* Penalize the strain from casting the spell */
    p2 += hit;

    /* Be more likely to use this if fighting Morgoth */
    if st.borg.near.unique >= 10 && (hit / 3 > 8) {
        p2 = p2 * 6 / 10;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if p1 > p2 && p2 <= limit(&st.borg) {
        return Some((p1 - p2, (p2, )));
    }
    /* Not worth it */
    None
}

/// This will simulate and cast the genocide spell
/// (`borg_defend_aux_genocide`).
///
/// There are two separate functions happening here.
/// 1. will genocide the race which is immediately threatening the borg.
/// 2. will genocide the race which is most dangerous on the level.  Though it
///    may not be threatening the borg right now.  It was considered to nuke
///    the escorts of a unique. But it could also be used to nuke a race if it
///    becomes too dangerous, for example a summoner called up 15-20 hounds,
///    and they must be dealt with. The first option may be called at any
///    time.  While the 2nd option is only called when the borg is in
///    relatively good health.
pub(super) fn borg_defend_aux_genocide(st: &BorgState, p1: i32) -> i32 {
    let mut notes = Notes::default();
    let scored = borg_defend_aux_genocide_score(st, p1, &mut notes);
    notes.flush_all(st);
    let Some((_, Genocide { p1, p_without_kill, b_kill_count, b_threat, tmp_genocide_target, biggest_danger, biggest_threat })) = scored else {
        return 0;
    };

    if biggest_danger != 0 {
        let mut m = b"# Banishing race '".to_vec();
        m.push(tmp_genocide_target as u8);
        m.extend_from_slice(
            format!(
                "' (qty:{}).  Danger after spell:{}",
                b_kill_count[usize::from(biggest_danger)],
                p_without_kill
            )
            .as_bytes(),
        );
        borg_note_bytes(&st.log, &m);
    }
    if biggest_threat != 0 {
        let mut m = b"# Banishing race '".to_vec();
        m.push(tmp_genocide_target as u8);
        m.extend_from_slice(
            format!(
                "' (qty:{}).  Danger from them:{}",
                b_kill_count[usize::from(biggest_threat)],
                b_threat[usize::from(biggest_threat)]
            )
            .as_bytes(),
        );
        borg_note_bytes(&st.log, &m);
    }

    /* do it! ---use scrolls first since they clutter inventory */
    if borg_read_scroll(st, st.item_val.sv_scroll_banishment)
        || borg_spell(st, BANISHMENT)
        || borg_activate_item(st, st.act.banishment)
        || borg_use_staff(st, st.item_val.sv_staff_banishment)
    {
        /* and the winner is.....*/
        borg_execute(&st.cmds, Command::MonsterSymbol(tmp_genocide_target as keycode_t));

        /* Remove this race from the borg_kill */
        for i in 1..i32::from(st.kills.nxt) {
            /* Monster (dead ones too: they read r_info[0]) */
            let r_idx = st.kills.kills[i as usize].r_idx;

            /* Our char of the monster */
            if crate::knowledge::race(r_idx).d_char != i32::from(tmp_genocide_target) {
                continue;
            }

            /* we do not genocide uniques */
            if crate::knowledge::race_flag_has(r_idx, RF_UNIQUE) {
                continue;
            }

            /* remove this monster (after the check, O20) */
            crate::borg_flow_kill::forget_after_check(&st.log, &st.cmds, &st.kills, i);
        }
    }

    /* immediate danger to borg */
    if biggest_danger != 0 {
        return p1 - p_without_kill;
    }

    /* threat to level */
    if biggest_threat != 0 {
        return b_threat[usize::from(biggest_threat)];
    }

    /* default to can't do it. */
    0
}

/// The score of `borg_defend_aux_genocide` (Track O, O3): the donor's
/// simulation of it. `None` where the donor returned 0. The notes it wrote
/// in both passes and the ones it wrote only when performing come back in
/// `notes`.
pub(super) fn borg_defend_aux_genocide_score(st: &BorgState, mut p1: i32, notes: &mut Notes) -> Option<(i32, Genocide)> {
    /* power of danger without this kill */
    let mut p_without_kill = 0;

    /* arrays based on kill's char (`UCHAR_MAX` entries, as C) */
    let mut b_kill_count = [0i32; UCHAR_MAX];
    /* current danger to the borg */
    let mut b_danger = [0i32; UCHAR_MAX];
    /* danger in general */
    let mut b_threat = [0i32; UCHAR_MAX];

    let mut total_danger_to_me = 0;

    /* C: `char`, so a race character >= 128 is negative */
    let mut tmp_genocide_target: i8 = 0;

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Normalize the p1 value.  It contains danger added from
     * regional fear and monster fear.  Which won't be counted
     * in the post-genocide checks
     */
    let (cy, cx) = (st.borg.c.y as usize, st.borg.c.x as usize);
    let region = i32::from(st.danger.fear_region[cy / 11][cx / 11]);
    if region != 0 {
        p1 -= region;
    }
    let fear = i32::from(st.danger.fear_monsters[cy][cx]);
    if fear != 0 {
        p1 -= fear;
    }

    /* Make sure I have the spell */
    let genocide_spell = borg_spell_okay_fail(&Means::of(st), BANISHMENT, fail_allowed)
        || borg_equips_item(&Means::of(st), st.act.banishment, true)
        || borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_banishment)
        || (borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_banishment).is_some());

    if !genocide_spell {
        return None;
    }

    /* Don't try it if really weak */
    if tr(&st.borg, BI_CURHP) <= 75 {
        return None;
    }

    /* two methods to calculate the threat:
     * 1. cycle each character of monsters on the level
     *    sum collective threat of each char to the player
     * 2. cycle each character of monsters on the level
     *    sum collective threat of each char in general
     */

    /* Clear previous dangers */
    let mut biggest_danger: u8 = 0;
    let mut biggest_threat: u8 = 0;

    /* start with a danger of 1 so non-dangerous (0) will not be saved */
    let mut max_threat = 1;

    /* Find a monster and calculate its danger */
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(kill.r_idx) {
            continue;
        }

        /* we try not to genocide uniques */
        if rf(kill.r_idx, RF_UNIQUE) {
            continue;
        }

        /* Calculate danger */
        /* Danger to me by this monster */
        let p = danger_one_here(st, i, true);

        /* Danger of this monster to his own grid */
        let p_threat = borg_danger_one_kill(st, kill.pos, 1, i, true, true);

        /* Our char of the monster.  This is used because genocide uses a */
        /* single char designation for selecting the kill */
        let kill_char = crate::knowledge::race(kill.r_idx).d_char as u8 as usize;

        /* total danger to me */
        total_danger_to_me += p;

        /* store the danger for this type of monster */
        /* Danger to me */
        b_danger[kill_char] += p;
        /* Danger added to level */
        b_threat[kill_char] += p_threat;

        /* Store the count of this type of monster */
        b_kill_count[kill_char] += 1;
    }

    /* Now, see which race contributes the most danger
     * both to me and danger on the level
     */
    for i in 0..UCHAR_MAX {
        /* skip the ones not found on this level */
        if b_kill_count[i] == 0 {
            continue;
        }

        /* for the race threatening me right now */
        if b_danger[i] > max_threat {
            /* track the race */
            max_threat = b_danger[i];
            biggest_danger = i as u8;

            /* note the danger with this race gone.  Note that the borg does max
             * his danger from a single monster at 2000 points.  It could be
             * much, much higher at depth 99 or so. What the borg should do is
             * recalculate the danger without considering this monster instead
             * of this hack which does not yield the true danger.
             */
            p_without_kill = total_danger_to_me - b_danger[usize::from(biggest_danger)];
        }

        /* for this race on the whole level */
        if b_threat[i] > max_threat {
            /* track the race */
            max_threat = b_threat[i];
            biggest_threat = i as u8;
        }

        /* Leave an interesting note for debugging (the donor wrote it only
         * when performing) */
        let mut m = b"# Race '".to_vec();
        m.push(i as u8);
        m.extend_from_slice(
            format!(
                "' is a threat with total danger {} from {} individuals.",
                b_threat[i], b_kill_count[i]
            )
            .as_bytes(),
        );
        notes.note_when_performing(&m);
    }

    /* This will track and decide if it is worth genociding this dangerous race
     * for the level */
    if biggest_threat != 0 {
        /* Not if I am weak (should have 400 HP really in case of a Pit) */
        if tr(&st.borg, BI_CURHP) < 375 {
            biggest_threat = 0;
        }

        /* The threat must be real */
        if b_threat[usize::from(biggest_threat)] < tr(&st.borg, BI_MAXHP) * 3 {
            biggest_threat = 0;
        }

        /* Too painful to cast it (padded to be safe in case of unknown monsters)
         */
        if (b_kill_count[usize::from(biggest_threat)] * 4) * 12 / 10 >= tr(&st.borg, BI_CURHP) {
            biggest_threat = 0;
        }

        /* Loads of monsters might be a pit, in which case, try not to nuke them
         */
        if b_kill_count[usize::from(biggest_threat)] >= 75 {
            biggest_threat = 0;
        }

        /* Do not perform in Danger */
        if p1 > avoid(&st.borg) / 5 {
            biggest_threat = 0;
        }

        /* report the danger and most dangerous race */
        if biggest_threat != 0 {
            let mut m = b"# Race '".to_vec();
            m.push(biggest_threat);
            m.extend_from_slice(
                format!(
                    "' is a real threat with total danger {} from {} individuals.",
                    b_threat[usize::from(biggest_threat)],
                    b_kill_count[usize::from(biggest_threat)]
                )
                .as_bytes(),
            );
            notes.note_bytes(&m);
        }

        /* Genociding this race would reduce the danger of the level */
        tmp_genocide_target = biggest_threat as i8;
    }

    /* Consider the immediate threat genocide */
    if biggest_danger != 0 {
        /* Too painful to cast it (padded to be safe in case of unknown monsters)
         */
        if (b_kill_count[usize::from(biggest_danger)] * 4) * 12 / 10 >= tr(&st.borg, BI_CURHP) {
            biggest_danger = 0;
        }

        /* See if he is in real danger, generally,
         * or deeper in the dungeon, conservatively,
         */
        let a = avoid(&st.borg);
        if p1 < a * 7 / 10 || (tr(&st.borg, BI_CDEPTH) > 75 && p1 < a * 6 / 10) {
            biggest_danger = 0;
        }

        /* Did this help improve my situation? */
        if p_without_kill <= (a / 2) {
            biggest_danger = 0;
        }

        /* Genociding this race would help me immediately */
        if biggest_danger != 0 {
            tmp_genocide_target = biggest_danger as i8;
        }
    }

    /* Complete the genocide routine */
    if tmp_genocide_target != 0 {
        /* Simulation for immediate danger */
        if biggest_danger != 0 {
            return Some((p1 - p_without_kill, Genocide { p1, p_without_kill, b_kill_count, b_threat, tmp_genocide_target, biggest_danger, biggest_threat }));
        }

        /* Simulation for threat to level */
        if biggest_threat != 0 {
            return Some((b_threat[usize::from(biggest_threat)], Genocide { p1, p_without_kill, b_kill_count, b_threat, tmp_genocide_target, biggest_danger, biggest_threat }));
        }

        /* A target is always the biggest threat or the biggest danger, so
         * the donor's simulation never went past this point. */
    }

    /* default to can't do it. */
    None
}

/// This will cast the genocide spell on Hounds and other really nasty guys
/// like Ainur, Demons, Dragons and Liches at the beginning of each level or
/// when they get too numerous (`borg_defend_aux_genocide_nasties`). The
/// acceptable numbers are `borg_nasties_limit[]`; the list is
/// `borg_nasties[7] = "ZAVULWD"`.
pub(super) fn borg_defend_aux_genocide_nasties(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (b_i, ))) = borg_defend_aux_genocide_nasties_score(st, p1) else {
        return 0;
    };

    let b = b_i as usize;
    let nasty = st.kills.nasties[b];

    /* Note it */
    let mut m = b"# Banishing nasties '".to_vec();
    m.push(nasty);
    m.extend_from_slice(format!("' (qty:{}).", st.kills.nasties_count[b]).as_bytes());
    borg_note_bytes(&st.log, &m);

    /* Execute -- Nice pun*/
    if borg_activate_item(st, st.act.banishment)
        || borg_use_staff(st, st.item_val.sv_staff_banishment)
        || borg_spell(st, BANISHMENT)
    {
        /* and the winner is.....*/
        borg_execute(&st.cmds, Command::MonsterSymbol(keycode_t::from(st.kills.nasties[b])));

        /* set the count to not do it again */
        borg_record(&st.cmds, Record::NastiesBanished(b));

        /* Remove this race from the borg_kill */
        for i in 1..i32::from(st.kills.nxt) {
            /* Monster (dead ones too: they read r_info[0]) */
            let r_idx = st.kills.kills[i as usize].r_idx;

            /* Our char of the monster */
            if crate::knowledge::race(r_idx).d_char != i32::from(st.kills.nasties[b]) {
                continue;
            }

            /* remove this monster (after the check, O20) */
            crate::borg_flow_kill::forget_after_check(&st.log, &st.cmds, &st.kills, i);
        }

        return 10;
    }

    /* default to can't do it. */
    0
}

/// The score of `borg_defend_aux_genocide_nasties` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_genocide_nasties_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, ))> {
    let mut b_i: i32 = -1;

    /* Not if I am weak */
    if tr(&st.borg, BI_CURHP) < (tr(&st.borg, BI_MAXHP) * 7 / 10) || tr(&st.borg, BI_CURHP) < 250 {
        return None;
    }

    /* only do it when Hounds start to show up, */
    if tr(&st.borg, BI_CDEPTH) < 25 {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Do not perform in Danger */
    if p1 > avoid(&st.borg) / 4 {
        return None;
    }

    let genocide_spell = borg_spell_okay_fail(&Means::of(st), BANISHMENT, 35)
        || borg_equips_item(&Means::of(st), st.act.banishment, true)
        || borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_banishment);

    if !genocide_spell {
        return None;
    }

    /* Find the numerous nasty in order of nastiness */
    for i in 0..usize::from(st.kills.nasties_num) {
        if st.kills.nasties_count[i] >= st.kills.nasties_limit[i] {
            b_i = i as i32;
        }
    }

    /* Nothing good to Genocide */
    if b_i == -1 {
        return None;
    }
    Some((10, (b_i, )))
}

/// The kill's danger to the Borg's grid for the banishment notes:
/// `borg_danger_one_kill(borg.c.y, borg.c.x, 1, ag->kill, true, full)`,
/// where `ag` is the grid the kill is on (C bug: not always kill `i`).
pub(super) fn banish_note(st: &BorgState, kill_idx: crate::borg_types::KillIdx, full_damage: bool, what: &str) {
    let kill = st.kills.kills[kill_idx.ix()];
    let ag_kill = i32::from(grid(&st.cave, kill.pos).kill);
    let d = danger_one_here(st, ag_kill, full_damage);
    let mut m = format!("# Banishing Evil: ({},{}): ", kill.pos.y, kill.pos.x).into_bytes();
    m.extend_from_slice(borg_race_name(kill.r_idx).to_bytes());
    m.extend_from_slice(format!(", danger {}. {}", d, what).as_bytes());
    borg_note_bytes(&st.log, &m);
}

/// The second pass of `borg_defend_aux_banishment`: note each monster in
/// view, and forget each booted one at once, as the donor did. The next
/// monster's note reads the grid the forgetting cleared, and its danger
/// reads the monsters on the grids around it (#564 review).
pub(super) fn boot_evil(st: &mut BorgState) {
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(kill.r_idx) {
            continue;
        }

        /* Check the LOS */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        if !borg_projectable(st, loc { y: cy, x: cx }, kill.pos) {
            continue;
        }

        /* Note who gets considered */
        banish_note(st, crate::borg_types::KillIdx(i as u16), false, "is considered.");

        /* Non evil monsters*/
        if !rf(kill.r_idx, RF_EVIL) {
            /* Note who gets to stay */
            banish_note(st, crate::borg_types::KillIdx(i as u16), false, "Stays (not evil).");
            continue;
        }

        /* Unique Monster in good health*/
        if rf(kill.r_idx, RF_UNIQUE) && kill.injury > 60 {
            /* Note who gets to stay */
            let what = format!("Unique not considered: Injury {}.", kill.injury);
            banish_note(st, crate::borg_types::KillIdx(i as u16), false, &what);
            continue;
        }

        /* Monsters in walls cant be booted */
        if !borg_cave_floor_bold(&st.cave, &st.game, kill.pos) {
            /* Note who gets banished */
            banish_note(st, crate::borg_types::KillIdx(i as u16), true, "Stays (in wall).");
            continue;
        }

        /* Note who gets banished */
        banish_note(st, crate::borg_types::KillIdx(i as u16), true, "Booted.");
        borg_delete_kill(st, i);
    }
}

/// Remove Evil guys within LOS.  The Priest Spell
/// (`borg_defend_aux_banishment`).
pub(super) fn borg_defend_aux_banishment(st: &mut BorgState, p1: i32) -> i32 {
    let Some((value, (using_artifact, ))) = borg_defend_aux_banishment_score(st, p1) else {
        return 0;
    };

    /* The donor's second pass scanned the monsters again, noting each one
     * in view and deleting the booted ones, then cast. Its sums only fed
     * the value it returned, which the caller ignores. Each booted monster
     * is forgotten at once, as the donor did: the next monster's note reads
     * the cleared grid, and its danger reads the monsters on the grids
     * around it (#564 review: a record would leave a booted monster
     * blocking a corridor in that danger). */
    boot_evil(st);

    /* attempt the banish */
    if using_artifact && borg_activate_item(st, st.act.loskill) {
        return value;
    }
    if borg_spell(st, BANISH_EVIL) {
        return value;
    }
    0
}

/// The score of `borg_defend_aux_banishment` (Track O, O3): the donor's
/// simulation of it. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_banishment_score(st: &BorgState, mut p1: i32) -> Option<(i32, (bool, ))> {
    let mut fail_allowed = 15;
    let mut banished_monsters = 0;

    let a = avoid(&st.borg);

    /* Only tell away if scared */
    if p1 < a / 10 {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    if p1 > a * 4 {
        fail_allowed -= 10;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* The stock Borg reads the item counts (`borg.has`) at the index of
     * the current hit points here (#502) */
    let hp = if cfg!(feature = "vanilla-angband") { st.borg.has.get(BI_CURHP as usize).copied().unwrap_or(0) } else { st.borg.tr(BI_CURHP) };
    let using_artifact = borg_equips_item(&Means::of(st), st.act.loskill, true) && hp > 100;

    if !using_artifact && !borg_spell_okay_fail(&Means::of(st), BANISH_EVIL, fail_allowed) {
        return None;
    }

    /* reset initial danger */
    p1 = 1;

    /* Two passes to determine exact danger */
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* Check the LOS */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        if !borg_projectable(st, loc { y: cy, x: cx }, kill.pos) {
            continue;
        }

        /* Calculate danger of who is left over */
        p1 += danger_one_here(st, i, true);
    }

    /* Set P2 to be P1 and subtract the danger from each monster
     * which will be booted.  Non booted monsters won't decrement
     * the p2
     */
    let mut p2 = p1;

    /* Pass two -- Find a monster and calculate its danger */
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(kill.r_idx) {
            continue;
        }

        /* Check the LOS */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        if !borg_projectable(st, loc { y: cy, x: cx }, kill.pos) {
            continue;
        }

        /* Non evil monsters*/
        if !rf(kill.r_idx, RF_EVIL) {
            continue;
        }

        /* Unique Monster in good health*/
        if rf(kill.r_idx, RF_UNIQUE) && kill.injury > 60 {
            continue;
        }

        /* Monsters in walls cant be booted */
        if !borg_cave_floor_bold(&st.cave, &st.game, kill.pos) {
            continue;
        }

        /* Count */
        banished_monsters += 1;

        /* Calculate danger of who is left over */
        p2 -= danger_one_here(st, i, true);
    }

    /* p2 is the danger after all the bad guys are removed. */
    /* no negatives */
    if p2 <= 0 {
        p2 = 0;
    }

    /* No monsters get booted */
    if banished_monsters == 0 {
        p2 = 9999;
    }

    /* Try not to cast this against Morgy/Sauron */
    if st.borg.near.unique >= 10 && tr(&st.borg, BI_CURHP) > 250 && tr(&st.borg, BI_CDEPTH) == 99 {
        p2 = 9999;
    }
    if st.borg.near.unique >= 10 && tr(&st.borg, BI_CURHP) > 350 && tr(&st.borg, BI_CDEPTH) == 100 {
        p2 = 9999;
    }

    /* check to see if I am left better off */
    if p1 > p2 && p2 <= limit(&st.borg) {
        /* Simulation */
        return Some((p1 - p2, (using_artifact, )));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A corridor east of the Borg, walled on both sides: an evil cave
    /// spider beside the Borg, and an evil fast dog behind it, which can
    /// reach the Borg only through the spider's grid.
    fn corridor() -> BorgState {
        let evil = |k: &mut crate::knowledge::Knowledge| {
            let f = (crate::headers::list_mon_race_flags_h::RF_EVIL - 1) as usize;
            for r in [1, 2] {
                k.races[r].flags[f / 8] |= 1 << (f % 8);
            }
        };
        let mut st = crate::test_state::warrior_in_a_room_knowing(evil, |_| {});
        let c = st.borg.c;
        for dx in 1..=2 {
            for dy in [-1, 1] {
                st.cave.grid_mut(loc { x: c.x + dx, y: c.y + dy }).feat = crate::headers::list_terrain_h::FEAT_GRANITE as u8;
            }
        }
        let mut monster = |i: usize, r: u16, at: loc, speed: u8| {
            let k = &mut st.kills.kills[i];
            *k = crate::borg_flow_kill::BorgKill { r_idx: crate::borg_types::RaceIdx(r), pos: at, speed: speed, awake: true, ..crate::borg_flow_kill::BorgKill::BLANK };
            st.cave.grid_mut(at).kill = i as u8;
        };
        monster(1, 2, loc { x: c.x + 1, y: c.y }, 120);
        monster(2, 1, loc { x: c.x + 2, y: c.y }, 130);
        st.kills.cnt = 2;
        st.kills.nxt = 3;
        st
    }

    /// Banish Evil forgets each booted monster at once, as the donor did
    /// (#564 review): the spider's forgetting is noted before the dog's
    /// notes, and the dog's "Booted." danger is the one with the spider
    /// gone, which differs from the one with the spider blocking.
    #[test]
    fn banish_evil_forgets_a_booted_monster_before_the_next_note() {
        let blocked = danger_one_here(&corridor(), 2, true);
        assert!(crate::knowledge::race_flag_has(crate::borg_types::RaceIdx(2), crate::headers::list_mon_race_flags_h::RF_EVIL));
        let open = {
            let mut st = corridor();
            crate::borg_flow_kill::borg_delete_kill(&mut st, 1);
            danger_one_here(&st, 2, true)
        };
        assert_ne!(open, blocked, "the corridor must make the dog's danger depend on the spider");

        let mut st = corridor();
        let before = st.log.pending().len();
        boot_evil(&mut st);
        let notes = st.log.pending()[before..].to_vec();
        let at = |prefix: &str| notes.iter().position(|n| n.starts_with(prefix)).unwrap_or_else(|| panic!("no {prefix:?} in {notes:?}"));
        let forgot_spider = at("# Forgetting a monster 'cave spider'");
        let dog_first = notes.iter().position(|n| n.contains("Grip")).expect("the dog is noted");
        assert!(forgot_spider < dog_first, "{notes:?}");
        let dog_booted = notes.iter().position(|n| n.contains("Grip") && n.ends_with("Booted.")).expect("the dog is booted");
        assert!(notes[dog_booted].ends_with(&format!("danger {open}. Booted.")), "{notes:?}");
        assert_eq!(st.kills.cnt, 0);
    }
}
