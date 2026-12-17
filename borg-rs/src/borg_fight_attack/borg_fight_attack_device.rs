//! Attack devices: staffs, rods, wands, unknown devices, activations, rings, dragon armour, artifacts; score and act.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// Simulate/Apply the optimal result of using a "dispel" staff
/// (`borg_attack_aux_staff_dispel`): dispel evil, power, holiness.
/// Genocide handled later.
pub(super) fn borg_attack_aux_staff_dispel(st: &BorgState, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_staff_dispel_score(st, &mut sc, sval, rad, dam, typ, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Cast the prayer */
    let _ = borg_use_staff(st, sval);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_staff_dispel` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_staff_dispel_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* look for the staff */
    if !borg_equips_staff_fail(&Means::of(st), sval) {
        return None;
    }

    /* Choose optimal location--radius defined as 10 */
    let mut b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    /* Big Penalize charge usage */
    b_n -= 50;

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of using a "normal" attack rod
/// (`borg_attack_aux_rod_bolt`).
pub(super) fn borg_attack_aux_rod_bolt(st: &BorgState, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_rod_bolt_score(st, &mut sc, sval, rad, dam, typ, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Zap the rod */
    let _ = borg_zap_rod(st, sval);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_rod_bolt` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_rod_bolt_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Not likely to be successful in the activation */
    if 500 < borg_activate_failure(&Means::of(st), TV_ROD as i32, sval) {
        return None;
    }

    /* Look for that rod */
    if !borg_equips_rod(&Means::of(st), sval) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// `borg_keypress('b' + selection)` for a breath choice (`selection` is
/// -1 for none).
pub(super) fn select_effect(cmds: &crate::borg_execute::CommandLog, selection: i32) {
    if selection != -1 {
        borg_execute(&cmds, Command::ChooseEffect(EffectChoice(selection)));
    }
}

/// Simulate/Apply the optimal result of using a "normal" attack wand
/// (`borg_attack_aux_wand_bolt`).
pub(super) fn borg_attack_aux_wand_bolt(st: &BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_wand_bolt_score(st, &mut sc, sval, rad, dam, typ, selection, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Aim the wand */
    let _ = borg_aim_wand(st, sval);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_wand_bolt` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_wand_bolt_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, _selection: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Dont use wands in town, charges are too spendy */
    if tr(&st.borg, BI_CDEPTH) == 0 {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Look for that wand */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_WAND as i32, sval) else {
        return None;
    };

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return None;
    }

    /* Not likely to be successful in the activation */
    if 500 < borg_activate_failure(&Means::of(st), TV_WAND as i32, sval) {
        return None;
    }

    /* Choose optimal location */
    let mut b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    /* Penalize charge usage */
    if tr(&st.borg, BI_CLEVEL) > 5 {
        b_n -= 5;
    }

    /* Wands of wonder are used in last ditch efforts.  They behave
     * randomly, so the best use of them is an emergency.  I have seen
     * borgs die from hill orcs with fully charged wonder wands.  Odds
     * are he could have taken the orcs with the wand.  So use them in
     * an emergency after all the borg_caution() steps have failed
     */
    if sval == st.item_val.sv_wand_wonder {
        /* check the danger */
        if b_n > 0 && danger_here(st, 1, true) >= (avoid(&st.borg) * 7 / 10) {
            /* make the wand appear deadly */
            b_n = 999;

            /* note the use of the wand in the emergency */
            sc.note("# Emergency use of a Wand of Wonder.");
        } else {
            b_n = 0;
        }
    }

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of using an un-id'd wand or rod
/// (`borg_attack_aux_wand_bolt_unknown`, `borg_attack_aux_rod_bolt_unknown`):
/// the same code with the tval, the "tried" test (rods), the command key
/// and the `trying_unknown` flag (wands).
pub(super) fn borg_attack_aux_bolt_unknown(st: &BorgState, dam: i32, typ: i32, rod: bool, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_bolt_unknown_score(st, &mut sc, dam, typ, rod, rng);
    sc.end_performing(st);
    let Some((_, (b_i, b_n, ))) = scored else {
        return 0;
    };

    /* Log the message */
    let mut m = if rod { b"# Aiming unknown rod '".to_vec() } else { b"# Aiming unknown wand '".to_vec() };
    m.extend_from_slice(&desc(&st.items.items[b_i as usize]));
    m.extend_from_slice(b".'");
    borg_note_bytes(&st.log, &m);

    /* Perform the action */
    borg_execute(&st.cmds, if rod { Command::ZapUnknown(Slot(b_i)) } else { Command::AimUnknown(Slot(b_i)) });

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    if !rod {
        borg_record(&st.cmds, Record::TryingUnknown);
    }

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    if rod {
        borg_record(&st.cmds, Record::TryingUnknown);
    }

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_bolt_unknown` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_bolt_unknown_score(st: &BorgState, sc: &mut FightScratch, dam: i32, typ: i32, rod: bool, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 5, rng) {
        return None;
    }

    let tval = if rod { TV_ROD } else { TV_WAND };

    /* Look for an un-id'd wand */
    for i in 0..i32::from(crate::knowledge::z_info().pack_size) {
        let item = &st.items.items[i as usize];
        if item.iqty == 0 {
            continue;
        }

        if u32::from(item.tval) != tval {
            continue;
        }

        /* known */
        if item.aware {
            continue;
        }

        /* No charges */
        if item.pval == 0 {
            continue;
        }

        /* Not an attacker */
        if rod && contains(&desc(item), b"tried") {
            continue;
        }

        /* Select this wand */
        b_i = i;
    }

    /* None available */
    if b_i < 0 {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, 0, dam, typ, max_range(), 0);

    Some((b_n, (b_i, b_n, )))
}

/// Simulate/Apply the optimal result of ACTIVATING an attack artifact
/// (`borg_attack_aux_activation`).
pub(super) fn borg_attack_aux_activation(
    st: &BorgState,
    activation: crate::borg_types::ActIdx,
    rad: i32,
    dam: i32,
    typ: i32,
    aim: bool,
    selection: i32,
    rng: &mut dyn crate::rng::Draw,
) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_activation_score(st, &mut sc, activation, rad, dam, typ, aim, selection, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Activate the artifact */
    let _ = borg_activate_item(st, activation);

    /* Use target */
    if aim {
        borg_execute(&st.cmds, Command::UseTarget);

        /* Set our shooting flag */
        borg_record(&st.cmds, Record::SuccessfulTarget(-1));
    }

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_activation` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_activation_score(
    st: &BorgState, sc: &mut FightScratch,
    activation: crate::borg_types::ActIdx,
    rad: i32,
    dam: i32,
    typ: i32,
    _aim: bool,
    _selection: i32,
    rng: &mut dyn crate::rng::Draw,
) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Look for and item with that activation and to see if it is charged */
    if !borg_equips_item(&Means::of(st), activation, true) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of ACTIVATING an attack ring
/// (`borg_attack_aux_ring`).
pub(super) fn borg_attack_aux_ring(st: &BorgState, ring_name: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_ring_score(st, &mut sc, ring_name, rad, dam, typ, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Activate the artifact */
    let _ = borg_activate_ring(st, ring_name);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_ring` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_ring_score(st: &BorgState, sc: &mut FightScratch, ring_name: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Look for that ring and to see if it is charged */
    if !borg_equips_ring(&Means::of(st), ring_name) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of ACTIVATING a DRAGON ARMOUR
/// (`borg_attack_aux_dragon`).
pub(super) fn borg_attack_aux_dragon(st: &BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_dragon_score(st, &mut sc, sval, rad, dam, typ, selection, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Activate the scale mail */
    let _ = borg_activate_dragon(st, sval);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_dragon` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_dragon_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, _selection: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Randart dragon armors do not activate for breath */
    if st.items.items[(inven_wield() + 6) as usize].art_idx != crate::borg_types::ArtIdx::NONE {
        return None;
    }

    /* Look for that scale mail and charged*/
    if !borg_equips_dragon(&Means::of(st), sval) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_arc_score(st, sc, rad, dam, typ, max_range());

    Some((b_n, (b_n, )))
}

/// The sleep ii activation of Holcolleth (`borg_attack_aux_artifact_holcolleth`).
pub(super) fn borg_attack_aux_artifact_holcolleth(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_artifact_holcolleth_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    if borg_activate_item(st, st.act.sleepii) {
        /* Value */
        d
    } else {
        borg_note(&st.log, "# Failed to properly activate the artifact");
        0
    }
}

/// The score of `borg_attack_aux_artifact_holcolleth` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_artifact_holcolleth_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    if !borg_equips_item(&Means::of(st), st.act.sleepii, true) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    /* value is d, enhance the value for rogues and rangers so that
     * they can use their critical hits.
     */
    let d = p1 - p2;

    Some((d, (d, )))
}
