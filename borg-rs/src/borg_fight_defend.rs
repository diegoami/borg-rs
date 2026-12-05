//! Port of `borg-fight-defend.c`: defensive moves during a fight.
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
//!
//! There are several types of setup moves: temporary speed, Protection from
//! Evil, Bless/Prayer, Berserk/Heroism, temporary resists (all or some),
//! Shield, teleport away, Glyph of Warding, See Invisible, and many others.
//! `borg_defend` simulates each of them (`borg_simulate`) and then performs
//! the best one. The simulations pretend to be protected, look at the danger
//! again, and restore what they changed, in C's order.

use crate::borg_danger::Means;
use crate::borg_types::Dir;
use crate::borg::BorgTime;
use crate::borg_cave::BorgGrid;
use crate::borg_cave_util::{
    borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid,
};
use crate::borg::Borg;
use crate::borg_danger::{borg_danger, borg_danger_as, borg_danger_one_kill, Me};
use crate::borg_trait::TraitState;
use crate::borg_escape::{borg_caution_teleport_notes, borg_surrounded_notes};
use crate::borg_fight_attack::{borg_launch_bolt_score_on, FightEvent, FightScratch};
use crate::borg_flow_kill::{borg_delete_kill, borg_race_name};
use crate::borg_inventory::borg_slot;
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_io::{borg_note, borg_note_bytes, Notes};
use crate::borg_item_use::{
    borg_activate_item, borg_activate_ring, borg_aim_wand, borg_eat, borg_equips_item,
    borg_equips_ring, borg_equips_rod, borg_equips_staff_fail, borg_quaff_potion,
    borg_read_scroll, borg_use_staff, borg_zap_rod,
};
use crate::borg_light::{borg_light_beam, borg_light_beam_dir};
use crate::borg_magic::{borg_heroism_level, borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::borg_projection::{
    borg_inc_motion, borg_los, borg_projectable, borg_projectable_dark, borg_projectable_pure,
    borg_target,
};
use crate::borg_headers::borg_fight_attack_h::{BORG_ATTACK_AWAY_ALL, BORG_ATTACK_AWAY_ALL_MORGOTH};
use crate::borg_headers::borg_h::BORG_MONEY_SCUM_AMOUNT;
use crate::borg_headers::borg_magic_h::{
    BANISHMENT, BANISH_EVIL, BERSERK_STRENGTH, BLESS, CLAIRVOYANCE, DETECTION, DOOR_CREATION,
    FUME_OF_MORDOR, GLYPH_OF_WARDING, GRIM_PURPOSE, GRONDS_BLOW, HASTE_SELF, HEROISM,
    MASS_BANISHMENT, PROTECTION_FROM_EVIL, QUAKE, RAPID_REGENERATION, RESISTANCE, RESIST_POISON,
    REVEAL_MONSTERS, SENSE_INVISIBLE, SMITE_EVIL, SPEAR_OF_LIGHT, TELEPORT_LEVEL, TELEPORT_OTHER,
    TREMOR, WORD_OF_DESTRUCTION,
};
use crate::borg_headers::borg_trait_h::{
    BI_AESCAPE, BI_AGLYPH, BI_AMASSBAN, BI_ATELEPORT, BI_ATELEPORTLVL, BI_CDEPTH, BI_CLEVEL,
    BI_CURHP, BI_CURSP, BI_FRACT, BI_ISBLIND, BI_ISCONFUSED, BI_ISFORGET, BI_ISIMAGE, BI_LIGHT,
    BI_MAXHP, BI_RCONF, BI_WS_EVIL,
};
use crate::headers::list_mon_race_flags_h::{RF_EVIL, RF_UNIQUE};
use crate::headers::list_player_timed_h::TMD_OPP_ACID;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_GRANITE, FEAT_LESS, FEAT_MORE, FEAT_OPEN, FEAT_PERM,
    FEAT_RUBBLE,
};
use crate::headers::list_tvals_h::{TV_MUSHROOM, TV_POTION, TV_SCROLL, TV_WAND};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// The module's globals (borg-fight-defend.c).
#[derive(Default)]
pub struct FightDefendState {
    /// `borg_attempting_refresh_resist`: for the Resistance spell
    pub attempting_refresh_resist: bool,
}

