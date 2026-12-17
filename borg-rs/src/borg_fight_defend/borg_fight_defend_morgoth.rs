//! The defences against Morgoth: teleport him away, banish around him, light his room; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Try to get rid of all of the monsters while I build my Sea of Runes
/// (`borg_defend_aux_tele_away_morgoth`).
pub(super) fn borg_defend_aux_tele_away_morgoth(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_defend_aux_tele_away_morgoth_score(st, &mut sc);
    /* The target the donor read back from `borg_target_loc` (O20). */
    let target = sc.end_performing(st).unwrap_or(st.projection.target_loc);
    let Some((p2, ())) = scored else {
        return 0;
    };
    let _ = p2;

    /* Log the Path for Debug */
    borg_log_spellpath(st, target);

    /* (the donor logged its Teleport Other list here; the list was
     * always empty at this point) */

    borg_note(&st.log, "# Attempting to cast T.O. for depth 100.");

    /* Cast the spell */
    if borg_spell(st, TELEPORT_OTHER)
        || borg_activate_item(st, st.act.tele_other)
        || borg_aim_wand(st, st.item_val.sv_wand_teleport_away)
    {
        /* Use target */
        borg_execute(&st.cmds, Command::UseTarget);

        /* Set our shooting flag */
        borg_record(&st.cmds, Record::SuccessfulTarget(-1));

        /* Value */
        return p2;
    }

    0
}

/// The score of `borg_defend_aux_tele_away_morgoth` (Track O, O3): the donor's simulation of it, over
/// a target list of its own. The donor filled the live list (`borg_temp_*`)
/// and left it filled or reset; that is recorded in `sc` and written back.
/// `None` where the donor returned 0.
pub(super) fn borg_defend_aux_tele_away_morgoth_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, ())> {
    let fail_allowed = 40;

    /* Only if on level 100 */
    if tr(&st.borg, BI_CDEPTH) != 100 {
        return None;
    }

    /* Not if Morgoth is not on this level */
    if !st.borg.near.morgoth {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Do I have the T.O. spell? */
    if !borg_spell_okay_fail(&Means::of(st), TELEPORT_OTHER, fail_allowed) {
        return None;
    }

    /* Do I have the Glyph spell? No good to use TO if I cant build the sea of
     * runes */
    if tr(&st.borg, BI_AGLYPH) < 10 {
        return None;
    }

    /* No Teleport Other if surrounded */
    let mut notes = Notes::default();
    let surrounded = borg_surrounded_notes(st, &mut notes);
    sc.add_notes(notes);
    if surrounded {
        return None;
    }

    /* (see borg_defend_aux_tele_away about borg_temp_n) */

    /* Nobody around so dont worry */
    if st.kills.cnt == 0 {
        return None;
    }

    /* Reset list (the donor's live list; see TempList) */
    let mut targets: Vec<(i32, i32)> = Vec::new();

    /* Find "nearby" monsters */
    for i in 0..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* Require current knowledge */
        if borg_timer(&st.borg, kill.when) > 2 {
            continue;
        }

        /* Get grid */
        let ag = grid(&st.cave, kill.pos);

        /* Never shoot off-screen */
        if ag.info & BORG_OKAY == 0 {
            continue;
        }

        /* Never shoot through walls */
        if ag.info & BORG_VIEW == 0 {
            continue;
        }

        /* Check the distance XXX XXX XXX */
        if crate::knowledge::distance(st.borg.c, kill.pos) > max_range() {
            continue;
        }

        /* Check the LOS */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        if !borg_projectable(st, loc { y: cy, x: cx }, kill.pos) {
            continue;
        }

        /* Save the location (careful) */
        targets.push((i32::from(kill.pos.y as u8), i32::from(kill.pos.x as u8)));
    }

    /* No destinations */
    if targets.is_empty() {
        sc.events.push(FightEvent::TempList(targets));
        return None;
    }

    /* choose then target a bad guy or several
     * If left as bolt, he targets the single most nasty guy.
     * If left as beam, he targets the collection of monsters.
     */
    let mut p2 =
        borg_launch_bolt_score_on(st, sc, &targets, 0, 50, BORG_ATTACK_AWAY_ALL_MORGOTH as i32, max_range(), 0);

    /* Normalize the value a bit */
    if p2 > 1000 {
        p2 = 1000;
    }

    /* Reset list */
    sc.events.push(FightEvent::TempList(Vec::new()));

    /* Return a good score to make him do it */
    Some((p2, ()))
}

