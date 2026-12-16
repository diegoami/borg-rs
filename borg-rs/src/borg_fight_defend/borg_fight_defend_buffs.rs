//! Preparations that raise the Borg: bless, speed, grim purpose, heroism, regeneration, berserk strength, smite evil, stone skin; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// Bless/Prayer to prepare for battle (`borg_defend_aux_bless`).
pub(super) fn borg_defend_aux_bless(st: &BorgState, p1: i32) -> i32 {
    let Some((_, ())) = borg_defend_aux_bless_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast Bless");

    /* No resting to recoup mana */
    crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NoRestPrep(11000));

    /* do it! */
    if borg_spell(st, BLESS)
        || borg_activate_item(st, st.act.blessing)
        || borg_activate_item(st, st.act.blessing2)
        || borg_activate_item(st, st.act.blessing3)
        || borg_read_scroll(st, st.item_val.sv_scroll_blessing)
        || borg_read_scroll(st, st.item_val.sv_scroll_holy_chant)
        || borg_read_scroll(st, st.item_val.sv_scroll_holy_prayer)
    {
        return 1;
    }

    0
}

/// The score of `borg_defend_aux_bless` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_bless_score(st: &BorgState, p1: i32) -> Option<(i32, ())> {
    let fail_allowed = 25;

    let mut borg_near_kill = false;

    /* already blessed */
    if st.borg.temp.bless {
        return None;
    }

    /* Cant when Blind */
    if screwed(&st.borg) {
        return None;
    }

    /* Dark */
    if dark_here(&st.borg, &st.cave) {
        return None;
    }

    /* no spell */
    if !borg_spell_okay_fail(&Means::of(st), BLESS, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.blessing, true)
        && !borg_equips_item(&Means::of(st), st.act.blessing2, true)
        && !borg_equips_item(&Means::of(st), st.act.blessing3, true)
        && borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_blessing).is_none()
        && borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_holy_chant).is_none()
        && borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_holy_prayer).is_none()
    {
        return None;
    }

    /* Check if a monster is close to me . */
    for i in 1..i32::from(st.kills.nxt) {
        let kill = &st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* Require current knowledge */
        if borg_timer(&st.borg, kill.when) > 5 {
            continue;
        }

        /* Check the distance XXX XXX XXX */
        if crate::knowledge::distance(st.borg.c, kill.pos) > 3 {
            continue;
        }

        /* kill near me */
        borg_near_kill = true;
    }

    /* if we are in some danger but not much, go for a quick bless */
    let a = avoid(&st.borg);
    if (p1 > a / 12 || tr(&st.borg, BI_CLEVEL) <= 15) && p1 > 0 && borg_near_kill && p1 < a / 2 {
        /* Simulation */
        /* bless is a low priority */
        return Some((1, ()));
    }
    None
}

/// Speed to prepare for battle (`borg_defend_aux_speed`).
pub(super) fn borg_defend_aux_speed(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, ))) = borg_defend_aux_speed_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast Speed");

    /* No resting to recoup mana */
    crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::NoRestPrep(tr(&st.borg, BI_CLEVEL) * 1000));

    /* do it! */
    if borg_zap_rod(st, st.item_val.sv_rod_speed)
        || borg_activate_item(st, st.act.haste)
        || borg_activate_item(st, st.act.haste1)
        || borg_activate_item(st, st.act.haste2)
        || borg_use_staff(st, st.item_val.sv_staff_speed)
        || borg_quaff_potion(st, st.item_val.sv_potion_speed)
    {
        /* Value */
        return p1 - p2;
    }

    if borg_spell_fail(st, HASTE_SELF, fail_allowed) {
        return p1 - p2;
    }

    0
}

