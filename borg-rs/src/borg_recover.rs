//! Port of `borg-recover.c`: attempt to recover from damage and such after
//! a battle.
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

use crate::borg_danger::borg_danger;
use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, borg_note, KC_ENTER};
use crate::borg_item_use::{
    borg_activate_item, borg_eat, borg_quaff_crit, borg_quaff_potion, borg_read_scroll,
    borg_use_staff, borg_use_staff_fail, borg_zap_rod, borg_quaff_unknown, borg_eat_unknown, borg_use_unknown,
};
use crate::borg_light::{borg_check_light_only, borg_maintain_light, BorgNeed};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay};
use crate::borg_flow_misc;
use crate::engine;
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, CURE_POISON, HEALING, HERBAL_CURING, HEROISM, HOLY_WORD, MINOR_HEALING,
    RECHARGING, REMEMBRANCE, REMOVE_HUNGER, RESTORATION, REVITALIZE, UNHOLY_REPRIEVE,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CRSFEAR, BI_CURHP, BI_CURSP, BI_FOOD, BI_ISAFRAID, BI_ISBLIND,
    BI_ISCONFUSED, BI_ISCUT, BI_ISFIXALL, BI_ISFIXCON, BI_ISFIXDEX, BI_ISFIXEXP, BI_ISFIXINT,
    BI_ISFIXSTR, BI_ISFIXWIS, BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISIMAGE, BI_ISPOISONED, BI_ISSTUN,
    BI_ISWEAK, BI_MAXHP, BI_MAXSP,
};
use crate::headers::list_tvals_h::{TV_FOOD, TV_MUSHROOM, TV_ROD};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r::effects::Effect;
use crate::track_r::{recovery_cure_gate as cure_gate, recovery_rest_gate as rest_gate};
use crate::track_r::recovery::cures::{
    Activation, CheapCure, CheapPlan, Cure, Gate, LaterCure, LaterPlan, Potion, Rod, Treatment,
    CHEAP_CURES, LATER_CURES,
};
use crate::track_r::recovery::{RestAilment, RestEffect, RestGate, RestKind, RestNeed, RestPlan, RestResource};

/// `GOAL_RECOVER` (borg-flow.h): the goal of flowing somewhere safe to rest.
const GOAL_RECOVER: i16 = 9;

/// A literal key (`borg_keypress('R')` etc.).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// The rest keys `R`, `c`, Enter (`c` is `'&'` or `'*'`).
fn rest(st: &mut BorgState, c: u8) {
    borg_keypress(st, key(b'R'));
    borg_keypress(st, key(c));
    borg_keypress(st, KC_ENTER);
}

/// `borg_items[borg_slot(TV_ROD, sval)].pval == 0`: the rod is charging.
///
/// Like C, this assumes the slot exists (the caller has checked
/// `borg.has[kind]`); a missing rod would index `borg_items[-1]` in C and
/// panics here.
fn rod_charging(st: &mut BorgState, sval: i32) -> bool {
    let slot = borg_slot(st, TV_ROD as i32, sval);
    st.items.items[slot as usize].pval == 0
}

