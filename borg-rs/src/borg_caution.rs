//! Port of `borg-caution.c`: try to be careful and not die when things are
//! dangerous.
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

use crate::borg::BorgTime;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid};
use crate::borg_danger::borg_danger;
use crate::borg_fight_defend::borg_defend;
use crate::borg_escape::{
    borg_safe_to_phase, borg_escape, borg_freedom, borg_recall, borg_surrounded,
};
use crate::borg_flow_stairs::{
    borg_flow_stair_less, borg_flow_stair_more, borg_prep_leave_level_spells,
};
use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, KC_ENTER};
use crate::borg_item_use::{
    borg_activate_failure, borg_activate_item, borg_eat, borg_eat_food_any, borg_eat_unknown,
    borg_equips_staff_fail, borg_quaff_crit, borg_quaff_potion, borg_quaff_unknown,
    borg_read_scroll, borg_read_unknown, borg_use_staff_fail, borg_use_unknown,
    borg_zap_rod,
};
use crate::borg_item_val::borg_lookup_kind;
use crate::borg_item_wear::borg_backup_swap;
use crate::borg_light::{borg_maintain_light, BorgNeed};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_legal};
use crate::borg_store_sell::borg_count_sell;
use crate::engine;
use crate::borg_headers::borg_h::BORG_PLAYS_RISKY;
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, CURE_POISON, HEALING, HERBAL_CURING, HEROISM, HOLY_WORD, MINOR_HEALING,
    PHASE_DOOR, PORTAL, REMOVE_HUNGER, TELEPORT_LEVEL,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_AESCAPE, BI_AEZHEAL, BI_AFUEL, BI_AHEAL, BI_AMISSILES, BI_ATELEPORT, BI_CDEPTH,
    BI_CLASS, BI_CLEVEL, BI_CRSFEAR, BI_CURHP, BI_CURSP, BI_ESP, BI_FOOD, BI_GOLD, BI_IFIRE,
    BI_ISAFRAID, BI_ISBLIND, BI_ISCONFUSED, BI_ISCUT, BI_ISFIXCON, BI_ISFIXDEX, BI_ISFIXINT,
    BI_ISFIXSTR, BI_ISFIXWIS, BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISIMAGE, BI_ISPOISONED, BI_ISSTUN,
    BI_ISWEAK, BI_KING, BI_LIGHT, BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXHP, BI_MAXSP, BI_SPEED,
};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_player_timed_h::TMD_OPP_ACID;
use crate::headers::list_terrain_h::{FEAT_LAVA, FEAT_LESS, FEAT_MORE};
use crate::headers::list_tvals_h::{TV_MUSHROOM, TV_POTION, TV_ROD, TV_STAFF};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::caution::{
    BackAwayDanger, BackAwayTie, CautionAction, CautionGoal, CautionResponse, CautionStep, GoalEffect,
    GoalPlan, MoveEffect, MovePlan, ResponsePlan, RetreatPosition, RetreatRouteRule, RetreatStep,
    StairApproach, StairChange, StairPlan, StairRule,
};
use crate::track_r::caution_travel::{Check as Travel, FoodMethod, FoodOrder};
use crate::track_r::caution_travel_check as check_travel;
use crate::track_r::combat_injury::{Check as Injury, Recipe as InjuryRecipe, Stage as InjuryStage};
use crate::track_r::combat_injury_check as check_injury;
use crate::track_r::combat_conditions::{Check as Condition, Roll as ConditionRoll};
use crate::track_r::combat_condition_check as check_condition;
use crate::track_r::effects::Effect;
use crate::track_r::healing_ladder::{Band as HealingBand, Method as HealingMethod, Methods, Wound};
use crate::track_r::late_caution::{
    Check as Late, Cure as LateCure, CureSituation, Roll as LateRoll,
};
use crate::track_r::late_caution_check as check_late_caution;
use crate::track_r::caution_lifecycle::{Bailout, BailoutOrder, Check as Lifecycle};
use crate::track_r::questor_healing::{Check as Questor, Drains, Method as QuestorMethod, Order as QuestorOrder, Role};
use crate::track_r::questor_healing_check as check_questor;
use crate::track_r::recall::{Check as RecallCheck, Method as RecallMethod, Stage as RecallStage};
use crate::track_r::recall_check;
use crate::track_r::recovery::cures::{Activation, CombatCure, CombatCurePlan, Cure, Potion, Treatment};
use crate::track_r::recovery::{CombatHealing, CombatHealingRoll, HealingAmounts, HealingUrgency};

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;

/// `GOAL_FLEE` (borg-flow.h): flee the level.
const GOAL_FLEE: i32 = 7;

