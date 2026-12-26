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

use crate::headers::z_type_h::loc;
use crate::borg_types::Dir;
use crate::borg::BorgTime;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid};
use crate::borg_danger::borg_danger;
use crate::borg_fight_defend::borg_defend;
use crate::borg_escape::{
    borg_safe_to_phase, borg_escape, borg_freedom, borg_recall, borg_surrounded,
};
use crate::borg_flow_stairs::{
    borg_dive_blocked_by_food, borg_flow_stair_less, borg_flow_stair_more, borg_prep_leave_level_spells, StairFlowCommit,
};
use crate::borg_inventory::borg_slot;
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_io::{borg_note, borg_note_bytes};
use crate::borg_item_use::{
    borg_activate_failure, borg_activate_item, borg_eat, borg_eat_food_any, borg_eat_unknown,
    borg_equips_staff_fail, borg_quaff_crit, borg_quaff_potion, borg_quaff_unknown,
    borg_read_scroll, borg_read_unknown, borg_use_staff, borg_use_staff_fail, borg_use_unknown,
    borg_zap_rod,
};
use crate::borg_item_val::borg_lookup_kind;
use crate::borg_item_wear::borg_backup_swap;
use crate::borg_light::{borg_maintain_light, BorgNeed};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_legal};
use crate::borg_store_sell::borg_count_sell;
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
use crate::state::BorgState;

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;