/// Attempt to recover from damage and such after a battle.
///
/// Note that resting while in danger is counter-productive, unless
/// the danger is low, in which case it may induce "farming".
///
/// Note that resting while recall is active will often cause you
/// to lose hard-won treasure from nasty monsters, so we disable
/// resting when waiting for recall in the dungeon near objects.
///
/// First we try spells/prayers, which are "free", and then we
/// try food, potions, scrolls, staffs, rods, artifacts, etc.
///
/// XXX XXX XXX
/// Currently, we use healing spells as if they were "free", but really,
/// this is only true if the "danger" is less than the "reward" of doing
/// the healing spell, and if there are no monsters which might soon step
/// around the corner and attack.
pub fn borg_recover(st: &mut BorgState) -> bool {
    /*** Handle annoying situations ***/
    let need = borg_maintain_light(st);
    if need == BorgNeed::MetNeed {
        return true;
    } else if need == BorgNeed::UnmetNeed {
        borg_note(st, "# Need to refuel but cant!");
    }

    /*** Do not recover when in danger ***/

    // Look around for danger
    let p = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);

    // Never recover in dangerous situations
    let risk = crate::track_r::recovery::RecoveryRisk {
        danger: p,
        avoidance: i32::from(st.borg.avoidance),
    };
    if crate::track_r::recovery_is_dangerous(risk, native_recovery_is_dangerous) {
        return false;
    }

    /*** Roll for "paranoia" ***/

    // One shared draw, after the same early exits and before reading HP.
    let draw = engine::randint0(100);
    crate::track_r::observe(Effect::RecoveryDraw(draw));
    let roll = crate::track_r::recovery::RecoveryRoll {
        roll: draw,
        below_half_hp: st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2,
        below_quarter_hp: st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 4,
    };
    let q = crate::track_r::recovery_roll(roll, native_recovery_roll);

    let cheap = crate::track_r::cheap_recovery(native_cheap_recovery);
    for cure in CHEAP_CURES {
        if cheap_cure_ready(st, cure, q, p) && try_cheap_cure(st, cure, &cheap) {
            let reason = match cure {
                CheapCure::Stun => Some("Cure Stun"),
                CheapCure::HeavyStun => Some("Cure Heavy Stun"),
                CheapCure::Cuts => Some("Cure Cuts"),
                CheapCure::Poison => Some("Cure poison"),
                CheapCure::Fear => Some("Cure fear"),
                _ => None,
            };
            if matches!(cure, CheapCure::Damage) {
                borg_note(st, "# heal damage (recovering)");
            } else if let Some(reason) = reason {
                borg_note(st, &format!("# {reason} - danger {p}"));
            }
            return true;
        }
    }

    let later = crate::track_r::later_recovery(native_later_recovery);
    for cure in LATER_CURES {
        if later_cure_ready(st, cure, q) && try_later_cure(st, cure, &later) {
            return true;
        }
    }

    if needs_rod_rest(st)
        && rest_has_no_ailment(st, RestKind::RechargeRod)
        && borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x)
        && !borg_spell_okay(st, RECHARGING)
    {
        apply_rest(st, RestKind::RechargeRod, p);
        return true;
    }

    let depth = st.borg.tr(BI_CDEPTH);
    if rest_has_no_ailment(st, RestKind::Healing)
        && needs_healing_rest(st, depth)
        && borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x)
        && healing_rest_position(st, p)
    {
        if !borg_check_light_only(st) {
            apply_rest(st, RestKind::Healing, p);
        } else {
            borg_note(st, "# Lighted the darkened room instead of resting.");
        }
        return true;
    }

    if mana_rest_candidate(st)
        && rest_needed(st, RestResource::RefillMana)
        && {
            let avoidance = i32::from(st.borg.avoidance);
            rest_gate(RestGate::ManaDanger { danger: p, avoidance }, || p < avoidance / 10)
        }
        && borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x)
        && rest_has_no_ailment(st, RestKind::Mana)
        && {
            let food = st.borg.tr(BI_FOOD);
            rest_gate(RestGate::ManaFood(food), || food > 2)
        }
    {
        apply_rest(st, RestKind::Mana, p);
        return true;
    }

    // Nope
    false
}

fn needs_rod_rest(st: &mut BorgState) -> bool {
    let kv_recall = st.item_val.kv_rod_recall as usize;
    let kv_healing = st.item_val.kv_rod_healing as usize;
    if st.borg.has[kv_recall] == 0 && st.borg.has[kv_healing] == 0 {
        return false;
    }
    let healing = st.borg.has[kv_healing] != 0 && rod_charging(st, st.item_val.sv_rod_healing);
    let recall = !healing && st.borg.has[kv_recall] != 0 && rod_charging(st, st.item_val.sv_rod_recall);
    rest_gate(RestGate::ChargingRod { healing, recall }, || healing || recall)
}

fn rest_has_no_ailment(st: &BorgState, kind: RestKind) -> bool {
    let blocker = kind.blockers().iter().copied().find(|ailment| {
        st.borg.tr(match ailment {
            RestAilment::Blind => BI_ISBLIND,
            RestAilment::Poisoned => BI_ISPOISONED,
            RestAilment::Cut => BI_ISCUT,
            RestAilment::Weak => BI_ISWEAK,
            RestAilment::Hungry => BI_ISHUNGRY,
        }) != 0
    });
    rest_gate(RestGate::Clear(blocker), || blocker.is_none())
}

