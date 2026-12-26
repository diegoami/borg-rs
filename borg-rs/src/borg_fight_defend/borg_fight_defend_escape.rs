//! Getting monsters away or out of sight: teleport other, teleport level, invisibility, light beam, panel shift, resting; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Try to get rid of all of the non-uniques around so you can go at it
/// 'mano-e-mano' with the unique. Teleport Other
/// (`borg_defend_aux_tele_away`).
pub(super) fn borg_defend_aux_tele_away(st: &BorgState, p1: i32) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_defend_aux_tele_away_score(st, &mut sc, p1);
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

    /* Reset list */
    borg_record(&st.cmds, Record::TempList(Vec::new()));

    /* Cast the spell */
    if borg_spell(st, TELEPORT_OTHER)
        || borg_activate_item(st, st.act.tele_other)
        || borg_aim_wand(st, st.item_val.sv_wand_teleport_away)
        /* the stock Borg has no Teleport Other rod here (#502) */
        || (!cfg!(feature = "vanilla-angband") && borg_zap_rod(st, st.item_val.sv_rod_teleport_other))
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

/// The score of `borg_defend_aux_tele_away` (Track O, O3): the donor's simulation of it, over
/// a target list of its own. The donor filled the live list (`borg_temp_*`)
/// and left it filled or reset; that is recorded in `sc` and written back.
/// `None` where the donor returned 0.
pub(super) fn borg_defend_aux_tele_away_score(st: &BorgState, sc: &mut FightScratch, p1: i32) -> Option<(i32, ())> {
    let mut fail_allowed = 50;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    let a = avoid(&st.borg);

    /* Only tport monster away if scared or getting low on mana */
    if st.borg.near.unique != 0 {
        if p1 < a * 7 / 10 && tr(&st.borg, BI_CURSP) > 30 {
            return None;
        }
    } else if p1 < a * 5 / 10 && tr(&st.borg, BI_CURSP) > 30 {
        return None;
    }

    /* No real Danger to speak of */
    if p1 < a * 4 / 10 {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    if p1 > a * 3 {
        fail_allowed -= 10;
    } else if p1 > a * 2 {
        /* scary */
        fail_allowed -= 5;
    }
    /* The stock Borg has a third branch, "a little scary" (p1 > a * 5 / 2):
     * +5. It can never run, since it follows p1 <= a * 2, so the vanilla
     * build needs no gate for it (#502, PR #505 review). */

    /* do I have the ability? */
    let spell_ok = borg_spell_okay_fail(&Means::of(st), TELEPORT_OTHER, fail_allowed)
        || borg_equips_item(&Means::of(st), st.act.tele_other, true)
        || (borg_slot(&Means::of(st), TV_WAND as i32, st.item_val.sv_wand_teleport_away).is_some() && {
            let s = borg_slot(&Means::of(st), TV_WAND as i32, st.item_val.sv_wand_teleport_away).expect("found just above");
            st.items.items[s.ix()].pval != 0
        })
        || (!cfg!(feature = "vanilla-angband") && borg_equips_rod(&Means::of(st), st.item_val.sv_rod_teleport_other));

    if !spell_ok {
        return None;
    }

    /* No Teleport Other if surrounded */
    let mut notes = Notes::default();
    let surrounded = borg_surrounded_notes(st, &mut notes);
    sc.add_notes(notes);
    if surrounded {
        return None;
    }

    /* Borg_temp_n temporarily stores several things.
     * Some of the borg_attack() sub-routines use these numbers,
     * which would have been filled in borg_attack().
     * Since this is a defense maneuver which will move into
     * and borrow some of the borg_attack() subroutines, we need
     * to make sure that the borg_temp_n arrays are properly
     * filled.  Otherwise, the borg will attempt to consider
     * these grids which were left filled by some other routine.
     * Which was probably a flow routine which stored about 200
     * grids into the array.
     * Any change in inclusion/exclusion criteria for filling this
     * array in borg_attack() should be included here also.
     */
    /* Nobody around so don't worry */
    if st.kills.cnt == 0 {
        return None;
    }

    /* Reset list (the donor's live list; see TempList) */
    let mut targets: Vec<(i32, i32)> = Vec::new();

    /* Find "nearby" monsters */
    for i in 1..i32::from(st.kills.nxt) {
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
        if u32::from(ag.feat) >= FEAT_RUBBLE && u32::from(ag.feat) <= FEAT_PERM {
            continue;
        }

        /* Check the distance XXX XXX XXX */
        if crate::knowledge::distance(st.borg.c, kill.pos) > max_range() {
            continue;
        }

        /* Save the location (careful) */
        targets.push((i32::from(kill.pos.y as u8), i32::from(kill.pos.x as u8)));
    }

    /* No targets for me. */
    if targets.is_empty() {
        sc.events.push(FightEvent::TempList(targets));
        return None;
    }

    /* choose, then target a bad guy.
     * Damage will be the danger to my grid which the monster creates.
     * We are targeting the single most dangerous monster.
     * p1 will be the original danger. p2 is how much p1 is reduced by
     * the teleported monsters. ie:  if we are fighting only a single monster
     * is generating 500 danger and we target him, then p2 _should_
     * end up 500, since p1 - his danger is 500-0. If we are fighting two guys
     * each creating 500 danger, then p2 will be 500, since 1000-500 = 500.
     */
    let p2 = borg_launch_bolt_score_on(st, sc, &targets, 0, p1, BORG_ATTACK_AWAY_ALL as i32, max_range(), 0);
    if p2 <= 0 {
        /* the donor left its list filled */
        sc.events.push(FightEvent::TempList(targets));
        return None;
    }

    /* check to see if I am left better off */
    /* Reset list */
    sc.events.push(FightEvent::TempList(Vec::new()));

    if p2 != 0 && p2 > avoid(&st.borg) / 2 {
        /* Simulation */
        Some((p2, ()))
    } else {
        None
    }
}

/// Teleport Level, priest and mage spells.  Death is right around the
/// corner, Get off the level now (`borg_defend_aux_teleportlevel`).
pub(super) fn borg_defend_aux_teleportlevel(st: &BorgState, p1: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    /* Cast the spell */
    if borg_spell(st, TELEPORT_LEVEL) {
        /* Must make a new Sea too */
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NeedsNewSea);
        return 500;
    }

    /* The donor then fell through into its simulation, which draws landing
     * samples and may note, and returned 0. */
    let mut notes = Notes::default();
    let _ = borg_defend_aux_teleportlevel_score(st, p1, &mut notes, rng);
    notes.flush_all(st);
    0
}

