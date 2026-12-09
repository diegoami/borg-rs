//! Port of `borg-fight-perm.c`: do moves we want as persistent during a
//! fight and beyond.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.

use crate::borg_danger::Means;
use crate::borg_execute::{borg_record, Record};
use crate::borg_inventory::borg_slot;
use crate::borg_io::borg_note;
use crate::borg_item_use::{borg_activate_item, borg_equips_item, borg_quaff_potion};
use crate::borg_magic::{
    borg_get_spell_power, borg_heroism_level, borg_spell, borg_spell_fail, borg_spell_okay_fail,
};
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, HASTE_SELF, HEROISM, MANA_CHANNEL, PROTECTION_FROM_EVIL,
    RAPID_REGENERATION, RESISTANCE, RESIST_POISON, SENSE_INVISIBLE, SMITE_EVIL, VENOM,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURSP, BI_ISBLIND, BI_ISCONFUSED, BI_ISFORGET, BI_LIGHT, BI_MAXHP,
    BI_MAXSP, BI_SINV, BI_WB_POIS2, BI_WB_POIS3, BI_WS_EVIL,
};
use crate::headers::list_tvals_h::TV_POTION;
use crate::state::BorgState;

/// `BORG_GLOW` (borg-cave.h grid info bit).
const BORG_GLOW: u16 = 0x02;

/*
 * Perma spells.  Some are cool to have on all the time, so long as their
 * mana cost is not too much.
 * There are several types of setup moves:
 *
 *   Temporary speed
 *   Protect From Evil
 *   Prayer
 *   Temp Resist (either all or just cold/fire?)
 *   Shield
 */
const BP_SPEED: i32 = 0;
const BP_PROT_FROM_EVIL: i32 = 1;
const BP_BLESS: i32 = 2;
const BP_RESIST_ALL: i32 = 3;
const BP_RESIST_ALL_COLLUIN: i32 = 4;
const BP_RESIST_P: i32 = 5;
const BP_FASTCAST: i32 = 6;
const BP_HERO: i32 = 7;
const BP_BERSERK: i32 = 8;
const BP_BERSERK_POTION: i32 = 9;
const BP_SMITE_EVIL: i32 = 10;
const BP_VENOM: i32 = 11;
const BP_REGEN: i32 = 12;
const BP_GLYPH: i32 = 13;
const BP_SEE_INV: i32 = 14;
const BP_MAX: i32 = 15;

/// The allowed fail rate: `base`, raised to `if_mon` when a unique is on
/// the level and to `if_near` when one is near.
fn fail_allowed(borg: &crate::borg::Borg, base: i32, if_mon: i32, if_near: i32) -> i32 {
    let mut fail_allowed = base;

    /* increase the threshold */
    if borg.mon.unique != 0 {
        fail_allowed = if_mon;
    }
    if borg.near.unique != 0 {
        fail_allowed = if_near;
    }
    fail_allowed
}

/// `cost >= (borg.mon.unique ? CURSP / 7 : CURSP / 10)`: the spell is not
/// cheap enough.
fn too_costly(borg: &crate::borg::Borg, cost: i32) -> bool {
    cost >= if borg.mon.unique != 0 {
        borg.tr(BI_CURSP) / 7
    } else {
        borg.tr(BI_CURSP) / 10
    }
}

/// `borg.trait[BI_ISBLIND] || borg.trait[BI_ISCONFUSED]`
fn blind_or_confused(borg: &crate::borg::Borg) -> bool {
    borg.tr(BI_ISBLIND) != 0 || borg.tr(BI_ISCONFUSED) != 0
}

/// `borg.trait[BI_CLEVEL] * 1000` stored in `borg.no_rest_prep`.
fn level_times_1000(borg: &crate::borg::Borg) -> i32 {
    borg.tr(BI_CLEVEL) * 1000
}

/// Prayer to prepare for battle
fn borg_perma_aux_bless(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_bless_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    borg_spell(st, BLESS);

    /* No resting to recoup mana */
    borg_record(&st.cmds, Record::NoRestPrep(10000));

    1
}