fn needs_healing_rest(st: &BorgState, depth: i32) -> bool {
    let condition = [BI_ISCONFUSED, BI_ISIMAGE, BI_ISAFRAID, BI_ISSTUN, BI_ISHEAVYSTUN]
        .into_iter().any(|trait_id| st.borg.tr(trait_id) != 0);
    let hp = !condition && rest_needed(st, RestResource::HitPoints);
    let mana = !condition && !hp && rest_needed(st, RestResource::HealingMana { depth });
    rest_gate(RestGate::HealingReason { condition, hp, mana }, || condition || hp || mana)
}

fn healing_rest_position(st: &BorgState, danger: i32) -> bool {
    let scary = st.borg.mon.scary;
    let fear = if scary {
        0
    } else {
        i32::from(st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize])
    };
    let recovering = !scary && danger <= fear && st.borg.goal.type_0 == GOAL_RECOVER;
    rest_gate(
        RestGate::HealingPosition { scary, danger, fear, recovering },
        || !scary && danger <= fear && !recovering,
    )
}

fn mana_rest_candidate(st: &BorgState) -> bool {
    let max_mana = st.borg.tr(BI_MAXSP);
    let level = if max_mana != 0 { st.borg.tr(BI_CLEVEL) } else { 0 };
    let depth = if max_mana != 0 && level > 40 { st.borg.tr(BI_CDEPTH) } else { 0 };
    rest_gate(
        RestGate::ManaCandidate { max_mana, level, depth },
        || max_mana != 0 && (level <= 40 || depth >= 85),
    )
}

fn curable_fear(st: &BorgState) -> bool {
    let afraid = st.borg.tr(BI_ISAFRAID) != 0;
    let cursed = afraid && st.borg.tr(BI_CRSFEAR) != 0;
    cure_gate(Gate::CurableFear { afraid, cursed }, || afraid && !cursed)
}

fn below_half_hp(st: &BorgState) -> bool {
    let hp = st.borg.tr(BI_CURHP);
    let maximum = st.borg.tr(BI_MAXHP);
    cure_gate(Gate::BelowHalfHp { hp, maximum }, || hp < maximum / 2)
}

fn cheap_cure_ready(st: &BorgState, cure: CheapCure, roll: i32, danger: i32) -> bool {
    use CheapCure::*;

    let active = match cure {
        Stun => st.borg.tr(BI_ISSTUN) != 0,
        HeavyStun => st.borg.tr(BI_ISHEAVYSTUN) != 0,
        Cuts => st.borg.tr(BI_ISCUT) != 0,
        Poison => st.borg.tr(BI_ISPOISONED) != 0,
        Fear => curable_fear(st),
        Hunger => st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0,
        Hallucination => st.borg.tr(BI_ISIMAGE) != 0,
        Damage => below_half_hp(st),
        Experience => st.borg.tr(BI_ISFIXEXP) != 0,
        Stats => [BI_ISFIXSTR, BI_ISFIXINT, BI_ISFIXWIS, BI_ISFIXDEX, BI_ISFIXCON, BI_ISFIXALL]
            .into_iter().any(|stat| st.borg.tr(stat) != 0),
        Reprieve => [BI_ISFIXSTR, BI_ISFIXINT, BI_ISFIXCON].into_iter().any(|stat| st.borg.tr(stat) != 0)
            && {
                let hp = st.borg.tr(BI_CURHP);
                cure_gate(Gate::ReprieveHp(hp), || hp > 90)
            },
    };
    let native = || active && (matches!(cure, HeavyStun | Experience | Stats | Reprieve) || roll < 75);
    if !cure_gate(Gate::Cheap { cure, active, roll }, native) {
        return false;
    }
    if matches!(cure, Damage) {
        let (mana, max_mana) = if danger == 0 {
            (st.borg.tr(BI_CURSP), st.borg.tr(BI_MAXSP))
        } else {
            (0, 0)
        };
        return cure_gate(Gate::CanHealCheaply { danger, mana, max_mana }, || danger == 0 && mana > max_mana / 4);
    }
    true
}