/// The score of `borg_defend_aux_teleportlevel` (Track O, O3): the donor's
/// simulation of it. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_teleportlevel_score(st: &BorgState, p1: i32, notes: &mut Notes, rng: &mut dyn crate::rng::Draw) -> Option<(i32, ())> {
    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* See if he is in real danger */
    if p1 < avoid(&st.borg) * 2 {
        return None;
    }

    /* Borg_defend() is called before borg_escape().  He may have some
     * easy ways to escape (teleport scroll) but he may attempt this spell
     * of this spell instead of using the scrolls.
     * Note that there will be some times when it is better for
     * the borg to use this instead of Teleport;  too
     * often he will die out-of-the-frying-pan-into-the-fire.
     * So we have him to a quick check on safe landing zones.
     */

    /* Use teleport scrolls instead if safe to land */
    if (tr(&st.borg, BI_ATELEPORT) != 0 || tr(&st.borg, BI_ATELEPORTLVL) != 0)
        && tr(&st.borg, BI_ISBLIND) == 0
        && tr(&st.borg, BI_ISCONFUSED) == 0
        && borg_caution_teleport_notes(st, 65, 2, notes, rng)
    {
        return None;
    }

    /* Use teleport staff instead if safe to land */
    if tr(&st.borg, BI_AESCAPE) >= 2 && borg_caution_teleport_notes(st, 65, 2, notes, rng) {
        return None;
    }

    /* capable of casting the spell */
    if !borg_spell_okay_fail(&Means::of(st), TELEPORT_LEVEL, 55) {
        return None;
    }

    /* Try not to cast this against special uniques */
    if st.borg.near.morgoth || (st.borg.near.unique >= 1 && st.borg.status.anti_summon) {
        return None;
    }

    /* Simulation */
    Some((p1, ()))
}