/// `BORG_GLOW` (borg-cave.h grid info bit).
const BORG_GLOW: u16 = 0x02;
/// `BORG_OKAY` (borg-cave.h grid info bit).
const BORG_OKAY: u16 = 0x08;
/// `BORG_VIEW` (borg-cave.h grid info bit).
const BORG_VIEW: u16 = 0x20;

/// `UCHAR_MAX`: the size of the per-character arrays of the genocide.
const UCHAR_MAX: usize = 255;

/* The defence types, in C's enum order (`borg_defend` tries them in this
 * order and keeps the first best). */
const BD_BLESS: i32 = 0;
const BD_SPEED: i32 = 1;
const BD_GRIM_PURPOSE: i32 = 2;
const BD_RESIST_FECAP: i32 = 3;
const BD_RESIST_F: i32 = 4;
const BD_RESIST_C: i32 = 5;
const BD_RESIST_A: i32 = 6;
const BD_RESIST_E: i32 = 7;
const BD_RESIST_P: i32 = 8;
const BD_PROT_FROM_EVIL: i32 = 9;
const BD_SHIELD: i32 = 10;
const BD_TELE_AWAY: i32 = 11;
const BD_HERO: i32 = 12;
const BD_BERSERK: i32 = 13;
const BD_SMITE_EVIL: i32 = 14;
const BD_REGEN: i32 = 15;
const BD_GLYPH: i32 = 16;
const BD_CREATE_DOOR: i32 = 17;
const BD_MASS_GENOCIDE: i32 = 18;
const BD_GENOCIDE: i32 = 19;
const BD_GENOCIDE_NASTIES: i32 = 20;
const BD_EARTHQUAKE: i32 = 21;
const BD_DESTRUCTION: i32 = 22;
const BD_TPORTLEVEL: i32 = 23;
const BD_BANISHMENT: i32 = 24;
const BD_DETECT_INVISO: i32 = 25;
const BD_LIGHT_BEAM: i32 = 26;
const BD_REST: i32 = 27;
const BD_TELE_AWAY_MORGOTH: i32 = 28;
const BD_BANISHMENT_MORGOTH: i32 = 29;
const BD_LIGHT_MORGOTH: i32 = 30;
const BD_MAX: i32 = 31;

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `borg.trait[i]`
fn tr(borg: &crate::borg::Borg, i: u32) -> i32 {
    borg.tr(i)
}

/// `borg.avoidance` (promoted to `int`).
fn avoid(borg: &crate::borg::Borg) -> i32 {
    i32::from(borg.avoidance)
}

/// A copy of `borg_grids[y][x]`.
fn grid(cave: &crate::borg_cave::CaveState, x: i32, y: i32) -> BorgGrid {
    *cave.grid(x, y)
}

/// "Cant when screwed": blind, confused or amnesiac.
fn screwed(borg: &crate::borg::Borg) -> bool {
    tr(&borg, BI_ISBLIND) != 0 || tr(&borg, BI_ISCONFUSED) != 0 || tr(&borg, BI_ISFORGET) != 0
}

/// The usual fail-rate scaling: very scary (`p1 > avoidance`) allows 19
/// less, a little scary (`p1 > avoidance * 2 / 3`) `mid` less, not very
/// scary (`p1 < avoidance / 3`) `low` more.
fn scaled_fail(borg: &crate::borg::Borg, p1: i32, base: i32, mid: i32, low: i32) -> i32 {
    let a = avoid(&borg);
    if p1 > a {
        base - 19
    } else if p1 > (a * 2) / 3 {
        base - mid
    } else if p1 < a / 3 {
        base + low
    } else {
        base
    }
}

