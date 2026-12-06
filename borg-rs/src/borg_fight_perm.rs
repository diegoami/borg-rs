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

use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, HASTE_SELF, HEROISM, MANA_CHANNEL, PROTECTION_FROM_EVIL,
    RAPID_REGENERATION, RESISTANCE, RESIST_POISON, SENSE_INVISIBLE, SMITE_EVIL, VENOM,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURSP, BI_ISBLIND, BI_ISCONFUSED, BI_ISFORGET, BI_LIGHT, BI_MAXHP,
    BI_MAXSP, BI_SINV, BI_WB_POIS, BI_WB_POIS3, BI_WS_EVIL,
};
use crate::borg_inventory::borg_slot;
use crate::borg_io::borg_note;
use crate::borg_item_use::{borg_activate_item, borg_equips_item, borg_quaff_potion};
use crate::borg_magic::{
    borg_get_spell_power, borg_heroism_level, borg_spell, borg_spell_fail, borg_spell_okay_fail,
};
use crate::headers::list_tvals_h::TV_POTION;
use crate::state::BorgState;
use crate::track_r::permanent_buffs::{
    Buff, Choice, Gate, Phase, ResistanceSource, Rest, Threat,
};
use crate::track_r::{self, effects::Effect};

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


fn fail_allowed(st: &BorgState, buff: Buff) -> i32 {
    let on_level = st.borg.mon.unique != 0;
    let nearby = st.borg.near.unique != 0;

    track_r::buff_allowed_failure(
        Threat {
            buff,
            on_level,
            nearby,
        },
    )
}

fn affordable(st: &BorgState, cost: i32, poison_only: bool) -> bool {
    let unique = !poison_only && st.borg.mon.unique != 0;
    let mana = st.borg.tr(BI_CURSP);

    track_r::buff_gate(
        Gate::Affordable {
            cost,
            mana,
            unique,
            poison_only,
        },
    )
}

fn impaired(st: &BorgState) -> bool {
    st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0
}

fn new_effect(active: bool) -> bool {
    track_r::buff_gate(Gate::NewEffect { active })
}

fn clear_head(impaired: bool) -> bool {
    track_r::buff_gate(Gate::ClearHead { impaired })
}

fn require_unique(present: bool) -> bool {
    track_r::buff_gate(Gate::Unique { present })
}

fn level_times_1000(st: &BorgState) -> i32 {
    st.borg.tr(BI_CLEVEL) * 1000
}

/// The adapter attempts the source only in execution, then applies the
/// selected writes. Some legacy buffs count an unsuccessful attempt.
fn finish(
    st: &mut BorgState,
    buff: Buff,
    attempt: impl FnOnce(&mut BorgState) -> bool,
) -> i32 {
    let phase = if st.traits.simulate {
        Phase::Simulate
    } else {
        Phase::Execute {
            succeeds: attempt(st),
        }
    };
    let result = track_r::buff_result(buff, phase);
    if let Some(timeout) = result.see_invisible {
        st.borg.see_inv = timeout;
    }
    match result.rest {
        Rest::NoChange => {}
        Rest::Fixed(timeout) => st.borg.no_rest_prep = timeout,
        Rest::PerLevel => st.borg.no_rest_prep = level_times_1000(st),
    }
    result.score
}

fn borg_perma_aux_bless(st: &mut BorgState) -> i32 {
    let buff = Buff::Bless;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.bless)
        || !clear_head(impaired(st))
        || !borg_spell_okay_fail(st, BLESS, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, BLESS);
    let level = st.borg.tr(BI_CLEVEL);
    if track_r::buff_gate(Gate::CheckBlessCost { level })
        && !affordable(st, cost, false)
    {
        return 0;
    }
    finish(
        st,
        buff,
        |st| borg_spell(st, BLESS),
    )
}

fn resistance_needed(st: &BorgState, buff: Buff) -> bool {
    let t = &st.borg.temp;
    track_r::buff_gate(
        Gate::Resistance {
            buff,
            fire: t.res_fire,
            acid: t.res_acid,
            electricity: t.res_elec,
            cold: t.res_cold,
            poison: t.res_pois,
        },
    )
}

fn borg_perma_aux_resist(st: &mut BorgState) -> i32 {
    let buff = Buff::Resistance;
    let fail = fail_allowed(st, buff);
    if !resistance_needed(st, buff) || !borg_spell_okay_fail(st, RESISTANCE, fail) {
        return 0;
    }
    let cost = borg_get_spell_power(st, RESISTANCE);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(
        st,
        buff,
        |st| borg_spell_fail(st, RESISTANCE, fail),
    )
}