/// Detect Inviso/Monsters (`borg_defend_aux_inviso`). Used only if I am hit
/// by an unseen guy. Casts detect invis.
pub(super) fn borg_defend_aux_inviso(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_defend_aux_inviso_score(st, p1) else {
        return 0;
    };

    /* smoke em if you got em */
    /* short time */
    /* snap shot */
    if borg_spell_fail(st, REVEAL_MONSTERS, fail_allowed)
        || borg_spell_fail(st, DETECTION, fail_allowed)
        || borg_read_scroll(st, st.item_val.sv_scroll_detect_invis)
        || borg_use_staff(st, st.item_val.sv_staff_detect_invis)
        || borg_use_staff(st, st.item_val.sv_staff_detect_evil)
        || borg_activate_item(st, st.act.detect_invis)
        || borg_activate_item(st, st.act.tmd_sinvis)
        || borg_activate_item(st, st.act.tmd_esp)
        || borg_activate_item(st, st.act.detect_evil)
    {
        /* hack, actually a snap shot, no ignition message */
        borg_record(&st.cmds, Record::SeeInv(3000));
        return 10;
    }
    if borg_quaff_potion(st, st.item_val.sv_potion_detect_invis) {
        borg_record(&st.cmds, Record::SeeInv(18000));
        borg_record(&st.cmds, Record::NoRestPrep(18000));
        return 10;
    }
    /* long time */
    if borg_spell_fail(st, SENSE_INVISIBLE, fail_allowed) {
        borg_record(&st.cmds, Record::SeeInv(30000));
        borg_record(&st.cmds, Record::NoRestPrep(16000));
        return 10;
    }

    /* ah crap, I guess I won't be able to see them */
    0
}

/// The score of `borg_defend_aux_inviso` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_inviso_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, ))> {
    let fail_allowed = 25;

    /* no need */
    if tr(&st.borg, BI_ISFORGET) != 0
        || tr(&st.borg, BI_ISBLIND) != 0
        || tr(&st.borg, BI_ISCONFUSED) != 0
        || st.borg.see_inv != 0
    {
        return None;
    }

    /* not recent */
    if borg_timer(&st.borg, st.borg.need_see_invis) > 45 {
        return None;
    }

    /* too dangerous to cast */
    if p1 > avoid(&st.borg) * 2 {
        return None;
    }

    /* Do I have anything that will work? */
    if borg_slot(&Means::of(st), TV_POTION as i32, st.item_val.sv_potion_detect_invis).is_none()
        && borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_detect_invis).is_none()
        && !borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_detect_invis)
        && !borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_detect_evil)
        && !borg_spell_okay_fail(&Means::of(st), SENSE_INVISIBLE, fail_allowed)
        && !borg_spell_okay_fail(&Means::of(st), DETECTION, fail_allowed)
        && !borg_spell_okay_fail(&Means::of(st), REVEAL_MONSTERS, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.detect_invis, true)
        && !borg_equips_item(&Means::of(st), st.act.tmd_sinvis, true)
        && !borg_equips_item(&Means::of(st), st.act.tmd_esp, true)
        && !borg_equips_item(&Means::of(st), st.act.detect_evil, true)
    {
        return None;
    }

    /* Darkness */
    if dark_here(&st.borg, &st.cave) {
        return None;
    }

    /* No real value known, but lets cast it to find the bad guys. */
    Some((10, (fail_allowed, )))
}

/// Light Beam to spot lurkers (`borg_defend_aux_lbeam`). Used only if I am
/// hit by an unseen guy. Lights up a hallway.
pub(super) fn borg_defend_aux_lbeam(st: &BorgState, p1: i32) -> i32 {
    let Some((_, ())) = borg_defend_aux_lbeam_score(st, p1) else {
        return 0;
    };

    /* if in a hallway call the Light Beam routine */
    if borg_light_beam(st) {
        return 10;
    }
    0
}