fn later_cure_ready(st: &BorgState, cure: LaterCure, roll: i32) -> bool {
    use LaterCure::*;

    let active = match cure {
        Stun => st.borg.tr(BI_ISSTUN) != 0,
        HeavyStun => st.borg.tr(BI_ISHEAVYSTUN) != 0,
        Cuts => st.borg.tr(BI_ISCUT) != 0,
        Poison => st.borg.tr(BI_ISPOISONED) != 0,
        Blindness => st.borg.tr(BI_ISBLIND) != 0,
        Confusion => st.borg.tr(BI_ISCONFUSED) != 0,
        Fear => curable_fear(st),
        Hunger => st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0,
        Damage => below_half_hp(st),
    };
    cure_gate(Gate::Later { cure, active, roll }, || {
        let threshold = if matches!(cure, HeavyStun) { 95 } else { 25 };
        active && roll < threshold
    })
}

fn native_cheap_recovery() -> CheapPlan {
    use Treatment::*;

    CheapPlan([
        &[
            Activate(Activation::CureBody),
            Activate(Activation::CureCritical),
            Activate(Activation::CureFull),
            Activate(Activation::CureFull2),
            Activate(Activation::CureTemp),
            Activate(Activation::Heal3),
            Cast(MINOR_HEALING),
            Cast(HEALING),
            Cast(HERBAL_CURING),
            Cast(HOLY_WORD),
        ],
        &[
            FastRecoveryMushroom,
            Activate(Activation::CureBody),
            Activate(Activation::CureCritical),
            Activate(Activation::CureFull),
            Activate(Activation::CureFull2),
            Activate(Activation::CureTemp),
            Activate(Activation::Heal3),
            Cast(MINOR_HEALING),
            Cast(HEALING),
            Cast(HERBAL_CURING),
            Cast(HOLY_WORD),
        ],
        &[
            Activate(Activation::CureLight),
            Cast(MINOR_HEALING),
            Cast(HEALING),
            Cast(HERBAL_CURING),
            Cast(HOLY_WORD),
        ],
        &[
            FastRecoveryMushroom,
            Activate(Activation::RemFearPois),
            Cast(HERBAL_CURING),
            Cast(CURE_POISON),
        ],
        &[
            CureMindMushroom,
            Activate(Activation::RemFearPois),
            Cast(HEROISM),
            Cast(BERSERK_STRENGTH),
            Cast(HOLY_WORD),
        ],
        &[Cast(REMOVE_HUNGER), Cast(HERBAL_CURING)],
        &[CureMindMushroom],
        &[
            Activate(Activation::Heal1),
            Activate(Activation::Heal2),
            Activate(Activation::Heal3),
            Cast(HEALING),
            Cast(HOLY_WORD),
            Cast(MINOR_HEALING),
            Cast(HEROISM),
        ],
        &[
            Activate(Activation::RestoreExp),
            Activate(Activation::RestoreStLev),
            Activate(Activation::RestoreLife),
            Cast(REVITALIZE),
            Cast(REMEMBRANCE),
            CastAtHp(UNHOLY_REPRIEVE, 90),
        ],
        &[Cast(RESTORATION), Cast(REVITALIZE)],
        &[Cast(UNHOLY_REPRIEVE)],
    ])
}

fn native_later_recovery() -> LaterPlan {
    use Treatment::*;

    LaterPlan([
        &[
            StaffCuring,
            ZapRod(Rod::Curing),
            ZapRod(Rod::Healing),
            CureCritical { force: false },
        ],
        &[
            CureCritical { force: true },
            StaffCuring,
            ZapRod(Rod::Curing),
            ZapRod(Rod::Healing),
        ],
        &[
            StaffCuring,
            ZapRod(Rod::Curing),
            ZapRod(Rod::Healing),
            Activate(Activation::Heal1),
            Activate(Activation::Heal2),
            CureCriticalBelow(10),
        ],
        &[
            FastRecoveryMushroom,
            Quaff(Potion::CurePoison),
            Waybread,
            FastRecoveryMushroom,
            CureCriticalBelow(10),
            StaffCuring,
            ZapRod(Rod::Curing),
            Activate(Activation::RemFearPois),
            Activate(Activation::FoodWaybread),
        ],
        &[
            FastRecoveryMushroom,
            Quaff(Potion::CureLight),
            Quaff(Potion::CureSerious),
            CureCritical { force: false },
            StaffCuring,
            ZapRod(Rod::Curing),
        ],
        &[
            CureMindMushroom,
            Quaff(Potion::CureSerious),
            CureCritical { force: false },
            StaffCuring,
            Activate(Activation::CureConfusion),
            ZapRod(Rod::Curing),
        ],
        &[
            CureMindMushroom,
            Quaff(Potion::Boldness),
            Quaff(Potion::Heroism),
            Quaff(Potion::Berserk),
            Activate(Activation::RemFearPois),
        ],
        &[HungerScroll, Activate(Activation::Satisfy)],
        &[
            ZapRod(Rod::Healing),
            Quaff(Potion::CureSerious),
            CureCritical { force: false },
            Activate(Activation::CureSerious),
        ],
    ])
}