/// `(borg.near.unique ? ((borg.avoidance * 2) / 3) : (borg.avoidance / 2))`
fn limit(borg: &crate::borg::Borg) -> i32 {
    if borg.near.unique != 0 {
        (avoid(&borg) * 2) / 3
    } else {
        avoid(&borg) / 2
    }
}

/// The usual "is this an improvement" test: `p1 > p2`, `p2` within the
/// limit, and `p1 > avoidance / div`.
fn improves(borg: &crate::borg::Borg, p1: i32, p2: i32, div: i32) -> bool {
    p1 > p2 && p2 <= limit(&borg) && p1 > (avoid(&borg) / div)
}

/// The "some danger but not much" window of the low priority buffs:
/// `p1 > avoidance / 10` and `p1 < avoidance * (unique ? 7 : 5) / 10`.
fn some_danger(borg: &crate::borg::Borg, p1: i32) -> bool {
    let a = avoid(&borg);
    p1 > a / 10 && p1 < (a * if borg.near.unique != 0 { 7 } else { 5 }) / 10
}

/// `!(ag->info & BORG_GLOW) && borg.trait[BI_LIGHT] == 0` for the Borg's
/// grid.
fn dark_here(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState) -> bool {
    let ag = grid(&cave, borg.c.x, borg.c.y);
    ag.info & BORG_GLOW == 0 && tr(&borg, BI_LIGHT) == 0
}

/// `kill->r_idx >= z_info->r_max - 1` ("player ghosts").
fn is_ghost(r_idx: crate::borg_types::RaceIdx) -> bool {
    i32::from(r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1
}

/// `z_info->max_range`
fn max_range() -> i32 {
    i32::from(crate::knowledge::z_info().max_range)
}

/// `borg_danger(borg.c.y, borg.c.x, 1, average, false)`
fn danger_here(st: &BorgState, average: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, loc { y: y, x: x }, 1, average, false)
}

/// The danger here, computed on copies of the Borg's player and trait
/// records changed by `assume` (Track O, O3). The donor set the flags on the
/// live state, computed the danger and restored them; every flag it set
/// here was restored to its value before (the guards before each one
/// return when it is already set, and `on_glyph` and `create_door` are
/// only ever set here).
fn danger_here_assuming(
    st: &BorgState,
    average: bool,
    assume: impl FnOnce(&mut Borg, &mut TraitState),
) -> i32 {
    let mut borg = st.borg.clone();
    let mut traits = st.traits.clone();
    assume(&mut borg, &mut traits);
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger_as(st, &Me::of(st).with_borg(&borg).with_traits(&traits), loc { y: y, x: x }, 1, average, false)
}

/// `borg_danger_one_kill(borg.c.y, borg.c.x, 1, i, true, full_damage)`
fn danger_one_here(st: &BorgState, i: i32, full_damage: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger_one_kill(st, loc { y: y, x: x }, 1, i, true, full_damage)
}

