//! Changing the ground: glyph of warding, doors, earthquake, destruction; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Glyph of Warding and Rune of Protection (`borg_defend_aux_glyph`).
pub(super) fn borg_defend_aux_glyph(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, ))) = borg_defend_aux_glyph_score(st, p1) else {
        return 0;
    };

    /* do it! */
    if borg_spell_fail(st, GLYPH_OF_WARDING, fail_allowed)
        || borg_read_scroll(st, st.item_val.sv_scroll_rune_of_protection)
        || borg_activate_item(st, st.act.glyph)
    {
        /* Check for an existing glyph */
        for i in 0..st.glyph.track.num as usize {
            /* Stop if we already new about this glyph */
            if st.glyph.track.x[i] == st.borg.c.x && st.glyph.track.y[i] == st.borg.c.y {
                return p1 - p2;
            }
        }

        /* Track the newly discovered glyph */
        if st.glyph.track.num < st.glyph.track.size {
            borg_note(&st.log, "# Noting the creation of a glyph.");
            crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::TrackGlyph(st.borg.c));
        }
        return p1 - p2;
    }

    0
}

/// The score of `borg_defend_aux_glyph` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_glyph_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, i32, ))> {
    let mut glyph_spell = false;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* He should not cast it while on an object.
     * I have addressed this inadequately in borg9.c when dealing with
     * messages.  The message "the object resists" will delete the glyph
     * from the array.  Then I set a broken door on that spot, the borg ignores
     * broken doors, so he won't loop.
     */
    let ag = grid(&st.cave, st.borg.c);
    let feat = u32::from(ag.feat);
    if ag.take != 0
        || ag.trap
        || feat == FEAT_LESS
        || feat == FEAT_MORE
        || feat == FEAT_OPEN
        || feat == FEAT_BROKEN
    {
        return None;
    }

    /* Morgoth breaks these in one try so its a waste of mana against him */
    if st.borg.near.unique >= 10 {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 5, 20);

    if borg_spell_okay_fail(&Means::of(st), GLYPH_OF_WARDING, fail_allowed) {
        glyph_spell = true;
    }

    if borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_rune_of_protection).is_some() {
        glyph_spell = true;
    }

    if borg_equips_item(&Means::of(st), st.act.glyph, true) {
        glyph_spell = true;
    }

    if (tr(&st.borg, BI_ISBLIND) != 0 || tr(&st.borg, BI_ISCONFUSED) != 0 || tr(&st.borg, BI_ISIMAGE) != 0)
        && glyph_spell
    {
        glyph_spell = false;
    }

    if dark_here(&st.borg, &st.cave) {
        glyph_spell = false;
    }

    if !glyph_spell {
        return None;
    }

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, true, |_borg, traits| {
        traits.on_glyph = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (fail_allowed, p2, )));
    }

    /* default to can't do it. */
    None
}

/// Create Door (`borg_defend_aux_create_door`).
pub(super) fn borg_defend_aux_create_door(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, ))) = borg_defend_aux_create_door_score(st, p1) else {
        return 0;
    };

    /* do it! */
    if borg_spell_fail(st, DOOR_CREATION, fail_allowed) {
        /* Set the breeder flag to keep doors closed. Avoid summons */
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NearBreeder);

        /* Must make a new Sea too */
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NeedsNewSea);

        /* Value */
        return p1 - p2;
    }

    0
}

/// The score of `borg_defend_aux_create_door` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_create_door_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, i32, ))> {
    let mut door_bad = 0;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* any summoners near?*/
    if !st.borg.near.summoner {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 30, 5, 20);

    if !borg_spell_okay_fail(&Means::of(st), DOOR_CREATION, fail_allowed) {
        return None;
    }

    /* Do not cast if surounded by doors or something */
    /* Get grid */
    for door_x in -1..=1 {
        for door_y in -1..=1 {
            /* Acquire location */
            let x = door_x + st.borg.c.x;
            let y = door_y + st.borg.c.y;

            let ag = grid(&st.cave, loc { x: x, y: y });
            let feat = u32::from(ag.feat);

            /* track spaces already protected */
            if ag.glyph
                || ag.kill != 0
                || (feat == FEAT_GRANITE || feat == FEAT_PERM || feat == FEAT_CLOSED)
            {
                door_bad += 1;
            }

            /* track spaces that cannot be protected */
            if ag.take != 0
                || ag.trap
                || feat == FEAT_LESS
                || feat == FEAT_MORE
                || feat == FEAT_OPEN
                || feat == FEAT_BROKEN
                || ag.kill != 0
            {
                door_bad += 1;
            }
        }
    }

    /* Track it */
    /* lets make sure that we going to be benifited */
    if door_bad >= 6 {
        /* not really worth it.  Only 2 spaces protected */
        return None;
    }

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, true, |_borg, traits| {
        traits.create_door = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (fail_allowed, p2, )));
    }

    /* default to can't do it. */
    None
}

/// Earthquake, priest and mage spells (`borg_defend_aux_earthquake`).
pub(super) fn borg_defend_aux_earthquake(st: &BorgState, _p1: i32) -> i32 {
    /* the donor's starting value, returned by the spells without aim */
    let p2 = 9999;

    /* Must make a new Sea too */
    crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NeedsNewSea);

    /* for now aim Tremor around the borg */
    if borg_spell(st, TREMOR) {
        borg_execute(&st.cmds, Command::TargetPick(b'5'));
    } else if borg_spell(st, QUAKE)
        || borg_spell(st, GRONDS_BLOW)
        || borg_activate_item(st, st.act.earthquakes)
    {
        /* other spells don't need aim */
        return p2;
    }

    /* The donor then fell through into its simulation, which only reads,
     * and returned 0. */
    0
}