fn try_cheap_cure(st: &mut BorgState, cure: CheapCure, plan: &CheapPlan) -> bool {
    try_cure(st, Cure::First(cure), plan.treatments(cure))
}

fn try_later_cure(st: &mut BorgState, cure: LaterCure, plan: &LaterPlan) -> bool {
    try_cure(st, Cure::Later(cure), plan.treatments(cure))
}

pub(crate) fn try_cure(st: &mut BorgState, cure: Cure, treatments: &[Treatment]) -> bool {
    crate::track_r::observe(Effect::BeginCure(cure));
    let succeeded = treatments.iter().copied().any(|treatment| {
        let succeeded = apply_treatment(st, treatment);
        crate::track_r::observe(Effect::Treatment { treatment, succeeded });
        succeeded
    });
    crate::track_r::observe(Effect::EndCure { succeeded });
    succeeded
}

pub(crate) fn apply_treatment(st: &mut BorgState, treatment: Treatment) -> bool {
    match treatment {
        Treatment::Activate(activation) => {
            let item = match activation {
                Activation::CureBody => st.act.cure_body,
                Activation::CureCritical => st.act.cure_critical,
                Activation::CureFull => st.act.cure_full,
                Activation::CureFull2 => st.act.cure_full2,
                Activation::CureTemp => st.act.cure_temp,
                Activation::Heal3 => st.act.heal3,
                Activation::CureLight => st.act.cure_light,
                Activation::RemFearPois => st.act.rem_fear_pois,
                Activation::Heal1 => st.act.heal1,
                Activation::Heal2 => st.act.heal2,
                Activation::RestoreExp => st.act.restore_exp,
                Activation::RestoreStLev => st.act.restore_st_lev,
                Activation::RestoreLife => st.act.restore_life,
                Activation::FoodWaybread => st.act.food_waybread,
                Activation::CureConfusion => st.act.cure_confusion,
                Activation::Satisfy => st.act.satisfy,
                Activation::CureSerious => st.act.cure_serious,
                Activation::CureLarge => st.act.cure_nonorlybig,
                Activation::PurgingMushroom => st.act.shroom_purging,
                Activation::RestoreMana => st.act.restore_mana,
            };
            borg_activate_item(st, item)
        }
        Treatment::FastRecoveryMushroom => {
            borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
        }
        Treatment::CureMindMushroom => {
            borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
        }
        Treatment::PurgingMushroom => borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_purging),
        Treatment::QuaffUnknown => borg_quaff_unknown(st),
        Treatment::EatUnknown => borg_eat_unknown(st),
        Treatment::UseUnknown => borg_use_unknown(st),
        Treatment::Waybread => borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_waybread),
        Treatment::StaffCuringUnchecked => borg_use_staff(st, st.item_val.sv_staff_curing),
        Treatment::StaffCuring => borg_use_staff_fail(st, st.item_val.sv_staff_curing),
        Treatment::StaffHealing => borg_use_staff_fail(st, st.item_val.sv_staff_healing),
        Treatment::HungerScroll => borg_read_scroll(st, st.item_val.sv_scroll_satisfy_hunger),
        Treatment::Quaff(potion) => {
            let item = match potion {
                Potion::CurePoison => st.item_val.sv_potion_cure_poison,
                Potion::CureLight => st.item_val.sv_potion_cure_light,
                Potion::CureSerious => st.item_val.sv_potion_cure_serious,
                Potion::Healing => st.item_val.sv_potion_healing,
                Potion::StarHealing => st.item_val.sv_potion_star_healing,
                Potion::Life => st.item_val.sv_potion_life,
                Potion::Boldness => st.item_val.sv_potion_boldness,
                Potion::Heroism => st.item_val.sv_potion_heroism,
                Potion::Berserk => st.item_val.sv_potion_berserk,
                Potion::CureCritical => st.item_val.sv_potion_cure_critical,
                Potion::RestoreMana => st.item_val.sv_potion_restore_mana,
            };
            borg_quaff_potion(st, item)
        }
        Treatment::ZapRod(rod) => {
            let item = match rod {
                Rod::Curing => st.item_val.sv_rod_curing,
                Rod::Healing => st.item_val.sv_rod_healing,
            };
            borg_zap_rod(st, item)
        }
        Treatment::CureCritical { force } => borg_quaff_crit(st, force),
        Treatment::CureCriticalBelow(threshold) => {
            borg_quaff_crit(st, st.borg.tr(BI_CURHP) < threshold)
        }
        Treatment::Cast(spell) => borg_spell(st, spell),
        Treatment::CastWithFailure(spell, cap) => borg_spell_fail(st, spell, cap),
        Treatment::CastAtHp(spell, threshold) => {
            st.borg.tr(BI_CURHP) > threshold && borg_spell(st, spell)
        }
    }
}

