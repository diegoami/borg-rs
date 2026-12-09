//! Resistances and protection from evil; score and act.
//!
//! Moved from `borg_fight_defend.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// All resists (`borg_defend_aux_resist_fecap`).
pub(super) fn borg_defend_aux_resist_fecap(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, p1, ))) = borg_defend_aux_resist_fecap_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast FECAP");

    /* do it! */
    if borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2 + 2;
}

/// The score of `borg_defend_aux_resist_fecap` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_fecap_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, ))> {
    let t = &st.borg.temp;
    if t.res_fire && t.res_acid && t.res_pois && t.res_elec && t.res_cold {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    if !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let mut p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_fire = true;
        borg.temp.res_elec = true;
        borg.temp.res_cold = true;
        borg.temp.res_acid = true;
        borg.temp.res_pois = true;
    });

    /* If the borg is fighting a particular unique enhance the
     * benefit of the spell. */
    if st.borg.near.unique != 0 && unique_is(&st.borg, b"The Tarrasque") {
        p2 = p2 * 8 / 10;
    }

    /* If borg is high enough level, he does not need to worry
     * about mana consumption.  Cast the good spell. */
    if tr(&st.borg, BI_CLEVEL) >= 45 {
        p2 = p2 * 8 / 10;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2 + 2, (p2, p1, )));
    }

    /* default to can't do it. */
    None
}

/// Fire (`borg_defend_aux_resist_f`).
pub(super) fn borg_defend_aux_resist_f(st: &mut BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, p1, ))) = borg_defend_aux_resist_f_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast RFire");
    /* do it! */
    if borg_activate_ring(st, st.item_val.sv_ring_flames)
        || borg_activate_item(st, st.act.ring_flames)
    {
        /* Ring also attacks so target self */
        borg_execute(&st.cmds, Command::TargetPick(b'5'));
        return p1 - p2;
    }
    if borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.resist_fire)
        || borg_activate_item(st, st.act.rage_bless_resist)
        || borg_spell_fail(st, RESISTANCE, fail_allowed)
        || borg_quaff_potion(st, st.item_val.sv_potion_resist_heat)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_resist_f` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_f_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, i32, ))> {

    if st.borg.temp.res_fire {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), RESISTANCE, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.resist_fire, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
        && !borg_equips_ring(&Means::of(st), st.item_val.sv_ring_flames)
        && !borg_equips_item(&Means::of(st), st.act.ring_flames, true)
        && borg_slot(&Means::of(st), TV_POTION as i32, st.item_val.sv_potion_resist_heat).is_none()
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let mut p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_fire = true;
    });

    /* If the borg is fighting a particular unique enhance the
     * benefit of the spell. */
    if st.borg.near.unique != 0 && unique_is(&st.borg, b"The Tarrasque") {
        p2 = p2 * 8 / 10;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (fail_allowed, p2, p1, )));
    }

    /* default to can't do it. */
    None
}

/// Cold (`borg_defend_aux_resist_c`).
pub(super) fn borg_defend_aux_resist_c(st: &mut BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, p1, ))) = borg_defend_aux_resist_c_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast RCold");

    /* do it! */
    if borg_activate_ring(st, st.item_val.sv_ring_ice) || borg_activate_item(st, st.act.ring_ice)
    {
        /* Ring also attacks so target self */
        borg_execute(&st.cmds, Command::TargetPick(b'5'));
        return p1 - p2;
    }
    if borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
        || borg_activate_item(st, st.act.resist_cold)
        || borg_spell_fail(st, RESISTANCE, fail_allowed)
        || borg_quaff_potion(st, st.item_val.sv_potion_resist_cold)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_resist_c` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_c_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, i32, ))> {
    if st.borg.temp.res_cold {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), RESISTANCE, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
        && !borg_equips_item(&Means::of(st), st.act.resist_cold, true)
        && !borg_equips_ring(&Means::of(st), st.item_val.sv_ring_ice)
        && !borg_equips_item(&Means::of(st), st.act.ring_ice, true)
        && borg_slot(&Means::of(st), TV_POTION as i32, st.item_val.sv_potion_resist_cold).is_none()
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let mut p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_cold = true;
    });

    /* If the borg is fighting a particular unique enhance the
     * benefit of the spell. */
    if st.borg.near.unique != 0 && unique_is(&st.borg, b"The Tarrasque") {
        p2 = p2 * 8 / 10;
    }

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (fail_allowed, p2, p1, )));
    }

    /* default to can't do it. */
    None
}