/// A literal key (`borg_keypress('R')` etc.).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `I2D(dir)`: the key of a direction.
fn i2d(dir: i32) -> keycode_t {
    (dir + i32::from(b'0')) as keycode_t
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`, the light slot of `borg_items`).
fn inven_light() -> usize {
    usize::from(engine::z_info().pack_size) + 5
}

/// `borg.trait[BI_CURSP] = v` (the "pretend to have full mana" hacks).
fn set_cursp(st: &mut BorgState, v: i32) {
    st.borg.trait_[BI_CURSP as usize] = v;
}

/// The "am I bouncing between two grids" test of the retreat and back-away
/// scans: healthy, and (x, y) is where the Borg was two steps ago while it
/// was here three steps ago; or the anti-bounce counter is high.
fn bouncing(st: &BorgState, y: i32, x: i32) -> bool {
    let ts = &st.flow.track_step;
    (st.borg.tr(BI_CURHP) >= st.borg.tr(BI_MAXHP) * 7 / 10
        && (ts.num > 2 && {
            let n2 = (ts.num - 2) as usize;
            let n3 = (ts.num - 3) as usize;
            ts.y[n2] == y && ts.x[n2] == x && ts.y[n3] == st.borg.c.y && ts.x[n3] == st.borg.c.x
        }))
        || st.borg.antibounce_count >= 300
}

/// `!borg.trait[BI_ATELEPORT] && !borg.trait[BI_AESCAPE]) || rod_good`: may
/// the Borg use its healing rod (it is kept for when it cannot escape)?
fn rod_ok(st: &BorgState, rod_good: bool) -> bool {
    (st.borg.tr(BI_ATELEPORT) == 0 && st.borg.tr(BI_AESCAPE) == 0) || rod_good
}

fn native_start_goal(active: bool) -> GoalPlan {
    if !active {
        return GoalPlan(&[GoalEffect::Note, GoalEffect::Set]);
    }
    GoalPlan(&[])
}

fn start_goal(st: &mut BorgState, goal: CautionGoal, note: &'static str) {
    let active = match goal {
        CautionGoal::Leaving => st.borg.goal.leaving,
        CautionGoal::Fleeing => st.borg.goal.fleeing,
    };
    let plan = crate::track_r::caution_goal(goal, active, native_start_goal);
    crate::track_r::observe(Effect::BeginCautionGoal { goal, active });
    for &effect in plan.0 {
        match effect {
            GoalEffect::Note => borg_note(st, note),
            GoalEffect::Set => match goal {
                CautionGoal::Leaving => st.borg.goal.leaving = true,
                CautionGoal::Fleeing => st.borg.goal.fleeing = true,
            },
        }
        crate::track_r::observe(Effect::CautionGoal { goal, effect });
    }
}

fn native_caution_response(response: CautionResponse) -> ResponsePlan {
    use CautionAction::*;

    match response {
        CautionResponse::DefendFirst => ResponsePlan(&[Defend, Heal]),
        CautionResponse::HealFirst => ResponsePlan(&[Heal, Defend]),
        CautionResponse::HealWhileFleeing => ResponsePlan(&[Heal]),
        CautionResponse::KeepFleeing => ResponsePlan(&[]),
    }
}

fn try_caution_response(st: &mut BorgState, danger: i32, response: CautionResponse) -> bool {
    let plan = crate::track_r::caution_response(response, native_caution_response);
    let mut attempted = [None; 2];
    let mut succeeded = false;
    for (slot, &action) in plan.0.iter().enumerate() {
        attempted[slot] = Some(action);
        succeeded = match action {
            CautionAction::Heal => borg_heal(st, danger),
            CautionAction::Defend => borg_defend(st, danger),
        };
        if succeeded {
            break;
        }
    }
    crate::track_r::observe(Effect::CautionResponse { response, attempted, succeeded });
    succeeded
}

/// `*_heal = (hp_down * pct / 100)`, at least `min`.
fn heal_amount(hp_down: i32, pct: i32, min: i32) -> i32 {
    let v = hp_down * pct / 100;
    if v < min {
        min
    } else {
        v
    }
}

fn native_combat_healing(input: CombatHealing) -> HealingAmounts {
    let (light, serious, critical) = if input.vanilla {
        (
            heal_amount(input.missing_hp, 15, 15),
            heal_amount(input.missing_hp, 20, 25),
            heal_amount(input.missing_hp, 25, 30),
        )
    } else {
        (20, 40, 60)
    };
    HealingAmounts { light, serious, critical, major: heal_amount(input.missing_hp, 35, 300) }
}

fn native_combat_healing_roll(input: CombatHealingRoll) -> bool {
    let mut chance = input.draw;
    if input.near_unique {
        chance += 10;
    }
    match input.urgency {
        HealingUrgency::LethalBeforeHealing => chance += 75,
        HealingUrgency::OtherClass => chance -= 25,
        HealingUrgency::PriestOrPaladin => {}
    }
    if input.risky {
        chance -= 5;
    }
    let missing = input.percent_missing;
    (missing <= 15 && chance < 98)
        || ((16..=25).contains(&missing) && chance < 95)
        || ((26..=50).contains(&missing) && chance < 80)
        || ((51..=65).contains(&missing) && chance < 50)
        || ((66..=74).contains(&missing) && chance < 25)
        || (missing >= 75 && chance < 1)
}

/// How many stat drains are worth a Life potion against Morgoth
/// (`stats_needing_fix`).
fn stats_needing_fix(st: &BorgState) -> i32 {
    let tr = |i| st.borg.tr(i);
    let attributes = [BI_ISFIXSTR, BI_ISFIXINT, BI_ISFIXWIS, BI_ISFIXDEX, BI_ISFIXCON]
        .map(|id| tr(id) != 0);
    let [_, intelligence, wisdom, _, constitution] = attributes;
    let class = tr(BI_CLASS);
    let max_hp = tr(BI_MAXHP);
    let max_mana = if class == CLASS_PRIEST || class == CLASS_MAGE { tr(BI_MAXSP) } else { 0 };

    let native = || {
        let mut score = attributes.into_iter().filter(|drained| *drained).count() as i32;
        if (class == CLASS_MAGE || class == CLASS_NECROMANCER) && intelligence {
            score += 1;
        }
        if (class == CLASS_PRIEST || class == CLASS_DRUID) && wisdom {
            score += 1;
        }
        if class == CLASS_WARRIOR && constitution {
            score += 1;
        }
        if max_hp <= 850 && constitution {
            score += 1;
        }
        if max_hp <= 700 && constitution {
            score += 3;
        }
        if class == CLASS_PRIEST && max_mana < 100 && wisdom {
            score += 5;
        }
        if class == CLASS_MAGE && max_mana < 100 && intelligence {
            score += 5;
        }
        score
    };

    let role = match class {
        CLASS_MAGE => Role::Mage,
        CLASS_NECROMANCER => Role::IntelligenceCaster,
        CLASS_PRIEST => Role::Priest,
        CLASS_DRUID => Role::WisdomCaster,
        CLASS_WARRIOR => Role::Warrior,
        _ => Role::Other,
    };
    crate::track_r::questor_stat_drains(Drains { attributes, role, max_hp, max_mana }, native)
}

fn native_combat_cure(cure: CombatCure) -> CombatCurePlan {
    use Treatment::*;

    CombatCurePlan(match cure {
        CombatCure::SevereConfusion => &[
            Quaff(Potion::StarHealing),
            Quaff(Potion::Life),
        ],
        CombatCure::ManageableConfusion => &[
            CureMindMushroom,
            Quaff(Potion::CureSerious),
            CureCritical { force: false },
            Quaff(Potion::Healing),
            StaffHealing,
            Activate(Activation::CureConfusion),
            StaffCuring,
        ],
        CombatCure::ConfusionWithStaff => &[
            CureCritical { force: true },
            Quaff(Potion::Healing),
        ],
        CombatCure::ConfusionWithoutStaff => &[
            CureCritical { force: true },
            Quaff(Potion::CureSerious),
            Quaff(Potion::Healing),
        ],
        CombatCure::Blindness => &[
            FastRecoveryMushroom,
            Quaff(Potion::CureLight),
            Quaff(Potion::CureSerious),
            CureCritical { force: true },
            StaffHealing,
            StaffCuring,
            Quaff(Potion::Healing),
        ],
    })
}

fn try_combat_cure(st: &mut BorgState, cure: CombatCure) -> bool {
    let plan = crate::track_r::combat_cure(cure, native_combat_cure);
    crate::borg_recover::try_cure(st, Cure::Combat(cure), plan.0)
}

/// Try healing.
///
/// This function tries to heal the borg before trying to flee.
/// The ez_heal items (*Heal* and Life) are reserved for Morgoth.
/// In severe emergencies the borg can drink an ez_heal item but that is
/// checked in borg_caution().  He should bail out of the fight before
/// using an ez_heal.
///
/// Divides by `BI_MAXHP` like C (0 panics where C would trap).
fn borg_heal(st: &mut BorgState, danger: i32) -> bool {
    use crate::track_r::healing_guard;
    use crate::track_r::healing_ladder::Guard;

    let allow_fail = 15;
    let avoidance = |st: &BorgState| i32::from(st.borg.avoidance);

    let hp_down = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    let pct_down = (st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP)) * 100 / st.borg.tr(BI_MAXHP);
    // Cure Light, Serious and Critical Wounds heal a fixed 20, 40 and 60
    // hit points (object.txt HEAL_HP dice, no percentage part) - patch 0133.
    // cmw_heal (30%, at least 50) is computed in C but never used.
    let estimate = CombatHealing { missing_hp: hp_down, vanilla: cfg!(feature = "vanilla-angband") };
    let HealingAmounts { light: clw_heal, serious: csw_heal, critical: ccw_heal, major: heal_heal } =
        crate::track_r::combat_healing(estimate, native_combat_healing);

    // Quick check for rod success (used later on)
    let rod_good = borg_slot(st, TV_ROD as i32, st.item_val.sv_rod_healing) != -1 && {
        let failure = borg_activate_failure(st, TV_ROD as i32, st.item_val.sv_rod_healing);
        healing_guard(Guard::RodFailure(failure), || failure < 500)
    };

    // when fighting Morgoth, we want the borg to use Life potion to fix his
    // stats.  So we need to add up the ones that are dropped.
    let stats_needing_fix = stats_needing_fix(st);

    // Try to cure confusion while healing can keep us alive.
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        let hp = st.borg.tr(BI_CURHP);
        let percent = pct_down;
        let healing = heal_heal;
        if check_condition(
            Condition::DeepConfusion { percent, danger, hp, healing },
            || percent >= 80 && danger - healing < hp,
        ) && borg_quaff_potion(st, st.item_val.sv_potion_healing)
        {
            borg_note(st, "# Fixing Confusion. Level 1");
            return true;
        }

        let hp = st.borg.tr(BI_CURHP);
        if check_condition(
            Condition::LethalConfusion { percent, danger, hp },
            || percent >= 85 && danger >= hp * 2,
        ) && try_combat_cure(st, CombatCure::SevereConfusion)
        {
            borg_note(st, "# Fixing Confusion. Level 1.a");
            return true;
        }

        let hp = st.borg.tr(BI_CURHP);
        let healing = csw_heal;
        if check_condition(
            Condition::TreatableConfusion { danger, hp, healing },
            || danger < hp + healing,
        ) && try_combat_cure(st, CombatCure::ManageableConfusion)
        {
            borg_note(st, "# Fixing Confusion. Level 2");
            return true;
        }

        if borg_equips_staff_fail(st, st.item_val.sv_staff_teleportation) {
            let failure = borg_activate_failure(st, TV_STAFF as i32, st.item_val.sv_staff_teleportation);
            let limit = avoidance(st);
            let healing = ccw_heal;
            if check_condition(
                Condition::StaffFailure { failure, danger, avoidance: limit, healing },
                || failure > 650 && danger < (limit + healing) * 15 / 10,
            ) && try_combat_cure(st, CombatCure::ConfusionWithStaff)
            {
                borg_note(st, "# Fixing Confusion. Level 3");
                return true;
            }

            let limit = avoidance(st);
            if check_condition(Condition::StaffEscape { danger, avoidance: limit }, || danger > limit * 2) {
                borg_note(st, "# Too scary to fix Confusion. Level 4");
                return false;
            }
        } else if try_combat_cure(st, CombatCure::ConfusionWithoutStaff) {
            borg_note(st, "# Fixing Confusion. Level 5");
            return true;
        }
    }

    if st.borg.tr(BI_ISBLIND) != 0 {
        let draw = combat_condition_draw(ConditionRoll::Blindness);
        if check_condition(Condition::BlindRoll(draw), || draw < 85) {
            let limit = avoidance(st);
            if check_condition(
                Condition::BlindEscape { danger, avoidance: limit },
                || danger > limit * 25 / 10,
            ) && borg_equips_staff_fail(st, st.item_val.sv_staff_teleportation)
            {
                return false;
            }
            if check_condition(Condition::BlindPotion(hp_down), || hp_down >= 300)
                && borg_quaff_potion(st, st.item_val.sv_potion_healing)
            {
                return true;
            }

            let warrior = st.borg.tr(BI_CLASS) == CLASS_WARRIOR;
            let (hp, max_hp) = if warrior { (st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP)) } else { (0, 0) };
            let esp = warrior && hp > max_hp / 4 && st.borg.tr(BI_ESP) != 0;
            if !check_condition(
                Condition::CanWaitBlind { warrior, hp, max_hp, esp },
                || warrior && hp > max_hp / 4 && esp,
            ) && try_combat_cure(st, CombatCure::Blindness)
            {
                borg_note(st, "# Fixing Blindness.");
                return true;
            }
        }
    }

    // Reserve potions can justify curing both ailments in severe danger.
    let impaired = st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0;
    let hp = if impaired && hp_down < 400 { st.borg.tr(BI_CURHP) } else { 0 };
    if check_condition(
        Condition::ReserveCure { impaired, missing: hp_down, danger, hp },
        || impaired && (hp_down >= 400 || (danger > hp * 5 && hp_down > 100)),
    ) && borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
    {
        borg_note(st, "# Fixing Confusion/Blind.");
        return true;
    }

    let unique = st.borg.near.unique;
    if check_questor(Questor::Combat(i32::from(unique)), || unique >= 10) {
        let hp = st.borg.tr(BI_CURHP);
        if check_questor(Questor::Heal(hp), || hp <= 700)
            && heal_questor(st, hp_down, stats_needing_fix)
        {
            borg_note(st, "# Healing in Questor Combat.");
            return true;
        }
    }

    // Use the staff readily. Save potions for more pressing fights.
    let current = st.borg.tr(BI_CURSP);
    let maximum = st.borg.tr(BI_MAXSP);
    if check_condition(Condition::ManaStaff { current, maximum }, || current < maximum / 5) {
        let draw = combat_condition_draw(ConditionRoll::ManaStaff);
        if check_condition(Condition::ManaRoll(draw), || draw < 50)
            && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
                || borg_activate_item(st, st.act.staff_magi))
        {
            borg_note(st, "# Use Magi Staff");
            return true;
        }
    }

    let current = st.borg.tr(BI_CURSP);
    let maximum = st.borg.tr(BI_MAXSP);
    if check_condition(
        Condition::LowMana { current, maximum },
        || current < maximum / 10 || (current < 70 && maximum > 200),
    ) {
        let unique = i32::from(st.borg.near.unique);
        let limit = avoidance(st);
        let escapes = if unique < 10 && (unique == 0 || danger >= limit * 2) {
            st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE)
        } else {
            0
        };
        if check_condition(
            Condition::ManaPressure { unique, danger, avoidance: limit, escapes },
            || unique >= 10 || (unique != 0 && danger < limit * 2) || (escapes == 0 && danger > limit),
        ) && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
            || borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
            || borg_activate_item(st, st.act.staff_magi))
        {
            borg_note(st, "# Restored My Mana");
            return true;
        }
    }

    if !healing_guard(Guard::MissingHp(hp_down), || hp_down != 0) {
        return false;
    }

    let poison = danger == 0 && st.borg.tr(BI_ISPOISONED) != 0;
    let cuts = danger == 0 && !poison && st.borg.tr(BI_ISCUT) != 0;
    if !healing_guard(Guard::NeedsTreatment { danger, poison, cuts }, || danger != 0 || poison || cuts) {
        return false;
    }

    // Restoring while fighting Morgoth
    let urgency = stats_needing_fix;
    let unique = i32::from(st.borg.near.unique);
    let hp = if urgency >= 5 && unique >= 10 { st.borg.tr(BI_CURHP) } else { 0 };
    if check_questor(
        Questor::Restore { urgency, unique, hp },
        || urgency >= 5 && unique >= 10 && hp > 650,
    ) && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_restoring)
        || borg_activate_item(st, st.act.restore_all))
    {
        borg_note(st, "# Trying to fix stats in combat.");
        return true;
    }

    let unique = i32::from(st.borg.near.unique);
    if check_questor(Questor::Combat(unique), || unique >= 10) {
        return false;
    }

    // Heal when wounded a percent of the time.
    let draw = engine::randint0(100);
    crate::track_r::observe(Effect::CombatHealingDraw(draw));
    let near_unique = st.borg.near.unique != 0;
    let urgency = if danger >= st.borg.tr(BI_CURHP) && danger < st.borg.tr(BI_MAXHP) {
        HealingUrgency::LethalBeforeHealing
    } else if st.borg.tr(BI_CLASS) != CLASS_PRIEST && st.borg.tr(BI_CLASS) != CLASS_PALADIN {
        HealingUrgency::OtherClass
    } else {
        HealingUrgency::PriestOrPaladin
    };
    let roll = CombatHealingRoll {
        draw,
        near_unique,
        urgency,
        risky: st.cfg(BORG_PLAYS_RISKY) != 0,
        percent_missing: pct_down,
    };
    let deferred = crate::track_r::combat_healing_roll(roll, native_combat_healing_roll);
    let urgent = deferred && [BI_ISHEAVYSTUN, BI_ISSTUN, BI_ISPOISONED, BI_ISCUT]
        .into_iter().any(|condition| st.borg.tr(condition) != 0);
    if healing_guard(Guard::CanDefer { deferred, urgent }, || deferred && !urgent) {
        return false;
    }

    let current_wound = |st: &BorgState, healing| Wound {
        percent: pct_down,
        hp: st.borg.tr(BI_CURHP),
        danger,
        healing,
        ..Wound::default()
    };

    // Cure light Wounds (20)
    let wound = Wound {
        level: st.borg.tr(BI_CLEVEL),
        ..current_wound(st, clw_heal)
    };
    if crate::track_r::healing_band(wound, HealingBand::Light, || pct_down >= 30
        && (pct_down <= 40 || wound.level < 10)
        && danger < wound.hp + clw_heal
        && clw_heal > danger / 3)
        && try_healing_band(st, HealingBand::Light, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 1.");
        return true;
    }
    // Cure Serious Wounds (40)
    let wound = Wound {
        level: st.borg.tr(BI_CLEVEL),
        ..current_wound(st, csw_heal)
    };
    if crate::track_r::healing_band(wound, HealingBand::Serious, || pct_down >= 40
        && (pct_down <= 50 || wound.level < 20)
        && danger < wound.hp + csw_heal
        && csw_heal > danger / 3)
        && try_healing_band(st, HealingBand::Serious, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 2.");
        return true;
    }

    // Cure Critical Wounds (60)
    let wound = current_wound(st, ccw_heal);
    if crate::track_r::healing_band(wound, HealingBand::Critical, || (50..=55).contains(&pct_down)
        && danger < wound.hp + ccw_heal
        && ccw_heal > danger / 3)
        && try_healing_band(st, HealingBand::Critical, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 3.");
        return true;
    }

    // If in danger try  one more Cure Critical if it will help
    let wound = Wound {
        max_hp: st.borg.tr(BI_MAXHP),
        ..current_wound(st, ccw_heal)
    };
    if crate::track_r::healing_band(wound, HealingBand::ImmediateCritical, || danger >= wound.hp
        && danger < wound.max_hp
        && wound.hp < 50
        && danger < ccw_heal)
        && try_healing_band(st, HealingBand::ImmediateCritical, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 5.");
        return true;
    }

    // if deep, and low on HP, but in a zero danger spot, drink some CCW to
    // add a few HP before resting
    let wound = Wound {
        depth: st.borg.tr(BI_CDEPTH),
        ..current_wound(st, ccw_heal)
    };
    if crate::track_r::healing_band(wound, HealingBand::DeepCritical, || wound.depth >= 80
        && danger < 50
        && pct_down >= 20)
        && try_healing_band(st, HealingBand::DeepCritical, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 5B.");
        return true;
    }

    // Heal step one (200hp)
    let wound = current_wound(st, heal_heal);
    if crate::track_r::healing_band(wound, HealingBand::FirstMajor, || pct_down >= 55
        && danger < wound.hp + heal_heal)
        && try_healing_band(st, HealingBand::FirstMajor, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 6.");
        return true;
    }

    // Generally continue to heal.  But if we are preparing for the end
    // game uniques, then bail out here in order to save our heal pots.
    // (unless morgoth is dead)
    // Priests won't need to bail, they have good heal spells.
    let max_depth = st.borg.tr(BI_MAXDEPTH);
    let won = max_depth >= 98 && st.borg.tr(BI_KING) != 0;
    let unique = max_depth >= 98 && !won && st.borg.near.unique != 0;
    let priest = max_depth >= 98 && !won && !unique && st.borg.tr(BI_CLASS) == CLASS_PRIEST;
    if healing_guard(
        Guard::ReserveForQuestor { max_depth, won, unique, priest },
        || max_depth >= 98 && !won && !unique && !priest,
    ) {
        // Bail out to save the heal pots for Morgoth
        return false;
    }

    // Heal step two (300hp)
    let wound = current_wound(st, heal_heal);
    if crate::track_r::healing_band(wound, HealingBand::SecondMajor, || pct_down > 50
        && danger < wound.hp + heal_heal)
        && try_healing_band(st, HealingBand::SecondMajor, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 7.");
        return true;
    }

    // Healing step three (300hp).
    let wound = current_wound(st, heal_heal);
    if crate::track_r::healing_band(wound, HealingBand::ThirdMajor, || pct_down > 60
        && danger < wound.hp + heal_heal)
        && try_healing_band(st, HealingBand::ThirdMajor, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 8.");
        return true;
    }

    // Healing.  First use of EZ_Heals
    let wound = current_wound(st, heal_heal);
    if crate::track_r::healing_band(wound, HealingBand::UniqueReserve, || pct_down > 65
        && danger < wound.hp + heal_heal)
        && try_healing_band(st, HealingBand::UniqueReserve, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 9.");
        return true;
    }

    // Healing final check.  Note that *heal* and Life potions are not
    // wasted.  They are saved for Morgoth and emergencies.  The
    // Emergency check is at the end of borg_caution() which is after the
    // borg_escape() routine.
    let wound = current_wound(st, heal_heal);
    let escapes = if pct_down > 75 && danger > wound.hp {
        st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE)
    } else {
        0
    };
    let wound = Wound {
        escapes,
        ..wound
    };
    if crate::track_r::healing_band(wound, HealingBand::LastResort, || pct_down > 75
        && danger > wound.hp
        && wound.escapes <= 0)
        && try_healing_band(st, HealingBand::LastResort, allow_fail, rod_good)
    {
        borg_note(st, "# Healing Level 10.");
        return true;
    }

    /*** Cures ***/

    let limit = avoidance(st);
    if check_injury(Injury::LeaveToEscape { danger, avoidance: limit }, || danger > limit * 2 / 10) {
        return false;
    }

    let poisoned = st.borg.tr(BI_ISPOISONED) != 0;
    let (hp, max_hp) = if poisoned {
        (st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP))
    } else {
        (0, 0)
    };
    if check_injury(
        Injury::PoisonConcerning { poisoned, hp, max_hp },
        || poisoned && hp < max_hp / 2,
    ) {
        if try_injury_treatment(st, InjuryStage::Poison) {
            borg_note(st, "# Curing.");
            return true;
        }
        if (borg_spell_legal(st, CURE_POISON) || borg_spell_legal(st, HERBAL_CURING))
            && try_injury_treatment(st, InjuryStage::RestoreMana)
        {
            borg_note(st, "# Curing next round.");
            return true;
        }
    }

    if critical_injury(st, BI_ISPOISONED) {
        let saved = st.borg.tr(BI_CURSP);
        set_cursp(st, st.borg.tr(BI_MAXSP));
        if try_injury_treatment(st, InjuryStage::EmergencyPoison) {
            borg_note(st, "# Emergency Cure Poison! Gasp!!!....");
            return true;
        }
        set_cursp(st, saved);

        if try_injury_treatment(st, InjuryStage::BuyTime)
            || try_injury_treatment(st, InjuryStage::RestoreMana)
        {
            return true;
        }
        if reserve_injury(st) && try_injury_treatment(st, InjuryStage::PoisonReserve) {
            borg_note(st, "# Healing. Curing section.");
            return true;
        }
        if try_injury_treatment(st, InjuryStage::UnknownItems) {
            return true;
        }
    }

    if st.borg.tr(BI_ISCUT) != 0 {
        let hp = st.borg.tr(BI_CURHP);
        let max_hp = st.borg.tr(BI_MAXHP);
        let wound_needs_treatment = check_injury(Injury::BleedingLowHp { hp, max_hp }, || hp < max_hp / 3);
        if (wound_needs_treatment || {
            let draw = engine::randint0(100);
            crate::track_r::observe(Effect::BleedingTreatmentRoll { draw });
            check_injury(Injury::BleedingRoll(draw), || draw < 20)
        }) && try_injury_treatment(st, InjuryStage::Bleeding)
        {
            return true;
        }
    }
    if critical_injury(st, BI_ISCUT) {
        let saved = st.borg.tr(BI_CURSP);
        set_cursp(st, st.borg.tr(BI_MAXSP));

        if try_injury_treatment(st, InjuryStage::BuyTime)
            || try_injury_treatment(st, InjuryStage::RestoreMana)
        {
            return true;
        }
        if reserve_injury(st) && try_injury_treatment(st, InjuryStage::BleedingReserve) {
            borg_note(st, "# Healing.  Bleeding.");
            return true;
        }
        if borg_spell(st, MINOR_HEALING) {
            borg_note(st, "# Emergency Wound Patch! Gasp!!!....");
            return true;
        }
        set_cursp(st, saved);

        if try_injury_treatment(st, InjuryStage::UnknownItems) {
            return true;
        }
    }
    false
}

fn critical_injury(st: &BorgState, status: u32) -> bool {
    let afflicted = st.borg.tr(status) != 0;
    let hp = if afflicted { st.borg.tr(BI_CURHP) } else { 0 };
    let max_hp = if afflicted && hp >= 2 { st.borg.tr(BI_MAXHP) } else { 0 };
    check_injury(
        Injury::Critical { afflicted, hp, max_hp },
        || afflicted && (hp < 2 || hp < max_hp / 20),
    )
}

fn reserve_injury(st: &BorgState) -> bool {
    let hp = st.borg.tr(BI_CURHP);
    let max_hp = st.borg.tr(BI_MAXHP);
    check_injury(Injury::Reserve { hp, max_hp }, || hp < max_hp / 20)
}

fn try_injury_treatment(st: &mut BorgState, stage: InjuryStage) -> bool {
    use Treatment::*;

    let native = || InjuryRecipe(match stage {
        InjuryStage::Poison => &[
            CastWithFailure(CURE_POISON, 60), CastWithFailure(HERBAL_CURING, 60),
            Quaff(Potion::CurePoison), Activate(Activation::CureBody),
            Activate(Activation::CureCritical), Activate(Activation::CureTemp),
            Activate(Activation::RemFearPois), Activate(Activation::CureFull),
            Activate(Activation::CureFull2), Activate(Activation::CureLarge),
            StaffCuringUnchecked, FastRecoveryMushroom, PurgingMushroom,
            Activate(Activation::PurgingMushroom), CureCritical { force: true },
            CastWithFailure(HEALING, 60), CastWithFailure(HOLY_WORD, 60), StaffHealing,
        ],
        InjuryStage::RestoreMana => &[Quaff(Potion::RestoreMana), Activate(Activation::RestoreMana)],
        InjuryStage::EmergencyPoison => &[Cast(CURE_POISON), Cast(HERBAL_CURING), Cast(HOLY_WORD), Cast(HEALING)],
        InjuryStage::BuyTime => &[Quaff(Potion::CureLight), Quaff(Potion::CureSerious)],
        InjuryStage::PoisonReserve => &[Quaff(Potion::StarHealing), Quaff(Potion::Life), Quaff(Potion::Healing)],
        InjuryStage::UnknownItems => &[QuaffUnknown, EatUnknown, UseUnknown],
        InjuryStage::Bleeding => &[
            Quaff(Potion::CureSerious), Quaff(Potion::CureLight), CureCriticalBelow(10),
            Cast(MINOR_HEALING), Quaff(Potion::CureCritical),
        ],
        InjuryStage::BleedingReserve => &[Quaff(Potion::Healing), Quaff(Potion::StarHealing), Quaff(Potion::Life)],
    });
    crate::track_r::combat_injury_recipe(stage, native).0.iter().copied().any(|method| {
        crate::borg_recover::apply_treatment(st, method)
    })
}

fn combat_condition_draw(kind: ConditionRoll) -> i32 {
    let draw = engine::randint0(100);
    crate::track_r::observe(Effect::CombatConditionRoll { kind, draw });
    draw
}

fn heal_questor(st: &mut BorgState, missing: i32, urgency: i32) -> bool {
    use QuestorMethod::*;

    let native = || QuestorOrder([
        HolyWordBalanced, FixStatsWithLife, LifeWithoutStarHealing, StarHealing, HealingPotion,
        HealOne, HealTwo, HealThree, HolyWordLow, HolyWordHigh, HealingSpell, Life, HealingRod,
    ]);
    crate::track_r::questor_healing_order(native).0.into_iter().any(|method| match method {
        HolyWordBalanced => {
            let hp = st.borg.tr(BI_CURHP);
            check_questor(Questor::BalancedHp(hp), || hp > 250) && borg_spell_fail(st, HOLY_WORD, 14)
        }
        FixStatsWithLife => {
            check_questor(Questor::UrgentStats(urgency), || urgency >= 5)
                && borg_quaff_potion(st, st.item_val.sv_potion_life)
        }
        LifeWithoutStarHealing => {
            check_questor(Questor::LifeFallback(missing), || missing > 500)
                && {
                    let sv = st.item_val.sv_potion_star_healing;
                    let kind = borg_lookup_kind(st, TV_POTION as i32, sv);
                    st.borg.has[kind as usize] <= 0
                }
                && borg_quaff_potion(st, st.item_val.sv_potion_life)
        }
        StarHealing => borg_quaff_potion(st, st.item_val.sv_potion_star_healing),
        HealingPotion => borg_quaff_potion(st, st.item_val.sv_potion_healing),
        HealOne => borg_activate_item(st, st.act.heal1),
        HealTwo => borg_activate_item(st, st.act.heal2),
        HealThree => borg_activate_item(st, st.act.heal3),
        HolyWordLow => {
            let hp = st.borg.tr(BI_CURHP);
            check_questor(Questor::LowHp(hp), || hp < 250) && borg_spell_fail(st, HOLY_WORD, 5)
        }
        HolyWordHigh => {
            let hp = st.borg.tr(BI_CURHP);
            check_questor(Questor::HighHp(hp), || hp > 550) && borg_spell_fail(st, HOLY_WORD, 15)
        }
        HealingSpell => borg_spell_fail(st, HEALING, 15),
        Life => borg_quaff_potion(st, st.item_val.sv_potion_life),
        HealingRod => borg_zap_rod(st, st.item_val.sv_rod_healing),
    })
}

fn try_healing_band(st: &mut BorgState, band: HealingBand, allow_fail: i32, rod_good: bool) -> bool {
    use HealingMethod::*;

    let native = || Methods(match band {
        HealingBand::Light => &[MinorHealing, LightPotion, LightActivation],
        HealingBand::Serious => &[SeriousPotion, SeriousActivation],
        HealingBand::Critical => &[CriticalActivation, CriticalPotion],
        HealingBand::ImmediateCritical => &[EmergencyCriticalPotion],
        HealingBand::DeepCritical => &[StandardCriticalPotion],
        HealingBand::FirstMajor => &[ReliableRod, FullCure, FullCureTwo, CureLargeWounds, HealOne,
                                     HealTwo, HealThree, Staff, HealingSpell],
        HealingBand::SecondMajor => &[Staff, HolyWord, HealingSpell, ReliableRod, Rod, HealingPotion],
        HealingBand::ThirdMajor => &[HolyWord, ReliableRod, HealingSpell, Staff, HealingPotion, FullCure,
                                     FullCureTwo, CureLargeWounds, HealOne, HealTwo, HealThree],
        HealingBand::UniqueReserve => &[HolyWord, HealingSpell, Staff, ReliableRod, HealingPotion,
                                         FullCure, FullCureTwo, CureLargeWounds, HealOne, HealTwo,
                                         HealThree, UniquePotions],
        HealingBand::LastResort => &[HealingPotion, StarHealing, Life],
    });
    crate::track_r::healing_methods(band, native).0.iter().any(|method| match method {
        MinorHealing => borg_spell_fail(st, MINOR_HEALING, allow_fail),
        LightPotion => borg_quaff_potion(st, st.item_val.sv_potion_cure_light),
        LightActivation => borg_activate_item(st, st.act.cure_light),
        SeriousPotion => borg_quaff_potion(st, st.item_val.sv_potion_cure_serious),
        SeriousActivation => borg_activate_item(st, st.act.cure_serious),
        CriticalPotion => borg_quaff_crit(st, false),
        CriticalActivation => borg_activate_item(st, st.act.cure_critical),
        EmergencyCriticalPotion => borg_quaff_crit(st, true),
        StandardCriticalPotion => borg_quaff_potion(st, st.item_val.sv_potion_cure_critical),
        ReliableRod => rod_ok(st, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing),
        Rod => borg_zap_rod(st, st.item_val.sv_rod_healing),
        FullCure => borg_activate_item(st, st.act.cure_full),
        FullCureTwo => borg_activate_item(st, st.act.cure_full2),
        CureLargeWounds => borg_activate_item(st, st.act.cure_nonorlybig),
        HealOne => borg_activate_item(st, st.act.heal1),
        HealTwo => borg_activate_item(st, st.act.heal2),
        HealThree => borg_activate_item(st, st.act.heal3),
        Staff => borg_use_staff_fail(st, st.item_val.sv_staff_healing),
        HealingSpell => borg_spell_fail(st, HEALING, allow_fail),
        HolyWord => st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail),
        HealingPotion => borg_quaff_potion(st, st.item_val.sv_potion_healing),
        StarHealing => borg_quaff_potion(st, st.item_val.sv_potion_star_healing),
        Life => borg_quaff_potion(st, st.item_val.sv_potion_life),
        UniquePotions => st.borg.near.unique != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life)),
    })
}


/// Notes on where the Borg stands: on a glyph, on stairs. Returns
/// `(on_upstair, on_dnstair)`, which C sets to `false` when the Borg stands
/// on such stairs (and leaves `false` otherwise).
fn note_standing(st: &mut BorgState) -> (bool, bool) {
    let mut on_upstair = false;
    let mut on_dnstair = false;

    // Comment on glyph
    let mut i = 0;
    while i < i32::from(st.glyph.track.num) {
        let iu = i as usize;
        if st.glyph.track.y[iu] == st.borg.c.y && st.glyph.track.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on Glyph");
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.less.num) {
        let iu = i as usize;
        if st.stairs.less.y[iu] == st.borg.c.y && st.stairs.less.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on up-stairs");
            on_upstair = false;
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.more.num) {
        let iu = i as usize;
        if st.stairs.more.y[iu] == st.borg.c.y && st.stairs.more.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on dn-stairs");
            on_dnstair = false;
        }
        i += 1;
    }
    (on_upstair, on_dnstair)
}

/// The distance of the nearest stair of `track` without a monster on it,
/// or -1.
fn nearest_free_stair(st: &BorgState, up: bool) -> i32 {
    let track = if up { &st.stairs.less } else { &st.stairs.more };
    let mut best = -1;
    for i in 0..track.num.max(0) as usize {
        let x = track.x[i];
        let y = track.y[i];

        // How far is the nearest stair
        let j = engine::distance(st.borg.c, loc { x, y });

        let occupied = st.cave.grid(x, y).kill != 0;
        if !check_travel(
            Travel::NearerStair { best, distance: j, occupied },
            || !occupied && (best == -1 || j < best),
        ) {
            continue;
        }

        // track it
        best = j;
    }
    best
}

fn native_stair_plan(approach: StairApproach, distance: i32) -> StairPlan {
    let (reachable, up, note) = match approach {
        StairApproach::SurvivableAscent => (distance < 3, true, "# Desperate for Stairs (one)"),
        StairApproach::CloseAscent => (distance <= 2, true, "# Desperate for Stairs (two)"),
        StairApproach::ScaryAscent => (distance < 20, true, "# Desperate for Stairs (three)"),
        StairApproach::CloseDescent => (distance <= 2, false, "# Desperate for Stairs (four)"),
    };
    if reachable && distance != -1 {
        StairPlan::Attempt { up, note }
    } else {
        StairPlan::OutOfReach
    }
}

/// `borg_flow_stair_less/more(GOAL_FLEE, ...)` with `borg.status.desperate`
/// set around the call; notes `why` when it worked.
fn desperate_flow(st: &mut BorgState, plan: StairPlan) -> bool {
    let StairPlan::Attempt { up, note } = plan else {
        return false;
    };
    st.borg.status.desperate = true;
    crate::track_r::observe(Effect::Desperate(true));
    let ok = if up {
        borg_flow_stair_less(st, GOAL_FLEE, false)
    } else {
        borg_flow_stair_more(st, GOAL_FLEE, false, false)
    };
    if ok {
        borg_note(st, note);
    }
    crate::track_r::observe(Effect::StairFlow { up, note, succeeded: ok });
    st.borg.status.desperate = false;
    crate::track_r::observe(Effect::Desperate(false));
    ok
}

/// Desperation: head for stairs (the "Flee on foot" block of
/// `borg_caution`). If you are low level and near the stairs and you can
/// hop onto them in very few steps, try to head to them out of
/// desperation.
fn desperate_for_stairs(st: &mut BorgState, pos_danger: i32) -> bool {
    // Check for an existing "up stairs"
    let b_j = nearest_free_stair(st, true);

    // Check for an existing "down stairs"
    let b_m = nearest_free_stair(st, false);

    // If you are within a few (3) steps of the stairs
    // and you can take some damage to get there
    // go for it
    let ascent = crate::track_r::stair_plan(StairApproach::SurvivableAscent, b_j, native_stair_plan);
    if ascent != StairPlan::OutOfReach
        && pos_danger < st.borg.tr(BI_CURHP)
        && desperate_flow(st, ascent)
    {
        return true;
    }

    // If you are next to steps of the stairs go for it
    let ascent = crate::track_r::stair_plan(StairApproach::CloseAscent, b_j, native_stair_plan);
    if desperate_flow(st, ascent) {
        return true;
    }

    // Low level guys tend to waste money reading the recall scrolls
    let ascent = crate::track_r::stair_plan(StairApproach::ScaryAscent, b_j, native_stair_plan);
    if ascent != StairPlan::OutOfReach && st.borg.mon.scary && st.borg.tr(BI_CLEVEL) < 20 {
        let mut safe = true;

        // do not attempt it if an adjacent monster is faster than me
        for i in 0..8 {
            let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
            let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));

            // check for bounds
            if !engine::square_in_bounds(x, y) {
                continue;
            }

            // Monster there ?
            let kill = st.cave.grid(x, y).kill;
            if kill == 0 {
                continue;
            }

            // Access the monster and check it's speed
            if i32::from(st.kills.kills[usize::from(kill)].speed) > st.borg.tr(BI_SPEED) {
                safe = false;
            }
        }

        // Don't run from Grip or Fang
        if (st.borg.tr(BI_CDEPTH) <= 5 && st.borg.tr(BI_CDEPTH) != 0 && st.borg.near.unique != 0)
            || !safe
        {
            // try to take them on, you cant outrun them
        } else if desperate_flow(st, ascent) {
            return true;
        }
    }

    // If you are next to steps of the down stairs go for it
    let descent = crate::track_r::stair_plan(StairApproach::CloseDescent, b_m, native_stair_plan);
    desperate_flow(st, descent)
}

fn native_retreat_step_is_dangerous(step: RetreatStep) -> bool {
    match step.position {
        RetreatPosition::Open { current_danger } => {
            if step.danger >= step.hit_points * 4 / 10 {
                return true;
            }
            step.danger > current_danger * 5 / 10
        }
        RetreatPosition::SurroundedNearby => step.danger >= step.hit_points * 15 / 10,
        RetreatPosition::SurroundedFar => step.danger >= step.hit_points,
        RetreatPosition::SurroundedBelowLevelTwenty => step.danger >= step.hit_points * 4,
    }
}

fn native_retreat_route(rule: RetreatRouteRule) -> bool {
    match rule {
        RetreatRouteRule::Bounds { x_distance, y_distance, best_distance } => {
            !(x_distance > best_distance || y_distance > best_distance)
        }
        RetreatRouteRule::StepLimit(steps) => !(steps >= 10),
        RetreatRouteRule::Safer { next, current } => !(next >= current),
    }
}

/// Strategic retreat to a "happy" grid in view (the first "Retreat" block
/// of `borg_caution`).
fn retreat(st: &mut BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    let mut b_r = -1;
    let mut b_p = -1;
    let mut p1 = -1;
    let mut b_x = st.borg.c.x;
    let mut b_y = st.borg.c.y;

    // Scan the useful viewable grids
    let mut j = 1;
    while j < i32::from(st.view.view_n) {
        let mut x1 = st.borg.c.x;
        let mut y1 = st.borg.c.y;

        let x2 = i32::from(st.view.view_x[j as usize]);
        let y2 = i32::from(st.view.view_y[j as usize]);
        j += 1;

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Require "floor" grids
        if !borg_cave_floor_bold(st, y2, x2) {
            continue;
        }

        // Try to avoid pillar dancing if at good health
        if bouncing(st, y2, x2) {
            continue;
        }

        // Require "happy" grids (most of the time)
        if !crate::borg_flow_misc::borg_happy_grid_bold(st, y2, x2) {
            continue;
        }

        // Track "nearest" grid
        if b_r >= 0 {
            let ay = (y2 - y1).abs();
            let ax = (x2 - x1).abs();

            // Ignore "distant" locations
            let bounds = RetreatRouteRule::Bounds { x_distance: ax, y_distance: ay, best_distance: b_r };
            if !crate::track_r::retreat_route(bounds, native_retreat_route) {
                continue;
            }
        }

        // Reset
        let mut r = 0;

        // Simulate movement
        loop {
            // Obtain direction
            let d = crate::borg_flow_misc::borg_goto_dir(st, y1, x1, y2, x2);

            // Verify direction
            if d == 0 || d == 5 {
                break;
            }

            // Track distance
            r += 1;

            // Simulate the step
            y1 += i32::from(engine::ddy(d as usize));
            x1 += i32::from(engine::ddx(d as usize));

            // Lets make one more check that we are not bouncing
            if bouncing(st, y1, x1) {
                break;
            }

            // Require floor
            let ag = *st.cave.grid(x1, y1);
            if !borg_cave_floor_grid(&ag)
                || (u32::from(ag.feat) == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0)
            {
                break;
            }

            // Require it to be somewhat close
            if !crate::track_r::retreat_route(RetreatRouteRule::StepLimit(r), native_retreat_route) {
                break;
            }

            // Check danger of that spot
            p1 = borg_danger(st, y1, x1, 1, true, false);
            let danger = RetreatRouteRule::Safer { next: p1, current: pos_danger };
            if !crate::track_r::retreat_route(danger, native_retreat_route) {
                break;
            }

            // make sure it is not dangerous to take the first step; unless
            // surrounded.
            if r == 1 {
                let position = if !borg_surround || st.borg.goal.ignoring {
                    RetreatPosition::Open { current_danger: pos_danger }
                } else if st.borg.tr(BI_CLEVEL) < 20 {
                    RetreatPosition::SurroundedBelowLevelTwenty
                } else if b_r <= 5 {
                    RetreatPosition::SurroundedNearby
                } else {
                    RetreatPosition::SurroundedFar
                };
                let step = RetreatStep { position, hit_points: st.borg.tr(BI_CURHP), danger: p1 };
                if crate::track_r::retreat_step_is_dangerous(step, native_retreat_step_is_dangerous) {
                    break;
                }

                // A faster monster adjacent to the first step can hit us there.
                if !borg_surround
                    && st.kills.kills[1..st.kills.nxt.max(1) as usize]
                        .iter()
                        .any(|kill| {
                            kill.r_idx != 0
                                && borg_timer(st, kill.when) <= 2
                                && engine::distance(kill.pos, loc { x: x1, y: y1 }) <= 1
                                && i32::from(kill.speed) > st.borg.tr(BI_SPEED)
                        })
                {
                    break;
                }
            }

            let ag = *st.cave.grid(x1, y1);

            // Skip monsters
            if ag.kill != 0 {
                break;
            }

            // Skip traps
            if ag.trap && !ag.glyph {
                break;
            }

            // Safe arrival
            if x1 == x2 && y1 == y2 {
                // Save distance
                b_r = r;
                b_p = p1;

                // Save location
                b_x = x2;
                b_y = y2;

                // Done
                break;
            }
        }
    }

    // Retreat
    if b_r >= 0 {
        // Save direction
        let b_d = crate::borg_flow_misc::borg_goto_dir(st, st.borg.c.y, st.borg.c.x, b_y, b_x);

        apply_caution_move(st, CautionStep::Direction(b_d), |st| {
            format!(
                "# Retreating to {},{} (distance {}) via {},{} ({} > {})",
                b_y, b_x, b_r, st.borg.goal.g.y, st.borg.goal.g.x, pos_danger, b_p
            )
        });

        // Success
        return true;
    }
    false
}

/// Back away from danger to an adjacent grid (the "Back away" block of
/// `borg_caution`).
fn back_away(st: &mut BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    let mut b_i = -1;
    let mut g_k = 0;
    // Whether the grid being examined is next to a monster (reset per grid)
    let mut adjacent_monster;

    // Current danger
    let mut b_k = pos_danger;

    // Fake the danger down if surrounded so that he can move.
    if borg_surround {
        b_k = b_k * 12 / 10;
    }

    // Check the freedom
    let mut b_f = borg_freedom(st, st.borg.c.y, st.borg.c.x);

    // Attempt to find a better grid
    for i in 0..8 {
        let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Access the grid
        let ag = *st.cave.grid(x, y);

        // Skip walls/doors
        if !borg_cave_floor_grid(&ag) {
            continue;
        }

        // Skip monster grids
        if ag.kill != 0 {
            continue;
        }

        // Mega-Hack -- skip stores XXX XXX XXX
        if engine::feat_is_shop(i32::from(ag.feat)) {
            continue;
        }

        // Mega-Hack -- skip traps XXX XXX XXX
        if ag.trap && !ag.glyph {
            continue;
        }

        // If i was here last round and 3 rounds ago, suggesting a "bounce"
        if bouncing(st, y, x) {
            continue;
        }

        // Skip this grid if it is adjacent to a monster.  He will just hit
        // me when I land on that grid.
        adjacent_monster = false;
        for ii in 1..i32::from(st.kills.nxt).max(1) {
            let kill = &st.kills.kills[ii as usize];

            // Skip dead monsters
            if kill.r_idx == 0 {
                continue;
            }

            // Require current knowledge
            if borg_timer(st, kill.when) > 2 {
                continue;
            }

            // Check distance -- 1 grid away
            if engine::distance(kill.pos, loc { x, y }) <= 1 && !borg_surround {
                adjacent_monster = true;
            }

            // Check distance -- 2 grids away and he is faster than me
            if engine::distance(kill.pos, loc { x, y }) <= 2
                && i32::from(kill.speed) > st.borg.tr(BI_SPEED)
                && !borg_surround
            {
                adjacent_monster = true;
            }
        }

        // Skip this grid consideration because it is next to a monster
        if adjacent_monster {
            continue;
        }

        // Extract the danger there
        let k = borg_danger(st, y, x, 1, true, false);

        let avoidance = i32::from(st.borg.avoidance);
        let danger = BackAwayDanger {
            danger: k,
            avoidance,
            best_danger: b_k,
            max_level: (k <= avoidance).then(|| st.borg.tr(BI_MAXCLEVEL)),
        };
        if !crate::track_r::back_away_danger(danger, native_back_away_danger) {
            continue;
        }

        // Record the danger of this preferred grid
        g_k = k;

        // Check the freedom there
        let f = borg_freedom(st, y, x);

        // Equal danger lets freedom and recovery decide.
        if b_k == k {
            let recovering = st.borg.tr(BI_CLEVEL) <= 10
                && st.borg.tr(BI_CDEPTH) != 0
                && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP)
                    || st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP));
            let tie = BackAwayTie {
                recovering,
                best_freedom: b_f,
                freedom: f,
                depth: (!recovering && b_f <= f).then(|| st.borg.tr(BI_CDEPTH)),
            };
            if !crate::track_r::back_away_tie(tie, native_back_away_tie) {
                continue;
            }
        }

        // Save the info
        b_i = i as i32;
        b_k = k;
        b_f = f;
    }

    // Back away
    if b_i >= 0 {
        apply_caution_move(st, CautionStep::Neighbor(b_i as usize), |st| {
            format!(
                "# Backing up to {},{} ({} > {})",
                st.borg.goal.g.x, st.borg.goal.g.y, pos_danger, g_k
            )
        });

        // Success
        return true;
    }
    false
}

fn native_back_away_danger(input: BackAwayDanger) -> bool {
    if input.danger > input.avoidance {
        return false;
    }
    let Some(max_level) = input.max_level else {
        return false;
    };
    if max_level >= 35 && input.danger > input.best_danger * 6 / 10 {
        return false;
    }
    if max_level < 35 && input.danger > input.best_danger * 8 / 10 {
        return false;
    }
    input.danger <= input.best_danger
}

fn native_back_away_tie(input: BackAwayTie) -> bool {
    if input.recovering {
        return true;
    }
    if input.best_freedom > input.freedom {
        return false;
    }
    input.depth.is_some_and(|depth| depth < 85)
}

fn native_caution_move(step: CautionStep) -> MovePlan {
    MovePlan([
        MoveEffect::SetGoal(step),
        MoveEffect::Note,
        MoveEffect::QueueStep(step),
        MoveEffect::ClearFlow,
    ])
}

fn apply_caution_move(st: &mut BorgState, step: CautionStep, note: impl Fn(&BorgState) -> String) {
    let plan = crate::track_r::caution_move(step, native_caution_move);
    for effect in plan.0 {
        match effect {
            MoveEffect::SetGoal(CautionStep::Direction(direction)) => {
                st.borg.goal.g.x = st.borg.c.x + i32::from(engine::ddx(direction as usize));
                st.borg.goal.g.y = st.borg.c.y + i32::from(engine::ddy(direction as usize));
            }
            MoveEffect::SetGoal(CautionStep::Neighbor(index)) => {
                st.borg.goal.g.x = st.borg.c.x + i32::from(engine::ddx_ddd(index));
                st.borg.goal.g.y = st.borg.c.y + i32::from(engine::ddy_ddd(index));
            }
            MoveEffect::Note => {
                let message = note(st);
                borg_note(st, &message);
            }
            MoveEffect::QueueStep(step) => {
                let direction = match step {
                    CautionStep::Direction(direction) => direction,
                    CautionStep::Neighbor(index) => i32::from(engine::ddd(index)),
                };
                borg_keypress(st, i2d(direction));
            }
            MoveEffect::ClearFlow => st.borg.goal.type_0 = 0,
        }
        crate::track_r::observe(Effect::CautionMove(effect));
    }
}

/// The common start of the retreat and back-away tests: some danger and
/// not "nasty", or surrounded; not in a Sea of Runes or an anti-summon
/// corridor, not confused, not in a vault, and not too many HP.
///
/// `retreat` selects the strategic-retreat face: it additionally skips the
/// retreat when a lone adjacent monster would die in one blow
/// (`borg_adjacent_kill_in_one_blow`, consumer improvement unit I-001). The
/// back-away face has no such test, as in the C.
fn may_move_away(
    st: &BorgState,
    danger_test: bool,
    nasty: bool,
    borg_surround: bool,
    pos_danger: i32,
    retreat: bool,
) -> bool {
    let no_retreat = danger_test && !nasty && st.borg.no_retreat != 0;
    if !check_travel(
        Travel::Pressure { high: danger_test, nasty, no_retreat, surrounded: borg_surround, danger: pos_danger },
        || (danger_test && !nasty && !no_retreat) || (borg_surround && pos_danger != 0),
    ) {
        return false;
    }

    let sea = st.borg.morgoth_position;
    let corridor_age = if sea { 0 } else { borg_timer(st, st.borg.time.antisummon) };
    let confused = !sea && corridor_age >= 50 && st.borg.tr(BI_ISCONFUSED) != 0;
    if !check_travel(
        Travel::Move { sea, corridor_age, confused },
        || !sea && corridor_age >= 50 && !confused,
    ) || engine::square_isvault(st.borg.c.x, st.borg.c.y)
    {
        return false;
    }
    let hp = st.borg.tr(BI_CURHP);
    let vanilla = cfg!(feature = "vanilla-angband");
    check_travel(Travel::Health(hp), || hp < 500)
        && !(check_travel(Travel::CheckOneHit { vanilla, retreat }, || !vanilla && retreat)
            && borg_adjacent_kill_in_one_blow(st))
}

/// A lone adjacent known monster that one blow would kill does not justify
/// retreat: swinging removes the threat outright, while retreating hands the
/// initiative back and lets a flee route walk straight back into reach.
/// Requires exactly one adjacent known kill, so a killable monster never
/// masks a dangerous one.
///
/// (Consumer improvement unit I-001, better-borg-c `4.2.6-impact-v10`.)
fn borg_adjacent_kill_in_one_blow(st: &BorgState) -> bool {
    let afraid = st.borg.tr(BI_ISAFRAID) != 0;
    if !check_travel(Travel::CanFight { afraid }, || !afraid) {
        return false;
    }

    let mut adjacent = 0;
    let mut killable = 0;

    for i in 1..st.kills.nxt {
        let i = i32::from(i);
        let kill = &st.kills.kills[i as usize];

        if kill.r_idx == 0 {
            continue;
        }
        // C: `kill->r_idx >= z_info->r_max - 1`. `r_max` is a `uint16_t`
        // promoted to `int`, so the comparison is signed; with an empty
        // race table `r_max - 1` is -1 and every kill is skipped.
        let count = engine::r_max();
        let index = i32::from(kill.r_idx);
        let count = if count == 0 { 0 } else { engine::r_max() as i32 };
        if !check_travel(Travel::KnownRace { index, count }, || index < count - 1) {
            continue;
        }
        let age = borg_timer(st, kill.when);
        let distance = if age <= 2 { engine::distance(st.borg.c, kill.pos) } else { 0 };
        if !check_travel(Travel::RecentAdjacent { age, distance }, || age <= 2 && distance == 1) {
            continue;
        }

        adjacent += 1;
        let damage = crate::borg_fight_attack::borg_thrust_damage_one(st, i);
        let hp = kill.power as i32;
        if check_travel(Travel::LethalHit { damage, hp }, || damage >= hp) {
            killable += 1;
        }
    }

    check_travel(Travel::LoneKillable { adjacent, killable }, || adjacent == 1 && killable == 1)
}

/// Be "cautious" and attempt to prevent death or dishonor.
///
/// Strategy:
///
///   (1) Caution
///   (1a) Analyze the situation
///   (1a1) try to heal
///   (1a2) try a defense
///   (1b) Teleport from danger
///   (1c) Handle critical stuff
///   (1d) Retreat to happy grids
///   (1e) Back away from danger
///   (1f) Heal various conditions
///
///   (2) Attack
///   (2a) Simulate possible attacks
///   (2b) Perform optimal attack
///
///   (3) Recover
///   (3a) Recover by spells/prayers
///   (3b) Recover by items/etc
///   (3c) Recover by resting
///
/// When in danger, attempt to "flee" by "teleport" or "recall", and if
/// this is not possible, attempt to "heal" damage, if needed, and else
/// attempt to "flee" by "running".
///
/// Whenever we are in a situation in which, even when fully healed, we
/// could die in a single round, we set the "goal.fleeing" flag, and if
/// we could die in two rounds, we set the "goal.leaving" flag.
///
/// In town, whenever we could die in two rounds if we were to stay still,
/// we set the "goal.leaving" flag.
///
/// We will also take stairs if we happen to be standing on them, and we
/// could die in two rounds.
///
/// (See borg-caution.c for the full commentary.)
pub fn borg_caution(st: &mut BorgState) -> bool {
    let dark = st.borg.tr(BI_LIGHT) == 0;
    let fuel = if dark { i32::from(st.items.items[inven_light()].timeout) } else { 0 };
    let mut ill = false;
    for trait_id in [BI_ISWEAK, BI_ISBLIND, BI_ISCONFUSED, BI_ISIMAGE] {
        ill |= st.borg.tr(trait_id) != 0;
    }
    let nasty = crate::track_r::caution_lifecycle_check(Lifecycle::Nasty { dark, fuel, ill }, || dark && fuel < 250 || ill);

    let depth = st.borg.tr(BI_CDEPTH);
    let age = if depth == 100 { borg_timer(st, st.borg.time.level) } else { 0 };
    let prepared_position = st.borg.morgoth_position;
    let ready = st.borg.ready_morgoth;
    let king = depth == 100 && age < 10 && !prepared_position && ready <= 0 && st.borg.tr(BI_KING) != 0;
    if crate::track_r::caution_lifecycle_check(
        Lifecycle::Bailout { depth, age, prepared_position, ready, king },
        || depth == 100 && age < 10 && !prepared_position && ready <= 0 && !king,
    ) {
        let native = || BailoutOrder([Bailout::Spell, Bailout::Scroll, Bailout::Activation]);
        if crate::track_r::caution_bailout_order(native).0.into_iter().any(|method| match method {
            Bailout::Spell => borg_spell(st, TELEPORT_LEVEL),
            Bailout::Scroll => borg_read_scroll(st, st.item_val.sv_scroll_teleport_level),
            Bailout::Activation => borg_activate_item(st, st.act.tele_level),
        }) {
            crate::track_r::observe(Effect::CautionLifecycle { action: "bailout" });
            borg_note(st, "# Rising one dlevel (Not ready for Morgoth)");
            return true;
        }

        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            borg_note(st, "# Leaving (Not ready for Morgoth now)");

            // Start leaving
            st.borg.goal.leaving = true;
            if borg_flow_stair_less(st, GOAL_FLEE, false) {
                return true;
            }
        }
    }

    /*** Evaluate local danger ***/

    // Monsters on all sides of me?
    let borg_surround = borg_surrounded(st);

    // Only allow three 'escapes' per level unless heading for morogoth
    // or fighting a unique, then allow 85.
    let escapes = st.borg.escapes;
    let unique = i32::from(st.borg.mon.unique != 0);
    let ready = st.borg.ready_morgoth;
    let depth = st.borg.tr(BI_CDEPTH);
    let native = || ((escapes > 3 && unique == 0 && ready == 0) || escapes > 55) && depth <= 98;
    if crate::track_r::caution_lifecycle_check(Lifecycle::ExcessEscapes { escapes, unique, ready, depth }, native) {
        // Start leaving
        start_goal(st, CautionGoal::Leaving, "# Leaving (Too many escapes)");

        // Start fleeing
        if st.borg.escapes > 3 {
            start_goal(st, CautionGoal::Fleeing, "# Fleeing (Too many escapes)");
        }
    }

    // No hanging around if nasty here.
    if st.borg.mon.scary {
        // Note
        borg_note(st, "# Scary guy on level.");

        // Start leaving
        start_goal(st, CautionGoal::Leaving, "# Leaving (Scary guy on level)");

        // Start fleeing
        start_goal(st, CautionGoal::Fleeing, "# Fleeing (Scary guy on level)");

        // Return to town quickly after leaving town
        if st.borg.tr(BI_CDEPTH) == 0 {
            st.borg.goal.fleeing_to_town = true;
        }
    }

    // Make a note if Ignoring monsters (no fighting)
    if st.borg.goal.ignoring {
        borg_note(st, "# Ignoring combat with monsters.");
    }

    // Note if ignorig messages
    if st.borg.dont_react {
        borg_note(st, "# Borg ignoring messges.");
    }

    // Look around
    let pos_danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);

    // Describe (briefly) the current situation
    // Danger (ignore stupid "fear" danger)
    if (pos_danger > i32::from(st.borg.avoidance) / 10
        || pos_danger
            > i32::from(
                st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize],
            )
        || st.borg.morgoth_position
        || st.borg.tr(BI_ISWEAK) != 0
        || st.borg.tr(BI_CDEPTH) == 100)
        && st.borg.tr(BI_KING) == 0
    {
        // Describe (briefly) the current situation
        let note = format!(
            "# Loc:{},{} Dep:{} Lev:{} HP:{}/{} SP:{}/{} Danger:p={}",
            st.borg.c.y,
            st.borg.c.x,
            st.borg.tr(BI_CDEPTH),
            st.borg.tr(BI_CLEVEL),
            st.borg.tr(BI_CURHP),
            st.borg.tr(BI_MAXHP),
            st.borg.tr(BI_CURSP),
            st.borg.tr(BI_MAXSP),
            pos_danger
        );
        borg_note(st, &note);
        if st.borg.resistance != 0 {
            // Divides by borg_game_ratio like C (0 panics where C traps).
            let ratio = i32::from(st.traits.game_ratio);
            let note = format!(
                "# Protected by Resistance (borg turns:{}; game turns:{})",
                i32::from(st.borg.resistance) / ratio,
                engine::player_timed(TMD_OPP_ACID)
            );
            borg_note(st, &note);
        }
        if st.borg.temp.shield {
            borg_note(st, "# Protected by Mystic Shield");
        }
        if st.borg.temp.prot_from_evil {
            borg_note(st, "# Protected by PFE");
        }
        if st.borg.morgoth_position {
            borg_note(st, "# Protected by Sea of Runes.");
        }
        if st.borg.near.unique >= 10 {
            borg_note(st, "# Questor Combat.");
        }
        if st.borg.status.anti_summon {
            borg_note(st, "# Protected by anti-summon corridor.");
        }
    }
    // Comment on glyph and stairs
    let (on_upstair, on_dnstair) = note_standing(st);

    let response = if !st.borg.goal.fleeing {
        if st.borg.tr(BI_CLASS) == CLASS_MAGE
            && !st.borg.morgoth_position
            && !st.borg.status.anti_summon
            && st.borg.tr(BI_ISBLIND) == 0
            && st.borg.tr(BI_ISCUT) == 0
            && st.borg.tr(BI_ISPOISONED) == 0
            && st.borg.tr(BI_ISCONFUSED) == 0
        {
            CautionResponse::DefendFirst
        } else {
            CautionResponse::HealFirst
        }
    } else {
        // Consumer improvement I-002 permits healing while fleeing from a survivable grid.
        let vanilla = cfg!(feature = "vanilla-angband");
        let hp = if vanilla { 0 } else { st.borg.tr(BI_CURHP) };
        if check_travel(Travel::HealWhileFleeing { vanilla, danger: pos_danger, hp }, || !vanilla && pos_danger < hp) {
            CautionResponse::HealWhileFleeing
        } else {
            CautionResponse::KeepFleeing
        }
    };
    if try_caution_response(st, pos_danger, response) {
        return true;
    }

    // do some swapping before running away!
    if crate::borg_trait::borg_uses_swaps(st)
        && pos_danger > i32::from(st.borg.avoidance) / 3
        && borg_backup_swap(st, pos_danger)
    {
        return true;
    }

    // A rest-safety observation is only needed while Recall is pending.
    let recalling = st.borg.goal.recalling != 0;
    let safe = recalling && crate::borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x);
    let dungeon = safe && st.borg.tr(BI_CDEPTH) != 0;
    let hungry = dungeon && st.borg.tr(BI_ISHUNGRY) != 0;
    if crate::track_r::caution_lifecycle_check(
        Lifecycle::RecallRest { recalling, safe, dungeon, hungry }, || recalling && safe && dungeon && !hungry,
    ) {
        // rest here until lift off
        borg_note(st, "# Resting for Recall.");
        borg_keypress(st, key(b'R'));
        borg_keypress(st, key(b'5'));
        borg_keypress(st, key(b'0'));
        borg_keypress(st, key(b'0'));
        borg_keypress(st, KC_ENTER);

        // I'm not in a store
        st.borg.in_shop = false;

        return true;
    }

    let recalling = st.borg.goal.recalling;
    let ratio = i32::from(st.traits.game_ratio);
    let depth = st.borg.tr(BI_CDEPTH);
    if crate::track_r::caution_lifecycle_check(
        Lifecycle::RecallTown { recalling, ratio, depth },
        || recalling != 0 && recalling <= ratio * 2 && depth == 0,
    ) && borg_prep_leave_level_spells(st) {
        return true;
    }

    /*** Danger ***/

    // Impending doom
    // Don't take off in the middle of a fight
    // just to restock and it is useless to restock
    // if you have just left town.
    let unique = st.borg.near.unique;
    let town_age = if unique == 0 { borg_timer(st, st.borg.time.town) } else { 0 };
    if crate::track_r::caution_lifecycle_check(Lifecycle::Restock { unique, town_age }, || unique == 0 && town_age > 200)
        && crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH)).is_some()
    {
        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(st, b"# Leaving (restock) ", r);

            // Start leaving
            st.borg.goal.leaving = true;
        }
        // Start fleeing
        let fleeing = st.borg.goal.fleeing;
        let cures = st.borg.tr(BI_ACCW);
        let food = st.borg.tr(BI_FOOD);
        let fuel = st.borg.tr(BI_AFUEL);
        let eligible = !fleeing && cures < 2 && food > 3 && fuel > 2;
        let level_age = if eligible { borg_timer(st, st.borg.time.level) } else { 0 };
        if crate::track_r::caution_lifecycle_check(
            Lifecycle::FleeRestock { fleeing, cures, food, fuel, level_age },
            || eligible && level_age > 400,
        ) {
            // Flee
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(st, b"# Fleeing (restock) ", r);

            // Start fleeing
            st.borg.goal.fleeing = true;
        }
    }
    else {
        let hp = st.borg.tr(BI_CURHP);
        if crate::track_r::caution_lifecycle_check(
            Lifecycle::ExcessDanger { danger: pos_danger, hp }, || pos_danger > hp * 2,
        ) {
            let fleeing = st.borg.goal.fleeing;
            let unique = st.borg.near.unique;
            let level = st.borg.tr(BI_CLEVEL);
            let vault = st.borg.status.vault;
            let depth = st.borg.tr(BI_CDEPTH);
            let ready = st.borg.ready_morgoth;
            let vanilla = cfg!(feature = "vanilla-angband");
            if crate::track_r::caution_lifecycle_check(
                Lifecycle::FleeDanger { fleeing, unique, level, vault, depth, ready, vanilla },
                || {
                    let ready_allowed = if vanilla { ready == 1 } else { ready != 1 };
                    !fleeing && unique == 0 && level < 50 && !vault && depth < 100 && ready_allowed
                },
            ) {
                borg_note(st, "# Fleeing (excessive danger)");
                st.borg.goal.fleeing = true;
                crate::track_r::observe(Effect::CautionLifecycle { action: "flee_danger" });
            }
        } else {
            let depth = st.borg.tr(BI_CDEPTH);
            let level = st.borg.tr(BI_CLEVEL);
            if crate::track_r::caution_lifecycle_check(
                Lifecycle::TownDanger { depth, danger: pos_danger, hp, level },
                || depth == 0 && pos_danger > hp && level < 50,
            ) {
                start_goal(st, CautionGoal::Leaving, "# Leaving (potential danger)");
            }
        }
    }

    /*** Stairs ***/

    let avoidance = i32::from(st.borg.avoidance);
    let leaving = st.borg.goal.leaving;
    let fleeing = st.borg.goal.fleeing;
    let scary = st.borg.mon.scary;
    let novice = !leaving && !fleeing && !scary && pos_danger <= avoidance
        && st.borg.tr(BI_CLEVEL) < 5;
    if check_travel(
        Travel::StairPlan { leaving, fleeing, scary, danger: pos_danger, avoidance, novice, on_up: on_upstair },
        || leaving || fleeing || scary || ((pos_danger > avoidance || (novice && pos_danger > avoidance / 2)) && on_upstair),
    ) {
        choose_stairs(st, pos_danger);
    }

    let allowed = st.borg.stair_less;
    let forced_down = allowed && engine::player_opt(OPT_birth_force_descend);
    if check_travel(Travel::Ascend { allowed, forced_down }, || allowed && !forced_down) {
        let here = u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_LESS;
        if check_travel(Travel::Stair { here, tracked: on_upstair }, || here || on_upstair) {
            borg_note(st, "# Leaving via up stairs.");
            borg_keypress(st, key(b'<'));
            return true;
        }
    }

    let allowed = st.borg.stair_more;
    let recalling = st.borg.goal.recalling;
    if check_travel(Travel::Descend { allowed, recalling }, || allowed && recalling == 0) {
        let here = u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_MORE;
        if check_travel(Travel::Stair { here, tracked: on_dnstair }, || here || on_dnstair) {
            if borg_prep_leave_level_spells(st) {
                return true;
            }
            borg_keypress(st, key(b'>'));
            return true;
        }
    }

    /*** Deal with critical situations ***/

    if st.borg.tr(BI_LIGHT) == 0 {
        match borg_maintain_light(st) {
            BorgNeed::MetNeed => return true,
            BorgNeed::UnmetNeed => {
                let depth = st.borg.tr(BI_CDEPTH);
                if check_travel(Travel::Dungeon(depth), || depth != 0) {
                    start_goal(st, CautionGoal::Leaving, "# Leaving (need fuel)");
                }
            }
            _ => {}
        }
    }

    if st.borg.tr(BI_ISWEAK) != 0 {
        use FoodMethod::*;
        let native = || FoodOrder([Eat, RemoveHunger, HerbalCuring, ManaPotion, ManaActivation]);
        if crate::track_r::caution_food_order(native).0.into_iter().any(|method| match method {
            Eat => borg_eat_food_any(st),
            RemoveHunger => borg_spell(st, REMOVE_HUNGER),
            HerbalCuring => borg_spell(st, HERBAL_CURING),
            ManaPotion => borg_quaff_potion(st, st.item_val.sv_potion_restore_mana),
            ManaActivation => borg_activate_item(st, st.act.restore_mana),
        }) {
            return true;
        }
        let depth = st.borg.tr(BI_CDEPTH);
        if check_travel(Travel::Dungeon(depth), || depth != 0) {
            start_goal(st, CautionGoal::Leaving, "# Leaving (need food)");
            start_goal(st, CautionGoal::Fleeing, "# Fleeing (need food)");
        }
    }

    let nearby = st.borg.near.breeder;
    let level = if nearby { st.borg.tr(BI_CLEVEL) } else { 0 };
    if check_travel(Travel::Breeders { nearby, level }, || nearby && level < 15) {
        start_goal(st, CautionGoal::Fleeing, "# Fleeing (breeder level)");
    }

    /*** Flee on foot ***/

    let stairs = st.stairs.less.num != 0 || st.stairs.more.num != 0;
    let fleeing = st.borg.goal.fleeing;
    let scary = st.borg.mon.scary;
    let avoidance = i32::from(st.borg.avoidance);
    let level = if stairs && !fleeing && !scary && pos_danger > avoidance {
        st.borg.tr(BI_CLEVEL)
    } else {
        0
    };
    if check_travel(
        Travel::Desperate { stairs, fleeing, scary, danger: pos_danger, avoidance, level },
        || stairs && (fleeing || scary || (pos_danger > avoidance && level < 35)),
    ) && desperate_for_stairs(st, pos_danger)
    {
        return true;
    }

    let avoidance = i32::from(st.borg.avoidance);
    let danger_test = check_travel(
        Travel::Danger { retreat: true, danger: pos_danger, avoidance },
        || pos_danger > avoidance / 3,
    );
    if may_move_away(st, danger_test, nasty, borg_surround, pos_danger, true)
        && retreat(st, pos_danger, borg_surround)
    {
        return true;
    }

    /*** Escape if possible ***/

    // Attempt to escape via spells
    if borg_escape(st, pos_danger) {
        // increment the escapes this level counter
        st.borg.escapes = st.borg.escapes.wrapping_add(1);

        // Clear any Flow queues
        st.borg.goal.type_0 = 0;

        // Success
        return true;
    }

    /*** Back away ***/
    // Do not back up if
    // 1) we are nasty (poisoned, blind, confused etc
    // 2) we are boosting our avoidance because we are stuck
    // 3) we are in a sweet Morgoth position (sea of runes)
    // 4) the monster causing concern is asleep
    // 5) we are not in a vault
    // 6) loads of HP
    let avoidance = i32::from(st.borg.avoidance);
    let danger_test = check_travel(
        Travel::Danger { retreat: false, danger: pos_danger, avoidance },
        || pos_danger > avoidance * 4 / 10,
    );
    if may_move_away(st, danger_test, nasty, borg_surround, pos_danger, false)
        && back_away(st, pos_danger, borg_surround)
    {
        return true;
    }

    /*** Cures ***/

    if st.borg.tr(BI_ISCONFUSED) != 0 {
        let missing_hp = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
        if (check_late_caution(Late::Confusion { missing_hp }, || missing_hp >= 300)
            && try_late_cures(st, CureSituation::SevereConfusion))
            || try_late_cures(st, CureSituation::Confusion)
        {
            borg_note(st, "# Healing.  Confusion.");
            return true;
        }
    }

    let afraid = st.borg.tr(BI_ISAFRAID) != 0;
    let cursed = afraid && st.borg.tr(BI_CRSFEAR) != 0;
    if check_late_caution(Late::Fear { afraid, cursed }, || afraid && !cursed) {
        let draw = late_caution_draw(LateRoll::Fear);
        let unarmed_warrior = draw >= 70
            && st.borg.tr(BI_CLASS) == CLASS_WARRIOR
            && st.borg.tr(BI_AMISSILES) <= 0;
        if check_late_caution(Late::FearRoll { draw, unarmed_warrior }, || draw < 70 || unarmed_warrior)
            && try_late_cures(st, CureSituation::Fear)
        {
            return true;
        }
    }

    let hp = st.borg.tr(BI_CURHP);
    let max_hp = st.borg.tr(BI_MAXHP);
    let level = st.borg.tr(BI_CLEVEL);
    let cures = st.borg.tr(BI_ACCW);
    let heals = st.borg.tr(BI_AHEAL);
    let depth = st.borg.tr(BI_CDEPTH);
    let native = || (hp < max_hp / 3 || (hp < max_hp / 2 && hp < level * 3))
        && cures < 3
        && heals < 1
        && depth != 0;
    if check_late_caution(Late::LowHp { hp, max_hp, level, cures, heals, depth }, native)
        && late_caution_flee_roll(LateRoll::LowHp)
    {
        start_goal(st, CautionGoal::Leaving, "# Leaving (low hit-points)");
        start_goal(st, CautionGoal::Fleeing, "# Fleeing (low hit-points)");
    }

    let hurt = st.borg.tr(BI_ISCUT) != 0 || st.borg.tr(BI_ISPOISONED) != 0;
    if check_late_caution(
        Late::Bleeding { hurt, hp, max_hp, depth },
        || hurt && hp < max_hp / 2 && depth != 0,
    ) && late_caution_flee_roll(LateRoll::Bleeding)
    {
        start_goal(st, CautionGoal::Leaving, "# Leaving (bleeding/poison)");
        start_goal(st, CautionGoal::Fleeing, "# Fleeing (bleeding/poison)");
    }

    // Reserve healing comes after ordinary healing, retreat and escape.
    let escapes = st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE);
    let reserve = st.borg.tr(BI_AEZHEAL);
    let unique = st.borg.near.unique != 0;
    let danger = pos_danger;
    let native = || hp < max_hp / 10
        || (danger > hp && escapes <= 2 && hp < max_hp / 4)
        || (reserve > 5 && hp < max_hp / 4)
        || (max_hp - hp >= 600 && unique && depth >= 85);
    if check_late_caution(Late::Reserve { hp, max_hp, danger, escapes, reserve, unique, depth }, native)
        && try_late_cures(st, CureSituation::Reserve)
    {
        borg_note(st, "# Using reserve EZ_Heal.");
        return true;
    }

    let fleeing = st.borg.goal.fleeing;
    let to_town = st.borg.goal.fleeing_to_town;
    if check_late_caution(
        Late::FleeRecall { fleeing, to_town, depth },
        || fleeing && !to_town && depth >= 1,
    ) && borg_recall(st)
    {
        borg_note(st, "# Fleeing the level (recall)");
        return true;
    }

    let recalling = st.borg.goal.recalling != 0;
    let avoidance = i32::from(st.borg.avoidance);
    if check_late_caution(
        Late::RecallDanger { recalling, danger, avoidance },
        || recalling && danger > avoidance * 2,
    ) && buy_time_for_recall(st)
    {
        return true;
    }

    let hp = st.borg.tr(BI_CURHP);
    let level = st.borg.tr(BI_CLEVEL);
    let max_mana = st.borg.tr(BI_MAXSP);
    if check_late_caution(
        Late::LastResort { danger, hp, level, max_mana },
        || danger > hp * 4 && level < 20 && max_mana == 0,
    ) && try_late_cures(st, CureSituation::Unknown)
    {
        return true;
    }

    // Nothing
    false
}

fn late_caution_draw(kind: LateRoll) -> i32 {
    let draw = engine::randint0(100);
    crate::track_r::observe(Effect::LateCautionRoll { kind, draw });
    draw
}

fn late_caution_flee_roll(kind: LateRoll) -> bool {
    let draw = late_caution_draw(kind);
    check_late_caution(Late::FleeRoll { draw }, || draw < 25)
}

fn try_late_cures(st: &mut BorgState, situation: CureSituation) -> bool {
    use LateCure::*;

    let native = || -> &'static [LateCure] {
        match situation {
            CureSituation::SevereConfusion => &[Healing, StarHealing, Life],
            CureSituation::Confusion => &[Mushroom, Serious, Critical, Healing, CureConfusion, HealingStaff],
            CureSituation::Fear => &[
                Mushroom, Boldness, HeroismPotion, BerserkPotion, BerserkSpell, HeroismSpell,
                CureParanoia, Hero, Shero, CureMind, RageBlessResist, RemoveFearPoison, HolyWord,
            ],
            CureSituation::Reserve => &[StarHealing, Healing, Life],
            CureSituation::Unknown => &[UseUnknown, ReadUnknown, QuaffUnknown, EatUnknown],
        }
    };
    crate::track_r::late_cure_order(situation, native)
        .iter()
        .any(|method| match method {
            Healing => borg_quaff_potion(st, st.item_val.sv_potion_healing),
            StarHealing => borg_quaff_potion(st, st.item_val.sv_potion_star_healing),
            Life => borg_quaff_potion(st, st.item_val.sv_potion_life),
            Mushroom => borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind),
            Serious => borg_quaff_potion(st, st.item_val.sv_potion_cure_serious),
            Critical => borg_quaff_crit(st, false),
            CureConfusion => borg_activate_item(st, st.act.cure_confusion),
            HealingStaff => borg_use_staff_fail(st, st.item_val.sv_staff_healing),
            Boldness => borg_quaff_potion(st, st.item_val.sv_potion_boldness),
            HeroismPotion => borg_quaff_potion(st, st.item_val.sv_potion_heroism),
            BerserkPotion => borg_quaff_potion(st, st.item_val.sv_potion_berserk),
            BerserkSpell => borg_spell_fail(st, BERSERK_STRENGTH, 25),
            HeroismSpell => borg_spell_fail(st, HEROISM, 25),
            CureParanoia => borg_activate_item(st, st.act.cure_paranoia),
            Hero => borg_activate_item(st, st.act.hero),
            Shero => borg_activate_item(st, st.act.shero),
            CureMind => borg_activate_item(st, st.act.cure_mind),
            RageBlessResist => borg_activate_item(st, st.act.rage_bless_resist),
            RemoveFearPoison => borg_activate_item(st, st.act.rem_fear_pois),
            HolyWord => borg_spell_fail(st, HOLY_WORD, 25),
            UseUnknown => borg_use_unknown(st),
            ReadUnknown => borg_read_unknown(st),
            QuaffUnknown => borg_quaff_unknown(st),
            EatUnknown => borg_eat_unknown(st),
        })
}

/// `borg_note(format("<prefix>%s", reason))` for a `borg_restock()` reason.
/// A NULL reason prints as empty in Angband's `format()` (it cannot be NULL
/// here: the caller has just seen a non-NULL one for the same depth).
fn note_with_reason(st: &mut BorgState, prefix: &[u8], reason: Option<Vec<u8>>) {
    let mut note = prefix.to_vec();
    note.extend_from_slice(reason.as_deref().unwrap_or(b""));
    borg_note_bytes(st, &note);
}

/// Decide which stairs to take when leaving or fleeing (the body of the
/// "Leaving or Fleeing, take stairs" test of `borg_caution`): sets
/// `borg.stair_less` / `borg.stair_more`.
fn choose_stairs(st: &mut BorgState, pos_danger: i32) {
    let force_descend = engine::player_opt(OPT_birth_force_descend);
    let ready_morgoth = i32::from(st.borg.ready_morgoth);
    let king = ready_morgoth == 0 && st.borg.tr(BI_KING) != 0;
    if apply_stair_rule(st, StairRule::Readiness { ready_morgoth, king, force_descend }) {
        if st.borg.mon.scary {
            borg_note(st, "# Fleeing and leaving the level. (scaryguy)");
        }
        if pos_danger > i32::from(st.borg.avoidance)
            && st.borg.tr(BI_CLEVEL) <= 49
            && u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_LESS
        {
            borg_note(st, "# Leaving level,  Some danger but I'm on a stair.");
        }
    }

    let scary_ascent = st.borg.mon.scary.then(|| engine::player_opt(OPT_birth_force_descend));
    apply_stair_rule(st, StairRule::ScaryAscent { force_descend: scary_ascent });

    let fleeing = st.borg.goal.fleeing;
    apply_stair_rule(st, StairRule::Fleeing(fleeing));
    let prepared = crate::borg_prepared::borg_prepared_c(st, st.borg.tr(BI_CDEPTH) + 1).is_none();
    apply_stair_rule(st, StairRule::Prepared(prepared));

    let short = (st.stairs.less.num != 0).then(|| {
        st.borg.tr(BI_LIGHT) == 0
            || st.borg.tr(BI_ISHUNGRY) != 0
            || st.borg.tr(BI_ISWEAK) != 0
            || st.borg.tr(BI_FOOD) < 2
    });
    apply_stair_rule(st, StairRule::Supplies { short });

    let count = (st.stairs.less.num != 0
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < 25
        && st.borg.tr(BI_GOLD) < 25000)
        .then(|| i32::from(borg_count_sell(st)));
    apply_stair_rule(st, StairRule::Selling { count });

    let scary = st.borg.mon.scary;
    apply_stair_rule(st, StairRule::ScaryDescent(scary));
    let depth = st.borg.tr(BI_CDEPTH);
    apply_stair_rule(st, StairRule::Town { depth });
}

fn native_stair_rule(rule: StairRule) -> StairChange {
    let (active, change) = match rule {
        StairRule::Readiness { ready_morgoth, king, force_descend } => {
            (ready_morgoth == 0 && !king && !force_descend, StairChange::AllowUp)
        }
        StairRule::ScaryAscent { force_descend } => {
            (force_descend.is_some_and(|force| !force), StairChange::AllowUp)
        }
        StairRule::Fleeing(fleeing) => (fleeing, StairChange::AllowDown),
        StairRule::Prepared(prepared) => (prepared, StairChange::AllowDown),
        StairRule::Supplies { short } => (short.unwrap_or(false), StairChange::BlockDown),
        StairRule::Selling { count } => (count.is_some_and(|count| count >= 13), StairChange::BlockDown),
        StairRule::ScaryDescent(scary) => (scary, StairChange::AllowDown),
        StairRule::Town { depth } => (depth == 0, StairChange::AllowDown),
    };
    if active { change } else { StairChange::Keep }
}

fn apply_stair_rule(st: &mut BorgState, rule: StairRule) -> bool {
    let change = crate::track_r::stair_rule(rule, native_stair_rule);
    match change {
        StairChange::Keep => return false,
        StairChange::AllowUp => st.borg.stair_less = true,
        StairChange::AllowDown => st.borg.stair_more = true,
        StairChange::BlockDown => st.borg.stair_more = false,
    }
    crate::track_r::observe(Effect::StairChoice { rule, change });
    true
}

/// Buy time while waiting for recall in danger: mana, phase door, cure
/// potions (the last block but one of `borg_caution`).
fn buy_time_for_recall(st: &mut BorgState) -> bool {
    let confused = st.borg.tr(BI_ISCONFUSED) != 0;
    let blind = !confused && st.borg.tr(BI_ISBLIND) != 0;
    let maximum = if !confused && !blind { st.borg.tr(BI_MAXSP) } else { 0 };
    let current = if maximum > 60 { st.borg.tr(BI_CURSP) } else { 0 };
    if recall_check(
        RecallCheck::RestoreMana { confused, blind, maximum, current },
        || !confused && !blind && maximum > 60 && current < maximum / 4,
    ) && try_recall_delay(st, RecallStage::Mana)
    {
        borg_note(st, "# Buying time waiting for Recall.(1)");
        return true;
    }

    if borg_safe_to_phase(st, 50, 1) && try_recall_delay(st, RecallStage::Phase) {
        borg_note(st, "# Buying time waiting for Recall.(2)");
        return true;
    }

    let missing = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    if recall_check(RecallCheck::SmallWound(missing), || missing < 100)
        && try_recall_delay(st, RecallStage::MinorWound)
    {
        borg_note(st, "# Buying time waiting for Recall.(3)");
        return true;
    }

    let missing = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    if recall_check(RecallCheck::LargeWound(missing), || missing > 150)
        && try_recall_delay(st, RecallStage::MajorWound)
    {
        borg_note(st, "# Buying time waiting for Recall.(4)");
        return true;
    }
    false
}

fn try_recall_delay(st: &mut BorgState, stage: RecallStage) -> bool {
    use RecallMethod::*;

    let native = || -> &'static [RecallMethod] {
        match stage {
            RecallStage::Mana => &[ManaPotion, ManaActivation],
            RecallStage::Phase => &[PhaseScroll, PhaseSpell, Portal, PhaseActivation],
            RecallStage::MinorWound => &[Critical, Serious, Light],
            RecallStage::MajorWound => &[HealingRod, Healing, StarHealing, Life, Critical, Serious, Light],
            RecallStage::Initiate => unreachable!("Recall delay stage"),
        }
    };
    crate::track_r::recall_order(stage, native).iter().any(|method| match method {
        ManaPotion => borg_quaff_potion(st, st.item_val.sv_potion_restore_mana),
        ManaActivation => borg_activate_item(st, st.act.restore_mana),
        PhaseScroll => borg_read_scroll(st, st.item_val.sv_scroll_phase_door),
        PhaseSpell => borg_spell_fail(st, PHASE_DOOR, 30),
        Portal => borg_spell_fail(st, PORTAL, 30),
        PhaseActivation => borg_activate_item(st, st.act.tele_phase),
        Critical => borg_quaff_crit(st, true),
        Serious => borg_quaff_potion(st, st.item_val.sv_potion_cure_serious),
        Light => borg_quaff_potion(st, st.item_val.sv_potion_cure_light),
        HealingRod => borg_zap_rod(st, st.item_val.sv_rod_healing),
        Healing => borg_quaff_potion(st, st.item_val.sv_potion_healing),
        StarHealing => borg_quaff_potion(st, st.item_val.sv_potion_star_healing),
        Life => borg_quaff_potion(st, st.item_val.sv_potion_life),
        _ => unreachable!("Recall delay method"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_r_caution_moves_keep_target_note_key_and_flow_order() {
        for step in [CautionStep::Direction(6), CautionStep::Neighbor(0)] {
            let expected = MovePlan([
                MoveEffect::SetGoal(step),
                MoveEffect::Note,
                MoveEffect::QueueStep(step),
                MoveEffect::ClearFlow,
            ]);
            assert_eq!(native_caution_move(step), expected);
            assert_eq!(step.plan(), expected);
        }
    }

    #[test]
    fn track_r_caution_response_orders_defence_and_healing() {
        use CautionAction::*;
        for (response, expected) in [
            (CautionResponse::DefendFirst, ResponsePlan(&[Defend, Heal])),
            (CautionResponse::HealFirst, ResponsePlan(&[Heal, Defend])),
            (CautionResponse::HealWhileFleeing, ResponsePlan(&[Heal])),
            (CautionResponse::KeepFleeing, ResponsePlan(&[])),
        ] {
            assert_eq!(native_caution_response(response), expected);
            assert_eq!(response.plan(), expected);
        }
    }

    #[test]
    fn track_r_caution_goal_notes_before_setting_the_flag_once() {
        assert_eq!(native_start_goal(false), GoalPlan(&[GoalEffect::Note, GoalEffect::Set]));
        assert_eq!(GoalPlan::start(false), native_start_goal(false));
        assert_eq!(native_start_goal(true), GoalPlan(&[]));
        assert_eq!(GoalPlan::start(true), native_start_goal(true));
    }

    #[test]
    fn track_r_combat_cures_keep_staff_and_potion_order() {
        for cure in [
            CombatCure::SevereConfusion, CombatCure::ManageableConfusion, CombatCure::ConfusionWithStaff,
            CombatCure::ConfusionWithoutStaff, CombatCure::Blindness,
        ] {
            assert_eq!(native_combat_cure(cure), cure.plan());
        }
        assert_eq!(CombatCure::ConfusionWithStaff.plan().0[0], Treatment::CureCritical { force: true });
        assert_eq!(CombatCure::ManageableConfusion.plan().0[2], Treatment::CureCritical { force: false });
        assert_eq!(CombatCure::Blindness.plan().0[4], Treatment::StaffHealing);
    }

    #[test]
    fn track_r_combat_healing_keeps_amounts_and_roll_cutoffs() {
        for (missing_hp, vanilla, expected) in [
            (99, true, HealingAmounts { light: 15, serious: 25, critical: 30, major: 300 }),
            (999, true, HealingAmounts { light: 149, serious: 199, critical: 249, major: 349 }),
            (999, false, HealingAmounts { light: 20, serious: 40, critical: 60, major: 349 }),
        ] {
            let input = CombatHealing { missing_hp, vanilla };
            assert_eq!(native_combat_healing(input), expected);
            assert_eq!(input.amounts(), expected);
        }
        for (percent_missing, threshold) in [(15, 98), (16, 95), (26, 80), (51, 50), (66, 25), (75, 1)] {
            let mut input = CombatHealingRoll {
                draw: threshold, near_unique: false, urgency: HealingUrgency::PriestOrPaladin,
                risky: false, percent_missing,
            };
            assert!(!native_combat_healing_roll(input));
            assert!(!input.defer());
            input.draw -= 1;
            assert!(native_combat_healing_roll(input));
            assert!(input.defer());
        }
        let mut input = CombatHealingRoll {
            draw: 42, near_unique: true, urgency: HealingUrgency::LethalBeforeHealing,
            risky: true, percent_missing: 51,
        };
        assert!(!native_combat_healing_roll(input));
        assert!(!input.defer());
        input.urgency = HealingUrgency::OtherClass;
        assert!(native_combat_healing_roll(input));
        assert!(input.defer());
    }

    #[test]
    fn track_r_retreat_route_keeps_bounds_steps_and_danger_cutoffs() {
        for (rule, expected) in [
            (RetreatRouteRule::Bounds { x_distance: 3, y_distance: 4, best_distance: 4 }, true),
            (RetreatRouteRule::Bounds { x_distance: 5, y_distance: 4, best_distance: 4 }, false),
            (RetreatRouteRule::StepLimit(9), true),
            (RetreatRouteRule::StepLimit(10), false),
            (RetreatRouteRule::Safer { next: 19, current: 20 }, true),
            (RetreatRouteRule::Safer { next: 20, current: 20 }, false),
        ] {
            assert_eq!(native_retreat_route(rule), expected);
            assert_eq!(rule.allowed(), expected);
        }
    }

    #[test]
    fn track_r_retreat_first_step_keeps_strict_hp_and_inclusive_danger_cutoffs() {
        for (position, hit_points, danger, allowed) in [
            (RetreatPosition::Open { current_danger: 11 }, 17, 5, true),
            (RetreatPosition::Open { current_danger: 11 }, 17, 6, false),
            (RetreatPosition::Open { current_danger: 10 }, 50, 6, false),
            (RetreatPosition::SurroundedNearby, 17, 24, true),
            (RetreatPosition::SurroundedNearby, 17, 25, false),
            (RetreatPosition::SurroundedFar, 17, 16, true),
            (RetreatPosition::SurroundedFar, 17, 17, false),
            (RetreatPosition::SurroundedBelowLevelTwenty, 17, 67, true),
            (RetreatPosition::SurroundedBelowLevelTwenty, 17, 68, false),
        ] {
            let step = RetreatStep { position, hit_points, danger };
            assert_eq!(step.allowed(), allowed);
            assert_eq!(!native_retreat_step_is_dangerous(step), allowed);
        }
    }

    #[test]
    fn track_r_desperate_stairs_preserve_distance_direction_and_note() {
        for (approach, limit, up, note) in [
            (StairApproach::SurvivableAscent, 2, true, "# Desperate for Stairs (one)"),
            (StairApproach::CloseAscent, 2, true, "# Desperate for Stairs (two)"),
            (StairApproach::ScaryAscent, 19, true, "# Desperate for Stairs (three)"),
            (StairApproach::CloseDescent, 2, false, "# Desperate for Stairs (four)"),
        ] {
            for (distance, expected) in [
                (-1, StairPlan::OutOfReach),
                (0, StairPlan::Attempt { up, note }),
                (limit, StairPlan::Attempt { up, note }),
                (limit + 1, StairPlan::OutOfReach),
            ] {
                assert_eq!(native_stair_plan(approach, distance), expected);
                assert_eq!(approach.plan(distance), expected);
            }
        }
    }

    #[test]
    fn track_r_stair_rules_keep_forced_descent_and_selling_cutoffs() {
        for (rule, expected) in [
            (StairRule::Readiness { ready_morgoth: 0, king: false, force_descend: false }, StairChange::AllowUp),
            (StairRule::Readiness { ready_morgoth: 0, king: false, force_descend: true }, StairChange::Keep),
            (StairRule::Readiness { ready_morgoth: 1, king: false, force_descend: false }, StairChange::Keep),
            (StairRule::ScaryAscent { force_descend: None }, StairChange::Keep),
            (StairRule::ScaryAscent { force_descend: Some(false) }, StairChange::AllowUp),
            (StairRule::Fleeing(true), StairChange::AllowDown),
            (StairRule::Prepared(false), StairChange::Keep),
            (StairRule::Supplies { short: Some(true) }, StairChange::BlockDown),
            (StairRule::Selling { count: Some(12) }, StairChange::Keep),
            (StairRule::Selling { count: Some(13) }, StairChange::BlockDown),
            (StairRule::ScaryDescent(true), StairChange::AllowDown),
            (StairRule::Town { depth: 0 }, StairChange::AllowDown),
        ] {
            assert_eq!(native_stair_rule(rule), expected);
            assert_eq!(rule.change(), expected);
        }
    }

    #[test]
    fn track_r_back_away_keeps_danger_and_freedom_tie_cutoffs() {
        for (danger, avoidance, best_danger, max_level, expected) in [
            (8, 7, 10, None, false),
            (8, 8, 10, Some(34), true),
            (8, 8, 10, Some(35), false),
            (6, 8, 10, Some(35), true),
            (-7, 8, -8, Some(35), false),
        ] {
            let input = BackAwayDanger { danger, avoidance, best_danger, max_level };
            assert_eq!(native_back_away_danger(input), expected);
            assert_eq!(input.accept(), expected);
        }
        for (recovering, best_freedom, freedom, depth, expected) in [
            (true, 10, 4, None, true),
            (false, 10, 4, None, false),
            (false, 10, 10, Some(84), true),
            (false, 10, 10, Some(85), false),
        ] {
            let input = BackAwayTie { recovering, best_freedom, freedom, depth };
            assert_eq!(native_back_away_tie(input), expected);
            assert_eq!(input.accept(), expected);
        }
    }
}