fn rest_needed(st: &BorgState, resource: RestResource) -> bool {
    let (current, maximum) = match resource {
        RestResource::HitPoints => (st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP)),
        RestResource::HealingMana { .. } | RestResource::RefillMana => {
            (st.borg.tr(BI_CURSP), st.borg.tr(BI_MAXSP))
        }
    };
    crate::track_r::rest_needed(RestNeed { resource, current, maximum }, native_rest_needed)
}

fn native_rest_needed(need: RestNeed) -> bool {
    match need.resource {
        RestResource::HitPoints => need.current < need.maximum,
        RestResource::HealingMana { depth } => {
            let sp_tenths = if depth > 85 { 7 } else { 6 };
            need.current < need.maximum * sp_tenths / 10
        }
        RestResource::RefillMana => need.current < need.maximum * 8 / 10,
    }
}

fn native_rest_plan(kind: RestKind) -> RestPlan {
    use RestEffect::*;

    match kind {
        RestKind::Healing => RestPlan(&[
            NoteHealing,
            RestUntil(b'&'),
            ResetBounceTimer,
            ResetInvisibilityTimer,
        ]),
        RestKind::Mana => RestPlan(&[NoteMana, RestUntil(b'*'), LeaveShop]),
        RestKind::RechargeRod => RestPlan(&[NoteRodRecharge, ResetBounceTimer, Rest100Turns, LeaveShop]),
    }
}

fn apply_rest(st: &mut BorgState, kind: RestKind, danger: i32) {
    let plan = crate::track_r::recovery_rest(kind, native_rest_plan);
    for effect in plan.0 {
        match *effect {
            RestEffect::NoteHealing => borg_note(st, "# Resting to recover HP/SP..."),
            RestEffect::NoteMana => {
                borg_note(st, &format!("# Resting to gain Mana. (danger {danger})..."));
            }
            RestEffect::NoteRodRecharge => borg_note(st, "# Resting to recharge a rod..."),
            RestEffect::RestUntil(command) => rest(st, command),
            RestEffect::Rest100Turns => {
                for command in b"R100" {
                    borg_keypress(st, key(*command));
                }
                borg_keypress(st, KC_ENTER);
            }
            RestEffect::ResetBounceTimer => st.borg.antibounce_count = 0,
            RestEffect::ResetInvisibilityTimer => st.borg.need_see_invis = st.borg.time.now,
            RestEffect::LeaveShop => st.borg.in_shop = false,
        }
        crate::track_r::observe(Effect::Rest { kind, effect: *effect });
    }
}

fn native_recovery_is_dangerous(input: crate::track_r::recovery::RecoveryRisk) -> bool {
    input.danger > input.avoidance / 4
}