/// Acid (`borg_defend_aux_resist_a`).
pub(super) fn borg_defend_aux_resist_a(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, p1, ))) = borg_defend_aux_resist_a_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast RAcid");

    /* do it! */
    if borg_spell(st, RESISTANCE) {
        return p1 - p2;
    }

    if borg_activate_ring(st, st.item_val.sv_ring_acid)
        || borg_activate_item(st, st.act.ring_acid)
    {
        /* Ring also attacks so target self */
        borg_execute(&st.cmds, Command::TargetPick(b'5'));
        return p1 - p2;
    }

    if borg_activate_item(st, st.act.resist_acid)
        || borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_resist_a` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_a_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, ))> {
    if st.borg.temp.res_acid {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), RESISTANCE, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.resist_acid, true)
        && !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
        && !borg_equips_ring(&Means::of(st), st.item_val.sv_ring_acid)
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_acid = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (p2, p1, )));
    }
    /* default to can't do it. */
    None
}

/// Electricity (`borg_defend_aux_resist_e`).
pub(super) fn borg_defend_aux_resist_e(st: &BorgState, p1: i32) -> i32 {
    let Some((_, (p2, p1, ))) = borg_defend_aux_resist_e_score(st, p1) else {
        return 0;
    };

    /* (the stock Borg's note says RAcid here, #502) */
    borg_note(&st.log, if cfg!(feature = "vanilla-angband") { "# Attempting to cast RAcid" } else { "# Attempting to cast RElec" });

    /* do it! */
    if borg_spell(st, RESISTANCE) {
        return p1 - p2;
    }

    if borg_activate_ring(st, st.item_val.sv_ring_lightning)
        || borg_activate_item(st, st.act.ring_lightning)
    {
        /* Ring also attacks so target self */
        borg_execute(&st.cmds, Command::TargetPick(b'5'));
        return p1 - p2;
    }

    if borg_activate_item(st, st.act.resist_elec)
        || borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_resist_e` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_e_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, ))> {
    if st.borg.temp.res_elec {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), RESISTANCE, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.resist_elec, true)
        && !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
        && !borg_equips_ring(&Means::of(st), st.item_val.sv_ring_lightning)
        && !borg_equips_item(&Means::of(st), st.act.ring_lightning, true)
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_elec = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (p2, p1, )));
    }
    /* default to can't do it. */
    None
}

/// Poison (`borg_defend_aux_resist_p`).
pub(super) fn borg_defend_aux_resist_p(st: &mut BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, p1, ))) = borg_defend_aux_resist_p_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast RPois");

    /* do it! */
    if borg_spell_fail(st, RESIST_POISON, fail_allowed)
        || borg_activate_item(st, st.act.resist_pois)
        || borg_activate_item(st, st.act.resist_all)
        || borg_activate_item(st, st.act.rage_bless_resist)
        || borg_quaff_potion(st, st.item_val.sv_potion_resist_pois)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(21000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_resist_p` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_resist_p_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, i32, ))> {
    if st.borg.temp.res_pois {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 10, 10);

    if !borg_spell_okay_fail(&Means::of(st), RESIST_POISON, fail_allowed)
        && !borg_equips_item(&Means::of(st), st.act.resist_pois, true)
        && !borg_equips_item(&Means::of(st), st.act.resist_all, true)
        && !borg_equips_item(&Means::of(st), st.act.rage_bless_resist, true)
        && borg_slot(&Means::of(st), TV_POTION as i32, st.item_val.sv_potion_resist_pois).is_none()
    {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.res_pois = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7) {
        return Some((p1 - p2, (fail_allowed, p2, p1, )));
    }

    /* default to can't do it. */
    None
}

/// Protection from Evil (`borg_defend_aux_prot_evil`).
pub(super) fn borg_defend_aux_prot_evil(st: &mut BorgState, p1: i32) -> i32 {
    let Some((_, (fail_allowed, p2, p1, ))) = borg_defend_aux_prot_evil_score(st, p1) else {
        return 0;
    };

    borg_note(&st.log, "# Attempting to cast PFE");

    /* do it! */
    if borg_spell_fail(st, PROTECTION_FROM_EVIL, fail_allowed)
        || borg_activate_item(st, st.act.protevil)
        || borg_read_scroll(st, st.item_val.sv_scroll_protection_from_evil)
    {
        /* No resting to recoup mana */
        borg_record(&st.cmds, Record::NoRestPrep(tr(&st.borg, BI_CLEVEL) * 1000));
    }

    /* Value */
    return p1 - p2;
}

/// The score of `borg_defend_aux_prot_evil` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_defend_aux_prot_evil_score(st: &BorgState, mut p1: i32) -> Option<(i32, (i32, i32, i32, ))> {
    let mut pfe_spell = false;

    /* if already protected */
    if st.borg.temp.prot_from_evil {
        return None;
    }

    /* Cant when screwed */
    if screwed(&st.borg) {
        return None;
    }

    /* if very scary, do not allow for much chance of fail */
    let fail_allowed = scaled_fail(&st.borg, p1, 25, 5, 10);

    if borg_spell_okay_fail(&Means::of(st), PROTECTION_FROM_EVIL, fail_allowed) {
        pfe_spell = true;
    }

    if borg_slot(&Means::of(st), TV_SCROLL as i32, st.item_val.sv_scroll_protection_from_evil).is_some() {
        pfe_spell = true;
    }

    if tr(&st.borg, BI_ISBLIND) != 0 || tr(&st.borg, BI_ISCONFUSED) != 0 || tr(&st.borg, BI_ISIMAGE) != 0 {
        pfe_spell = false;
    }

    if dark_here(&st.borg, &st.cave) {
        pfe_spell = false;
    }

    if borg_equips_item(&Means::of(st), st.act.protevil, true) {
        pfe_spell = true;
    }

    if !pfe_spell {
        return None;
    }

    /* elemental and PFE use the 'averaging' method for danger.  Redefine p1 as
     * such. */
    p1 = danger_here(st, false);

    /* pretend we are protected and look again */
    let p2 = danger_here_assuming(st, false, |borg, _traits| {
        borg.temp.prot_from_evil = true;
    });

    /* if this is an improvement and we may not avoid monster now and */
    /* we may have before */
    if improves(&st.borg, p1, p2, 7)
        || (st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] >= 1 && tr(&st.borg, BI_CDEPTH) == 0)
    {
        return Some((p1 - p2, (fail_allowed, p2, p1, )));
    }

    /* default to can't do it. */
    None
}