/// The score of `borg_defend_aux_speed` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_speed_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, i32, ))> {
    let mut good_speed = false;
    let mut speed_spell = false;
    let mut speed_staff = false;
    let mut speed_rod = false;

    /* already fast */
    if st.borg.temp.fast || (!cfg!(feature = "vanilla-angband") && st.borg.temp.sprint) {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    /* only cast defense spells if fail rate is not too high */
    if borg_spell_okay_fail(&Means::of(st), HASTE_SELF, fail_allowed) {
        speed_spell = true;
    }

    /* staff must have charges */
    if borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_speed) {
        speed_staff = true;
    }

    /* rod can't be charging */
    if borg_equips_rod(&Means::of(st), st.item_val.sv_rod_speed) {
        speed_rod = true;
    }

    /* Need some form */
    if borg_slot(&Means::of(st), TV_POTION as i32, st.item_val.sv_potion_speed).is_none()
        && !speed_staff
        && !speed_rod
        && !speed_spell
        && !borg_equips_item(&Means::of(st), st.act.haste, true)
        && !borg_equips_item(&Means::of(st), st.act.haste1, true)
        && !borg_equips_item(&Means::of(st), st.act.haste2, true)
    {
        return None;
    }

    /* if we have an infinite/large suppy of speed we can */
    /* be generous with our use */
    if speed_rod
        || speed_spell
        || speed_staff
        || borg_equips_item(&Means::of(st), st.act.haste, true)
        || borg_equips_item(&Means::of(st), st.act.haste1, true)
        || borg_equips_item(&Means::of(st), st.act.haste2, true)
    {
        good_speed = true;
    }

    /* pretend we are protected and look again */
    let mut p2 = danger_here_assuming(st, true, |borg, _traits| {
        if cfg!(feature = "vanilla-angband") {
            borg.temp.fast = true;
        } else {
            borg.fake.fast = true;
        }
    });

    /* if scaryguy around cast it. */
    if st.borg.mon.scary {
        /* Further reduce danger to encourage speed use against scary or
         * unique monsters. */
        p2 = p2 * 3 / 10;
    }

    /* if we are fighting a unique cast it. */
    if good_speed && st.borg.near.unique != 0 {
        p2 = p2 * 7 / 10;
    }
    /* if we are fighting a unique and a summoner cast it. */
    if st.borg.near.summoner && st.borg.near.unique != 0 {
        p2 = p2 * 7 / 10;
    }
    /* if the unique is Sauron cast it */
    if tr(&st.borg, BI_CDEPTH) == 99 && st.borg.near.unique >= 10 {
        p2 = p2 * 6 / 10;
    }

    /* if the unique is a rather nasty one. */
    if st.borg.near.unique != 0
        && (unique_is(&st.borg, b"Bullroarer the Hobbit")
            || unique_is(&st.borg, b"Mughash the Kobold Lord")
            || unique_is(&st.borg, b"Wormtongue, Agent of Saruman")
            || unique_is(&st.borg, b"Lagduf, the Snaga")
            || unique_is(&st.borg, b"Brodda, the Easterling")
            || unique_is(&st.borg, b"Orfax, Son of Boldor"))
    {
        p2 = p2 * 6 / 10;
    }

    /* if the unique is Morgoth cast it */
    if tr(&st.borg, BI_CDEPTH) == 100 && st.borg.near.unique >= 10 {
        p2 = p2 * 5 / 10;
    }

    /* Attempt to conserve Speed at end of game */
    if tr(&st.borg, BI_CDEPTH) >= 97 && st.borg.near.unique == 0 && !good_speed {
        p2 = 9999;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    let a = avoid(&st.borg);
    let u = st.borg.near.unique != 0;
    if ((p1 > p2) && p2 <= (if u { (a * 2) / 3 } else { a / 2 }) && (p1 > (a / 5)) && good_speed)
        || ((p1 > p2) && p2 <= (if u { (a * 2) / 3 } else { a / 3 }) && (p1 > (a / 7)))
    {
        return Some((p1 - p2, (fail_allowed, p2, )));
    }
    /* default to can't do it. */
    None
}

/// Grim Purpose (`borg_defend_aux_grim_purpose`).
pub(super) fn borg_defend_aux_grim_purpose(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, p1, ))) = borg_defend_aux_grim_purpose_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast Grim Purpose");

    /* do it! */
    if borg_spell(st, GRIM_PURPOSE) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(13000));
    }

    /* Value */
    return p1 - p2 + 2;
}