fn resistance_activation(st: &BorgState, source: ResistanceSource) -> i32 {
    match source {
        ResistanceSource::ResistAll => st.act.resist_all,
        ResistanceSource::RageBlessResist => st.act.rage_bless_resist,
    }
}

fn borg_perma_aux_resist_colluin(st: &mut BorgState) -> i32 {
    if !resistance_needed(st, Buff::ResistanceActivation)
        || !require_unique(st.borg.near.unique != 0)
    {
        return 0;
    }
    let order = track_r::resistance_activation_order();
    if !order
        .0
        .into_iter()
        .any(|source| borg_equips_item(st, resistance_activation(st, source), true))
    {
        return 0;
    }
    finish(
        st,
        Buff::ResistanceActivation,
        |st| {
            order
                .0
                .into_iter()
                .any(|source| borg_activate_item(st, resistance_activation(st, source)))
        },
    )
}

fn borg_perma_aux_resist_p(st: &mut BorgState) -> i32 {
    let buff = Buff::PoisonResistance;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.res_pois)
        || !require_unique(st.borg.mon.unique != 0)
        || !borg_spell_okay_fail(st, RESIST_POISON, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, RESIST_POISON);
    if !affordable(st, cost, true) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell_fail(st, RESIST_POISON, fail)
    })
}

fn borg_perma_aux_speed(st: &mut BorgState) -> i32 {
    let buff = Buff::Speed;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.speed.fast) || !borg_spell_okay_fail(st, HASTE_SELF, fail) {
        return 0;
    }
    let cost = borg_get_spell_power(st, HASTE_SELF);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell_fail(st, HASTE_SELF, fail)
    })
}

fn borg_perma_aux_prot_evil(st: &mut BorgState) -> i32 {
    if !new_effect(st.borg.temp.prot_from_evil) {
        return 0;
    }
    let buff = Buff::ProtectionFromEvil;
    let fail = fail_allowed(st, buff);
    if !borg_spell_okay_fail(st, PROTECTION_FROM_EVIL, fail) {
        return 0;
    }
    let cost = borg_get_spell_power(st, PROTECTION_FROM_EVIL);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell_fail(st, PROTECTION_FROM_EVIL, fail)
    })
}

fn borg_perma_aux_fastcast(st: &mut BorgState) -> i32 {
    let buff = Buff::FastCast;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.fastcast)
        || !clear_head(impaired(st))
        || !borg_spell_okay_fail(st, MANA_CHANNEL, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, MANA_CHANNEL);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(
        st,
        buff,
        |st| borg_spell(st, MANA_CHANNEL),
    )
}

fn borg_perma_aux_hero(st: &mut BorgState) -> i32 {
    let buff = Buff::Heroism;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.hero) || !clear_head(impaired(st)) {
        return 0;
    }
    let level = st.borg.tr(BI_CLEVEL);
    let threshold = borg_heroism_level(st);
    if !track_r::buff_gate(Gate::Heroism { level, threshold })
        || !borg_spell_okay_fail(st, HEROISM, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, HEROISM);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell(st, HEROISM)
    })
}

fn borg_perma_aux_regen(st: &mut BorgState) -> i32 {
    let buff = Buff::Regeneration;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.regen) || !clear_head(impaired(st) || st.borg.tr(BI_ISFORGET) != 0)
    {
        return 0;
    }
    let max_hp = st.borg.tr(BI_MAXHP);
    if !track_r::buff_gate(Gate::Regeneration { max_hp })
        || !borg_spell_okay_fail(st, RAPID_REGENERATION, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, RAPID_REGENERATION);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell(st, RAPID_REGENERATION)
    })
}

fn borg_perma_aux_smite_evil(st: &mut BorgState) -> i32 {
    let buff = Buff::SmiteEvil;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.smite_evil || st.borg.tr(BI_WS_EVIL) != 0)
        || !clear_head(impaired(st))
        || !borg_spell_okay_fail(st, SMITE_EVIL, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, SMITE_EVIL);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell(st, SMITE_EVIL)
    })
}

fn borg_perma_aux_venom(st: &mut BorgState) -> i32 {
    let buff = Buff::Venom;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.venom || st.borg.tr(BI_WB_POIS) != 0
        || (crate::track_r::PATCHED_V17 && st.borg.tr(BI_WB_POIS3) != 0))
        || !clear_head(impaired(st))
        || !borg_spell_okay_fail(st, VENOM, fail)
    {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell(st, VENOM)
    })
}

fn borg_perma_aux_berserk(st: &mut BorgState) -> i32 {
    let buff = Buff::Berserk;
    let fail = fail_allowed(st, buff);
    if !new_effect(st.borg.temp.berserk)
        || !clear_head(impaired(st))
        || !borg_spell_okay_fail(st, BERSERK_STRENGTH, fail)
    {
        return 0;
    }
    let cost = borg_get_spell_power(st, BERSERK_STRENGTH);
    if !affordable(st, cost, false) {
        return 0;
    }
    finish(st, buff, |st| {
        borg_spell(st, BERSERK_STRENGTH)
    })
}