/// The score of `borg_perma_aux_bless` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_bless_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 15, 20, 25);

    /* already blessed */
    if m.borg.temp.bless {
        return None;
    }

    /* Cant when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    /* XXX Dark */

    if !borg_spell_okay_fail(m, BLESS, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, BLESS);

    /* If its cheap, go ahead */
    if m.borg.tr(BI_CLEVEL) > 10 && too_costly(m.borg, cost) {
        return None;
    }

    /* Simulation */
    /* bless is a low priority */
    Some((1, ()))
}

/// all resists FECAP
fn borg_perma_aux_resist(st: &BorgState) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_perma_aux_resist_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    borg_spell_fail(st, RESISTANCE, fail_allowed);

    /* No resting to recoup mana */
    borg_record(&st.cmds, Record::NoRestPrep(21000));

    /* default to can't do it. */
    2
}

/// The score of `borg_perma_aux_resist` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_resist_score(m: &Means) -> Option<(i32, (i32, ))> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    let t = &m.borg.temp;
    if i32::from(t.res_fire) + i32::from(t.res_acid) + i32::from(t.res_elec)
        + i32::from(t.res_cold)
        >= 3
    {
        return None;
    }

    if !borg_spell_okay_fail(m, RESISTANCE, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, RESISTANCE);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    Some((2, (fail_allowed, )))
}

/// all resists from the cloak
fn borg_perma_aux_resist_colluin(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_resist_colluin_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    2
}

/// The score of `borg_perma_aux_resist_colluin` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_resist_colluin_score(m: &Means) -> Option<(i32, ())> {
    let t = &m.borg.temp;
    if i32::from(t.res_fire)
        + i32::from(t.res_acid)
        + i32::from(t.res_pois)
        + i32::from(t.res_elec)
        + i32::from(t.res_cold)
        >= 3
    {
        return None;
    }

    /* Only use it when Unique is close */
    if m.borg.near.unique == 0 {
        return None;
    }

    if !borg_equips_item(m, m.act.resist_all, true)
        && !borg_equips_item(m, m.act.rage_bless_resist, true)
    {
        return None;
    }

    Some((2, ()))
}

/// resists--- Only bother if a Unique is on the level.
fn borg_perma_aux_resist_p(st: &BorgState) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_perma_aux_resist_p_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell_fail(st, RESIST_POISON, fail_allowed) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));

        /* Value */
        return 1;
    }

    /* default to can't do it. */
    0
}

/// The score of `borg_perma_aux_resist_p` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_resist_p_score(m: &Means) -> Option<(i32, (i32, ))> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    if m.borg.temp.res_pois || m.borg.mon.unique == 0 {
        return None;
    }

    if !borg_spell_okay_fail(m, RESIST_POISON, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, RESIST_POISON);

    /* If its cheap, go ahead */
    if cost >= m.borg.tr(BI_CURSP) / 20 {
        return None;
    }

    Some((1, (fail_allowed, )))
}

/// Speed to prepare for battle
fn borg_perma_aux_speed(st: &BorgState) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_perma_aux_speed_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell_fail(st, HASTE_SELF, fail_allowed) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(level_times_1000(&st.borg)));
        return 5;
    }

    /* default to can't do it. */
    0
}

/// The score of `borg_perma_aux_speed` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_speed_score(m: &Means) -> Option<(i32, (i32, ))> {
    let fail_allowed = fail_allowed(m.borg, 7, 10, 15);

    /* already fast */
    if m.borg.temp.fast {
        return None;
    }

    /* only cast defense spells if fail rate is not too high */
    if !borg_spell_okay_fail(m, HASTE_SELF, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, HASTE_SELF);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    Some((5, (fail_allowed, )))
}

/// PFE to prepare for battle
fn borg_perma_aux_prot_evil(st: &BorgState) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_perma_aux_prot_evil_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell_fail(st, PROTECTION_FROM_EVIL, fail_allowed) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(level_times_1000(&st.borg)));

        /* Value */
        return 3;
    }

    /* default to can't do it. */
    0
}

