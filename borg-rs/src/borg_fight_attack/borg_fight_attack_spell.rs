//! Attack spells: bolts, the reserve bolt, dispels; score and act.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// The class's main attack spell, which is not penalized for its mana
/// (`primary_spell_for_class`).
pub(super) fn primary_spell_for_class(borg: &crate::borg::Borg) -> borg_spells {
    match tr(&borg, BI_CLASS) {
        CLASS_MAGE => MAGIC_MISSILE,
        CLASS_DRUID => STINKING_CLOUD,
        CLASS_PRIEST => ORB_OF_DRAINING,
        CLASS_NECROMANCER => NETHER_BOLT,
        _ => MAGIC_MISSILE,
    }
}

/// "Really penalize use of mana needed for final teleport": the mana each
/// class keeps (`penalty`).
pub(super) fn class_penalty(borg: &crate::borg::Borg) -> i32 {
    match tr(&borg, BI_CLASS) {
        CLASS_MAGE => 6,
        CLASS_RANGER => 22,
        CLASS_ROGUE => 20,
        CLASS_PRIEST => 8,
        CLASS_PALADIN => 20,
        CLASS_NECROMANCER => 10,
        _ => 0,
    }
}

/// Simulate/Apply the optimal result of using a "normal" attack spell
/// (`borg_attack_aux_spell_bolt`).
///
/// Take into account the failure rate of spells/objects/etc.  XXX XXX XXX
pub fn borg_attack_aux_spell_bolt(
    st: &BorgState,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
    is_arc: bool,
    rng: &mut dyn crate::rng::Draw,
) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_spell_bolt_score(st, &mut sc, spell, rad, dam, typ, max_range, is_arc, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    let _ = borg_spell(st, spell);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_spell_bolt` (Track O, O3): the donor's
/// simulation of it, with the value its second pass returned (the weak
/// primary-spell caster's value skips the mana penalties only while
/// simulating). `None` where the donor returned 0.
#[allow(clippy::too_many_arguments)]
pub(crate) fn borg_attack_aux_spell_bolt_score(
    st: &BorgState,
    sc: &mut FightScratch,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
    is_arc: bool,
    rng: &mut dyn crate::rng::Draw,
) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if sc.roll_paranoia
        && ((tr(&st.borg, BI_CLASS) != CLASS_MAGE && tr(&st.borg, BI_CLASS) != CLASS_NECROMANCER)
            && tr(&st.borg, BI_CLEVEL) <= 2)
        && rng.randint0(100) < 1
    {
        return None;
    }

    /* Not if low on food */
    if low_on_food(&Means::of(st)) {
        return None;
    }

    /* Require ability (right now) */
    if !borg_spell_okay_fail(&Means::of(st), spell, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    /* Choose optimal location */
    let mut b_n = if is_arc {
        borg_launch_arc_score(st, sc, rad, dam, typ, max_range)
    } else {
        borg_launch_bolt_score(st, sc, rad, dam, typ, max_range, 0)
    };

    let primary = primary_spell_for_class(&st.borg);

    /* weak mages need that spell, they don't get penalized (the donor
     * skipped the penalties only while simulating; the value with them is
     * what its second pass returned) */
    /* weak == those that can't teleport reliably anyway */
    let unpenalized = b_n;
    let weak_primary = spell == primary
        && (!borg_spell_legal_fail(&Means::of(st), TELEPORT_SELF, 15) || tr(&st.borg, BI_MAXCLEVEL) <= 30);

    /* Penalize mana usage except on MM */
    let spell_power = borg_get_spell_power(&st.game, &st.magic, spell);
    if spell != primary {
        /* Standard penalty */
        b_n -= spell_power;

        /* Extra penalty if the cost far outweighs the damage */
        if tr(&st.borg, BI_MAXSP) < 50 && spell_power > b_n {
            b_n -= spell_power;
        }

        /* Penalize use of reserve mana */
        if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
            b_n -= spell_power * 3;
        }

        /* Penalize use of deep reserve mana */
        if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 3 {
            b_n -= spell_power * 5;
        }
    }

    /* Really penalize use of mana needed for final teleport */
    let penalty = class_penalty(&st.borg);
    if tr(&st.borg, BI_MAXSP) > 30 && tr(&st.borg, BI_CURSP) - spell_power < penalty {
        b_n -= spell_power * 750;
    }

    /* Simulation */
    if weak_primary {
        return Some((unpenalized, (b_n, )));
    }
    Some((b_n, (b_n, )))
}

/// The same as `borg_attack_aux_spell_bolt` only in an emergency case:
/// the borg will enter negative mana casting this
/// (`borg_attack_aux_spell_bolt_reserve`).
pub(super) fn borg_attack_aux_spell_bolt_reserve(
    st: &mut BorgState,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_spell_bolt_reserve_score(st, &mut sc, spell, rad, dam, typ, max_range);
    sc.end_performing(st);
    let Some((b_n, ())) = scored else {
        return 0;
    };

    /* Cast the spell with fake mana */
    st.borg.trait_[BI_CURSP as usize] = tr(&st.borg, BI_MAXSP);
    if borg_spell_fail(st, spell, 25) {
        /* Note the use of the emergency spell */
        borg_note(&st.log, "# Emergency use of an Attack Spell.");

        /* verify use of spell */
        /* borg_keypress('y'); */
    }

    /* Use target */
    borg_queue_direction(&st.cmds, Dir(5));

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /* restore true mana */
    st.borg.trait_[BI_CURSP as usize] = 0;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_spell_bolt_reserve` (Track O, O3): the
/// donor's simulation of it. It takes the state mutably because, as the
/// donor, it scores with the mana raised to the maximum on the live state
/// (the spell checks read it there) and restores it before returning.
pub(super) fn borg_attack_aux_spell_bolt_reserve_score(
    st: &mut BorgState,
    sc: &mut FightScratch,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
) -> Option<(i32, ())> {
    let mut near_monsters = 0;

    /* Fake our Mana */
    let sv_mana = tr(&st.borg, BI_CURSP);

    /* Only Weak guys should try this */
    if tr(&st.borg, BI_CLEVEL) >= 15 {
        return None;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Not if low on food */
    if tr(&st.borg, BI_FOOD) == 0 && (tr(&st.borg, BI_ISWEAK) != 0 && borg_spell_legal(&Means::of(st), REMOVE_HUNGER)) {
        return None;
    }

    /* Must not have enough mana right now */
    if borg_spell_okay_fail(&Means::of(st), spell, 25) {
        return None;
    }

    /* Must be dangerous */
    if danger_here(st, 1, true) < avoid(&st.borg) * 2 {
        return None;
    }

    /* Find the monster */
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* check the location */
        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        /* Distance components */
        let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
        let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

        /* Distance */
        let d = ax.max(ay);

        /* Count the number of close monsters
         * There should only be one close monster.
         * We do not want to risk fainting.
         */
        if cfg!(feature = "vanilla-angband") {
            /* The stock Borg's block has no braces: it counts a close
             * monster, then checks the first live monster at any distance
             * and stops there (#502) */
            if d < 7 {
                near_monsters += 1;
            }
            if i32::from(kill.power) > dam + 4 {
                return None;
            }
            if tr(&st.borg, BI_CDEPTH) == 0 {
                return None;
            }
            break;
        }
        if d < 7 {
            near_monsters += 1;

            /* If it has too many hp to be taken out with this */
            /* spell, don't bother trying */
            /* NOTE: the +4 is because the damage is toned down
            as an 'average damage' */
            if i32::from(kill.power) > dam + 4 {
                return None;
            }

            /* Do not use it in town */
            if tr(&st.borg, BI_CDEPTH) == 0 {
                return None;
            }
        }
    }

    /* Should only be 1 near monster */
    if near_monsters > 1 {
        return None;
    }

    /* Require ability (with faked mana) */
    st.borg.trait_[BI_CURSP as usize] = tr(&st.borg, BI_MAXSP);
    if !borg_spell_okay_fail(&Means::of(st), spell, 25) {
        /* Restore Mana */
        st.borg.trait_[BI_CURSP as usize] = sv_mana;
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range, 0);

    /* Restore Mana */
    st.borg.trait_[BI_CURSP as usize] = sv_mana;

    /* return the value */
    Some((b_n, ()))
}

/// Simulate/Apply the optimal result of using a "dispel" attack spell
/// (`borg_attack_aux_spell_dispel`).
pub(super) fn borg_attack_aux_spell_dispel(st: &BorgState, spell: borg_spells, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_spell_dispel_score(st, &mut sc, spell, dam, typ, rng);
    sc.end_performing(st);
    let Some((_, (b_n, ))) = scored else {
        return 0;
    };

    /* Cast the prayer */
    let _ = borg_spell(st, spell);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_spell_dispel` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_spell_dispel_score(st: &BorgState, sc: &mut FightScratch, spell: borg_spells, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Not if low on food */
    if low_on_food(&Means::of(st)) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Require ability */
    if !borg_spell_okay_fail(&Means::of(st), spell, 25) {
        return None;
    }

    /* Choose optimal location--radius defined as 10 */
    let mut b_n = borg_launch_bolt_score(st, sc, 10, dam, typ, max_range(), 0);

    let spell_power = borg_get_spell_power(&st.game, &st.magic, spell);

    /* Penalize mana usage */
    b_n -= spell_power;

    /* Penalize use of reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
        b_n -= spell_power * 3;
    }

    /* Penalize use of deep reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 3 {
        b_n -= spell_power * 5;
    }

    /* Really penalize use of mana needed for final teleport */
    let penalty = class_penalty(&st.borg);
    if tr(&st.borg, BI_MAXSP) > 30 && tr(&st.borg, BI_CURSP) - spell_power < penalty {
        b_n -= spell_power * 750;
    }

    /* the stock Borg penalizes it a second time below 6 points (#502) */
    if cfg!(feature = "vanilla-angband") && tr(&st.borg, BI_MAXSP) > 30 && tr(&st.borg, BI_CURSP) - spell_power < 6 {
        b_n -= spell_power * 750;
    }

    /* never tap if we previously missed a tap */
    if sc.target_closest < 0 && BORG_ATTACK_TAP_UNLIFE as i32 == typ && b_n > 0 {
        sc.target_closest = 0;
        return None;
    }

    Some((b_n, (b_n, )))
}