/// The score of `borg_defend_aux_lbeam` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_lbeam_score(st: &BorgState, p1: i32) -> Option<(i32, ())> {
    let mut hallway = false;
    let x = st.borg.c.x;
    let y = st.borg.c.y;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Light Beam section to spot non seen guys */
    /* not recent, don't bother */
    if borg_timer(&st.borg, st.borg.need_see_invis) < 48 {
        return None;
    }

    let floor = |dy: i32, dx: i32| borg_cave_floor_bold(&st.cave, &st.game, loc { y: y + dy, x: x + dx });

    /* Check to see if I am in a hallway */
    /* Case 1a: north-south corridor */
    if floor(-1, 0)
        && floor(1, 0)
        && !floor(0, -1)
        && !floor(0, 1)
        && !floor(1, -1)
        && !floor(1, 1)
        && !floor(-1, -1)
        && !floor(-1, 1)
    {
        /* ok to light up */
        hallway = true;
    }

    /* Case 1b: east-west corridor */
    if floor(0, -1)
        && floor(0, 1)
        && !floor(-1, 0)
        && !floor(1, 0)
        && !floor(1, -1)
        && !floor(1, 1)
        && !floor(-1, -1)
        && !floor(-1, 1)
    {
        /* ok to light up */
        hallway = true;
    }

    /* Case 1aa: north-south doorway */
    if floor(-1, 0) && floor(1, 0) && !floor(0, -1) && !floor(0, 1) {
        /* ok to light up */
        hallway = true;
    }

    /* Case 1ba: east-west doorway */
    if floor(0, -1) && floor(0, 1) && !floor(-1, 0) && !floor(1, 0) {
        /* ok to light up */
        hallway = true;
    }

    /* not in a hallway */
    if !hallway {
        return None;
    }

    /* Make sure I am not in too much danger (the donor tested this only
     * while simulating; a performed choice passed it) */
    if p1 > (avoid(&st.borg) * 3) / 4 {
        return None;
    }

    /* test the beam function */
    if borg_light_beam_dir(st).is_none() {
        return None;
    }

    /* return some value */
    Some((10, ()))
}

/// The keys and note of a panel shift "as a precaution", with the time
/// mark (one of the four copied blocks of `borg_defend_panel_shift`).
pub(super) fn shift_as_precaution(cmds: &crate::borg_execute::CommandLog, log: &crate::borg_io::NoteLog, now: crate::borg::BorgTime, dir: Dir) {
    /* Send action (view panel info) */
    borg_execute(cmds, Command::LocatePanel(dir));
    borg_note(log, "# Shifted panel as a precaution.");
    /* Mark the time to avoid loops */
    crate::borg_execute::borg_record(cmds, crate::borg_execute::Record::ShiftedPanel(now));
    /* Leave the panel shift mode */
    borg_execute(cmds, Command::Escape);
}

/// Shift the panel to locate offscreen monsters
/// (`borg_defend_panel_shift`).
pub(super) fn borg_defend_panel_shift(st: &BorgState) -> bool {
    let mut dir = Dir(0);

    let mut panel_num_x = 1;
    let mut panel_num_y = 1;

    let term = st.game.term();
    let pos_on_panel_x = st.borg.c.x - term.offset_x;
    let pos_on_panel_y = st.borg.c.y - term.offset_y;

    /* no need */
    if !st.borg.need_shift_panel && tr(&st.borg, BI_CDEPTH) < 70 {
        return false;
    }

    /* if Morgy is on my panel, dont do it */
    if tr(&st.borg, BI_CDEPTH) == 100
        && st.core.w_y == st.borg.mon.morgoth_panel.y
        && st.core.w_x == st.borg.mon.morgoth_panel.x
    {
        return false;
    }

    if term.offset_x > borg_panel_wid(&st.game) {
        panel_num_x = ((term.offset_x * 2) / borg_panel_wid(&st.game)) + 1;
    }

    if term.offset_y > borg_panel_hgt(&st.game) {
        panel_num_y = ((term.offset_y * 2) / borg_panel_hgt(&st.game)) + 1;
    }

    /* Shift if within 5 spaces of the edge */
    /* Which direction do we need to move? */
    /* Shift panel to the right */
    if (borg_panel_wid(&st.game) - pos_on_panel_x) < 5 && panel_num_x < st.borg.panels.x {
        dir = Dir(6);
    }
    /* Shift panel to the left */
    if pos_on_panel_x < 5 && panel_num_x > 1 {
        dir = Dir(4);
    }
    /* Shift panel to the down */
    if (borg_panel_hgt(&st.game) - pos_on_panel_y) < 5 && panel_num_y < st.borg.panels.y {
        dir = Dir(2);
    }
    /* Shift panel to the up */
    if pos_on_panel_y < 5 && panel_num_y > 1 {
        dir = Dir(8);
    }

    if dir == Dir(0) {
        return false;
    }

    /* Do the Shift if needed, then note it,  reset the flag */
    if st.borg.need_shift_panel {
        /* Send action (view panel info) */
        borg_execute(&st.cmds, Command::LocatePanel(dir));

        borg_note(&st.log, "# Shifted panel to locate offscreen monster.");
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::PanelFound);

        /* Leave the panel shift mode */
        borg_execute(&st.cmds, Command::Escape);
        return true;
    }

    /* check to make sure its appropriate */
    /* Not if I just did one */
    if st.borg.when_shift_panel != 0
        && (borg_timer(&st.borg, st.borg.when_shift_panel) <= 10
            || borg_timer(&st.borg, st.borg.time.morgoth) <= 10)
    {
        /* do nothing */
        return false;
    }

    /* if not the first step */
    let ts = &st.flow.track_step;
    if ts.num == 0 {
        return false;
    }
    let last = (ts.num - 1) as usize;
    let (last_x, last_y) = (ts.x[last], ts.y[last]);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);

    /* shift up? only if a north corridor */
    if (dir == Dir(8) && borg_projectable_pure(&st.cave, loc { y: cy, x: cx }, loc { y: cy - 2, x: cx }) && last_y != cy - 1)
        /* shift down? only if a south corridor */
        || (dir == Dir(2) && borg_projectable_pure(&st.cave, loc { y: cy, x: cx }, loc { y: cy + 2, x: cx }) && last_y != cy + 1)
        /* shift Left? only if a west corridor */
        || (dir == Dir(4) && borg_projectable_pure(&st.cave, loc { y: cy, x: cx }, loc { y: cy, x: cx - 2 }) && last_x != cx - 1)
        /* shift Right? only if a east corridor */
        || (dir == Dir(6) && borg_projectable_pure(&st.cave, loc { y: cy, x: cx }, loc { y: cy, x: cx + 2 }) && last_x != cx + 1)
    {
        /* (the four copied blocks of C) */
        shift_as_precaution(&st.cmds, &st.log, st.borg.time.now, dir);
        return true;
    }

    false
}