/// Try to get rid of all of the monsters while I build my Sea of Runes
/// (`borg_defend_aux_banishment_morgoth`).
pub(super) fn borg_defend_aux_banishment_morgoth(st: &BorgState) -> i32 {
    let Some((_, (count, ))) = borg_defend_aux_banishment_morgoth_score(st) else {
        return 0;
    };

    borg_note(&st.log,
        &format!("# Attempting to cast Banishment for depth 100.  {} monsters ", count),
    );

    /* Cast the spell */
    if borg_spell(st, MASS_BANISHMENT) || borg_spell(st, BANISH_EVIL) {
        /* Remove this race from the borg_kill */
        for i in 0..i32::from(st.kills.nxt) {
            /* Monster */
            let r_idx = st.kills.kills[i as usize].r_idx;

            /* dead monsters or "player ghosts" */
            if r_idx == crate::borg_types::RaceIdx(0) || is_ghost(r_idx) {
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
        return 1000;
    }

    0
}

/// The score of `borg_defend_aux_banishment_morgoth` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_banishment_morgoth_score(st: &BorgState) -> Option<(i32, (i32, ))> {
    let fail_allowed = 50;

    /* Not if Morgoth is not on this level */
    if !st.borg.near.morgoth {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* (C has a disabled "#if 0" glyph count here) */

    let banish_evil = borg_spell_okay_fail(&Means::of(st), BANISH_EVIL, fail_allowed);
    let banishment = borg_spell_okay_fail(&Means::of(st), MASS_BANISHMENT, fail_allowed);

    /* Do I have the spell? (Banish Evil) */
    if !banishment && !banish_evil {
        return None;
    }

    /* Nobody around so dont worry */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if st.kills.cnt == 0 {
        return None;
    }

    /* Find "nearby" monsters */
    let mut count = 0;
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

        /* Require current knowledge */
        if borg_timer(&st.borg, kill.when) > 2 {
            continue;
        }

        /* Never try on non-evil guys if doing banish evil */
        if banish_evil && !banishment && !rf(kill.r_idx, RF_EVIL)
        {
            continue;
        }

        /* Check the distance  */
        if crate::knowledge::distance(st.borg.c, kill.pos) > max_range() {
            continue;
        }

        /* Monster must be LOS */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        if !borg_projectable(st, loc { y: cy, x: cx }, kill.pos) {
            continue;
        }

        /* Count the number of monsters too close double*/
        if crate::knowledge::distance(st.borg.c, kill.pos) <= 7 {
            count += 1;
        }

        /* Count the number of monster on screen */
        count += 1;
    }

    /* No destinations */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if count <= 7 {
        return None;
    }

    /* Return a good score to make him do it */
    Some((1500, (count, )))
}

/// Sometimes the borg will not fire on Morgoth as he approaches while
/// tunneling through rock (`borg_defend_aux_light_morgoth`).  The borg
/// still remembers and assumes that the rock is unknown grid.
pub(super) fn borg_defend_aux_light_morgoth(st: &BorgState) -> i32 {
    let Some((_, (best, ))) = borg_defend_aux_light_morgoth_score(st) else {
        return 0;
    };

    borg_note(&st.log, &format!("# Attempting to Illuminate a Pathway to ({}, {})", best.y, best.x));

    /* Target Morgoth Grid */
    let _ = borg_target(st, best, false);

    /* Cast the spell */
    if borg_spell(st, SPEAR_OF_LIGHT)
        || borg_spell(st, CLAIRVOYANCE)
        || borg_spell(st, FUME_OF_MORDOR)
    {
        /* Select the target */
        borg_execute(&st.cmds, Command::UseTarget);

        /* Value */
        return 200;
    }

    0
}

/// The score of `borg_defend_aux_light_morgoth` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_light_morgoth_score(st: &BorgState) -> Option<(i32, (loc, ))> {
    let fail_allowed = 50;
    /* C leaves `best` uninitialised; it is only read after a simulation of
     * the same state found Morgoth (count > 0), which sets it */
    let mut best = loc { x: 0, y: 0 };
    let mut count = 0;

    /* Only if on level 100 and in a sea of runes */
    if !st.borg.morgoth_position {
        return None;
    }

    /* Not if Morgoth is not on this level */
    if !st.borg.near.morgoth {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Do I have the spell? */
    if !borg_spell_okay_fail(&Means::of(st), SPEAR_OF_LIGHT, fail_allowed)
        && !borg_spell_okay_fail(&Means::of(st), CLAIRVOYANCE, fail_allowed)
        && !borg_spell_okay_fail(&Means::of(st), FUME_OF_MORDOR, fail_allowed)
    {
        return None;
    }

    /* Nobody around so dont worry */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if st.kills.cnt == 0 {
        return None;
    }

    /* Find "nearby" monsters */
    for i in 1..i32::from(st.kills.nxt) {
        /* Monster */
        let kill = &st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* Skip non- Morgoth monsters */
        if u32::from(kill.r_idx.0) != st.borg.id.morgoth {
            continue;
        }

        /* Require current knowledge */
        if borg_timer(&st.borg, kill.when) > 2 {
            continue;
        }

        /* Acquire location */
        let x = kill.pos.x;
        let y = kill.pos.y;

        /* Check the distance  */
        if crate::knowledge::distance(st.borg.c, kill.pos) > max_range() {
            continue;
        }
        if crate::knowledge::distance(st.borg.c, kill.pos) <= 5 {
            continue;
        }

        /* We want at least one dark spot on the path */
        if !borg_projectable_dark(&st.cave, st.borg.c, loc { y: y, x: x }) {
            continue;
        }

        /* Count Morgoth so I try the spell */
        count += 1;
        best.y = y;
        best.x = x;
    }

    /* No destinations */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if count <= 0 {
        return None;
    }

    /* Return a good score to make him do it */
    Some((500, (best, )))
}