/// `streq(r_info[borg.mon.unique].name, name)`
fn unique_is(borg: &crate::borg::Borg, name: &[u8]) -> bool {
    crate::knowledge::race_name(crate::borg_types::RaceIdx(borg.mon.unique as u16)) == name
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf(r_idx: crate::borg_types::RaceIdx, flag: u32) -> bool {
    crate::knowledge::race_flag_has(r_idx, flag)
}

/// Log the pathway and feature of the spell pathway
/// (`borg_log_spellpath`). Useful for debugging beams and Tport Other spell.
fn borg_log_spellpath(st: &BorgState) {
    let y = st.projection.target_loc.y;
    let x = st.projection.target_loc.x;
    let mut n_x = st.borg.c.x;
    let mut n_y = st.borg.c.y;

    let mut dist = 0;

    loop {
        let ag = grid(&st.cave, n_x, n_y);
        let kill = st.kills.kills[usize::from(ag.kill)];

        /* Note the Pathway */
        if !borg_cave_floor_grid(&ag) {
            borg_note(&st.log, &format!("# Logging Spell pathway ({},{}): Wall grid.", n_y, n_x));
            break;
        } else if ag.kill != 0 {
            let d = danger_one_here(st, i32::from(ag.kill), false);
            let mut m = format!("# Logging Spell pathway ({},{}): ", n_y, n_x).into_bytes();
            m.extend_from_slice(borg_race_name(kill.r_idx).to_bytes());
            m.extend_from_slice(format!(", danger {}", d).as_bytes());
            borg_note_bytes(&st.log, &m);
        } else if n_y == st.borg.c.y && n_x == st.borg.c.x {
            borg_note(&st.log, &format!("# Logging Spell pathway ({},{}): My grid.", n_y, n_x));
        } else {
            borg_note(&st.log, &format!("# Logging Spell pathway ({},{}).", n_y, n_x));
        }

        /* Stop loop if we reach our target if using bolt */
        if n_x == x && n_y == y {
            break;
        }

        /* Safegaurd not to loop */
        dist += 1;
        if dist >= max_range() {
            break;
        }

        /* Calculate the new location */
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        borg_inc_motion(&mut n_y, &mut n_x, loc { y: cy, x: cx }, loc { y: y, x: x });
    }
}

/// What `borg_defend_aux_genocide` decided while scoring, for its act part.
struct Genocide {
    p1: i32,
    p_without_kill: i32,
    b_kill_count: [i32; UCHAR_MAX],
    b_threat: [i32; UCHAR_MAX],
    tmp_genocide_target: i8,
    biggest_danger: u8,
    biggest_threat: u8,
}

/// Simulate/Apply the optimal result of using the given "type" of defense
/// (`borg_calculate_defense_effectiveness`). p1 is the current danger level
/// (passed in for effiency).
fn borg_calculate_defense_effectiveness(st: &mut BorgState, what: i32, p1: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    /* Analyze */
    match what {
        BD_SPEED => borg_defend_aux_speed(st, p1),
        BD_PROT_FROM_EVIL => borg_defend_aux_prot_evil(st, p1),
        BD_GRIM_PURPOSE => borg_defend_aux_grim_purpose(st, p1),
        BD_RESIST_FECAP => borg_defend_aux_resist_fecap(st, p1),
        BD_RESIST_F => borg_defend_aux_resist_f(st, p1),
        BD_RESIST_C => borg_defend_aux_resist_c(st, p1),
        BD_RESIST_A => borg_defend_aux_resist_a(st, p1),
        BD_RESIST_E => borg_defend_aux_resist_e(st, p1),
        BD_RESIST_P => borg_defend_aux_resist_p(st, p1),
        BD_BLESS => borg_defend_aux_bless(st, p1),
        BD_HERO => borg_defend_aux_hero(st, p1),
        BD_BERSERK => borg_defend_aux_berserk(st, p1),
        BD_SMITE_EVIL => borg_defend_aux_smite_evil(st, p1),
        BD_REGEN => borg_defend_aux_regen(st, p1),
        BD_SHIELD => borg_defend_aux_shield(st, p1),
        BD_TELE_AWAY => borg_defend_aux_tele_away(st, p1),
        BD_GLYPH => borg_defend_aux_glyph(st, p1),
        BD_CREATE_DOOR => borg_defend_aux_create_door(st, p1),
        BD_MASS_GENOCIDE => borg_defend_aux_mass_genocide(st, p1),
        BD_GENOCIDE => borg_defend_aux_genocide(st, p1),
        BD_GENOCIDE_NASTIES => borg_defend_aux_genocide_nasties(st, p1),
        BD_EARTHQUAKE => borg_defend_aux_earthquake(st, p1),
        BD_TPORTLEVEL => borg_defend_aux_teleportlevel(st, p1, rng),
        BD_DESTRUCTION => borg_defend_aux_destruction(st, p1),
        BD_BANISHMENT => borg_defend_aux_banishment(st, p1),
        BD_DETECT_INVISO => borg_defend_aux_inviso(st, p1),
        BD_LIGHT_BEAM => borg_defend_aux_lbeam(st, p1),
        BD_REST => borg_defend_aux_rest(st),
        BD_TELE_AWAY_MORGOTH => borg_defend_aux_tele_away_morgoth(st),
        BD_BANISHMENT_MORGOTH => borg_defend_aux_banishment_morgoth(st),
        BD_LIGHT_MORGOTH => borg_defend_aux_light_morgoth(st),
        _ => 0,
    }
}

/// The score of a defence (Track O, O3): what the donor's simulation pass
/// returned. Functions not yet split still run with the simulate flag set.
fn borg_calculate_defense_score(st: &BorgState, sc: &mut FightScratch, what: i32, p1: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
    /* Analyze */
    match what {
        BD_SPEED => borg_defend_aux_speed_score(st, p1).map_or(0, |(value, _)| value),
        BD_PROT_FROM_EVIL => borg_defend_aux_prot_evil_score(st, p1).map_or(0, |(value, _)| value),
        BD_GRIM_PURPOSE => borg_defend_aux_grim_purpose_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_FECAP => borg_defend_aux_resist_fecap_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_F => borg_defend_aux_resist_f_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_C => borg_defend_aux_resist_c_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_A => borg_defend_aux_resist_a_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_E => borg_defend_aux_resist_e_score(st, p1).map_or(0, |(value, _)| value),
        BD_RESIST_P => borg_defend_aux_resist_p_score(st, p1).map_or(0, |(value, _)| value),
        BD_BLESS => borg_defend_aux_bless_score(st, p1).map_or(0, |(value, _)| value),
        BD_HERO => borg_defend_aux_hero_score(&Means::of(st), p1).map_or(0, |(value, _)| value),
        BD_BERSERK => borg_defend_aux_berserk_score(&Means::of(st), p1).map_or(0, |(value, _)| value),
        BD_SMITE_EVIL => borg_defend_aux_smite_evil_score(st, p1).map_or(0, |(value, _)| value),
        BD_REGEN => borg_defend_aux_regen_score(&Means::of(st), p1).map_or(0, |(value, _)| value),
        BD_SHIELD => borg_defend_aux_shield_score(st, p1).map_or(0, |(value, _)| value),
        BD_TELE_AWAY => borg_defend_aux_tele_away_score(st, sc, p1).map_or(0, |(value, _)| value),
        BD_GLYPH => borg_defend_aux_glyph_score(st, p1).map_or(0, |(value, _)| value),
        BD_CREATE_DOOR => borg_defend_aux_create_door_score(st, p1).map_or(0, |(value, _)| value),
        BD_MASS_GENOCIDE => borg_defend_aux_mass_genocide_score(st, p1).map_or(0, |(value, _)| value),
        BD_GENOCIDE => {
            let mut notes = Notes::default();
            let value = borg_defend_aux_genocide_score(st, p1, &mut notes).map_or(0, |(value, _)| value);
            sc.add_notes(notes);
            value
        }
        BD_GENOCIDE_NASTIES => borg_defend_aux_genocide_nasties_score(st, p1).map_or(0, |(value, _)| value),
        BD_EARTHQUAKE => borg_defend_aux_earthquake_score(st, p1).map_or(0, |(value, _)| value),
        BD_TPORTLEVEL => {
            let mut notes = Notes::default();
            let value = borg_defend_aux_teleportlevel_score(st, p1, &mut notes, rng).map_or(0, |(value, _)| value);
            sc.add_notes(notes);
            value
        }
        BD_DESTRUCTION => {
            let mut notes = Notes::default();
            let value = borg_defend_aux_destruction_score(st, p1, &mut notes, rng).map_or(0, |(value, _)| value);
            sc.add_notes(notes);
            value
        }
        BD_BANISHMENT => borg_defend_aux_banishment_score(st, p1).map_or(0, |(value, _)| value),
        BD_DETECT_INVISO => borg_defend_aux_inviso_score(st, p1).map_or(0, |(value, _)| value),
        BD_LIGHT_BEAM => borg_defend_aux_lbeam_score(st, p1).map_or(0, |(value, _)| value),
        BD_REST => {
            let mut notes = Notes::default();
            let value = borg_defend_aux_rest_score(st, &mut notes).map_or(0, |(value, _)| value);
            sc.add_notes(notes);
            value
        }
        BD_TELE_AWAY_MORGOTH => borg_defend_aux_tele_away_morgoth_score(st, sc).map_or(0, |(value, _)| value),
        BD_BANISHMENT_MORGOTH => borg_defend_aux_banishment_morgoth_score(st).map_or(0, |(value, _)| value),
        BD_LIGHT_MORGOTH => borg_defend_aux_light_morgoth_score(st).map_or(0, |(value, _)| value),
        _ => 0,
    }
}

/// Prepare to attack... this is setup for a battle (`borg_defend`).
pub fn borg_defend(st: &mut BorgState, p1: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut b_n = 0;
    let mut b_g = -1;

    /* first try shifting the panels around so we can see better */
    if borg_defend_panel_shift(st) {
        return true;
    }

    /* Simulate */
    st.traits.simulate = true;

    /* if you have Resist All and it is about to drop, */
    /* refresh it (if you can) */
    let ratio = i32::from(st.traits.game_ratio);
    if st.borg.resistance != 0 && i32::from(st.borg.resistance) < ratio * 2 {
        /* check 'true' danger. This will make sure we do not */
        /* refresh our Resistance if no-one is around */
        st.traits.attacking = true;
        let p = danger_here(st, false); /* Note false for danger!! */
        st.traits.attacking = false;
        let (cy, cx) = (st.borg.c.y as usize, st.borg.c.x as usize);
        if (p > i32::from(st.danger.fear_region[cy / 11][cx / 11]) || st.borg.near.unique != 0)
            && borg_spell(st, RESISTANCE)
        {
            let ratio = st.traits.game_ratio;
            borg_note(&st.log,
                &format!(
                    "# Refreshing Resistance.  borg.resistance={}, player->={}, (ratio={})",
                    st.borg.resistance,
                    st.game.timed(TMD_OPP_ACID),
                    ratio
                ),
            );
            st.fight_defend.attempting_refresh_resist = true;
            st.borg.resistance = 25000;
            return true;
        }
    }

    /* Analyze the possible setup moves */
    let mut sc = FightScratch::scoring(st);
    for g in 0..BD_MAX {
        /* Score */
        let n = borg_calculate_defense_score(st, &mut sc, g, p1, rng);

        /* Track "best" attack */
        if n <= b_n {
            continue;
        }

        /* Track best */
        b_g = g;
        b_n = n;
    }

    sc.end_scoring(st);

    /* Nothing good */
    if b_n <= 0 {
        return false;
    }

    /* Note */
    borg_note(&st.log, &format!("# Performing defense type {} with value {}", b_g, b_n));

    /* Instantiate */
    st.traits.simulate = false;

    /* Instantiate */
    let _ = borg_calculate_defense_effectiveness(st, b_g, p1, rng);

    /* Success */
    true
}

// The parts of this module (Track O2, O14).
mod borg_fight_defend_buffs;
#[allow(unused_imports)]
pub use borg_fight_defend_buffs::*;
mod borg_fight_defend_resist;
#[allow(unused_imports)]
pub use borg_fight_defend_resist::*;
mod borg_fight_defend_escape;
#[allow(unused_imports)]
pub use borg_fight_defend_escape::*;
mod borg_fight_defend_terrain;
#[allow(unused_imports)]
pub use borg_fight_defend_terrain::*;
mod borg_fight_defend_genocide;
#[allow(unused_imports)]
pub use borg_fight_defend_genocide::*;
mod borg_fight_defend_morgoth;
#[allow(unused_imports)]
pub use borg_fight_defend_morgoth::*;