/// The score of `borg_defend_aux_grim_purpose` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_grim_purpose_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, ))> {
    /* C keeps the two traits in `bool`s and writes them back as 0/1 */
    let save_conf = tr(&st.borg, BI_RCONF) != 0;
    let save_fa = tr(&st.borg, BI_FRACT) != 0;

    /* already protected */
    if save_conf && save_fa {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), GRIM_PURPOSE, fail_allowed) {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.trait_[BI_RCONF as usize] = 1;
        borg.trait_[BI_FRACT as usize] = 1;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2 + 2, (p2, p1, )));
    }

    /* default to can't do it. */
    None
}

/// Shield (`borg_defend_aux_shield`).
pub(super) fn borg_defend_aux_shield(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, ))) = borg_defend_aux_shield_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to eat a stone skin");

    /* do it! */
    if borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_stoneskin)
        || borg_activate_item(st, st.act.shroom_stone)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(2000));
        return p1 - p2;
    }

    0
}

/// The score of `borg_defend_aux_shield` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_shield_score(st: &BorgState, p1: i32) -> Option<(i32, (i32, ))> {
    /* if already protected */
    if st.borg.temp.shield {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    if st.borg.has[st.item_val.kv_mush_stoneskin as usize] <= 0
        && !borg_equips_item(&Means::of(st), st.act.shroom_stone, true)
    {
        return None;
    }

    /* pretend we are protected and look again */
    let mut p2 = danger_here_assuming(st, true, |borg, _traits| {
        borg.temp.shield = true;
    });

    /* slightly enhance the value if fighting a unique */
    if st.borg.near.unique != 0 {
        p2 = p2 * 7 / 10;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (p2, )));
    }

    /* default to can't do it. */
    None
}

/// Hero to prepare for battle, +12 tohit (`borg_defend_aux_hero`).
pub(super) fn borg_defend_aux_hero(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (spell, ))) = borg_defend_aux_hero_score(&Means::of(st), p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast Hero");

    /* do it! */
    if (spell && borg_spell(st, HEROISM))
        || borg_quaff_potion(st, st.item_val.sv_potion_heroism)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(10000));
        return 1;
    }

    0
}

/// The score of `borg_defend_aux_hero` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_hero_score(m: &Means, p1: i32) -> Option<(i32, (bool, ))> {
    let fail_allowed = 15;

    /* already hero */
    if m.borg.temp.hero {
        return None;
    }

    /* Cant when screwed */
    if screwed(m.borg) {
        return None;
    }

    /* Heroism part of the heroism spell only kicks in after level 19 */
    let spell = borg_spell_okay_fail(m, HEROISM, fail_allowed)
        && tr(m.borg, BI_CLEVEL) >= borg_heroism_level(m);
    let potion = borg_slot(m, TV_POTION as i32, m.item_val.sv_potion_heroism).is_some();
    if !potion && !spell {
        return None;
    }

    /* if we are in some danger but not much, go for a quick bless */
    /* "some danger" defined as "10% of x and not more than 50% of x */
    /* (not more than 70% when fighting a unique) */
    /* where x is the danger we are avoiding, usually current hp */
    if some_danger(m.borg, p1) {
        /* Simulation */
        /* hero is a low priority */
        return Some((1, (spell, )));
    }
    None
}

/// Rapid Regen to prepare for battle (`borg_defend_aux_regen`).
pub(super) fn borg_defend_aux_regen(st: &BorgState, p1: i32) -> i32 {
    let Some((_, ())) = borg_defend_aux_regen_score(&Means::of(st), p1) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, RAPID_REGENERATION) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(10000));
        return 1;
    }

    0
}