/// The score of `borg_perma_aux_prot_evil` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_prot_evil_score(m: &Means) -> Option<(i32, (i32, ))> {
    /* if already protected */
    if m.borg.temp.prot_from_evil {
        return None;
    }

    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    if !borg_spell_okay_fail(m, PROTECTION_FROM_EVIL, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, PROTECTION_FROM_EVIL);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    Some((3, (fail_allowed, )))
}

/// Mana Channel to prepare for battle
fn borg_perma_aux_fastcast(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_fastcast_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, MANA_CHANNEL) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(6000));
        return 1;
    }

    0
}

/// The score of `borg_perma_aux_fastcast` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_fastcast_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already fast */
    if m.borg.temp.fastcast {
        return None;
    }

    /* Cant when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    if !borg_spell_okay_fail(m, MANA_CHANNEL, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, MANA_CHANNEL);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    /* Simulation */
    /* fastcast is a low priority */
    Some((5, ()))
}

/// Hero to prepare for battle
fn borg_perma_aux_hero(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_hero_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, HEROISM) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(3000));
        return 1;
    }

    0
}

/// The score of `borg_perma_aux_hero` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_hero_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already heroism */
    if m.borg.temp.hero {
        return None;
    }

    /* Can't when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    /* Heroism part of the Heroism spell doesn't kick in till later */
    if m.borg.tr(BI_CLEVEL) <= borg_heroism_level(m) {
        return None;
    }

    /* XXX Dark */

    if !borg_spell_okay_fail(m, HEROISM, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, HEROISM);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    /* Simulation */
    /* hero is a low priority */
    Some((1, ()))
}

/// Rapid Regen to prepare for battle
///
/// C bug (kept): there is no simulation check, so the spell is cast while
/// `borg_perma_spell` is only simulating (see docs/c-bugs.md).
fn borg_perma_aux_regen(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_regen_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, RAPID_REGENERATION) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(6000));
        return 1;
    }

    0
}

/// The score of `borg_perma_aux_regen` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_regen_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already regenerating */
    if m.borg.temp.regen {
        return None;
    }

    /* Cant when screwed */
    if blind_or_confused(m.borg) || m.borg.tr(BI_ISFORGET) != 0 {
        return None;
    }

    /* don't bother if not much to regenerate */
    if m.borg.tr(BI_MAXHP) < 100 {
        return None;
    }

    if !borg_spell_okay_fail(m, RAPID_REGENERATION, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, RAPID_REGENERATION);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    Some((1, ()))
}

/// Smite evil to prepare for battle
fn borg_perma_aux_smite_evil(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_smite_evil_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, SMITE_EVIL) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
        return 3;
    }

    0
}

/// The score of `borg_perma_aux_smite_evil` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_smite_evil_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already smiting */
    if m.borg.temp.smite_evil || m.borg.tr(BI_WS_EVIL) != 0 {
        return None;
    }

    /* Cant when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    if !borg_spell_okay_fail(m, SMITE_EVIL, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, SMITE_EVIL);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    /* Simulation */
    /* smite evil is a low priority */
    Some((3, ()))
}

/// Poison your weapon to prepare for battle
///
/// C bug (kept): the cost is that of Smite Evil, not Venom.
fn borg_perma_aux_venom(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_venom_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, VENOM) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(19000));
        return 3;
    }

    0
}

/// The score of `borg_perma_aux_venom` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_venom_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already smiting */
    if m.borg.temp.venom || m.borg.tr(BI_WB_POIS2) != 0 || m.borg.tr(BI_WB_POIS3) != 0 {
        return None;
    }

    /* Cant when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    if !borg_spell_okay_fail(m, VENOM, fail_allowed) {
        return None;
    }

    /* The stock Borg checks the cost, of Smite Evil (#502) */
    if cfg!(feature = "vanilla-angband") && too_costly(m.borg, borg_get_spell_power(m.game, m.magic, SMITE_EVIL)) {
        return None;
    }

    /* Simulation */
    /* smite evil is a low priority */
    Some((3, ()))
}