fn borg_perma_aux_berserk_potion(st: &mut BorgState) -> i32 {
    if !require_unique(st.borg.near.unique != 0)
        || !new_effect(st.borg.temp.hero || st.borg.temp.berserk)
        || borg_slot(st, TV_POTION as i32, st.item_val.sv_potion_berserk) == -1
    {
        return 0;
    }
    finish(
        st,
        Buff::BerserkPotion,
        |st| borg_quaff_potion(st, st.item_val.sv_potion_berserk),
    )
}

fn borg_perma_aux_see_inv(st: &mut BorgState) -> i32 {
    let buff = Buff::SeeInvisible;
    let impaired = impaired(st);
    let permanent = !impaired && st.borg.tr(BI_SINV) != 0;
    let timeout = st.borg.see_inv;
    if !track_r::buff_gate(
        Gate::SeeInvisible {
            impaired,
            permanent,
            timeout,
        },
    ) {
        return 0;
    }
    let fail = fail_allowed(st, buff);
    if !borg_spell_okay_fail(st, SENSE_INVISIBLE, fail) {
        return 0;
    }
    let glow = st.cave.grid(st.borg.c.x, st.borg.c.y).info & BORG_GLOW != 0;
    let radius = if glow { 0 } else { st.borg.tr(BI_LIGHT) };
    if !track_r::buff_gate(Gate::Light { glow, radius }) {
        return 0;
    }
    finish(
        st,
        buff,
        |st| borg_spell_fail(st, SENSE_INVISIBLE, fail),
    )
}

fn borg_perma_aux(st: &mut BorgState, buff: Buff) -> i32 {
    match buff {
        Buff::Speed => borg_perma_aux_speed(st),
        Buff::ProtectionFromEvil => borg_perma_aux_prot_evil(st),
        Buff::Bless => borg_perma_aux_bless(st),
        Buff::Resistance => borg_perma_aux_resist(st),
        Buff::ResistanceActivation => borg_perma_aux_resist_colluin(st),
        Buff::PoisonResistance => borg_perma_aux_resist_p(st),
        Buff::FastCast => borg_perma_aux_fastcast(st),
        Buff::Heroism => borg_perma_aux_hero(st),
        Buff::Berserk => borg_perma_aux_berserk(st),
        Buff::BerserkPotion => borg_perma_aux_berserk_potion(st),
        Buff::SmiteEvil => borg_perma_aux_smite_evil(st),
        Buff::Venom => borg_perma_aux_venom(st),
        Buff::Regeneration => borg_perma_aux_regen(st),
        Buff::Glyph => 0,
        Buff::SeeInvisible => borg_perma_aux_see_inv(st),
    }
}

/// Walk around with certain spells on if you can afford to do so.
pub fn borg_perma_spell(st: &mut BorgState) -> bool {
    // The donor leaves simulation enabled after an early return or no winner.
    st.traits.simulate = true;
    let depth = st.borg.tr(BI_CDEPTH);
    let level = if depth == 0 { 0 } else { st.borg.tr(BI_CLEVEL) };
    if !track_r::buff_gate(
        Gate::Depth { depth, level },
    ) {
        return false;
    }
    let current = st.borg.tr(BI_CURSP);
    let maximum = st.borg.tr(BI_MAXSP);
    if !track_r::buff_gate(
        Gate::Mana { current, maximum },
    ) {
        return false;
    }

    let mut best: Option<Choice> = None;
    for &buff in track_r::buff_order().0 {
        let candidate = Choice {
            buff,
            score: borg_perma_aux(st, buff),
        };
        let best_score = best.map_or(0, |choice| choice.score);
        if track_r::buff_preferred(best_score, candidate) {
            best = Some(candidate);
        }
    }

    let Some(Choice { buff, score }) = best else {
        return false;
    };
    borg_note(
        st,
        &format!(
            "# Performing perma-spell type {} with value {score}",
            buff as i32
        ),
    );
    st.traits.simulate = false;
    let executed_score = borg_perma_aux(st, buff);
    track_r::observe(Effect::BuffSelected {
        buff,
        score,
        executed_score,
        simulated: st.traits.simulate,
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;

    #[test]
    fn no_rest_prep_does_not_wrap_at_high_level() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CLEVEL as usize] = 35;
        st.borg.no_rest_prep = level_times_1000(&st);
        assert_eq!(st.borg.no_rest_prep, 35_000);
        assert!(st.borg.no_rest_prep > 0);
    }
}