/// The score of `borg_defend_aux_earthquake` (Track O, O3): the donor's
/// simulation of it. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_earthquake_score(st: &BorgState, p1: i32) -> Option<(i32, ())> {
    let mut p2 = 9999;
    let mut threat_count = 0;

    /* Can't when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Can I cast the spell? */
    if !borg_spell_okay_fail(&Means::of(st), TREMOR, 35)
        && !borg_spell_okay_fail(&Means::of(st), QUAKE, 35)
        && !borg_spell_okay_fail(&Means::of(st), GRONDS_BLOW, 35)
        && !borg_equips_item(&Means::of(st), st.act.earthquakes, true)
    {
        return None;
    }

    /* See if he is in real danger or fighting summoner*/
    if p1 < avoid(&st.borg) * 6 / 10 && !st.borg.near.summoner {
        return None;
    }

    /* Several monsters can see the borg and they have ranged attacks */
    for i in 0..usize::from(st.kills.nxt as u16) {
        let kill = &st.kills.kills[i];

        /* Look for threats */
        if borg_los(&st.cave, &st.game, st.borg.c, kill.pos)
            && kill.ranged_attack != 0
            && crate::knowledge::distance(kill.pos, st.borg.c) >= 2
        {
            /* They can hit me */
            threat_count += 1;
        }
    }

    /* Real danger? */
    let a = avoid(&st.borg);
    if threat_count >= 4 && p1 > a * 7 / 10 {
        p2 = p1 / 3;
    }
    if threat_count == 3 && p1 > a * 7 / 10 {
        p2 = p1 * 6 / 10;
    }

    if improves(&st.borg, p1, p2, 5) {
        /* Simulation */
        return Some((p1 - p2, ()));
    }
    None
}

/// Word of Destruction, priest and mage spells.  Death is right around the
/// corner, so kill everything (`borg_defend_aux_destruction`).
pub(super) fn borg_defend_aux_destruction(st: &BorgState, _p1: i32) -> i32 {
    /* Cant when screwed */
    if screwed(&st.borg) {
        return 0;
    }

    /* Cast the spell */
    if borg_spell(st, WORD_OF_DESTRUCTION)
        || borg_use_staff(st, st.item_val.sv_staff_destruction)
        || borg_activate_item(st, st.act.destruction2)
    {
        /* Must make a new Sea too */
        crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NeedsNewSea);

        /* borg9.c will check for the success of the spell and remove the
         * danger from the grids.
         */
    }

    500
}

/// The score of `borg_defend_aux_destruction` (Track O, O3): the donor's
/// simulation of it. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_destruction_score(st: &BorgState, p1: i32, notes: &mut Notes, rng: &mut dyn crate::rng::Draw) -> Option<(i32, ())> {
    let mut spell = false;
    let mut real_danger = false;

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* Not if in a sea of runes */
    if st.borg.morgoth_position {
        return None;
    }

    /* See if he is in real danger */
    let a = avoid(&st.borg);
    if p1 > a {
        real_danger = true;
    }
    if p1 > a * 8 / 10 && tr(&st.borg, BI_CDEPTH) >= 90 && tr(&st.borg, BI_CURHP) <= 300 {
        real_danger = true;
    }

    if !real_danger {
        return None;
    }

    /* Borg_defend() is called before borg_escape().  He may have some
     * easy ways to escape (teleport scroll) but he may attempt this spell
     * of Destruction instead of using the scrolls.
     * Note that there will be some times when it is better for
     * the borg to use Destruction instead of Teleport;  too
     * often he will die out-of-the-frying-pan-into-the-fire.
     * So we have him to a quick check on safe landing zones.
     */

    /* Examine landing zones from teleport scrolls instead of WoD */
    if (tr(&st.borg, BI_ATELEPORT) != 0 || tr(&st.borg, BI_ATELEPORTLVL) != 0)
        && tr(&st.borg, BI_ISBLIND) == 0
        && tr(&st.borg, BI_ISCONFUSED) == 0
        && st.borg.near.unique <= 4
        && tr(&st.borg, BI_CURHP) >= 275
        && borg_caution_teleport_notes(st, 75, 2, notes, rng)
    {
        return None;
    }

    /* Examine Landing zones from teleport staff instead of WoD */
    if tr(&st.borg, BI_AESCAPE) >= 2 && tr(&st.borg, BI_CURHP) >= 275 && borg_caution_teleport_notes(st, 75, 2, notes, rng) {
        return None;
    }

    /* capable of casting the spell */
    if borg_spell_okay_fail(&Means::of(st), WORD_OF_DESTRUCTION, 55)
        || borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_destruction)
        || borg_equips_item(&Means::of(st), st.act.destruction2, true)
    {
        spell = true;
    }

    /* Special check for super danger--no fail check */
    if (p1 > (a * 4) || (p1 > a && tr(&st.borg, BI_CURHP) <= 150))
        && borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_destruction)
    {
        spell = true;
    }

    if !spell {
        return None;
    }

    /* What effect is there? */
    let p2 = 0;

    /* value is d */
    let mut d = p1 - p2;

    /* Try not to cast this against uniques */
    if st.borg.near.unique <= 2 && p1 < a * 2 {
        d = 0;
    }
    if st.borg.near.unique >= 10 {
        d = 0;
    }

    /* Simulation */
    Some((d, ()))
}