/// Berserk to prepare for battle
fn borg_perma_aux_berserk(st: &BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_berserk_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_spell(st, BERSERK_STRENGTH) {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(11000));
        return 2;
    }

    0
}

/// The score of `borg_perma_aux_berserk` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_berserk_score(m: &Means) -> Option<(i32, ())> {
    let fail_allowed = fail_allowed(m.borg, 5, 10, 15);

    /* already blessed */
    if m.borg.temp.berserk {
        return None;
    }

    /* Cant when Blind */
    if blind_or_confused(m.borg) {
        return None;
    }

    if !borg_spell_okay_fail(m, BERSERK_STRENGTH, fail_allowed) {
        return None;
    }

    /* Obtain the cost of the spell */
    let cost = borg_get_spell_power(m.game, m.magic, BERSERK_STRENGTH);

    /* If its cheap, go ahead */
    if too_costly(m.borg, cost) {
        return None;
    }

    /* Simulation */
    /* Berserk is a low priority */
    Some((2, ()))
}

/// Berserk to prepare for battle
fn borg_perma_aux_berserk_potion(st: &mut BorgState) -> i32 {
    let Some((_, ())) = borg_perma_aux_berserk_potion_score(&Means::of(st)) else {
        return 0;
    };

    /* do it! */
    if borg_quaff_potion(st, st.item_val.sv_potion_berserk) {
        return 2;
    }

    0
}

/// The score of `borg_perma_aux_berserk_potion` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_berserk_potion_score(m: &Means) -> Option<(i32, ())> {
    /* Saver the potions */
    if m.borg.near.unique == 0 {
        return None;
    }

    /* already blessed */
    if m.borg.temp.hero || m.borg.temp.berserk {
        return None;
    }

    /* do I have any? */
    if borg_slot(m, TV_POTION as i32, m.item_val.sv_potion_berserk).is_none() {
        return None;
    }

    /* Simulation */
    /* Berserk is a low priority */
    Some((2, ()))
}

/// Detect Inviso/Monsters
/// Casts detect invis.
fn borg_perma_aux_see_inv(st: &BorgState) -> i32 {
    let Some((_, (fail_allowed, ))) = borg_perma_aux_see_inv_score(st) else {
        return 0;
    };

    /* long time */
    if borg_spell_fail(st, SENSE_INVISIBLE, fail_allowed) {
        borg_record(&st.cmds, Record::SeeInv(32000));
        borg_record(&st.cmds, Record::NoRestPrep(16000));
        return 10;
    }

    /* ah crap, I guess I won't be able to see them */
    0
}

/// The score of `borg_perma_aux_see_inv` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_perma_aux_see_inv_score(st: &BorgState) -> Option<(i32, (i32, ))> {
    let fail_allowed = 25;

    /* no need */
    if blind_or_confused(&st.borg) || st.borg.tr(BI_SINV) != 0 || st.borg.see_inv != 0 {
        return None;
    }

    /* Do I have anything that will work? */
    if !borg_spell_okay_fail(&Means::of(st), SENSE_INVISIBLE, fail_allowed) {
        return None;
    }

    /* Darkness */
    let info = st.cave.grid(st.borg.c).info;
    if info & BORG_GLOW == 0 && st.borg.tr(BI_LIGHT) == 0 {
        return None;
    }

    /* No real value known, but lets cast it to find the bad guys. */
    Some((10, (fail_allowed, )))
}

/// Simulate/Apply the optimal result of using the given "type" of set-up
fn borg_perma_aux(st: &mut BorgState, what: i32) -> i32 {
    /* Analyze */
    match what {
        BP_SPEED => borg_perma_aux_speed(st),
        BP_PROT_FROM_EVIL => borg_perma_aux_prot_evil(st),
        BP_RESIST_ALL => borg_perma_aux_resist(st),
        BP_RESIST_ALL_COLLUIN => borg_perma_aux_resist_colluin(st),
        BP_RESIST_P => borg_perma_aux_resist_p(st),
        BP_BLESS => borg_perma_aux_bless(st),
        BP_FASTCAST => borg_perma_aux_fastcast(st),
        BP_HERO => borg_perma_aux_hero(st),
        BP_BERSERK => borg_perma_aux_berserk(st),
        BP_BERSERK_POTION => borg_perma_aux_berserk_potion(st),
        BP_SMITE_EVIL => borg_perma_aux_smite_evil(st),
        BP_VENOM => borg_perma_aux_venom(st),
        BP_REGEN => borg_perma_aux_regen(st),
        /* return (borg_perma_aux_glyph()); Tends to use too much mana doing
         * this */
        BP_GLYPH => 0,
        BP_SEE_INV => borg_perma_aux_see_inv(st),
        _ => 0,
    }
}