/// `GOAL_FLEE` (borg-flow.h): flee the level.
const GOAL_FLEE: i32 = 7;

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`, the light slot of `borg_items`).
fn inven_light() -> usize {
    usize::from(crate::knowledge::z_info().pack_size) + 5
}

/// `borg.trait[BI_CURSP] = v` (the "pretend to have full mana" hacks).
fn set_cursp(st: &mut BorgState, v: i32) {
    st.borg.trait_[BI_CURSP as usize] = v;
}

/// The "am I bouncing between two grids" test of the retreat and back-away
/// scans: healthy, and (x, y) is where the Borg was two steps ago while it
/// was here three steps ago; or the anti-bounce counter is high.
fn bouncing(borg: &crate::borg::Borg, flow: &crate::borg_flow::FlowState, at: loc) -> bool {
    let (y, x) = (at.y, at.x);
    let ts = &flow.track_step;
    (borg.tr(BI_CURHP) >= borg.tr(BI_MAXHP) * 7 / 10
        && (ts.num > 2 && {
            let n2 = (ts.num - 2) as usize;
            let n3 = (ts.num - 3) as usize;
            ts.y[n2] == y && ts.x[n2] == x && ts.y[n3] == borg.c.y && ts.x[n3] == borg.c.x
        }))
        || borg.antibounce_count >= 300
}

/// A lone adjacent known monster that one blow would kill does not justify
/// retreat: swinging removes the threat outright, while retreating hands the
/// initiative back and lets a flee route walk straight back into reach.
/// Requires exactly one adjacent known kill, so a killable monster never
/// masks a dangerous one.
///
/// (Consumer improvement unit I-001, better-borg-c `4.2.6-impact-v10`.)
fn borg_adjacent_kill_in_one_blow(borg: &crate::borg::Borg, items: &crate::borg_item::ItemState, kills: &crate::borg_flow_kill::KillState) -> bool {
    if borg.tr(BI_ISAFRAID) != 0 {
        return false;
    }

    let mut adjacent = 0;
    let mut killable = 0;

    for i in 1..kills.nxt {
        let i = i32::from(i);
        let kill = &kills.kills[i as usize];

        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }
        // C: `kill->r_idx >= z_info->r_max - 1`. `r_max` is a `uint16_t`
        // promoted to `int`, so the comparison is signed; with an empty
        // race table `r_max - 1` is -1 and every kill is skipped.
        if crate::knowledge::r_max() == 0 || i32::from(kill.r_idx.0) >= crate::knowledge::r_max() as i32 - 1 {
            continue;
        }
        if borg_timer(&borg, kill.when) > 2 {
            continue;
        }
        if crate::knowledge::distance(borg.c, kill.pos) != 1 {
            continue;
        }

        adjacent += 1;
        if crate::borg_fight_attack::borg_thrust_damage_one(&borg, &items, &kills, i) >= kill.power as i32 {
            killable += 1;
        }
    }

    adjacent == 1 && killable == 1
}

fn just_fled(now: crate::borg::BorgTime, when: crate::borg::BorgTime) -> bool {
    !cfg!(feature = "vanilla-angband") && when != 0 && now >= when && now.saturating_sub(when) < 5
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
pub fn borg_caution(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut nasty = false;

    /*** Notice "nasty" situations ***/

    // About to run out of light is extremely nasty
    if st.borg.tr(BI_LIGHT) == 0 && st.items.items[inven_light()].timeout < 250 {
        nasty = true;
    }

    // Starvation, blindness, confusion, hallucination are nasty
    for f in [BI_ISWEAK, BI_ISBLIND, BI_ISCONFUSED, BI_ISIMAGE] {
        if st.borg.tr(f) != 0 {
            nasty = true;
        }
    }

    // if on level 100 and not ready for Morgoth, run
    if st.borg.tr(BI_CDEPTH) == 100
        && borg_timer(&st.borg, st.borg.time.level) < 10
        && !st.borg.morgoth_position
        && st.borg.ready_morgoth <= 0
        && st.borg.tr(BI_KING) == 0
    {
        // teleport level up to 99 to finish uniques
        if borg_spell(st, TELEPORT_LEVEL)
            || borg_read_scroll(st, st.item_val.sv_scroll_teleport_level)
            || borg_activate_item(st, st.act.tele_level)
        {
            borg_note(&st.log, "# Rising one dlevel (Not ready for Morgoth)");
            return true;
        }

        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            borg_note(&st.log, "# Leaving (Not ready for Morgoth now)");

            // Start leaving
            st.borg.goal.set_leaving(true);
            if borg_flow_stair_less(st, GOAL_FLEE, false, StairFlowCommit::Immediate, rng) {
                return true;
            }
        }
    }

    /*** Evaluate local danger ***/

    // Monsters on all sides of me?
    let borg_surround = borg_surrounded(st);

    // Only allow three 'escapes' per level unless heading for morogoth
    // or fighting a unique, then allow 85.
    if ((st.borg.escapes > 3 && st.borg.mon.unique == 0 && st.borg.ready_morgoth == 0)
        || st.borg.escapes > 55)
        // No leaving if going after questors
        && st.borg.tr(BI_CDEPTH) <= 98
    {
        // Start leaving
        st.borg.goal.start_leaving(&st.log, "# Leaving (Too many escapes)");

        // Start fleeing
        if st.borg.escapes > 3 {
            st.borg.goal.start_fleeing(&st.log, "# Fleeing (Too many escapes)");
        }
    }

    // No hanging around if nasty here.
    if st.borg.mon.scary {
        // Note
        borg_note(&st.log, "# Scary guy on level.");

        // Start leaving
        st.borg.goal.start_leaving(&st.log, "# Leaving (Scary guy on level)");

        // Start fleeing
        st.borg.goal.start_fleeing(&st.log, "# Fleeing (Scary guy on level)");

        // Return to town quickly after leaving town
        if st.borg.tr(BI_CDEPTH) == 0 {
            st.borg.goal.set_fleeing_to_town(true);
        }
    }

    // Make a note if Ignoring monsters (no fighting)
    if st.borg.goal.ignoring {
        borg_note(&st.log, "# Ignoring combat with monsters.");
    }

    // Note if ignorig messages
    if st.borg.dont_react {
        borg_note(&st.log, "# Borg ignoring messges.");
    }

    // Look around
    let pos_danger = borg_danger(st, st.borg.c, 1, true, false);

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
        borg_note(&st.log, &note);
        if st.borg.resistance != 0 {
            // Divides by borg_game_ratio like C (0 panics where C traps).
            let ratio = i32::from(st.traits.game_ratio);
            let note = format!(
                "# Protected by Resistance (borg turns:{}; game turns:{})",
                i32::from(st.borg.resistance) / ratio,
                st.game.timed(crate::borg_types::TmdIdx(TMD_OPP_ACID))
            );
            borg_note(&st.log, &note);
        }
        if st.borg.temp.shield {
            borg_note(&st.log, "# Protected by Mystic Shield");
        }
        if st.borg.temp.prot_from_evil {
            borg_note(&st.log, "# Protected by PFE");
        }
        if st.borg.morgoth_position {
            borg_note(&st.log, "# Protected by Sea of Runes.");
        }
        if st.borg.near.unique >= 10 {
            borg_note(&st.log, "# Questor Combat.");
        }
        if st.borg.status.anti_summon {
            borg_note(&st.log, "# Protected by anti-summon corridor.");
        }
    }
    // Comment on glyph and stairs
    let (on_upstair, on_dnstair) = note_standing(st);

    if !st.borg.goal.fleeing {
        // Start being cautious and trying to not die
        if st.borg.tr(BI_CLASS) == CLASS_MAGE
            && !st.borg.morgoth_position
            && !st.borg.status.anti_summon
            && st.borg.tr(BI_ISBLIND) == 0
            && st.borg.tr(BI_ISCUT) == 0
            && st.borg.tr(BI_ISPOISONED) == 0
            && st.borg.tr(BI_ISCONFUSED) == 0
        {
            // do some defense before running away
            if borg_defend(st, pos_danger, rng) {
                return true;
            }

            // try healing before running away
            if borg_heal(st, pos_danger, rng) {
                return true;
            }
        } else {
            // try healing before running away
            if borg_heal(st, pos_danger, rng) {
                return true;
            }

            // do some defense before running away!
            if borg_defend(st, pos_danger, rng) {
                return true;
            }
        }
    } else if !cfg!(feature = "vanilla-angband") && pos_danger < st.borg.tr(BI_CURHP) {
        // Fleeing, but this grid is survivable this round: still tend to
        // wounds, poison and cuts instead of staying untreated for the
        // rest of the level. The flee goal itself is untouched, and
        // borg_heal()'s own danger gates still apply.
        //
        // (Consumer improvement unit I-002, better-borg-c `4.2.6-impact-v10`.)
        if borg_heal(st, pos_danger, rng) {
            return true;
        }
    }

    // do some swapping before running away!
    if crate::borg_trait::borg_uses_swaps(st)
        && pos_danger > i32::from(st.borg.avoidance) / 3
        && borg_backup_swap(st, pos_danger)
    {
        return true;
    }

    // If I am waiting for recall, & safe, and not taking damage, stay put.
    // (Patched carry 0151, official Angband `f514618`: poison and cuts
    // cost hit points every turn, so the stock rest is not taken.)
    let afflicted = !cfg!(feature = "vanilla-angband")
        && (st.borg.tr(BI_ISPOISONED) != 0 || st.borg.tr(BI_ISCUT) != 0);
    if st.borg.goal.recalling != 0
        && crate::borg_flow_misc::borg_check_rest(st, st.borg.c)
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && !afflicted
    {
        // rest here until lift off
        borg_note(&st.log, "# Resting for Recall.");
        borg_execute(&st.cmds, Command::RestTurns(500));

        // I'm not in a store
        st.borg.in_shop = false;

        return true;
    }

    // Waiting for recall but not resting: the heal is skipped when fleeing
    // (0151, official `f514618`)
    if !cfg!(feature = "vanilla-angband")
        && st.borg.goal.fleeing
        && st.borg.goal.recalling != 0
        && borg_heal(st, pos_danger, rng)
    {
        return true;
    }

    // If I am waiting for recall in town
    if st.borg.goal.recalling != 0
        && st.borg.goal.recalling <= i32::from(st.traits.game_ratio) * 2
        && st.borg.tr(BI_CDEPTH) == 0
        && borg_prep_leave_level_spells(st)
    {
        return true;
    }

    /*** Danger ***/

    // Impending doom
    // Don't take off in the middle of a fight
    // just to restock and it is useless to restock
    // if you have just left town.
    if st.borg.near.unique == 0
        && borg_timer(&st.borg, st.borg.time.town) > 200
        && crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH)).is_some()
    {
        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(&st.log, b"# Leaving (restock) ", r);

            // Start leaving
            st.borg.goal.set_leaving(true);
        }
        // Start fleeing
        if !st.borg.goal.fleeing
            && st.borg.tr(BI_ACCW) < 2
            && st.borg.tr(BI_FOOD) > 3
            && st.borg.tr(BI_AFUEL) > 2
            && borg_timer(&st.borg, st.borg.time.level) > 400
        {
            // Flee
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(&st.log, b"# Fleeing (restock) ", r);

            // Start fleeing
            st.borg.goal.set_fleeing(true);
        }
    }
    // Excessive danger
    else if pos_danger > st.borg.tr(BI_CURHP) * 2 {
        // Start fleeing
        // do not flee level if going after Morgoth or fighting a unique
        if !st.borg.goal.fleeing
            && st.borg.near.unique == 0
            && st.borg.tr(BI_CLEVEL) < 50
            && !st.borg.status.vault
            && st.borg.tr(BI_CDEPTH) < 100
            && (if cfg!(feature = "vanilla-angband") {
                st.borg.ready_morgoth == 1
            } else {
                st.borg.ready_morgoth != 1
            })
        {
            // Note
            borg_note(&st.log, "# Fleeing (excessive danger)");

            // Start fleeing
            st.borg.goal.set_fleeing(true);
        }
    }
    // Potential danger (near death) in town
    else if st.borg.tr(BI_CDEPTH) == 0
        && pos_danger > st.borg.tr(BI_CURHP)
        && st.borg.tr(BI_CLEVEL) < 50
    {
        // Flee now
        st.borg.goal.start_leaving(&st.log, "# Leaving (potential danger)");
    }

    /*** Stairs ***/

    let avoidance = i32::from(st.borg.avoidance);
    let (mut stair_less, mut stair_more) = (st.borg.stair_less, st.borg.stair_more);
    // Leaving or Fleeing, take stairs
    if st.borg.goal.leaving
        || st.borg.goal.fleeing
        || st.borg.mon.scary
        || ((pos_danger > avoidance || (st.borg.tr(BI_CLEVEL) < 5 && pos_danger > avoidance / 2))
            && on_upstair)
    // danger and standing on stair
    {
        (stair_less, stair_more) = choose_stairs(st, pos_danger);
        borg_record(&st.cmds, Record::StairLess(stair_less));
        borg_record(&st.cmds, Record::StairMore(stair_more));
    }

    // Take stairs up
    if (stair_less || just_fled(st.borg.time.now, st.borg.time.flee_less)) && !st.game.opt(OPT_birth_force_descend) {
        // Usable stairs
        if u32::from(st.cave.grid(st.borg.c).feat) == FEAT_LESS || on_upstair {
            // Log it
            borg_note(&st.log, "# Leaving via up stairs.");

            // Take the stairs
            borg_execute(&st.cmds, Command::GoUp);

            // Success
            return true;
        }
    }

    if !cfg!(feature = "vanilla-angband") && stair_more && st.borg.tr(BI_CDEPTH) != 0
        && !st.borg.goal.fleeing && !st.borg.mon.scary && pos_danger <= avoidance
    {
        let up = st.stairs.less.num != 0;
        let depth = st.borg.tr(BI_CDEPTH) + 1;
        let blocked = up && (crate::borg_prepared::borg_prepared_c(st, depth).is_some()
            || borg_dive_blocked_by_food(&st.borg)
            || crate::borg_trip::legacy_sale_hold(st)
            || st.borg.tr(BI_LIGHT) == 0);
        if blocked {
            stair_more = false;
            borg_record(&st.cmds, Record::StairMore(false));
        }
    }

    // Take stairs down
    if (stair_more || just_fled(st.borg.time.now, st.borg.time.flee_more)) && st.borg.goal.recalling == 0 {
        // Usable stairs
        if u32::from(st.cave.grid(st.borg.c).feat) == FEAT_MORE || on_dnstair {
            if borg_prep_leave_level_spells(st) {
                return true;
            }

            // Take the stairs
            borg_execute(&st.cmds, Command::GoDown);

            // Success
            return true;
        }
    }

    /*** Deal with critical situations ***/

    // Require light
    if st.borg.tr(BI_LIGHT) == 0 {
        // No Lite, AND Not Glowing
        let need = borg_maintain_light(st);
        if need == BorgNeed::MetNeed {
            return true;
        } else if need == BorgNeed::UnmetNeed && st.borg.tr(BI_CDEPTH) != 0 {
            // Flee for fuel
            st.borg.goal.start_leaving(&st.log, "# Leaving (need fuel)");
        }
    }

    // Prevent starvation
    if st.borg.tr(BI_ISWEAK) != 0 {
        // Attempt to satisfy hunger
        if borg_eat_food_any(st) || borg_spell(st, REMOVE_HUNGER) || borg_spell(st, HERBAL_CURING)
        {
            // Success
            return true;
        }

        // Try to restore mana then cast the spell next round
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Flee for food
        if st.borg.tr(BI_CDEPTH) != 0 {
            st.borg.goal.start_leaving(&st.log, "# Leaving (need food)");
            st.borg.goal.start_fleeing(&st.log, "# Fleeing (need food)");
        }
    }

    // Prevent breeder explosions when low level
    if st.borg.near.breeder && st.borg.tr(BI_CLEVEL) < 15 {
        st.borg.goal.start_fleeing(&st.log, "# Fleeing (breeder level)");
    }

    /*** Flee on foot ***/

    // Desperation Head for stairs
    if (st.stairs.less.num != 0 || st.stairs.more.num != 0)
        && (st.borg.goal.fleeing
            || st.borg.mon.scary
            || (pos_danger > i32::from(st.borg.avoidance) && st.borg.tr(BI_CLEVEL) < 35))
        && desperate_for_stairs(st, pos_danger, rng)
    {
        return true;
    }

    // Strategic retreat
    //
    // Do not retreat if
    // 1) we are icky (poisoned, blind, confused etc
    // 2) we have boosted our avoidance because we are stuck
    // 3) we are in a Sea of Runes
    // 4) we are not in a vault
    let danger_test = pos_danger > i32::from(st.borg.avoidance) / 3;
    if may_move_away(st, danger_test, nasty, borg_surround, pos_danger, true)
        && retreat(st, pos_danger, borg_surround)
    {
        return true;
    }

    /*** Escape if possible ***/

    // Attempt to escape via spells
    if borg_escape(st, pos_danger, rng) {
        // increment the escapes this level counter
        st.borg.escapes = st.borg.escapes.wrapping_add(1);

        // Clear any Flow queues
        st.borg.goal.forget();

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
    let danger_test = pos_danger > i32::from(st.borg.avoidance) * 4 / 10;
    if may_move_away(st, danger_test, nasty, borg_surround, pos_danger, false)
        && back_away(st, pos_danger, borg_surround)
    {
        return true;
    }

    /*** Cures ***/

    // cure confusion, second check, first (slightly different) in
    // borg_heal
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        if st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) >= 300
            && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(&st.log, "# Healing.  Confusion.");
            return true;
        }
        if borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_crit(st, false, rng)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.cure_confusion)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
        {
            borg_note(&st.log, "# Healing.  Confusion.");
            return true;
        }
    }

    // Cure fear when afraid
    if (st.borg.tr(BI_ISAFRAID) != 0 && st.borg.tr(BI_CRSFEAR) == 0)
        && (rng.randint0(100) < 70
            || (st.borg.tr(BI_CLASS) == CLASS_WARRIOR && st.borg.tr(BI_AMISSILES) <= 0))
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_boldness)
            || borg_quaff_potion(st, st.item_val.sv_potion_heroism)
            || borg_quaff_potion(st, st.item_val.sv_potion_berserk)
            || borg_spell_fail(st, BERSERK_STRENGTH, 25) // berserk
            || borg_spell_fail(st, HEROISM, 25) // hero
            || borg_activate_item(st, st.act.cure_paranoia)
            || borg_activate_item(st, st.act.hero)
            || borg_activate_item(st, st.act.shero)
            || borg_activate_item(st, st.act.cure_mind)
            || borg_activate_item(st, st.act.rage_bless_resist)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_spell_fail(st, HOLY_WORD, 25))
    {
        return true;
    }

    /*** Note impending death XXX XXX XXX ***/

    // Flee from low hit-points
    if (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 3
        || (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2
            && st.borg.tr(BI_CURHP) < st.borg.tr(BI_CLEVEL) * 3))
        && st.borg.tr(BI_ACCW) < 3
        && st.borg.tr(BI_AHEAL) < 1
        // Flee from low hit-points
        && st.borg.tr(BI_CDEPTH) != 0
        && rng.randint0(100) < 25
    {
        st.borg.goal.start_leaving(&st.log, "# Leaving (low hit-points)");
        st.borg.goal.start_fleeing(&st.log, "# Fleeing (low hit-points)");
    }

    // Flee from bleeding wounds or poison and no heals
    if (st.borg.tr(BI_ISCUT) != 0 || st.borg.tr(BI_ISPOISONED) != 0)
        && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2
        // Flee from bleeding wounds
        && st.borg.tr(BI_CDEPTH) != 0
        && rng.randint0(100) < 25
    {
        st.borg.goal.start_leaving(&st.log, "# Leaving (bleeding/poison)");
        st.borg.goal.start_fleeing(&st.log, "# Fleeing (bleeding/poison)");
    }

    // Emergency check on healing.  Borg_heal has already been checked but
    // but we did not use our ez_heal potions.  All other attempts to save
    // ourselves have failed.  Use the ez_heal if I have it.
    if (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 10 // dangerously low HP -OR-
        || (pos_danger > st.borg.tr(BI_CURHP) // extreme danger -AND-
            && (st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) <= 2
                && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 4))
        // low on escapes
        || (st.borg.tr(BI_AEZHEAL) > 5 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 4)
        // moderate danger, lots of heals
        || (st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) >= 600
            && st.borg.near.unique != 0
            && st.borg.tr(BI_CDEPTH) >= 85))
        // moderate danger, unique, deep
        && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_life))
    {
        borg_note(&st.log, "# Using reserve EZ_Heal.");
        return true;
    }

    // Use "recall" to flee if possible
    if st.borg.goal.fleeing
        && !st.borg.goal.fleeing_to_town
        && st.borg.tr(BI_CDEPTH) >= 1
        && borg_recall(st)
    {
        // Note
        borg_note(&st.log, "# Fleeing the level (recall)");

        // Success
        return true;
    }

    // If I am waiting for recall,and in danger, buy time with
    // phase and cure_anythings.
    if st.borg.goal.recalling != 0
        && pos_danger > i32::from(st.borg.avoidance) * 2
        && buy_time_for_recall(st, rng)
    {
        return true;
    }

    // if I am gonna die next round, and I have no way to escape
    // use the unknown stuff (if I am low level).
    if pos_danger > st.borg.tr(BI_CURHP) * 4
        && st.borg.tr(BI_CLEVEL) < 20
        && st.borg.tr(BI_MAXSP) == 0
        && (borg_use_unknown(st)
            || borg_read_unknown(st)
            || borg_quaff_unknown(st)
            || borg_eat_unknown(&st.items, &st.log, &st.cmds))
    {
        return true;
    }

    // Nothing
    false
}

/// `borg_note(format("<prefix>%s", reason))` for a `borg_restock()` reason.
/// A NULL reason prints as empty in Angband's `format()` (it cannot be NULL
/// here: the caller has just seen a non-NULL one for the same depth).
fn note_with_reason(log: &crate::borg_io::NoteLog, prefix: &[u8], reason: Option<Vec<u8>>) {
    let mut note = prefix.to_vec();
    note.extend_from_slice(reason.as_deref().unwrap_or(b""));
    borg_note_bytes(&log, &note);
}

/// Decide which stairs to take when leaving or fleeing (the body of the
/// "Leaving or Fleeing, take stairs" test of `borg_caution`).
/// The caller uses the requests immediately and records them for the next check.
fn choose_stairs(st: &mut BorgState, pos_danger: i32) -> (bool, bool) {
    let (mut stair_less, mut stair_more) = (st.borg.stair_less, st.borg.stair_more);
    let force_descend = st.game.opt(OPT_birth_force_descend);
    if st.borg.ready_morgoth == 0 && st.borg.tr(BI_KING) == 0 && !force_descend {
        stair_less = true;
        if st.borg.mon.scary {
            borg_note(&st.log, "# Fleeing and leaving the level. (scaryguy)");
        }
        if pos_danger > i32::from(st.borg.avoidance)
            && st.borg.tr(BI_CLEVEL) <= 49
            && u32::from(st.cave.grid(st.borg.c).feat) == FEAT_LESS
        {
            borg_note(&st.log, "# Leaving level,  Some danger but I'm on a stair.");
        }
    }

    if st.borg.mon.scary && !st.game.opt(OPT_birth_force_descend) {
        stair_less = true;
    }

    // Only go down if fleeing or prepared
    if st.borg.goal.fleeing {
        stair_more = true;
    }

    if crate::borg_prepared::borg_prepared_c(st, st.borg.tr(BI_CDEPTH) + 1).is_none() {
        stair_more = true;
    }

    // don't go down if we can go up and are hungry
    if st.stairs.less.num != 0
        && (st.borg.tr(BI_LIGHT) == 0
            || st.borg.tr(BI_ISHUNGRY) != 0
            || st.borg.tr(BI_ISWEAK) != 0
            || st.borg.tr(BI_FOOD) < 2)
    {
        stair_more = false;
    }

    // If I need to sell crap, then don't go down if I can go up
    if st.stairs.less.num != 0
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < 25
        && st.borg.tr(BI_GOLD) < 25000
        && borg_count_sell(st) >= 13
    {
        stair_more = false;
    }

    // Its ok to go one level deep if evading scary guy
    if st.borg.mon.scary {
        stair_more = true;
    }

    // if fleeing town, then dive
    if st.borg.tr(BI_CDEPTH) == 0 {
        stair_more = true;
    }
    (stair_less, stair_more)
}

/// Buy time while waiting for recall in danger: mana, phase door, cure
/// potions (the last block but one of `borg_caution`).
fn buy_time_for_recall(st: &BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    // `CURSP < MAXSP / 4` (before milestone6 patch 0054 C compared the
    // current mana with itself, true only for negative mana). The vanilla
    // build keeps the stock comparison (#497).
    let low_mana_limit = if cfg!(feature = "vanilla-angband") { st.borg.tr(BI_CURSP) } else { st.borg.tr(BI_MAXSP) } / 4;
    if st.borg.tr(BI_ISCONFUSED) == 0
        && st.borg.tr(BI_ISBLIND) == 0
        && st.borg.tr(BI_MAXSP) > 60
        && st.borg.tr(BI_CURSP) < low_mana_limit
        && (borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana))
    {
        borg_note(&st.log, "# Buying time waiting for Recall.(1)");
        return true;
    }

    if borg_safe_to_phase(st, 50, 1, rng)
        && (borg_read_scroll(st, st.item_val.sv_scroll_phase_door)
            || borg_spell_fail(st, PHASE_DOOR, 30)
            || borg_spell_fail(st, PORTAL, 30)
            || borg_activate_item(st, st.act.tele_phase))
    {
        borg_note(&st.log, "# Buying time waiting for Recall.(2)");
        return true;
    }

    if st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) < 100
        && (borg_quaff_crit(st, true, rng)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
    {
        borg_note(&st.log, "# Buying time waiting for Recall.(3)");
        return true;
    }

    if st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) > 150
        && (borg_zap_rod(st, st.item_val.sv_rod_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_life)
            || borg_quaff_crit(st, true, rng)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
    {
        borg_note(&st.log, "# Buying time waiting for Recall.(4)");
        return true;
    }
    false
}

#[cfg(test)]
mod engine_free_tests {
    //! Caution runs without the engine (Track O, O7): no engine is linked
    //! into the tests (`engine_free.rs`), so a call into it would abort.
    use crate::borg_execute::Command;

    #[test]
    fn caution_uses_readiness_before_preparedness_and_scary_overrides_hunger() {
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
        use crate::borg_headers::borg_trait_h::{BI_FOOD, BI_GOLD};

        let mut st = crate::test_state::warrior_in_a_room();
        st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
        st.borg.ready_morgoth = -1;
        st.borg.trait_[BI_FOOD as usize] = 1;
        st.borg.trait_[BI_GOLD as usize] = 25_000;
        st.stairs.less.num = 1;

        assert_eq!(super::choose_stairs(&mut st, 0), (false, false));
        assert_eq!(st.borg.ready_morgoth, 0);
        assert_eq!(super::choose_stairs(&mut st, 0), (true, false));

        st.borg.mon.scary = true;
        assert_eq!(super::choose_stairs(&mut st, 0), (true, true));
        assert!(!st.borg.stair_less && !st.borg.stair_more);
    }

    #[test]
    fn caution_uses_new_stair_requests_in_the_same_check() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;

        for (feat, command, request) in [
            (super::FEAT_LESS, Command::GoUp, Record::StairLess(true)),
            (super::FEAT_MORE, Command::GoDown, Record::StairMore(true)),
        ] {
            let mut st = crate::test_state::warrior_in_a_room();
            st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = 1;
            st.borg.goal.set_leaving(true);
            st.borg.ready_morgoth = 0;
            st.cave.grid_mut(st.borg.c).feat = feat as u8;
            let mut rng = crate::rng::QuickRng { value: 7 };

            assert!(super::borg_caution(&mut st, &mut rng));
            assert_eq!(st.cmds.recorded(), [command]);
            assert!(!st.borg.stair_less && !st.borg.stair_more);
            assert!(st.cmds.records().contains(&request));
            crate::borg_execute::apply_records(&mut st);
            assert!(st.borg.stair_less && st.borg.stair_more);
        }
    }

    #[test]
    fn caution_preserves_dive_intent_during_recall() {
        use crate::borg_execute::Record;
        use crate::borg_headers::borg_trait_h::BI_ISHUNGRY;

        for recalling in [0, 1000] {
            let mut st = crate::test_state::warrior_in_a_room();
            // Hunger skips recall rest. With no up stair, it permits the dive.
            st.borg.trait_[BI_ISHUNGRY as usize] = 1;
            st.borg.stair_more = true;
            st.borg.goal.recalling = recalling;
            st.cave.grid_mut(st.borg.c).feat = super::FEAT_MORE as u8;
            let mut rng = crate::rng::QuickRng { value: 7 };

            super::borg_caution(&mut st, &mut rng);
            assert_eq!(st.cmds.recorded().contains(&Command::GoDown), recalling == 0);
            assert!(!st.cmds.records().contains(&Record::StairMore(false)));
        }
    }

    #[test]
    fn caution_lets_an_unhurt_warrior_in_an_empty_room_go_on() {
        let mut st = crate::test_state::warrior_in_a_room();
        let mut rng = crate::rng::QuickRng { value: 1 };
        // Caution's own checks read the traits the dungeon think computes
        // first (dungeon_notice).
        crate::borg_trait::borg_notice(&mut st, true);
        assert!(!super::borg_caution(&mut st, &mut rng));
        assert!(st.cmds.recorded().is_empty());
    }

    /// The test Warrior's maximum hit points (unhurt).
    fn full() -> i16 {
        crate::test_state::level_view().notice.unwrap().mhp
    }

    /// Caution on the test Warrior with `chp` hit points and the given
    /// monsters (race, x, y, hit points, awake): whether it acted, and how.
    fn test_caution(chp: i16, monsters: &[(u16, i32, i32, i16, bool)]) -> (bool, Vec<Command>, Vec<String>) {
        let mut st = crate::test_state::warrior_in_a_room();
        st.game.notice.as_mut().unwrap().chp = chp;
        for &(r, x, y, hp, awake) in monsters {
            crate::test_state::add_monster(&mut st, crate::borg_types::RaceIdx(r), x, y, hp, awake);
        }
        let mut rng = crate::rng::QuickRng { value: 1 };
        crate::borg_trait::borg_notice(&mut st, true);
        st.borg.avoidance = chp;
        let acted = super::borg_caution(&mut st, &mut rng);
        (acted, st.cmds.recorded(), st.log.pending())
    }

    /// Caution while waiting for Word of Recall (patched carry 0151, the
    /// official Angband commit `f514618`; the C fixture is
    /// `tools/recall-rest-scenario.c` in patched-borg-c): a safe, fed
    /// Warrior on dungeon level 5 with five rations, Recall active, given
    /// a timed effect, whether it is fleeing, the pack's extra potions
    /// (kind, quantity) and the monsters beside it. Returns the commands
    /// the decision recorded.
    fn recall_wait(timed: Option<usize>, fleeing: bool, extra: &[(u32, u8, &str)], monsters: &[(u16, i32, i32, i16, bool)]) -> Vec<Command> {
        use crate::test_tables::KIND_RATION;
        let mut st = crate::test_state::warrior_in_a_room_with(|v| {
            if let Some(t) = timed {
                v.timed[t] = 10;
            }
        });
        // The item tables are read from the game in play (`borg_init_item_val`);
        // here the one sval the food count needs is set by hand.
        st.item_val.sv_food_ration = i32::from(crate::test_tables::SV_FOOD_RATION);
        crate::test_state::carry(&mut st, 0, KIND_RATION, 5, "5 Rations of Food");
        for (slot, &(kind, qty, name)) in extra.iter().enumerate() {
            crate::test_state::carry(&mut st, slot + 1, kind, qty, name);
        }
        for &(r, x, y, hp, awake) in monsters {
            crate::test_state::add_monster(&mut st, crate::borg_types::RaceIdx(r), x, y, hp, awake);
        }
        crate::test_state::snapshot(&mut st);
        crate::test_state::think_before_dungeon(&mut st);
        st.borg.goal.recalling = 1000;
        st.borg.goal.fleeing = fleeing;
        st.borg.avoidance = st.game.notice().chp;
        let mut rng = crate::rng::QuickRng { value: 1 };
        super::borg_caution(&mut st, &mut rng);
        st.cmds.recorded()
    }

    #[test]
    fn recall_wait_rests_only_when_not_poisoned_or_cut() {
        use crate::headers::list_player_timed_h::{TMD_CUT, TMD_POISONED};
        let rest = vec![Command::RestTurns(500)];
        // Controls: a healthy Borg rests, calm or fleeing (both builds)
        assert_eq!(recall_wait(None, false, &[], &[]), rest);
        assert_eq!(recall_wait(None, true, &[], &[]), rest);
        // The four affliction cases: poisoned or cut, calm or fleeing, no
        // cure in the pack. The stock Borg rests until it dies; the carry
        // does not rest.
        // (The vanilla build is the stock Borg, which does rest.)
        let stock = cfg!(feature = "vanilla-angband");
        for t in [TMD_POISONED as usize, TMD_CUT as usize] {
            for fleeing in [false, true] {
                assert_eq!(recall_wait(Some(t), fleeing, &[], &[]) == rest, stock, "timed {t} fleeing {fleeing}");
            }
        }
        // Control: poisoned and fleeing with a cure in the pack still
        // acts (it is not the rest), as the C fixture's cure case
        let clw = [(crate::test_tables::KIND_CLW, 3, "3 Potions of Cure Light Wounds")];
        assert_eq!(recall_wait(Some(TMD_POISONED as usize), true, &clw, &[]) == rest, stock);
    }

    #[test]
    fn recall_wait_with_a_monster_beside_the_borg_does_not_rest() {
        // Control, unchanged by the carry: `borg_check_rest` refuses a rest
        // with a monster adjacent, poisoned or not.
        use crate::headers::list_player_timed_h::TMD_POISONED;
        use crate::test_tables::FLOATING_EYE as E;
        let rest = vec![Command::RestTurns(500)];
        for t in [None, Some(TMD_POISONED as usize)] {
            assert_ne!(recall_wait(t, true, &[], &[(E, 51, 30, 11, true)]), rest);
        }
    }

    #[test]
    fn caution_with_bullroarer_beside_the_borg() {
        // His danger (88, full damage) is below the avoidance of an unhurt
        // Borg; hurt, the Borg has no escape to use (no scrolls, no
        // spells), and a step away does not leave the reach of a monster
        // this fast: caution lets the fight go on.
        use crate::test_tables::BULLROARER_THE_HOBBIT as B;
        for chp in [full(), 30] {
            let (acted, cmds, _) = test_caution(chp, &[(B, 51, 30, 60, true)]);
            assert_eq!((acted, cmds), (false, vec![]));
        }
    }

    #[test]
    fn caution_with_a_floating_eye_beside_the_borg() {
        // Its gaze (danger 200) is above the avoidance, and the eye never
        // moves: the Borg backs up to a grid out of its reach, north-west.
        // (vanilla-angband: the stock scan keeps the flag of the first grid
        // next to the eye and skips every later grid, so caution does not
        // act (#497).)
        use crate::test_tables::FLOATING_EYE as E;
        for chp in [full(), 30] {
            let (acted, cmds, notes) = test_caution(chp, &[(E, 51, 30, 11, true)]);
            if cfg!(feature = "vanilla-angband") {
                assert_eq!((acted, cmds), (false, vec![]));
                continue;
            }
            assert_eq!((acted, cmds), (true, vec![Command::Move(crate::borg_types::Dir(7))]));
            assert_eq!(notes.last().map(String::as_str), Some("# Backing up to 49,29 (200 > 0)"));
        }
    }
}

// The parts of this module (Track O2, O14).
mod borg_caution_heal;
#[allow(unused_imports)]
pub use borg_caution_heal::*;
mod borg_caution_retreat;
#[allow(unused_imports)]
pub use borg_caution_retreat::*;