fn native_recovery_roll(input: crate::track_r::recovery::RecoveryRoll) -> i32 {
    let mut roll = input.roll;
    if input.below_half_hp {
        roll -= 10;
    }
    if input.below_quarter_hp {
        roll -= 10;
    }
    roll
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track_r::recovery::{RecoveryRisk, RecoveryRoll};

    #[test]
    fn track_r_later_recovery_keeps_critical_healing_and_repeated_poison_treatment() {
        let typed = LaterPlan::new();
        assert_eq!(native_later_recovery(), typed);

        let poison = typed.treatments(LaterCure::Poison);
        assert_eq!(poison[0], Treatment::FastRecoveryMushroom);
        assert_eq!(poison[3], Treatment::FastRecoveryMushroom);
        assert_eq!(poison[4], Treatment::CureCriticalBelow(10));
        assert_eq!(
            typed.treatments(LaterCure::HeavyStun)[0],
            Treatment::CureCritical { force: true }
        );
        assert_eq!(
            typed.treatments(LaterCure::Stun).last(),
            Some(&Treatment::CureCritical { force: false })
        );
    }

    #[test]
    fn track_r_cheap_recovery_keeps_cure_order_and_conditional_reprieve() {
        let typed = CheapPlan::new();
        assert_eq!(native_cheap_recovery(), typed);

        let heavy_stun = typed.treatments(CheapCure::HeavyStun);
        assert_eq!(heavy_stun[0], Treatment::FastRecoveryMushroom);
        assert_eq!(&heavy_stun[1..], typed.treatments(CheapCure::Stun));
        assert_eq!(
            typed.treatments(CheapCure::Experience).last(),
            Some(&Treatment::CastAtHp(UNHOLY_REPRIEVE, 90))
        );
        assert_eq!(
            typed.treatments(CheapCure::Reprieve),
            &[Treatment::Cast(UNHOLY_REPRIEVE)]
        );
    }

    #[test]
    fn track_r_rest_need_keeps_strict_hp_and_mana_cutoffs() {
        for (resource, maximum, threshold) in [
            (RestResource::HitPoints, 31, 31),
            (RestResource::HealingMana { depth: 85 }, 37, 22),
            (RestResource::HealingMana { depth: 86 }, 37, 25),
            (RestResource::RefillMana, 37, 29),
            (RestResource::RefillMana, 0, 0),
        ] {
            for (current, expected) in [(threshold - 1, true), (threshold, false)] {
                let need = RestNeed { resource, current, maximum };
                assert_eq!(native_rest_needed(need), expected);
                assert_eq!(need.needs_rest(), expected);
            }
        }
    }

    #[test]
    fn track_r_recovery_rest_keeps_effect_order() {
        use RestEffect::*;

        for (kind, expected) in [
            (
                RestKind::Healing,
                RestPlan(&[
                    NoteHealing,
                    RestUntil(b'&'),
                    ResetBounceTimer,
                    ResetInvisibilityTimer,
                ]),
            ),
            (RestKind::Mana, RestPlan(&[NoteMana, RestUntil(b'*'), LeaveShop])),
            (
                RestKind::RechargeRod,
                RestPlan(&[NoteRodRecharge, ResetBounceTimer, Rest100Turns, LeaveShop]),
            ),
        ] {
            assert_eq!(native_rest_plan(kind), expected);
            assert_eq!(kind.plan(), expected);
        }
    }

    #[test]
    fn track_r_recovery_risk_keeps_the_inclusive_quarter_cutoff() {
        for (danger, avoidance, allowed) in [(24, 103, true), (25, 103, true), (26, 103, false)] {
            let input = RecoveryRisk { danger, avoidance };
            assert_eq!(input.allows_recovery(), allowed);
            assert_eq!(!native_recovery_is_dangerous(input), allowed);
        }
    }

    #[test]
    fn track_r_recovery_keeps_both_hp_penalties_and_signed_rolls() {
        for (roll, below_half_hp, below_quarter_hp, expected) in [
            (99, false, false, 99),
            (19, true, false, 9),
            (19, true, true, -1),
            (0, true, true, -20),
        ] {
            let input = RecoveryRoll { roll, below_half_hp, below_quarter_hp };
            assert_eq!(input.adjusted(), expected);
            assert_eq!(input.adjusted(), native_recovery_roll(input));
        }
    }
}