/// The score of a perma-spell setup move (Track O, O3): 0 when it cannot
/// or should not be done.
fn borg_perma_aux_score(st: &BorgState, what: i32) -> i32 {
    /* Analyze */
    match what {
        BP_SPEED => borg_perma_aux_speed_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_PROT_FROM_EVIL => borg_perma_aux_prot_evil_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_RESIST_ALL => borg_perma_aux_resist_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_RESIST_ALL_COLLUIN => borg_perma_aux_resist_colluin_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_RESIST_P => borg_perma_aux_resist_p_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_BLESS => borg_perma_aux_bless_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_FASTCAST => borg_perma_aux_fastcast_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_HERO => borg_perma_aux_hero_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_BERSERK => borg_perma_aux_berserk_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_BERSERK_POTION => borg_perma_aux_berserk_potion_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_SMITE_EVIL => borg_perma_aux_smite_evil_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_VENOM => borg_perma_aux_venom_score(&Means::of(st)).map_or(0, |(value, _)| value),
        BP_REGEN => borg_perma_aux_regen_score(&Means::of(st)).map_or(0, |(value, _)| value),
        /* return (borg_perma_aux_glyph()); Tends to use too much mana doing
         * this */
        BP_GLYPH => 0,
        BP_SEE_INV => borg_perma_aux_see_inv_score(st).map_or(0, |(value, _)| value),
        _ => 0,
    }
}

/// Walk around with certain spells on if you can afford to do so.
pub fn borg_perma_spell(st: &mut BorgState) -> bool {
    let mut b_n = 0;
    let mut b_g = -1;

    /* Not in town */
    if st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }

    /* Not in shallow dungeon */
    if st.borg.tr(BI_CDEPTH) < st.borg.tr(BI_CLEVEL) / 3 || st.borg.tr(BI_CDEPTH) < 7 {
        return false;
    }

    /* Low Level, save your mana, use the defense maneuvers above */
    if st.borg.tr(BI_CLEVEL) <= 10 {
        return false;
    }

    /* Only when lots of mana is on hand */
    if st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) * 75 / 100 {
        return false;
    }

    /* Analyze the possible setup moves */
    for g in 0..BP_MAX {
        /* Score; the stock Borg's regeneration has no simulation guard, so
         * scoring it casts the spell and records the rest (#502) */
        let n = if cfg!(feature = "vanilla-angband") && g == BP_REGEN { borg_perma_aux(st, g) } else { borg_perma_aux_score(st, g) };

        /* Track "best" move */
        if n <= b_n {
            continue;
        }

        /* Track best */
        b_g = g;
        b_n = n;
    }

    /* Nothing good */
    if b_n <= 0 {
        return false;
    }

    /* Note */
    borg_note(&st.log, &format!("# Performing perma-spell type {b_g} with value {b_n}"));

    /* Instantiate */
    borg_perma_aux(st, b_g);

    /* Success */
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;

    #[test]
    fn no_rest_prep_at_high_level() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CLEVEL as usize] = 35;
        st.borg.no_rest_prep = crate::borg::rest_prep_turns(level_times_1000(&st.borg));
        if cfg!(feature = "vanilla-angband") {
            /* The stock Borg's 16-bit counter wraps (#502) */
            assert_eq!(st.borg.no_rest_prep, 35_000 - 65_536);
        } else {
            assert_eq!(st.borg.no_rest_prep, 35_000);
            assert!(st.borg.no_rest_prep > 0);
        }
    }
}