/// This and the next routine is used on level 100 and when attacking
/// Morgoth (`borg_defend_aux_rest`). The borg has found a safe place to wait
/// for Morgoth to show.
///
/// If the borg is not being threatened immediately by a monster, then rest
/// right here.
///
/// Only borgs with teleport away and a good attack spell do this routine.
pub(super) fn borg_defend_aux_rest(st: &BorgState) -> i32 {
    let mut notes = Notes::default();
    let scored = borg_defend_aux_rest_score(st, &mut notes);
    notes.flush_all(st);
    let Some((_, ())) = scored else {
        return 0;
    };

    /* Rest */
    borg_execute(&st.cmds, Command::Hold);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    borg_note(&st.log, &format!("# Resting on grid ({}, {}), waiting for Morgoth.", cy, cx));

    /* All done */
    200
}

/// The score of `borg_defend_aux_rest` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_rest_score(st: &BorgState, notes: &mut Notes) -> Option<(i32, ())> {
    if !st.borg.morgoth_position
        && (!st.borg.status.anti_summon || borg_timer(&st.borg, st.borg.time.antisummon) >= 50)
    {
        return None;
    }

    /* Not if Morgoth is not on this level */
    if !st.borg.near.morgoth
        && (!st.borg.status.anti_summon || borg_timer(&st.borg, st.borg.time.antisummon) >= 50)
    {
        return None;
    }

    /* never in town */
    if tr(&st.borg, BI_CDEPTH) == 0 {
        return None;
    }

    /* Not if I can not teleport others away */
    if borg_spell_okay_fail(&Means::of(st), TELEPORT_OTHER, 30) {
        return None;
    }

    /* Not if a monster can see me */
    /* Examine all the monsters */
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* Distance components */
        let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
        let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

        /* Distance */
        let d = ax.max(ay);

        /* Minimal distance */
        if d > max_range() {
            continue;
        }

        if !cfg!(feature = "vanilla-angband") && !st.borg.morgoth_position && d <= 1 && kill.awake {
            notes.note("# Not resting. There is a monster next to me.");
            return None;
        }

        /* If I can see Morgoth or a guy with Ranged Attacks, don't rest. */
        if borg_los(&st.cave, &st.game, st.borg.c, kill.pos)
            && (u32::from(kill.r_idx.0) == st.borg.id.morgoth || kill.ranged_attack != 0)
            && avoid(&st.borg) <= tr(&st.borg, BI_CURHP)
        {
            notes.note("# Not resting. I can see Morgoth or a shooter.");
            return None;
        }

        /* If a little twitchy, its ok to stay put (C: `continue` at the end
         * of the loop body) */
    }

    /* Return some value for this rest */
    Some((200, ()))
}