/// The score of `borg_defend_aux_regen` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_regen_score(m: &Means, p1: i32) -> Option<(i32, ())> {
    let fail_allowed = 15;

    /* already regenerating */
    if m.borg.temp.regen {
        return None;
    }

    /* Cant when screwed */
    if screwed(m.borg) {
        return None;
    }

    /* don't bother if not much to regenerate */
    if tr(m.borg, BI_MAXHP) < 100 {
        return None;
    }

    if !borg_spell_okay_fail(m, RAPID_REGENERATION, fail_allowed) {
        return None;
    }

    /* if we are in some danger but not much, go for a quick regen */
    if some_danger(m.borg, p1) {
        /* Simulation */
        /* regen is a low priority */
        return Some((1, ()));
    }
    None
}

/// Berserk to prepare for battle, +24 tohit, -10 AC
/// (`borg_defend_aux_berserk`).
pub(super) fn borg_defend_aux_berserk(st: &BorgState, p1: i32) -> i32 {
    let Some((_, ())) = borg_defend_aux_berserk_score(&Means::of(st), p1) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, BERSERK_STRENGTH)
        || borg_activate_item(st, st.act.berserker)
        || borg_activate_item(st, st.act.rage_bless_resist)
        || borg_activate_item(st, st.act.shero)
        || borg_quaff_potion(st, st.item_val.sv_potion_berserk)
    {
        return 5;
    }

    0
}

/// The score of `borg_defend_aux_berserk` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_berserk_score(m: &Means, p1: i32) -> Option<(i32, ())> {
    let fail_allowed = 15;

    /* already berserk */
    if m.borg.temp.berserk {
        return None;
    }

    /* Cant when screwed */
    if screwed(m.borg) {
        return None;
    }

    if !borg_spell_okay_fail(m, BERSERK_STRENGTH, fail_allowed)
        && borg_slot(m, TV_POTION as i32, m.item_val.sv_potion_berserk).is_none()
        && !borg_equips_item(m, m.act.berserker, true)
        && !borg_equips_item(m, m.act.rage_bless_resist, true)
        && !borg_equips_item(m, m.act.shero, true)
    {
        return None;
    }

    /* if we are in some danger but not much, go for a quick bless */
    if some_danger(m.borg, p1) {
        /* Simulation */
        /* berserk is a low priority */
        return Some((5, ()));
    }
    None
}

/// See if the borg is near something evil (`near_evil`).
pub(super) fn near_evil(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState, kills: &crate::borg_flow_kill::KillState) -> bool {
    /* Find "nearby" monsters */
    for i in 1..i32::from(kills.nxt) {
        /* Monster */
        let kill = &kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(kill.r_idx) {
            continue;
        }

        /* Require current knowledge */
        if borg_timer(&borg, kill.when) > 2 {
            continue;
        }

        /* Get grid */
        let ag = cave.grid(kill.pos);

        /* don't count off-screen */
        if ag.info & BORG_OKAY == 0 {
            continue;
        }

        /* Check the distance XXX XXX XXX */
        if crate::knowledge::distance(borg.c, kill.pos) > 3 {
            continue;
        }

        /* Monster race is evil */
        if rf(kill.r_idx, RF_EVIL) {
            return true;
        }
    }

    false
}

/// Smite Evil to prepare for battle (`borg_defend_aux_smite_evil`).
pub(super) fn borg_defend_aux_smite_evil(st: &BorgState, p1: i32) -> i32 {
    let Some((_, ())) = borg_defend_aux_smite_evil_score(st, p1) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, SMITE_EVIL) {
        return 5;
    }

    0
}

/// The score of `borg_defend_aux_smite_evil` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_smite_evil_score(st: &BorgState, p1: i32) -> Option<(i32, ())> {
    let fail_allowed = 15;

    /* already smiting evil */
    if st.borg.temp.smite_evil || tr(&st.borg, BI_WS_EVIL) != 0 {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    if !borg_spell_okay_fail(&Means::of(st), SMITE_EVIL, fail_allowed) {
        return None;
    }

    /* if the borg is not about to fight something evil. */
    if !near_evil(&st.borg, &st.cave, &st.kills) {
        return None;
    }

    /* if we are in some danger but not much, go for a quick smite */
    if some_danger(&st.borg, p1) {
        /* Simulation */
        /* smite evil is a low priority */
        return Some((5, ()));
    }
    None
}
