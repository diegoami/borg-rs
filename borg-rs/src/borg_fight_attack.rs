//! Port of `borg-fight-attack.c`: find the best attack.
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
//! `borg_attack` collects the monsters in reach, simulates every attack
//! type (`borg_calculate_attack_effectiveness` with `borg_simulate` set),
//! and performs the best one. Most attacks go through `borg_launch_bolt`,
//! which scores bolts, beams, balls and "dispels" at every target (and the
//! grids next to it), or `borg_launch_arc` for arcs and cones.

use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, DUNGEON_HGT, DUNGEON_WID};
use crate::borg_cave_util::{borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_danger::{borg_danger, borg_danger_one_kill};
use crate::borg_flow_kill::borg_race_name;
use crate::borg_flow_misc::borg_extract_dir;
use crate::borg_inventory::{borg_slot, borg_wield_slot};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, borg_queue_direction};
use crate::borg_item::{inven_wield, quiver_end, quiver_start};
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_item_use::{
    borg_activate_dragon, borg_activate_failure, borg_activate_item, borg_activate_ring,
    borg_aim_wand, borg_equips_dragon, borg_equips_item, borg_equips_ring, borg_equips_rod,
    borg_equips_staff_fail, borg_use_staff, borg_zap_rod,
};
use crate::borg_magic::{
    borg_get_spell_power, borg_spell, borg_spell_fail, borg_spell_legal, borg_spell_legal_fail,
    borg_spell_okay, borg_spell_okay_fail,
};
use crate::borg_projection::{
    borg_distance, borg_inc_motion, borg_los, borg_offset_projectable, borg_projectable_pure,
    borg_target,
};
use crate::borg_update::Detect;
use crate::engine;
use crate::borg_headers::borg_danger_h::*;
use crate::borg_headers::borg_fight_attack_h::*;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_mon_race_flags_h::*;
use crate::headers::list_mon_spells_h::*;
use crate::headers::list_options_h::OPT_birth_randarts;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_FLOOR, FEAT_MAGMA, FEAT_NONE, FEAT_OPEN, FEAT_PASS_RUBBLE, FEAT_PERM,
};
use crate::headers::list_tvals_h::{
    TV_BOOTS, TV_FLASK, TV_POTION, TV_RING, TV_ROD, TV_WAND,
};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::track_r::bolt_targets::{Check as BoltCheck, Score as BoltScore};
use crate::track_r::{bolt_target_check, bolt_target_score};
use crate::track_r::combat::{
    AmmoChoice, AttackRoll, AttackWait, CombatChoice, CombatDomain, CombatSelection, MeleeDamage, MeleeHit, MeleePriority,
    ManaReserves, MeleeScore, MeleeSlays, MeleeTarget, NetherTarget, ProjectilePriority, ProjectileRule, RangedTarget, SpellCost,
    WaitDecision, WaitEffect, WaitEffects,
};
use crate::track_r::device_attack::{Check as DeviceCheck, Score as DeviceScore};
use crate::track_r::effects::{observe_combat_scores, Effect, OrderedPairs};
use crate::track_r::projectile_control::{Check as ControlCheck, Reduction};
use crate::track_r::{projectile_control_check as check_control, projectile_control_reduction};
use crate::track_r::projectile_path::{Collateral, Miss, Unmapped};
use crate::track_r::{projectile_miss, projectile_stopped_score, projectile_unmapped};
use crate::track_r::{device_attack_check, device_attack_score};
use crate::track_r::special_melee::{Blows, Check as SpecialMelee};
use crate::track_r::{special_melee_check as check_special_melee, special_melee_blows};
use crate::track_r::spell_attack::{AreaSpellCost, Caster, Check as SpellCheck, Primary, Profile};
use crate::track_r::{area_spell_cost, spell_attack_check, spell_attack_failure, spell_attack_profile};

/// The module's globals (borg-fight-attack.c).
pub struct FightAttackState {
    /// `successful_target`: zero is "haven't shot", positive is "good to
    /// shoot current target", negative is "shot and missed", -12 and lower
    /// is "do not shoot".
    pub successful_target: i32,
    /// `target_closest`
    pub target_closest: i32,
    /// `borg_tp_other_n`: the monsters in the line of a Teleport Other
    pub tp_other_n: i16,
    /// `borg_tp_other_x`
    pub tp_other_x: [u8; 255],
    /// `borg_tp_other_y`
    pub tp_other_y: [u8; 255],
    /// `borg_tp_other_index`
    pub tp_other_index: [i32; 255],
}

impl Default for FightAttackState {
    fn default() -> Self {
        FightAttackState {
            successful_target: 0,
            target_closest: 0,
            tp_other_n: 0,
            tp_other_x: [0; 255],
            tp_other_y: [0; 255],
            tp_other_index: [0; 255],
        }
    }
}

/// `BTH_PLUS_ADJ` (player-calcs.h)
const BTH_PLUS_ADJ: i32 = 3;
/// `GOAL_KILL` (borg.h)
const GOAL_KILL: i16 = 1;
/// `BORG_OKAY` (borg-cave.h grid info bit).
const BORG_OKAY: u16 = 0x08;
/// `BORG_VIEW` (borg-cave.h grid info bit).
const BORG_VIEW: u16 = 0x20;

/* Player classes (`CLASS_*`, class.txt order). */
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;
const CLASS_ROGUE: i32 = 6;
const CLASS_RANGER: i32 = 7;

/// A literal key (`borg_keypress('5')` etc.).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `I2D(dir)`: the key of a direction.
fn i2d(dir: i32) -> keycode_t {
    (dir + i32::from(b'0')) as keycode_t
}

/// `borg.trait[i]`
fn tr(st: &BorgState, i: u32) -> i32 {
    st.borg.tr(i)
}

/// `borg.avoidance` (promoted to `int`).
fn avoid(st: &BorgState) -> i32 {
    i32::from(st.borg.avoidance)
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `borg_simulate` (borg-trait.c)
fn simulating(st: &mut BorgState) -> bool {
    st.traits.simulate
}

/// A copy of `borg_grids[y][x]`.
fn grid(st: &BorgState, x: i32, y: i32) -> BorgGrid {
    *st.cave.grid(x, y)
}

/// `z_info->max_range`
fn max_range() -> i32 {
    i32::from(engine::z_info().max_range)
}

/// `kill->r_idx >= z_info->r_max - 1` ("player ghosts").
fn is_ghost(r_idx: u16) -> bool {
    i32::from(r_idx) >= i32::from(engine::z_info().r_max) - 1
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf(r_idx: u16, flag: u32) -> bool {
    engine::race_flag_has(usize::from(r_idx), flag)
}

/// `rsf_has(r_info[r_idx].spell_flags, flag)`
fn rsf(r_idx: u16, flag: u32) -> bool {
    engine::flag_has(&engine::race(usize::from(r_idx)).spell_flags, flag as i32)
}

/// `r_ptr->friends || r_ptr->friends_base`
fn has_friends(r_idx: u16) -> bool {
    let r = engine::race(usize::from(r_idx));
    !r.friends.is_null() || !r.friends_base.is_null()
}

/// `strstr(hay, needle) != NULL` on C strings.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// The bytes of an item's `desc` (up to its NUL, `%s`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// "No firing while blind, confused, or hallucinating"
fn cant_aim(st: &BorgState) -> bool {
    tr(st, BI_ISBLIND) != 0 || tr(st, BI_ISCONFUSED) != 0 || tr(st, BI_ISIMAGE) != 0
}

/// "Paranoia": `borg_simulate && randint0(100) < pct` (the RNG is drawn
/// only while simulating).
fn paranoia(st: &mut BorgState, pct: i32) -> bool {
    simulating(st) && roll_attack_skip(pct)
}

fn roll_attack_skip(threshold: i32) -> bool {
    let draw = engine::randint0(100);
    crate::track_r::observe(Effect::AttackRoll { draw, threshold });
    crate::track_r::attack_roll(AttackRoll { draw, threshold }, native_attack_roll)
}

fn native_attack_roll(roll: AttackRoll) -> bool {
    roll.draw < roll.threshold
}

/// `borg_danger_one_kill(borg.c.y, borg.c.x, c, i, true, full)`
fn danger_one_here(st: &mut BorgState, c: i32, i: i32, full_damage: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger_one_kill(st, y, x, c, i, true, full_damage)
}

/// `borg_danger(borg.c.y, borg.c.x, c, average, false)`
fn danger_here(st: &mut BorgState, c: i32, average: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, y, x, c, average, false)
}

/// `distance(borg.c, loc(x, y))`
fn dist_to(st: &BorgState, x: i32, y: i32) -> i32 {
    engine::distance(st.borg.c, loc { x, y })
}

/// The "power" of a monster, promoted to `int`.
fn power(st: &BorgState, i: usize) -> i32 {
    i32::from(st.kills.kills[i].power)
}

/// Record monster `i` in the Teleport Other list (`borg_tp_other_*`).
/// Panics past the 255 entries, where C writes past the arrays.
fn tp_other_add(st: &mut BorgState, i: i32) {
    let pos = st.kills.kills[i as usize].pos;
    let fa = &mut st.fight_attack;
    let n = fa.tp_other_n as usize;
    fa.tp_other_index[n] = i;
    fa.tp_other_y[n] = pos.y as u8;
    fa.tp_other_x[n] = pos.x as u8;
    fa.tp_other_n = fa.tp_other_n.wrapping_add(1);
}

/// The summoner test (`rsf_has(.., RSF_S_*) || ...`); `hi_dragon` adds
/// `RSF_S_HI_DRAGON`, which the melee version leaves out.
fn is_summoner(r_idx: u16, hi_dragon: bool) -> bool {
    rsf(r_idx, RSF_S_KIN)
        || rsf(r_idx, RSF_S_HI_DEMON)
        || rsf(r_idx, RSF_S_MONSTER)
        || rsf(r_idx, RSF_S_MONSTERS)
        || rsf(r_idx, RSF_S_ANIMAL)
        || rsf(r_idx, RSF_S_SPIDER)
        || rsf(r_idx, RSF_S_HOUND)
        || rsf(r_idx, RSF_S_HYDRA)
        || rsf(r_idx, RSF_S_AINU)
        || rsf(r_idx, RSF_S_DEMON)
        || rsf(r_idx, RSF_S_UNDEAD)
        || rsf(r_idx, RSF_S_DRAGON)
        || (hi_dragon && rsf(r_idx, RSF_S_HI_DRAGON))
        || rsf(r_idx, RSF_S_HI_UNDEAD)
        || rsf(r_idx, RSF_S_WRAITH)
        || rsf(r_idx, RSF_S_UNIQUE)
}

/// The monster-blow effect names and values (`monblow[]`), with C's NULL
/// end entry.
const MONBLOW: [(Option<&[u8]>, u32); 31] = [
    (Some(b"NONE"), MONBLOW_NONE),
    (Some(b"HURT"), MONBLOW_HURT),
    (Some(b"POISON"), MONBLOW_POISON),
    (Some(b"DISENCHANT"), MONBLOW_DISENCHANT),
    (Some(b"DRAIN_CHARGES"), MONBLOW_DRAIN_CHARGES),
    (Some(b"EAT_GOLD"), MONBLOW_EAT_GOLD),
    (Some(b"EAT_ITEM"), MONBLOW_EAT_ITEM),
    (Some(b"EAT_FOOD"), MONBLOW_EAT_FOOD),
    (Some(b"EAT_LIGHT"), MONBLOW_EAT_LIGHT),
    (Some(b"ACID"), MONBLOW_ACID),
    (Some(b"ELEC"), MONBLOW_ELEC),
    (Some(b"FIRE"), MONBLOW_FIRE),
    (Some(b"COLD"), MONBLOW_COLD),
    (Some(b"BLIND"), MONBLOW_BLIND),
    (Some(b"CONFUSE"), MONBLOW_CONFUSE),
    (Some(b"TERRIFY"), MONBLOW_TERRIFY),
    (Some(b"PARALYZE"), MONBLOW_PARALYZE),
    (Some(b"LOSE_STR"), MONBLOW_LOSE_STR),
    (Some(b"LOSE_INT"), MONBLOW_LOSE_INT),
    (Some(b"LOSE_WIS"), MONBLOW_LOSE_WIS),
    (Some(b"LOSE_DEX"), MONBLOW_LOSE_DEX),
    (Some(b"LOSE_CON"), MONBLOW_LOSE_CON),
    (Some(b"LOSE_ALL"), MONBLOW_LOSE_ALL),
    (Some(b"SHATTER"), MONBLOW_SHATTER),
    (Some(b"EXP_10"), MONBLOW_EXP_10),
    (Some(b"EXP_20"), MONBLOW_EXP_20),
    (Some(b"EXP_40"), MONBLOW_EXP_40),
    (Some(b"EXP_80"), MONBLOW_EXP_80),
    (Some(b"HALLU"), MONBLOW_HALLU),
    (Some(b"BLACK_BREATH"), MONBLOW_BLACK_BREATH),
    (None, MONBLOW_NONE),
];

/// What effect does a blow from a monster have? (`borg_mon_blow_effect`)
///
/// *HACK* must match code in mon-blows.c. The search stops before the
/// NULL end entry, so an unknown name gives `MONBLOW_NONE`.
pub fn borg_mon_blow_effect(name: &[u8]) -> i32 {
    for (n, val) in &MONBLOW[..MONBLOW.len() - 1] {
        let n = n.expect("borg_mon_blow_effect: only the end entry is NULL");
        if name == n {
            return *val as i32;
        }
    }
    MONBLOW_NONE as i32
}

/// Guess how much damage a physical attack will do to a monster
/// (`borg_thrust_damage_one`).
///
/// The C consumer made this non-static for its improvement unit I-001
/// (better-borg-c `4.2.6-impact-v10`): `borg_caution()`'s
/// `borg_adjacent_kill_in_one_blow()` needs the melee damage of a full
/// round against a tracked kill.
pub fn borg_thrust_damage_one(st: &BorgState, i: i32) -> i32 {
    /* Examine current weapon */
    let item = &st.items.items[inven_wield() as usize];

    /* Monster record */
    let kill = &st.kills.kills[i as usize];

    /* Monster race */
    let r = kill.r_idx;

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }
    let r_ptr = engine::race(usize::from(r));

    let dice = i32::from(item.dd);
    let sides = i32::from(item.ds);

    /* here is the place for slays and such */
    let lesser = (tr(st, BI_WS_ANIMAL) != 0 && rf(r, RF_ANIMAL)) || (tr(st, BI_WS_EVIL) != 0 && rf(r, RF_EVIL));
    let slay_or_brand = (tr(st, BI_WS_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(st, BI_WS_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(st, BI_WS_ORC) != 0 && rf(r, RF_ORC))
        || (tr(st, BI_WS_TROLL) != 0 && rf(r, RF_TROLL))
        || (tr(st, BI_WS_GIANT) != 0 && rf(r, RF_GIANT))
        || (tr(st, BI_WS_DRAGON) != 0 && rf(r, RF_DRAGON))
        || (tr(st, BI_WB_ACID) != 0 && !rf(r, RF_IM_ACID))
        || (tr(st, BI_WB_FIRE) != 0 && !rf(r, RF_IM_FIRE))
        || (tr(st, BI_WB_COLD) != 0 && !rf(r, RF_IM_COLD))
        || (tr(st, BI_WB_POIS) != 0 && !rf(r, RF_IM_POIS))
        || (tr(st, BI_WB_ELEC) != 0 && !rf(r, RF_IM_ELEC));
    let greater = (tr(st, BI_WK_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(st, BI_WK_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(st, BI_WK_DRAGON) != 0 && rf(r, RF_DRAGON));

    let damage = MeleeDamage {
        dice,
        sides,
        slays: MeleeSlays { lesser, slay_or_brand, greater },
        weapon_bonus: i32::from(item.to_d),
        player_bonus: tr(st, BI_TODAM),
        blows: tr(st, BI_BLOWS),
    };
    let damage = crate::track_r::melee_damage(damage, native_melee_damage);
    let hit = MeleeHit {
        damage,
        skill: tr(st, BI_THN),
        player_to_hit: tr(st, BI_TOHIT),
        weapon_to_hit: i32::from(item.to_h),
        armor: r_ptr.ac,
        experienced: tr(st, BI_CLEVEL) > 15,
        caster_with_mana: (tr(st, BI_CLASS) == CLASS_MAGE || tr(st, BI_CLASS) == CLASS_NECROMANCER)
            && tr(st, BI_CURSP) > 1,
    };
    let damage = crate::track_r::melee_hit(hit, native_melee_hit);
    let priority = MeleePriority {
        damage,
        // A monster can still be alive at zero HP.
        cap: (!rf(r, RF_UNIQUE)).then(|| monster_damage_cap(kill.power)),
        prefer_casting: (tr(st, BI_CLASS) == CLASS_MAGE || tr(st, BI_CLASS) == CLASS_NECROMANCER)
            && tr(st, BI_MAXCLEVEL) < 40
            && tr(st, BI_CURSP) > 1,
        dungeon_unique: rf(r, RF_UNIQUE) && tr(st, BI_CDEPTH) >= 1,
        town_unique_below_level_five: (rf(r, RF_UNIQUE) && tr(st, BI_CDEPTH) == 0)
            .then(|| tr(st, BI_CLEVEL) < 5),
        breeder: rf(r, RF_MULTIPLY),
        summoner: is_summoner(r, false),
        questor: rf(r, RF_QUESTOR),
    };
    crate::track_r::melee_priority(priority, native_melee_priority)
}

fn native_melee_priority(input: MeleePriority) -> i32 {
    let mut damage = input.damage;
    if let Some(cap) = input.cap {
        damage = damage.min(cap);
    }
    if input.prefer_casting {
        damage = (damage * 8 / 10) + 1;
    }
    if input.dungeon_unique {
        damage += damage * 5;
    }
    if let Some(below_level_five) = input.town_unique_below_level_five {
        damage = damage * 2 / 3;
        if below_level_five {
            damage = 0;
        }
    }
    if input.breeder {
        damage = damage * 3 / 2;
    }
    if input.summoner {
        damage += (damage * 3) / 2;
    }
    if input.questor {
        damage += damage * 5;
    }
    damage
}

fn native_melee_damage(input: MeleeDamage) -> i32 {
    let mut damage = input.dice * (input.sides + 1) / 2;
    let mut multiplier = 1;
    if input.slays.lesser {
        multiplier = 2;
    }
    if input.slays.slay_or_brand {
        multiplier = 3;
    }
    if input.slays.greater {
        multiplier = 5;
    }
    damage *= multiplier;
    damage += input.weapon_bonus;
    damage += input.player_bonus;
    damage *= input.blows;
    damage
}

fn native_melee_hit(input: MeleeHit) -> i32 {
    let mut damage = input.damage;
    let mut chance = input.skill + ((input.player_to_hit + input.weapon_to_hit) * 3);
    if chance < (input.armor * 3 / 4) * 8 / 10 {
        damage = 0;
    }
    chance = chance.clamp(5, 95);
    if input.experienced {
        chance += 10;
    }
    if input.caster_with_mana {
        chance -= 10;
    }
    damage = damage * chance / 100;
    if damage <= 0 { 1 } else { damage }
}

/// The usual melee target scoring of thrust-like attacks: for an adjacent
/// (or reachable) monster with damage `d` at `(x, y)`, `None` to skip it
/// ("hard" sleeping monsters, sleeping town monsters), else the damage
/// plus the danger bonus.
fn melee_score(st: &mut BorgState, k: i32, x: i32, y: i32, d: i32) -> Option<i32> {
    /* Avoid waking most "hard" sleeping monsters */
    if !st.kills.kills[k as usize].awake && d <= power(st, k as usize) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, y, x, 1, k, true, true);

        if p > avoid(st) * 2 {
            return None;
        }
    }

    /* Ignore sleeping town monsters */
    if tr(st, BI_CDEPTH) == 0 && !st.kills.kills[k as usize].awake {
        return None;
    }

    /* Calculate "danger" to player */
    let danger = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    let input = MeleeScore {
        damage: d,
        danger,
        partial_at_high_level: d <= power(st, k as usize) && tr(st, BI_MAXCLEVEL) > 15,
    };
    Some(crate::track_r::melee_score(input, native_melee_score))
}

fn native_melee_score(input: MeleeScore) -> i32 {
    let mut danger = input.danger;
    if input.partial_at_high_level {
        danger /= 10;
    }
    input.damage + danger
}

fn native_melee_target(input: MeleeTarget) -> bool {
    if let Some(previous) = input.previous {
        if input.score < previous {
            return false;
        }
    }
    true
}

/// Simulate/Apply the optimal result of making a physical attack
/// (`borg_attack_aux_thrust`).
fn borg_attack_aux_thrust(st: &mut BorgState) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Too afraid to attack */
    if tr(st, BI_ISAFRAID) != 0 || tr(st, BI_CRSFEAR) != 0 {
        return 0;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        // FORK: reject stale targets on the player's square, matching C.
        // Queuing +5 there aborts play (docs/c-bugs.md section 54).
        if borg_distance(st.borg.c.y, st.borg.c.x, y, x) != 1 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(st, x, y).kill);

        /* Calculate "average" damage */
        let d = borg_thrust_damage_one(st, k);

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(st.kills.kills[k as usize].r_idx) {
            continue;
        }

        let Some(d) = melee_score(st, k, x, y, d) else {
            continue;
        };

        /* Ignore lower damage */
        let target = MeleeTarget { previous: (b_i >= 0).then_some(b_d), score: d };
        if !crate::track_r::melee_target(target, native_melee_target) {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return b_d;
    }

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.g.x = tx;
    st.borg.goal.g.y = ty;

    let g = st.borg.goal.g;
    let kill = st.kills.kills[usize::from(grid(st, g.x, g.y).kill)];

    /* Note */
    let mut m = b"# Facing ".to_vec();
    m.extend_from_slice(borg_race_name(i32::from(kill.r_idx)).to_bytes());
    m.extend_from_slice(format!(" at ({},{}) who has {} Hit Points.", g.y, g.x, kill.power).as_bytes());
    borg_note_bytes(st, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(st, &m);

    /* Get a direction for attacking */
    let dir = borg_extract_dir(st.borg.c.y, st.borg.c.x, g.y, g.x);

    /* Attack the grid */
    borg_keypress(st, key(b'+'));
    borg_keypress(st, i2d(dir));

    /* Success */
    b_d
}

/// The best brand/slay multiplier of an object (or of the player's
/// temporary brands and slays for an empty slot) against a race
/// (`borg_best_mult`, adapted from player_attack.c make_ranged_shot()).
fn borg_best_mult(obj: &borg_item, r_idx: u16) -> i32 {
    let flags = &engine::race(usize::from(r_idx)).flags;
    let mut max_mult = 1;

    /* Brands */
    for i in 1..i32::from(engine::z_info().brand_max) {
        let (resist_flag, vuln_flag, multiplier) = engine::brand_resist_vuln_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Brand is on an object */
            if !obj.brands[i as usize] {
                continue;
            }
        } else {
            /* Temporary brand */
            if !engine::player_has_temporary_brand(i) {
                continue;
            }
        }

        /* Is the monster vulnerable? */
        if !engine::flag_has(flags, resist_flag) {
            let mut mult = multiplier;
            if vuln_flag != 0 && engine::flag_has(flags, vuln_flag) {
                mult *= 2;
            }
            max_mult = mult.max(max_mult);
        }
    }

    /* Slays */
    for i in 1..i32::from(engine::z_info().slay_max) {
        let (race_flag, multiplier) = engine::slay_race_flag_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Slay is on an object */
            if obj.slays[i as usize] == 0 {
                continue;
            }
        } else {
            /* Temporary slay */
            if !engine::player_has_temporary_slay(i) {
                continue;
            }
        }

        if engine::flag_has(flags, race_flag) {
            max_mult = multiplier.max(max_mult);
        }
    }
    max_mult
}

/// `strchr("Egv", c)` with C's `char` conversion of the wide `d_char`
/// (the terminating NUL matches too).
fn strchr_egv(d_char: i32) -> bool {
    let c = d_char as u8;
    c == 0 || b"Egv".contains(&c)
}

/// The "out of commission" spells (confuse, scare, slow, sleep): the level
/// test shared by all of them.
fn too_high_level(st: &BorgState, level: i16) -> bool {
    let player = tr(st, BI_CLEVEL);
    let monster = i32::from(level);
    let native_max = if player < 13 { 10 } else { ((player - 10) / 4) * 3 + 10 };
    check_control(ControlCheck::Level { player, monster }, monster > native_max)
}

/// Which borg-trait.c spell flag a "put out of commission" simulation sets.
#[derive(Clone, Copy)]
enum SpellFlag {
    Confuse,
    FearMon,
    Slow,
    Sleep,
    SleepII,
    Crush,
}

/// `borg_<flag>_spell = v` (borg-trait.c globals).
fn set_flag(st: &mut BorgState, f: SpellFlag, v: bool) {
    match f {
        SpellFlag::Confuse => st.traits.confuse_spell = v,
        SpellFlag::FearMon => st.traits.fear_mon_spell = v,
        SpellFlag::Slow => st.traits.slow_spell = v,
        SpellFlag::Sleep => st.traits.sleep_spell = v,
        SpellFlag::SleepII => st.traits.sleep_spell_ii = v,
        SpellFlag::Crush => st.traits.crush_spell = v,
    }
}

/// The danger of monster `i` without and with the spell flag `f`, as C:
/// `flag = false; p1 = ...; [afraid bonus]; flag = true; p2 = ...;
/// flag = false; dam = p1 - p2`.
fn commission_value(st: &mut BorgState, i: i32, f: SpellFlag, afraid_bonus: bool) -> i32 {
    set_flag(st, f, false);
    let before = danger_one_here(st, 1, i, true);
    let afraid_at_low_level = afraid_bonus && st.kills.kills[i as usize].afraid && tr(st, BI_CLEVEL) <= 10;
    set_flag(st, f, true);
    let after = danger_one_here(st, 1, i, true);
    set_flag(st, f, false);
    let native_before = if afraid_at_low_level { before + 20 } else { before };
    projectile_control_reduction(Reduction { before, after, afraid_at_low_level }, native_before - after)
}

/// Guess how much damage a spell attack will do to a monster
/// (`borg_launch_damage_one`).
///
/// We only handle the "standard" damage types.
///
/// We are paranoid about monster resistances
///
/// He tends to waste all of his arrows on a monsters immediately adjacent
/// to him.  Then he has no arrows for the rest of the level.  We will
/// decrease the damage if the monster is adjacent and we are getting low
/// on missiles.
///
/// We will also decrease the value of the missile attack on breeders or
/// high clevel borgs town scumming.
fn borg_launch_damage_one(st: &mut BorgState, i: i32, mut dam: i32, typ: i32, ammo_location: i32) -> i32 {
    let mut borg_use_missile = false;
    let mut vault_grids = 0;
    let mut gold_eater = false;

    /* Monster record */
    let kill = st.kills.kills[i as usize];
    let r = kill.r_idx;

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }

    /* Monster race */
    let r_ptr = engine::race(usize::from(r));

    /* How far away is the target? */
    let cur_dis = engine::distance(st.borg.c, kill.pos);

    /* Calculation our chance of hitting.  Player bonuses, Bow bonuses, Ammo
     * Bonuses */
    let bow = st.items.items[(inven_wield() + 1) as usize];
    let ammo = st.items.items[ammo_location as usize];
    let bonus = tr(st, BI_TOHIT) + i32::from(bow.to_h) + i32::from(ammo.to_h);
    let chance = tr(st, BI_THB) + (bonus * BTH_PLUS_ADJ);
    let armor = r_ptr.ac + cur_dis;

    /* Very quickly look for gold eating monsters */
    for k in 0..4 {
        /* gold eater */
        if let Some(blow) = blow_effect_name(usize::from(r), k) {
            if borg_mon_blow_effect(blow) == MONBLOW_EAT_GOLD as i32 {
                gold_eater = true;
            }
        }
    }

    /* Analyze the damage type */
    match typ as u32 {
        /* Magic Missile */
        BORG_ATTACK_MISSILE => {}

        BORG_ATTACK_ARROW => {
            let bow_multiplier = borg_best_mult(&bow, r);
            let rule = ProjectileRule::Arrow {
                multiplier: bow_multiplier.max(borg_best_mult(&ammo, r)),
                point_blank_nonunique: cur_dis == 1 && !rf(r, RF_UNIQUE),
                chance,
                armor,
            };
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        BORG_ATTACK_MANA => {
            let boost = st.borg.near.unique != 0
                && st.borg.has[st.item_val.kv_potion_restore_mana as usize] > 3;
            dam = crate::track_r::projectile_damage(ProjectileRule::DoubleIf(boost), dam, native_projectile_damage);
        }

        /* Meteor -- powerful magic missile */
        BORG_ATTACK_METEOR => {}

        BORG_ATTACK_ACID | BORG_ATTACK_ELEC | BORG_ATTACK_FIRE | BORG_ATTACK_COLD
        | BORG_ATTACK_POIS | BORG_ATTACK_ICE => {
            let (immunity, vulnerability) = match typ as u32 {
                BORG_ATTACK_ACID => (RF_IM_ACID, None),
                BORG_ATTACK_ELEC => (RF_IM_ELEC, None),
                BORG_ATTACK_FIRE => (RF_IM_FIRE, Some(RF_HURT_FIRE)),
                BORG_ATTACK_COLD => (RF_IM_COLD, Some(RF_HURT_COLD)),
                BORG_ATTACK_POIS => (RF_IM_POIS, None),
                _ => (RF_IM_COLD, None),
            };
            let rule = ProjectileRule::Element {
                immune: rf(r, immunity),
                vulnerable: vulnerability.is_some_and(|flag| rf(r, flag)),
            };
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        BORG_ATTACK_HOLY_ORB => {
            let rule = ProjectileRule::DoubleIf(rf(r, RF_EVIL));
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        BORG_ATTACK_DISP_UNDEAD | BORG_ATTACK_DISP_SPIRITS | BORG_ATTACK_DISP_EVIL
        | BORG_ATTACK_DRAIN_LIFE | BORG_ATTACK_HOLY_WORD | BORG_ATTACK_LIGHT_WEAK => {
            let applies = match typ as u32 {
                BORG_ATTACK_DISP_UNDEAD => rf(r, RF_UNDEAD),
                BORG_ATTACK_DISP_SPIRITS => rf(r, RF_SPIRIT),
                BORG_ATTACK_DISP_EVIL | BORG_ATTACK_HOLY_WORD => rf(r, RF_EVIL),
                BORG_ATTACK_DRAIN_LIFE => !(rf(r, RF_NONLIVING) || rf(r, RF_UNDEAD)),
                _ => rf(r, RF_HURT_LIGHT),
            };
            dam = crate::track_r::projectile_damage(ProjectileRule::DamageIf(applies), dam, native_projectile_damage);
        }

        BORG_ATTACK_OLD_DRAIN => {
            let adjacent = engine::distance(st.borg.c, kill.pos) == 1;
            let immune = rf(r, RF_UNDEAD) || rf(r, RF_DEMON) || strchr_egv(r_ptr.d_char);
            dam = crate::track_r::projectile_damage(ProjectileRule::OldDrain { adjacent, immune }, dam, native_projectile_damage);
        }

        BORG_ATTACK_KILL_WALL => {
            dam = crate::track_r::projectile_damage(
                ProjectileRule::DamageIf(rf(r, RF_HURT_ROCK)), dam, native_projectile_damage,
            );
        }

        BORG_ATTACK_NETHER => {
            let target = if rf(r, RF_UNDEAD) { NetherTarget::Undead }
                else if rsf(r, RSF_BR_NETH) { NetherTarget::BreathesNether }
                else if rf(r, RF_EVIL) { NetherTarget::Evil }
                else { NetherTarget::Other };
            dam = crate::track_r::projectile_damage(ProjectileRule::Nether(target), dam, native_projectile_damage);
        }

        BORG_ATTACK_CHAOS => {
            let resists = rsf(r, RSF_BR_CHAO);
            let unique = rf(r, RF_UNIQUE);
            dam = crate::track_r::projectile_damage(ProjectileRule::Chaos { resists, unique }, dam, native_projectile_damage);
        }

        BORG_ATTACK_CONFU => {
            dam = crate::track_r::projectile_damage(
                ProjectileRule::DamageIf(!rf(r, RF_NO_CONF)), dam, native_projectile_damage,
            );
        }

        BORG_ATTACK_GRAVITY | BORG_ATTACK_SHARD | BORG_ATTACK_SOUND | BORG_ATTACK_PLASMA |
        BORG_ATTACK_DISEN | BORG_ATTACK_NEXUS | BORG_ATTACK_FORCE | BORG_ATTACK_INERTIA |
        BORG_ATTACK_TIME | BORG_ATTACK_LIGHT | BORG_ATTACK_DARK | BORG_ATTACK_WATER => {
            let flag = match typ as u32 {
                BORG_ATTACK_GRAVITY => RSF_BR_GRAV,
                BORG_ATTACK_SHARD => RSF_BR_SHAR,
                BORG_ATTACK_SOUND => RSF_BR_SOUN,
                BORG_ATTACK_PLASMA => RSF_BR_PLAS,
                BORG_ATTACK_DISEN => RSF_BR_DISE,
                BORG_ATTACK_NEXUS => RSF_BR_NEXU,
                BORG_ATTACK_FORCE => RSF_BR_WALL,
                BORG_ATTACK_INERTIA => RSF_BR_INER,
                BORG_ATTACK_TIME => RSF_BR_TIME,
                BORG_ATTACK_LIGHT => RSF_BR_LIGHT,
                BORG_ATTACK_DARK => RSF_BR_DARK,
                _ => RSF_BA_WATE,
            };
            let rule = ProjectileRule::BreathResistance {
                resists: rsf(r, flag),
                water: typ as u32 == BORG_ATTACK_WATER,
            };
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        /* Various */
        BORG_ATTACK_OLD_HEAL
        | BORG_ATTACK_OLD_CLONE
        | BORG_ATTACK_OLD_SPEED
        | BORG_ATTACK_DARK_WEAK
        | BORG_ATTACK_KILL_DOOR
        | BORG_ATTACK_KILL_TRAP
        | BORG_ATTACK_MAKE_WALL
        | BORG_ATTACK_MAKE_DOOR
        | BORG_ATTACK_MAKE_TRAP
        | BORG_ATTACK_AWAY_UNDEAD
        | BORG_ATTACK_TURN_EVIL => {
            dam = 0;
        }

        /* These spells which put the monster out of commission, we
         * look at the danger of the monster prior to and after being
         * put out of commission.  The difference is the damage.
         * The following factors are considered when we
         * consider the spell:
         *
         * 1. Is it already comprised by that spell?
         * 2. Is it compromised by another spell?
         * 3. Does it resist the modality?
         * 4. Will it make it's savings throw better than half the time?
         * 5. We generally ignore these spells for breeders.
         *
         * The spell sleep II and sanctuary have a special consideration
         * since the monsters must be adjacent to the player.
         */
        BORG_ATTACK_AWAY_ALL => {
            /* Teleport Other works differently.  Basically the borg
             * will keep a list of all the monsters in the line of
             * fire.  Then when he checks the danger, he will not
             * include those monsters.
             */

            /* try not to teleport away uniques. These are the guys you are
             * trying to kill! */
            if rf(r, RF_UNIQUE) {
                if kill.injury >= 60 {
                    /* This unique is low on HP, finish it off */
                    dam = -9999;
                } else if st.borg.status.anti_summon {
                    /* I am sitting pretty in an AS-Corridor */
                    dam = -9999;
                } else if dam > avoid(st) * 13 / 10 && tr(st, BI_CDEPTH) <= 98 {
                    /* If this unique is causing the danger, get rid of it */
                    tp_other_add(st, i);
                } else if st.borg.near.unique >= 2 && st.borg.near.unique <= 8 {
                    /* If fighting multiple uniques, get rid of one */
                    tp_other_add(st, i);
                } else if tr(st, BI_CLASS) == CLASS_MAGE && engine::distance(st.borg.c, kill.pos) <= 2 {
                    /* Unique is adjacent to Borg */
                    tp_other_add(st, i);
                } else if st.borg.status.vault {
                    /* Unique in a vault, get rid of it, clean vault */
                    /* Scan grids adjacent to monster */
                    for ii in 0..8 {
                        let x = kill.pos.x + i32::from(engine::ddx_ddd(ii));
                        let y = kill.pos.y + i32::from(engine::ddy_ddd(ii));

                        /* Access the grid */
                        let ag = grid(st, x, y);

                        /* Skip unknown grids (important) */
                        if u32::from(ag.feat) == FEAT_NONE {
                            continue;
                        }

                        /* Count adjacent Permas */
                        if u32::from(ag.feat) == FEAT_PERM {
                            vault_grids += 1;
                        }
                    }

                    /* Near enough perma grids? */
                    if vault_grids >= 2 {
                        /* get rid of unique next to perma grids */
                        tp_other_add(st, i);
                    }
                } else {
                    dam = -999;
                }
            } else {
                /* not a unique: get rid of this non-unique by storing his
                 * info */
                tp_other_add(st, i);
            }
        }

        /* This teleport away is used to teleport away all monsters
         * as the borg goes through his special attacks.
         */
        BORG_ATTACK_AWAY_ALL_MORGOTH => {
            /* Mostly no damage */
            dam = 0;

            /* If its touching a glyph grid, nail it. */
            for j in 0..8 {
                let y2 = kill.pos.y + i32::from(engine::ddy_ddd(j));
                let x2 = kill.pos.x + i32::from(engine::ddx_ddd(j));

                /* If its touching a glyph grid, nail it. */
                if grid(st, x2, y2).glyph {
                    /* get rid of this one by storing his info */
                    tp_other_add(st, i);
                    dam = 300;
                }
            }

            /* If the borg is not in a good position, do it */
            if st.borg.near.morgoth && !st.borg.morgoth_position {
                /* get rid of this one by storing his info */
                tp_other_add(st, i);
                dam = 100;
            }

            /* If the borg does not have enough Mana to attack this
             * round and cast Teleport Away next round, then do it now.
             */
            if tr(st, BI_CURSP) <= 35 {
                /* get rid of this unique by storing his info */
                tp_other_add(st, i);
                dam = 150;
            }
        }

        /* This BORG_ATTACK_ is hacked to work for Mass Genocide.  Since
         * we cannot mass gen uniques.
         */
        BORG_ATTACK_DISP_ALL => {
            if rf(r, RF_UNIQUE) {
                dam = 0;
            } else {
                dam = danger_one_here(st, 1, i, true);
            }
        }

        BORG_ATTACK_OLD_CONF | BORG_ATTACK_TURN_ALL | BORG_ATTACK_OLD_SLOW |
        BORG_ATTACK_OLD_SLEEP | BORG_ATTACK_SLEEP_EVIL => {
            let slowed = i32::from(kill.speed) < r_ptr.speed - 5;
            let (flag, blocked) = match typ as u32 {
                BORG_ATTACK_OLD_CONF => (SpellFlag::Confuse, rf(r, RF_NO_CONF) || rf(r, RF_MULTIPLY)),
                BORG_ATTACK_TURN_ALL => (SpellFlag::FearMon, !slowed && rf(r, RF_NO_FEAR)),
                BORG_ATTACK_OLD_SLOW => (SpellFlag::Slow, false),
                _ => (SpellFlag::Sleep, rf(r, RF_NO_SLEEP) || (!rf(r, RF_EVIL) && typ as u32 == BORG_ATTACK_SLEEP_EVIL)),
            };
            let high_level = !blocked && !slowed && !kill.confused && kill.awake && too_high_level(st, kill.level);
            let ready = check_control(
                ControlCheck::Ready { blocked, slowed, confused: kill.confused, awake: kill.awake, high_level },
                !(blocked || slowed || kill.confused || !kill.awake || high_level),
            );
            dam = if !ready { 0 }
                else if rf(r, RF_UNIQUE) { -999 }
                else { commission_value(st, i, flag, true) };
        }

        BORG_ATTACK_OLD_POLY => {
            dam = 0;
            if !too_high_level(st, kill.level) {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = danger_one_here(st, 2, i, true);
                    /* don't bother unless he is a scary monster */
                    let avoidance = avoid(st);
                    if !check_control(
                        ControlCheck::Polymorph { danger: dam, avoidance, afraid: kill.afraid },
                        !(dam < avoidance * 2 && !kill.afraid),
                    ) {
                        dam = 0;
                    }
                }
            }
        }

        BORG_ATTACK_TURN_UNDEAD => {
            dam = 0;
            if rf(r, RF_UNDEAD) {
                let slowed = i32::from(kill.speed) < r_ptr.speed - 5;
                let player = if !kill.confused && !slowed && kill.awake { tr(st, BI_CLEVEL) } else { 0 };
                let monster = i32::from(kill.level);
                if check_control(
                    ControlCheck::TurnUndead { confused: kill.confused, slowed, awake: kill.awake, monster, player },
                    !(kill.confused || slowed || !kill.awake || monster > player - 5),
                ) {
                    dam = commission_value(st, i, SpellFlag::FearMon, false);
                }
            }
        }

        /* Banishment-- cast when in extreme danger (checked in borg_defense). */
        BORG_ATTACK_AWAY_EVIL => {
            if rf(r, RF_EVIL) {
                /* try not teleport away uniques. */
                if rf(r, RF_UNIQUE) {
                    /* Banish ones with escorts */
                    if has_friends(r) {
                        dam = 0;
                    } else {
                        /* try not Banish non escorted uniques */
                        dam = -500;
                    }
                } else {
                    /* damage is the danger of the baddie */
                    dam = danger_one_here(st, 1, i, true);
                }
            } else {
                dam = 0;
            }
        }

        BORG_ATTACK_TAP_UNLIFE => {
            let undead = rf(r, RF_UNDEAD);
            // The donor subtracts current spell points from themselves.
            let mana_drained = if undead { tr(st, BI_CURSP) - tr(st, BI_CURSP) } else { 0 };
            let rule = ProjectileRule::TapUnlife { undead, mana_drained, target_hp: i32::from(kill.power) };
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        BORG_ATTACK_CURSE => {
            let rule = ProjectileRule::Curse { level: tr(st, BI_CLEVEL), injury: i32::from(kill.injury) };
            dam = crate::track_r::projectile_damage(rule, dam, native_projectile_damage);
        }

        BORG_ATTACK_ELEC_STRIKE => {
            let reaches = !rf(r, RF_IM_ELEC)
                && borg_projectable_pure(st, st.borg.c.y, st.borg.c.x, kill.pos.y, kill.pos.x);
            dam = crate::track_r::projectile_damage(ProjectileRule::DamageIf(reaches), dam, native_projectile_damage);
        }

        _ => {}
    }

    /* use Missiles on certain types of monsters */
    if tr(st, BI_CDEPTH) >= 1
        && (borg_danger_one_kill(st, kill.pos.y, kill.pos.x, 1, i, true, true) > avoid(st) * 2 / 10
            || (has_friends(r) /* monster has friends*/
                && i32::from(kill.level) >= tr(st, BI_CLEVEL) - 5/* close levels */)
            || kill.ranged_attack != 0 /* monster has a ranged attack */
            || rf(r, RF_UNIQUE)
            || rf(r, RF_MULTIPLY)
            || gold_eater /* Monster can steal gold */
            || rf(r, RF_NEVER_MOVE) /* monster never moves */
            || tr(st, BI_CLEVEL) <= 20/* stil very weak */)
    {
        borg_use_missile = true;
    }

    /* Return Damage as pure danger of the monster */
    if typ as u32 == BORG_ATTACK_AWAY_ALL
        || typ as u32 == BORG_ATTACK_AWAY_EVIL
        || typ as u32 == BORG_ATTACK_AWAY_ALL_MORGOTH
    {
        return dam;
    }

    let priority = ProjectilePriority {
        damage: dam,
        nonunique_cap: (!rf(r, RF_UNIQUE)).then(|| monster_damage_cap(kill.power)),
        player_depth: tr(st, BI_CDEPTH),
        player_level: tr(st, BI_CLEVEL),
        breeder: rf(r, RF_MULTIPLY),
        summoner: is_summoner(r, true),
        questor: rf(r, RF_QUESTOR),
        conserve_arrow: typ as u32 == BORG_ATTACK_ARROW && !borg_use_missile,
    };
    crate::track_r::projectile_priority(priority, native_projectile_priority)
}

fn native_projectile_priority(input: ProjectilePriority) -> i32 {
    let mut damage = input.damage;
    if let Some(cap) = input.nonunique_cap {
        damage = damage.min(cap);
    }
    if input.nonunique_cap.is_none() && input.player_depth >= 1 {
        damage *= 3;
    }
    if input.nonunique_cap.is_none() && input.player_depth == 0 {
        damage = damage * 2 / 3;
        if input.player_level < 5 {
            damage = 0;
        }
    }
    if input.breeder {
        damage = damage * 3 / 2;
    }
    if input.summoner {
        damage += (damage * 3) / 2;
    }
    if input.questor {
        damage += damage * 9;
    }
    if input.conserve_arrow {
        damage = 0;
    }
    damage
}

fn native_projectile_damage(rule: ProjectileRule, mut damage: i32) -> i32 {
    match rule {
        ProjectileRule::Arrow { multiplier, point_blank_nonunique, chance, armor } => {
            damage *= multiplier;
            if point_blank_nonunique {
                damage /= 5;
            }
            if chance < armor * 8 / 10 {
                damage = 0;
            }
        }
        ProjectileRule::Element { immune, vulnerable } => {
            if immune {
                damage = 0;
            }
            if vulnerable {
                damage *= 2;
            }
        }
        ProjectileRule::DoubleIf(applies) => {
            if applies {
                damage *= 2;
            }
        }
        ProjectileRule::DamageIf(applies) => {
            if !applies {
                damage = 0;
            }
        }
        ProjectileRule::OldDrain { adjacent, immune } => {
            if adjacent { damage /= 5; }
            if immune { damage = 0; }
        }
        ProjectileRule::Nether(target) => match target {
            NetherTarget::Undead => damage = 0,
            NetherTarget::BreathesNether => { damage *= 3; damage /= 9; }
            NetherTarget::Evil => damage /= 2,
            NetherTarget::Other => {}
        },
        ProjectileRule::Chaos { resists, unique } => {
            if resists { damage *= 3; damage /= 9; }
            if !unique { damage = -999; }
        }
        ProjectileRule::BreathResistance { resists, water } => {
            if resists { damage *= 3; damage /= 9; }
            if water { damage /= 2; }
        }
        ProjectileRule::TapUnlife { undead, mana_drained, target_hp } => {
            if !undead { damage = 0; }
            else if mana_drained < target_hp { damage = target_hp - mana_drained; }
        }
        ProjectileRule::Curse { level, injury } => damage = ((level / 12) * ((50 + injury) + 1)) / 2,
    }
    damage
}

/// `r_ptr->blow[k].effect ? r_ptr->blow[k].effect->name : NULL` for the
/// gold-eater scan (blows past the race's last one have no effect).
fn blow_effect_name(r_idx: usize, k: usize) -> Option<&'static [u8]> {
    engine::race_blow_effect_name(r_idx, k)
}

/// Simulate / Invoke the launching of a bolt at a monster
/// (`borg_launch_bolt_aux_hack`).
fn borg_launch_bolt_aux_hack(st: &mut BorgState, i: i32, dam: i32, typ: i32, ammo_location: i32) -> i32 {
    let mut walls = 0;
    let mut unknown = 0;

    /* Monster */
    let kill = st.kills.kills[i as usize];
    let r = kill.r_idx;

    /* Skip dead monsters */
    if r == 0 {
        return 0;
    }

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }

    /* Require current knowledge */
    let age = borg_timer(st, kill.when);
    if !bolt_target_check(BoltCheck::Recent(age), age <= 2) {
        return 0;
    }

    /* Acquire location */
    let x = kill.pos.x;
    let y = kill.pos.y;

    /* Acquire the grid */
    let ag = grid(st, x, y);

    /* Never shoot walls/doors */
    if !borg_cave_floor_grid(&ag) {
        return 0;
    }

    /* dont shoot at ghosts if not on known floor grid */
    let feat = u32::from(ag.feat);
    let passes_walls = rf(r, RF_PASS_WALL);
    let open_floor = matches!(feat, FEAT_FLOOR | FEAT_OPEN | FEAT_BROKEN);
    if !bolt_target_check(
        BoltCheck::KnownPhasingTerrain { passes_walls, open_floor, trap: ag.trap },
        !passes_walls || open_floor || ag.trap,
    ) {
        return 0;
    }

    /* dont shoot at ghosts in walls, not perfect */
    if rf(r, RF_PASS_WALL) {
        /* if 2 walls and 1 unknown skip this monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let ag = grid(st, kill.pos.x + o_x, kill.pos.y + o_y);
                let f = u32::from(ag.feat);

                if (FEAT_MAGMA..=FEAT_PERM).contains(&f) {
                    walls += 1;
                }
                if f == FEAT_NONE {
                    unknown += 1;
                }
            }
        }
        /* Is the ghost likely in a wall? */
        if bolt_target_check(BoltCheck::PhasingNeighbors { walls, unknown }, walls >= 2 && unknown >= 1) {
            return 0;
        }
    }

    /* Calculate damage */
    let d = borg_launch_damage_one(st, i, dam, typ, ammo_location);

    /* Return Damage, on Teleport Other, true damage is
     * calculated elsewhere */
    if typ as u32 == BORG_ATTACK_AWAY_ALL || typ as u32 == BORG_ATTACK_AWAY_ALL_MORGOTH {
        return d;
    }

    /* Return Damage as pure danger of the monster */
    if typ as u32 == BORG_ATTACK_AWAY_EVIL {
        return d;
    }

    /* Return 0 if the true damage (w/o the danger bonus) is 0 */
    if d <= 0 {
        return d;
    }

    /* Calculate danger (at the monster's grid: `x`, `y` are still the
     * monster's position, or its last neighbour for a ghost) */
    let (dy, dx) = if rf(r, RF_PASS_WALL) { (kill.pos.y + 1, kill.pos.x + 1) } else { (y, x) };
    let p2 = borg_danger_one_kill(st, dy, dx, 1, i, true, false);

    /* Avoid waking most "hard" sleeping monsters */
    let awake = kill.awake;
    let avoidance = if awake { 0 } else { avoid(st) };
    let hp = i32::from(kill.power);
    if bolt_target_check(
        BoltCheck::WakesDanger { awake, danger: p2, avoidance, damage: d, hp },
        !awake && p2 > avoidance / 2 && d <= hp,
    ) {
        return -999;
    }

    /* Ignore sleeping town monsters */
    let depth = tr(st, BI_CDEPTH);
    if bolt_target_check(BoltCheck::TownSleeper { depth, awake }, depth == 0 && !awake) {
        return 0;
    }

    /* Calculate "danger" to player */
    let p1 = danger_one_here(st, 1, i, false);

    /* Vanilla counts equal damage as lethal, the patched profile needs more. */
    let equal_hp_is_lethal = cfg!(feature = "vanilla-angband");
    let score = BoltScore { damage: d, danger: p1, hp, equal_hp_is_lethal };
    let native = if d > hp || (equal_hp_is_lethal && d == hp) { d * 2 } else { d };
    bolt_target_score(score, native + p1)
}

/// Upstream caps estimates at twice the tracked HP, including at zero HP.
fn monster_damage_cap(power: i16) -> i32 {
    let hp = if cfg!(feature = "vanilla-angband") { power } else { power.max(1) };
    i32::from(hp) * 2
}

/// Determine the penalty for destroying stuff by launching a spell at it
/// (`borg_launch_destroy_stuff`).
fn borg_launch_destroy_stuff(st: &BorgState, ag: &BorgGrid, typ: i32) -> i32 {
    let take = &st.takes.takes[usize::from(ag.take)];
    let k_ptr = engine::kind(take.kidx as usize);
    let iv = &st.item_val;

    let (input, native) = match (typ as u32, k_ptr.tval as u32) {
        (BORG_ATTACK_ACID | BORG_ATTACK_FIRE, TV_BOOTS) => {
            (Collateral::Boots { aware: k_ptr.aware }, if k_ptr.aware { 0 } else { 20 })
        }
        (BORG_ATTACK_ELEC, TV_RING) => {
            let aware = k_ptr.aware;
            let speed = aware && k_ptr.sval == iv.sv_ring_speed;
            let native = if !aware { 20 } else if speed { 2000 } else { 0 };
            (Collateral::Ring { aware, speed }, native)
        }
        (BORG_ATTACK_COLD, TV_POTION) => {
            let need = &st.borg.need_statgain;
            let important = !k_ptr.aware
                || k_ptr.sval == iv.sv_potion_healing
                || k_ptr.sval == iv.sv_potion_star_healing
                || k_ptr.sval == iv.sv_potion_life
                || (k_ptr.sval == iv.sv_potion_inc_str && need[STAT_STR as usize])
                || (k_ptr.sval == iv.sv_potion_inc_int && need[STAT_INT as usize])
                || (k_ptr.sval == iv.sv_potion_inc_wis && need[STAT_WIS as usize])
                || (k_ptr.sval == iv.sv_potion_inc_dex && need[STAT_DEX as usize])
                || (k_ptr.sval == iv.sv_potion_inc_con && need[STAT_CON as usize]);
            (Collateral::Potion { important }, if important { 2000 } else { 20 })
        }
        _ => (Collateral::Unexposed, 0),
    };
    crate::track_r::projectile_collateral(input, native)
}

/// The "stop here" result of the path scans: beams (`rad == -1`) and
/// "dispels" (`rad == 10`) keep what they collected, everything else
/// scores 0.
fn path_stop(rad: i32, n: i32) -> i32 {
    projectile_stopped_score(rad, n, if rad != -1 && rad != 10 { 0 } else { n })
}

/// "Stop at unseen walls / we just shot and missed": with
/// `successful_target < 0` the shot is skipped (a miss of -12 or worse is
/// forgotten, so only one round is skipped). `true` = stop.
fn missed_before(st: &mut BorgState) -> bool {
    let previous = st.fight_attack.successful_target;
    let native = if previous < 0 {
        if previous <= -12 { Miss::SkipAndForget } else { Miss::Skip }
    } else {
        Miss::Continue
    };
    let result = projectile_miss(previous, native);
    if result == Miss::SkipAndForget {
        st.fight_attack.successful_target = 0;
    }
    result != Miss::Continue
}

/// "if this area has been magic mapped, ok to shoot in the dark" is
/// false: no wall detection in the four panels around `(q_x, q_y)` and
/// the region's fear below `avoidance / 20` (C's `&&` order).
fn not_mapped(st: &BorgState, q_x: i32, q_y: i32) -> bool {
    let detected = st.update.detect(Detect::Wall, q_y, q_x)
        || st.update.detect(Detect::Wall, q_y, q_x + 1)
        || st.update.detect(Detect::Wall, q_y + 1, q_x)
        || st.update.detect(Detect::Wall, q_y + 1, q_x + 1);
    let (fear, avoidance) = if detected {
        (0, 0)
    } else {
        let fear = i32::from(st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize]);
        (fear, avoid(st))
    };
    projectile_unmapped(Unmapped { detected, fear, avoidance }, !detected && fear < avoidance / 20)
}

/// Determine the "reward" of launching a beam/bolt/ball at a location
/// (`borg_launch_bolt_at_location`).
///
/// An "unreachable" location always has zero reward.
///
/// Basically, we sum the "rewards" of doing the appropriate amount of
/// damage to each of the "affected" monsters.
#[allow(clippy::too_many_arguments)]
fn borg_launch_bolt_at_location(
    st: &mut BorgState,
    y: i32,
    x: i32,
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !engine::square_in_bounds_fully(x, y) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(st, x2, y2).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = engine::race(usize::from(kill_r)).light;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);

        /* Bounds Check */
        if !engine::square_in_bounds_fully(x, y) {
            break;
        }

        /* Get the grid of the pathway */
        let ag = grid(st, x, y);

        /* Stop at walls */
        /* note if beam, this is the end of the beam */
        /* dispel spells act like beams (sort of) */
        if !borg_cave_floor_grid(&ag) || u32::from(ag.feat) == FEAT_PASS_RUBBLE {
            return path_stop(rad, n);
        }

        /* Collect damage (bolts/beams) */
        if rad <= 0 {
            n += borg_launch_bolt_aux_hack(st, i32::from(ag.kill), dam, typ, ammo_location);
        }

        /* Check for arrival at "final target" */
        /* except beams, which keep going. */
        if rad != -1 && (x == x2 && y == y2) {
            break;
        }

        /* Stop bolts at monsters  */
        if rad == 0 && ag.kill != 0 {
            return n;
        }

        /* The missile path can be complicated.  There are several checks
         * which need to be made.  First we assume that we targeting
         * a monster.  That monster could be known from either sight or
         * ESP.  If the entire pathway from us to the monster is known,
         * then there is no concern.  But if the borg is shooting through
         * unknown grids, then there is a concern when he has ESP; without
         * ESP he would not see that monster if the unknown grids
         * contained walls or closed doors.
         *
         * 1.  ESP Inactive
         *   A.  No Infravision
         *       -Then the monster must be in a lit grid. OK to shoot
         *   B.  Yes Infravision
         *       -Then the monster must be projectable()  OK to shoot
         * 2.  ESP Active
         *   A. No Infravision
         *       -Then the monster could be in a lit grid.  Try to shoot
         *       -Or I detect it with ESP and it's not projectable().
         *   B.  Yes Infravision
         *       -Then the monster could be projectable()
         *       -Or I detect it with ESP and it's not projectable().
         *   -In the cases of ESP Active, the borg will test fire a missile.
         *    Then wait for a 'painful ouch' from the monster.
         *
         * Low level borgs will not take the shot unless they have
         * a clean and known pathway.  Borgs over a certain clevel,
         * will attempt the shot and listen for the 'ouch' response
         * to know that the clear.  If no 'Ouch' is heard, then the
         * borg will assume there is a wall in the way.  Exception to
         * this is with arrows.  Arrows can miss the target or fall
         * fall short, in which case no 'ouch' is heard.  So the borg
         * allowed to miss two shots with arrows/bolts/thrown objects.
         */

        /* dont do the check if esp */
        if tr(st, BI_ESP) == 0 {
            /* Check the missile path--no Infra, no HAS_LIGHT */
            if tr(st, BI_INFRA) <= 0 && r_light <= 0 {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(st) {
                return path_stop(rad, n);
            }
        } else {
            /* I do have ESP */
            /* if this area has been magic mapped,
             * ok to shoot in the dark
             */
            if not_mapped(st, q_x, q_y) {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
                /* Stop at unseen walls */
                /* We just shot and missed, this is our next shot */
                if missed_before(st) {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(st) {
                return path_stop(rad, n);
            }
        }
        dist += 1;
    }

    /* Bolt/Beam attack */
    if rad <= 0 {
        return n;
    }

    /* Excessive distance */
    if dist >= max {
        return 0;
    }

    /* Check monsters and objects in blast radius */
    for ry in (y2 - rad)..=(y2 + rad) {
        for rx in (x2 - rad)..=(x2 + rad) {
            /* Bounds check */
            if !engine::square_in_bounds(rx, ry) {
                continue;
            }

            /* Get the grid */
            let ag = grid(st, rx, ry);

            /* Check distance */
            let mut r = borg_distance(y2, x2, ry, rx);

            /* Maximal distance */
            if r > rad {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(st, y2, x2, ry, rx) {
                continue;
            }

            /*  dispel spells should hurt the same no matter the rad: make r= y
             * and x */
            if rad == 10 {
                r = 0;
            }

            /* Collect damage, lowered by distance */
            n += borg_launch_bolt_aux_hack(st, i32::from(ag.kill), dam / (r + 1), typ, ammo_location);

            /* probable damage int was just changed by b_l_b_a_h*/

            /* check destroyed stuff. */
            let ag = grid(st, rx, ry);
            if ag.take != 0 && st.takes.takes[usize::from(ag.take)].kidx != 0 {
                n -= borg_launch_destroy_stuff(st, &ag, typ);
            }
        }
    }

    /* Result */
    n
}

/// Simulate/Apply the optimal result of launching a beam/bolt/ball
/// (`borg_launch_bolt`).
///
/// Note that "beams" have a "rad" of "-1", "bolts" have a "rad" of "0",
/// and "balls" have a "rad" of "2" or "3", depending on "blast radius".
///  dispel spells have a rad  of 10
pub fn borg_launch_bolt(st: &mut BorgState, rad: i32, dam: i32, typ: i32, max: i32, ammo_location: i32) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_n: i32 = -1;
    let mut b_o_y = 0;
    let mut b_o_x = 0;
    let mut b_d = max_range();

    /* Examine possible destinations */

    /* This will allow the borg to target places adjacent to a monster
     * in order to exploit and abuse a feature of the game.  Whereas,
     * the borg, while targeting a monster will not score d/t walls, he
     * could land a successful hit by targeting adjacent to the monster.
     * For example:
     * ######################
     * #####....@......######
     * ############Px........
     * ######################
     * In order to hit the P, the borg must target the x and not the P.
     *
     */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (ty, tx) = st.flow.temp_at(i as usize);

        /* Consider each adjacent spot to and on top of the monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let x = tx + o_x;
                let y = ty + o_y;

                /* Reset Teleport Other variables */
                st.fight_attack.tp_other_n = 0;
                let mut n = 0;

                /* Bounds check */
                if !engine::square_in_bounds(x, y) {
                    continue;
                }

                /* Remember how far away the monster is */
                let d = dist_to(st, tx, ty);

                /* Skip certain types of Offset attacks */
                if (x != tx || y != ty) && typ as u32 == BORG_ATTACK_AWAY_ALL {
                    continue;
                }

                /* Skip places that are out of range */
                if dist_to(st, x, y) > max {
                    continue;
                }

                /* Consider it if its a ball spell or right on top of it */
                if (rad >= 2 && u32::from(grid(st, x, y).feat) != FEAT_NONE) || (y == ty && x == tx) {
                    n = borg_launch_bolt_at_location(st, y, x, rad, dam, typ, max, ammo_location);
                }

                /* Teleport Other is now considered */
                if typ as u32 == BORG_ATTACK_AWAY_ALL && n > 0 {
                    /* Consider danger with certain monsters removed
                     * from the danger check.  They were removed from the list
                     * of considered monsters (borg_tp_other array)
                     */
                    n = danger_here(st, 1, true);

                    /* since this is the danger after monster removal */
                    /* and dam for tel away is the previous danger */
                    /* we want the biggest reduction in danger */
                    n = dam - n;
                }

                /* Reset Teleport Other variables */
                st.fight_attack.tp_other_n = 0;

                /* Skip useless attacks */
                if n <= 0 {
                    continue;
                }

                /* The game forbids targeting the outside walls */
                if x == 0 || y == 0 || x == DUNGEON_WID - 1 || y == DUNGEON_HGT - 1 {
                    continue;
                }

                let target = RangedTarget {
                    has_target: b_i >= 0, score: n, distance: d, best_score: b_n, best_distance: b_d,
                };
                if !crate::track_r::ranged_target(target, native_ranged_target) {
                    continue;
                }

                /* Track it */
                b_i = i;
                b_n = n;
                b_o_y = o_y;
                b_o_x = o_x;
                b_d = d;
            }
        }
        i += 1;
    }
    if b_i == -1 {
        return 0;
    }

    /* Reset Teleport Other variables */
    st.fight_attack.tp_other_n = 0;

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.g.x = tx + b_o_x;
    st.borg.goal.g.y = ty + b_o_y;

    /* will need to add SINGLE COMBAT and COMMAND if those end up coded */
    let require_monster = typ as u32 == BORG_ATTACK_CURSE;

    /* Target the location */
    let g = st.borg.goal.g;
    let _ = borg_target(st, g, require_monster);

    /* Result */
    b_n
}

/// Determine the "reward" of launching an arc/spray/cone at a location
/// (`borg_launch_arc_at_location`).
///
/// This code is copied from borg_launch_bolt_at_location
/// both need to be optimized for shared code !FIX
fn borg_launch_arc_at_location(st: &mut BorgState, y: i32, x: i32, degrees: i32, dam: i32, typ: i32, max: i32) -> i32 {
    let mut path_grids = [loc { x: 0, y: 0 }; 256];

    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !engine::square_in_bounds_fully(x, y) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(st, x2, y2).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = engine::race(usize::from(kill_r)).light;

    /* starting square is always good */
    path_grids[0].x = x;
    path_grids[0].y = y;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);

        /* Bounds Check */
        if !engine::square_in_bounds_fully(x, y) {
            break;
        }

        let ag = grid(st, x, y);

        /* Stop at walls */
        /* note if beam, this is the end of the beam */
        /* dispel spells act like beams (sort of) */
        if !borg_cave_floor_grid(&ag) || u32::from(ag.feat) == FEAT_PASS_RUBBLE {
            break;
        }

        path_grids[dist as usize].x = x;
        path_grids[dist as usize].y = y;

        /* Check for arrival at "final target" */
        /* except beams, which keep going. */
        if x == x2 && y == y2 {
            break;
        }

        /* check unmapped squares */
        if u32::from(ag.feat) == FEAT_NONE {
            /* Check if we have ESP */
            if tr(st, BI_ESP) != 0 {
                /* no Infra, no HAS_LIGHT */
                if tr(st, BI_INFRA) <= 0 && r_light <= 0 {
                    break;
                }
            } else {
                /* no ESP */
                /* if this area has been magic mapped,
                 * ok to shoot in the dark
                 */
                if not_mapped(st, q_x, q_y) {
                    break;
                }
            }

            /* Stop if we missed previously */
            if missed_before(st) {
                /* reset the "miss" so only one shot is skipped  */
                break;
            }
        }
        dist += 1;
    }

    if dist < 21 {
        dist -= 1;
    } else {
        dist = 20;
    }

    /* Use angle comparison to delineate an arc. */

    /* reorient arc beam */
    let n1y = path_grids[dist as usize].y - y1 + 20;
    let n1x = path_grids[dist as usize].x - x1 + 20;

    /* Check monsters and objects in blast radius and on the arc */
    /* for an arc, blast radius starts at player */
    for ry in (y1 - max)..=(y1 + max) {
        for rx in (x1 - max)..=(x1 + max) {
            /* Bounds check */
            if !engine::square_in_bounds(rx, ry) {
                continue;
            }

            /* Get the grid */
            let ag = grid(st, rx, ry);

            /* Check distance */
            let r = borg_distance(y1, x1, ry, rx);

            /* Maximal distance */
            if r > max {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(st, y1, x1, ry, rx) {
                continue;
            }

            /* check on angle */
            /* Reorient current grid for table access. */
            let n2y = ry - y1 + 20;
            let n2x = rx - x1 + 20;

            /* Find the angular difference (/2) between the lines to
             * the end of the arc's center-line and to the current grid.
             */
            let rotate = 90 - i32::from(engine::get_angle_to_grid(n1y as usize, n1x as usize));
            let tmp = (i32::from(engine::get_angle_to_grid(n2y as usize, n2x as usize)) + rotate).abs() % 180;
            let diff = (90 - tmp).abs();

            /* If difference is greater then that allowed, skip it,
             * unless it's on the target path */
            if diff >= (degrees + 6) / 4 {
                continue;
            }

            if ag.kill != 0 {
                /* Collect damage, lowered by distance */
                n += borg_launch_bolt_aux_hack(st, i32::from(ag.kill), dam / (r + 1), typ, 0);
            }

            let ag = grid(st, rx, ry);
            if ag.take != 0 && st.takes.takes[usize::from(ag.take)].kidx != 0 {
                n -= borg_launch_destroy_stuff(st, &ag, typ);
            }
        }
    }

    /* Result */
    n
}

/// Simulate/Apply the optimal result of launching an arc/cone/spray
/// (`borg_launch_arc`).
fn borg_launch_arc(st: &mut BorgState, degrees: i32, dam: i32, typ: i32, mut max: i32) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_n: i32 = -1;

    /* (the offsets are never changed: arcs aim at the monster) */
    let b_o_y = 0;
    let b_o_x = 0;
    let mut b_d = max_range();

    if max > 20 {
        max = 20;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Remember how far away the monster is */
        let d = dist_to(st, x, y);

        /* Skip places that are out of range */
        if d > max {
            continue;
        }

        /* Consider it if its a ball spell or right on top of it */
        let n = borg_launch_arc_at_location(st, y, x, degrees, dam, typ, max);

        /* Skip useless attacks */
        if n <= 0 {
            continue;
        }

        let target = RangedTarget {
            has_target: b_i >= 0, score: n, distance: d, best_score: b_n, best_distance: b_d,
        };
        if !crate::track_r::ranged_target(target, native_ranged_target) {
            continue;
        }

        /* Track it */
        b_i = i - 1;
        b_n = n;
        b_d = d;
    }
    if b_i == -1 {
        return b_n;
    }

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.g.x = tx + b_o_x;
    st.borg.goal.g.y = ty + b_o_y;

    /* Target the location */
    let g = st.borg.goal.g;
    let _ = borg_target(st, g, false);

    /* Result */
    b_n
}

fn native_ranged_target(input: RangedTarget) -> bool {
    if input.has_target && input.score < input.best_score {
        return false;
    }
    if input.score == input.best_score && input.distance > input.best_distance {
        return false;
    }
    true
}

fn native_ammo_choice(input: AmmoChoice) -> bool {
    if input.score == input.best_score && input.value >= input.best_value {
        return false;
    }
    input.score >= input.best_score
}

/// Simulate/Apply the optimal result of launching a missile
/// (`borg_attack_aux_launch`).
///
/// When no missile is chosen (every `borg_launch_bolt` finds no target)
/// `b_k` stays -1 and nothing is used.
pub fn borg_attack_aux_launch(st: &mut BorgState) -> i32 {
    let mut b_n = 0;
    let mut b_k: i32 = -1;
    let mut b_v: i32 = -1;

    let bow = st.items.items[(inven_wield() + 1) as usize];

    /* skip if we don't have a bow */
    if bow.iqty == 0 {
        return 0;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(st) {
        return 0;
    }

    /* Scan the quiver */
    for k in quiver_start()..quiver_end() {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            break;
        }

        /* Skip missiles that don't match the bow */
        if i32::from(item.tval) != tr(st, BI_AMMO_TVAL) {
            continue;
        }

        /* Skip worthless missiles */
        if item.value <= 0 {
            continue;
        }

        /* Determine average damage */
        let mut d = i32::from(item.dd) * (i32::from(item.ds) + 1) / 2;
        d = d + i32::from(item.to_d) + i32::from(bow.to_d);
        d = d * tr(st, BI_AMMO_POWER) * tr(st, BI_SHOTS);

        let v = item.value;

        /* Boost the perceived damage on unID'd ones so he can get a quick
         * pseudoID on it */
        if borg_item_note_needs_id(st, &item) {
            d *= 99;
        }

        /* Paranoia */
        if d <= 0 {
            continue;
        }

        /* Choose optimal target of bolt */
        let power = 6 + 2 * tr(st, BI_AMMO_POWER);
        let n = borg_launch_bolt(st, 0, d, BORG_ATTACK_ARROW as i32, power, k);

        let ammo = AmmoChoice { score: n, value: v, best_score: b_n, best_value: b_v };
        if crate::track_r::ammo_choice(ammo, native_ammo_choice) {
            b_n = n;
            b_v = v;
            b_k = k;
        }
    }

    /* Nothing to use: no candidate missile was chosen, and b_n never goes
     * negative once initialized to zero (candidates only raise it). */
    if b_k < 0 {
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Do it */
    let mut m = b"# Firing missile '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(st, &m);

    /* Fire */
    borg_keypress(st, key(b'f'));

    /* Use the missile from the quiver */
    borg_keypress(st, ((b_k - quiver_start()) + i32::from(b'0')) as keycode_t);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -2;

    /* Value */
    b_n
}

/// Attempt to rest on the grid to allow the monster to approach me
/// (`borg_attack_aux_rest`). Make sure the monster does not have a ranged
/// attack and that I am inclined to attack him.
fn borg_attack_aux_rest(st: &mut BorgState) -> i32 {
    let wait = AttackWait::BeforeScan { waiting: simulating(st).then(|| st.borg.goal.waiting) };
    if crate::track_r::attack_wait(wait, native_attack_wait) == WaitDecision::Clear {
        st.borg.goal.waiting = false;
        crate::track_r::observe(Effect::ClearCombatWaiting(st.borg.goal.waiting));
        return 0;
    }

    let my_danger = danger_here(st, 1, false);

    /* Examine all the monsters */
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        let ok = 'check: {
            /* Skip dead monsters */
            if kill.r_idx == 0 {
                break 'check false;
            }

            /* "player ghosts" */
            if is_ghost(kill.r_idx) {
                break 'check false;
            }

            /* Distance components */
            let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
            let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

            /* Distance */
            let d = ax.max(ay);

            /* Minimal and maximal distance */
            if d != 2 {
                break 'check false;
            }

            /* Ranged Attacks, don't rest. */
            if kill.ranged_attack != 0 {
                break 'check false;
            }

            /* Skip the sleeping ones */
            if !kill.awake {
                break 'check false;
            }

            /* need to have seen it recently */
            if borg_timer(st, kill.when) > 10 {
                break 'check false;
            }

            /* Skip monsters that dont chase */
            if rf(kill.r_idx, RF_NEVER_MOVE) {
                break 'check false;
            }

            /* Monster better not be faster than me */
            if i32::from(kill.speed) - tr(st, BI_SPEED) >= 5 {
                break 'check false;
            }

            /* Monster can't have a status that prevents approach */
            if kill.afraid || kill.confused || kill.stunned {
                break 'check false;
            }

            /* Should be flowing towards the monster */
            if st.borg.goal.type_0 != GOAL_KILL || i32::from(st.flow.flow_y[0]) != kill.pos.y {
                break 'check false;
            }

            /* Cant have an obstacle between us */
            if !borg_los(st, st.borg.c.y, st.borg.c.x, kill.pos.y, kill.pos.x) {
                break 'check false;
            }

            /* Might be a little dangerous to just wait here */
            if my_danger > tr(st, BI_CURHP) {
                break 'check false;
            }

            true
        };
        if ok {
            break;
        }
        i += 1;
    }

    let wait = AttackWait::AfterScan {
        simulation: (i < i32::from(st.kills.nxt)).then(|| simulating(st)),
    };
    match crate::track_r::attack_wait(wait, native_attack_wait) {
        WaitDecision::Reject => 0,
        // A pre-scan decision here is already recorded as a mismatch.
        // Finish the replay without applying any wait effects.
        WaitDecision::Score | WaitDecision::Scan | WaitDecision::Clear => 1,
        WaitDecision::Execute => {
            let effects = crate::track_r::attack_wait_effects(native_wait_effects);
            for effect in effects.0 {
                match effect {
                    WaitEffect::QueueWait => {
                        borg_keypress(st, key(b','));
                    }
                    WaitEffect::NoteMonster => {
                        let mut note = b"# Waiting for monster '".to_vec();
                        note.extend_from_slice(engine::race_name(usize::from(st.kills.kills[i as usize].r_idx)));
                        note.extend_from_slice(b"' to approach.");
                        borg_note_bytes(st, &note);
                    }
                    WaitEffect::SetWaiting => st.borg.goal.waiting = true,
                }
                crate::track_r::observe(Effect::CombatWait(effect));
            }
            1
        }
    }
}

fn native_attack_wait(input: AttackWait) -> WaitDecision {
    match input {
        AttackWait::BeforeScan { waiting } => {
            if waiting == Some(true) { WaitDecision::Clear } else { WaitDecision::Scan }
        }
        AttackWait::AfterScan { simulation } => {
            if simulation.is_none() {
                return WaitDecision::Reject;
            }
            if simulation == Some(true) { WaitDecision::Score } else { WaitDecision::Execute }
        }
    }
}

fn native_wait_effects() -> WaitEffects {
    WaitEffects([WaitEffect::QueueWait, WaitEffect::NoteMonster, WaitEffect::SetWaiting])
}

/// Simulate/Apply the optimal result of throwing an object
/// (`borg_attack_aux_object`).
///
/// First choose the "best" object to throw, then check targets.
///
/// C has no `return` at the end (after the keys): the value of a real
/// call is whatever is left in the return register, but no caller uses
/// it (`borg_attack` ignores the result of the real call; so did the
/// munchkin attacks, removed with the mode in borg-rs#60).
/// Rust returns `b_n`, as the c2rust translation did.
fn borg_attack_aux_object(st: &mut BorgState) -> i32 {
    use crate::track_r::throwing::{Check as ThrowCheck, Score as ThrowScore};
    use crate::track_r::{throwing_check, throwing_score};

    // The shopping supply estimate is needed only for a throwable flask
    // while a fuel-burning lantern is worn. It is independent of the return
    // policy and reused within this evaluation.
    let mut supply_journey: Option<crate::borg_town_utility::Journey> = None;
    let mut b_k: i32 = -1;
    let mut b_d: i32 = -1;

    /* Scan the pack */
    for k in 0..i32::from(engine::z_info().pack_size) {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip my spell/prayer book */
        if engine::obj_kind_can_browse(item.kind as usize) {
            continue;
        }

        /* Skip "equipment" items (not ammo) */
        if borg_wield_slot(&item) >= 0 {
            continue;
        }

        let kind = engine::kind(item.kind as usize);
        let d = throwing_score(
            ThrowScore::AverageDamage { dice: kind.dd, sides: kind.ds },
            kind.dd * (kind.ds + 1) / 2,
        );
        let potion = u32::from(item.tval) == TV_POTION;
        let value = item.value;
        if !throwing_check(
            ThrowCheck::WorthThrowing { value, damage: d, potion },
            !(value > 100 && d < 5) && d > 0 && !potion,
        ) {
            continue;
        }

        /* Save last flasks for fuel, if needed */
        if u32::from(item.tval) == TV_FLASK {
            let light = st.items.items[(crate::borg_item::inven_wield() + 5) as usize];
            let lantern = u32::from(light.tval) == crate::headers::list_tvals_h::TV_LIGHT
                && i32::from(light.sval) == st.item_val.sv_light_lantern
                && !engine::flag_has(&light.flags, crate::headers::list_object_flags_h::OF_NO_FUEL as i32);
            let policy = st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
            let reserve = if policy && lantern {
                let journey = supply_journey.get_or_insert_with(||
                    crate::borg_town_utility::Journey::of(st));
                ((journey.turns - i64::from(light.timeout)).max(0) as u64)
                    .div_ceil(i64::from(item.pval).max(1) as u64) as i32
            } else { 0 };
            let fuel = tr(st, BI_AFUEL);
            let unique = st.borg.near.unique != 0;
            if throwing_check(
                ThrowCheck::ReserveOil { planned: policy, reserve, fuel, unique },
                oil_reserved(policy, reserve, fuel, unique),
            ) {
                continue;
            }
        }

        let device = u32::from(item.tval) == TV_WAND || u32::from(item.tval) == TV_ROD;
        if !throwing_check(
            ThrowCheck::BetterCandidate { device, best: (b_k >= 0).then_some(b_d), damage: d },
            !device && (b_k < 0 || d > b_d),
        ) {
            continue;
        }

        /* Track */
        b_k = k;
        b_d = d;

        /* (C also computes a throwing range here, `b_r`, which is never
         * used; it only reads `adj_str_blow`) */
        let _ = engine::adj_str_blow(tr(st, BI_STR_INDEX) as usize);
    }

    /* Nothing to use */
    if b_k < 0 {
        return 0;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(st) {
        return 0;
    }

    /* Choose optimal location */
    let ammo_power = tr(st, BI_AMMO_POWER);
    let power = throwing_score(ThrowScore::TargetRange(ammo_power), 6 + 2 * ammo_power);
    let b_n = borg_launch_bolt(st, 0, b_d, BORG_ATTACK_ARROW as i32, power, b_k);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Do it */
    let mut m = b"# Throwing painful object '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(st, &m);

    /* Fire */
    borg_keypress(st, key(b'v'));

    /* Use the object */
    borg_keypress(st, keycode_t::from(engine::all_letters_nohjkl(b_k)));

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -2;

    /* Value */
    b_n
}

/// The experimental supply model may stock oil for throwing with a torch.
/// Preserve the control's gate; reserve fuel only for a fuel-burning lantern
/// under the new policy. The unique-fight emergency exception stays intact.
fn oil_reserved(capability_policy: bool, required: i32, fuel: i32, unique: bool) -> bool {
    !unique && fuel <= if capability_policy { required } else { 1 } && (!capability_policy || required > 0)
}

fn spell_caster(class: i32) -> Caster {
    match class {
        CLASS_MAGE => Caster::Mage,
        CLASS_DRUID => Caster::Druid,
        CLASS_PRIEST => Caster::Priest,
        CLASS_NECROMANCER => Caster::Necromancer,
        CLASS_RANGER => Caster::Ranger,
        CLASS_ROGUE => Caster::Rogue,
        CLASS_PALADIN => Caster::Paladin,
        _ => Caster::Other,
    }
}

fn native_spell_profile(class: i32) -> Profile {
    let primary = match class {
        CLASS_DRUID => Primary::StinkingCloud,
        CLASS_PRIEST => Primary::OrbOfDraining,
        CLASS_NECROMANCER => Primary::NetherBolt,
        _ => Primary::MagicMissile,
    };
    let escape_mana = match class {
        CLASS_MAGE => 6,
        CLASS_RANGER => 22,
        CLASS_ROGUE | CLASS_PALADIN => 20,
        CLASS_PRIEST => 8,
        CLASS_NECROMANCER => 10,
        _ => 0,
    };
    Profile { primary, escape_mana }
}

fn attack_spell_profile(st: &BorgState) -> Profile {
    let class = tr(st, BI_CLASS);
    spell_attack_profile(spell_caster(class), native_spell_profile(class))
}

fn may_aim_attack(st: &BorgState) -> bool {
    spell_attack_check(
        SpellCheck::Aim {
            blind: tr(st, BI_ISBLIND) != 0,
            confused: tr(st, BI_ISCONFUSED) != 0,
            hallucinating: tr(st, BI_ISIMAGE) != 0,
        },
        !cant_aim(st),
    )
}

fn spell_hunger(st: &BorgState, herbal_curing: bool) -> bool {
    let food = tr(st, BI_FOOD);
    let weak = tr(st, BI_ISWEAK) != 0;
    spell_attack_check(SpellCheck::Hungry { food, weak }, food == 0 && weak)
        && (borg_spell_legal(st, REMOVE_HUNGER)
            || (herbal_curing && borg_spell_legal(st, HERBAL_CURING)))
}

/// Simulate/Apply the optimal result of using a "normal" attack spell
/// (`borg_attack_aux_spell_bolt`).
///
/// Take into account the failure rate of spells/objects/etc.  XXX XXX XXX
pub fn borg_attack_aux_spell_bolt(
    st: &mut BorgState,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
    is_arc: bool,
) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    let simulation = simulating(st);
    let class = tr(st, BI_CLASS);
    let level = tr(st, BI_CLEVEL);
    if spell_attack_check(
        SpellCheck::Roll { simulating: simulation, caster: spell_caster(class), level },
        simulation && class != CLASS_MAGE && class != CLASS_NECROMANCER && level <= 2,
    ) && roll_attack_skip(1) {
        return 0;
    }

    /* Not if low on food */
    if spell_hunger(st, true) {
        return 0;
    }

    /* Require ability (right now) */
    let unique = st.borg.near.unique != 0;
    let failure = spell_attack_failure(unique, if unique { 40 } else { 25 });
    if !borg_spell_okay_fail(st, spell, failure) {
        return 0;
    }

    /* Choose optimal location */
    let b_n = if is_arc {
        borg_launch_arc(st, rad, dam, typ, max_range)
    } else {
        borg_launch_bolt(st, rad, dam, typ, max_range, 0)
    };

    let profile = attack_spell_profile(st);
    let primary = match profile.primary {
        Primary::MagicMissile => MAGIC_MISSILE,
        Primary::StinkingCloud => STINKING_CLOUD,
        Primary::OrbOfDraining => ORB_OF_DRAINING,
        Primary::NetherBolt => NETHER_BOLT,
    };

    /* Weak casters rely on their primary spell until teleport is reliable. */
    if spell == primary {
        let reliable_teleport = borg_spell_legal_fail(st, TELEPORT_SELF, 15);
        let max_level = tr(st, BI_MAXCLEVEL);
        let simulation = simulating(st);
        if spell_attack_check(
            SpellCheck::PrimaryExemption { reliable_teleport, max_level, simulating: simulation },
            (!reliable_teleport || max_level <= 30) && simulation,
        ) {
            return b_n;
        }
    }

    let spell_power = borg_get_spell_power(st, spell);
    let ordinary = (spell != primary).then(|| ManaReserves {
        small_pool: tr(st, BI_MAXSP) < 50,
        below_half: tr(st, BI_CURSP) - spell_power < tr(st, BI_MAXSP) / 2,
        below_third: tr(st, BI_CURSP) - spell_power < tr(st, BI_MAXSP) / 3,
    });
    let cost = SpellCost {
        score: b_n,
        mana: spell_power,
        ordinary,
        uses_escape_reserve: tr(st, BI_MAXSP) > 30 && tr(st, BI_CURSP) - spell_power < profile.escape_mana,
    };
    let b_n = crate::track_r::spell_cost(cost, native_spell_cost);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Cast the spell */
    let _ = borg_spell(st, spell);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* Value */
    b_n
}

fn native_spell_cost(input: SpellCost) -> i32 {
    let mut score = input.score;
    if let Some(ordinary) = input.ordinary {
        score -= input.mana;
        if ordinary.small_pool && input.mana > score {
            score -= input.mana;
        }
        if ordinary.below_half {
            score -= input.mana * 3;
        }
        if ordinary.below_third {
            score -= input.mana * 5;
        }
    }
    if input.uses_escape_reserve {
        score -= input.mana * 750;
    }
    score
}

/// The same as `borg_attack_aux_spell_bolt` only in an emergency case:
/// the borg will enter negative mana casting this
/// (`borg_attack_aux_spell_bolt_reserve`).
fn borg_attack_aux_spell_bolt_reserve(
    st: &mut BorgState,
    spell: borg_spells,
    rad: i32,
    dam: i32,
    typ: i32,
    max_range: i32,
) -> i32 {
    let mut near_monsters = 0;

    /* Fake our Mana */
    let sv_mana = tr(st, BI_CURSP);

    /* Only Weak guys should try this */
    let level = tr(st, BI_CLEVEL);
    if !spell_attack_check(SpellCheck::BorrowLevel(level), level < 15) {
        return 0;
    }

    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Not if low on food */
    if spell_hunger(st, false) {
        return 0;
    }

    /* Must not have enough mana right now */
    if borg_spell_okay_fail(st, spell, 25) {
        return 0;
    }

    /* Must be dangerous */
    let danger = danger_here(st, 1, true);
    let avoidance = avoid(st);
    if !spell_attack_check(SpellCheck::BorrowDanger { danger, avoidance }, danger >= avoidance * 2) {
        return 0;
    }

    /* Find the monster */
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        /* Skip dead monsters */
        if kill.r_idx == 0 {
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
        if spell_attack_check(SpellCheck::Nearby(d), d < 7) {
            near_monsters += 1;

            /* If it has too many hp to be taken out with this */
            /* spell, don't bother trying */
            /* NOTE: the +4 is because the damage is toned down
            as an 'average damage' */
            let hp = i32::from(kill.power);
            let depth = tr(st, BI_CDEPTH);
            if !spell_attack_check(
                SpellCheck::BorrowTarget { hp, damage: dam, depth },
                hp <= dam + 4 && depth != 0,
            ) {
                return 0;
            }
        }
    }

    /* Should only be 1 near monster */
    if !spell_attack_check(SpellCheck::BorrowCount(near_monsters), near_monsters <= 1) {
        return 0;
    }

    /* Require ability (with faked mana) */
    st.borg.trait_[BI_CURSP as usize] = tr(st, BI_MAXSP);
    if !borg_spell_okay_fail(st, spell, 25) {
        /* Restore Mana */
        st.borg.trait_[BI_CURSP as usize] = sv_mana;
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt(st, rad, dam, typ, max_range, 0);

    /* return the value */
    if simulating(st) {
        /* Restore Mana */
        st.borg.trait_[BI_CURSP as usize] = sv_mana;
        return b_n;
    }

    /* Cast the spell with fake mana */
    st.borg.trait_[BI_CURSP as usize] = tr(st, BI_MAXSP);
    if borg_spell_fail(st, spell, 25) {
        /* Note the use of the emergency spell */
        borg_note(st, "# Emergency use of an Attack Spell.");

        /* verify use of spell */
        /* borg_keypress('y'); */
    }

    /* Use target */
    borg_queue_direction(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* restore true mana */
    st.borg.trait_[BI_CURSP as usize] = 0;

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of using a "dispel" attack spell
/// (`borg_attack_aux_spell_dispel`).
fn borg_attack_aux_spell_dispel(st: &mut BorgState, spell: borg_spells, dam: i32, typ: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Not if low on food */
    if spell_hunger(st, true) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Require ability */
    if !borg_spell_okay_fail(st, spell, 25) {
        return 0;
    }

    /* Choose optimal location--radius defined as 10 */
    let score = borg_launch_bolt(st, 10, dam, typ, max_range(), 0);
    let mana = borg_get_spell_power(st, spell);
    let remaining = tr(st, BI_CURSP) - mana;
    let max_mana = tr(st, BI_MAXSP);
    let below_half = remaining < max_mana / 2;
    let below_third = remaining < max_mana / 3;
    let escape_mana = attack_spell_profile(st).escape_mana;
    let cost = SpellCost {
        score,
        mana,
        ordinary: Some(ManaReserves { small_pool: false, below_half, below_third }),
        uses_escape_reserve: max_mana > 30 && remaining < escape_mana,
    };
    let b_n = crate::track_r::spell_cost(cost, native_spell_cost);

    /* Never tap if we previously missed a tap. */
    let target = st.fight_attack.target_closest;
    let tap_unlife = BORG_ATTACK_TAP_UNLIFE as i32 == typ;
    if spell_attack_check(
        SpellCheck::MissedTap { target, tap_unlife, score: b_n },
        target < 0 && tap_unlife && b_n > 0,
    ) {
        st.fight_attack.target_closest = 0;
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Cast the prayer */
    let _ = borg_spell(st, spell);

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of using a "dispel" staff
/// (`borg_attack_aux_staff_dispel`): dispel evil, power, holiness.
/// Genocide handled later.
fn borg_attack_aux_staff_dispel(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* look for the staff */
    if !borg_equips_staff_fail(st, sval) {
        return 0;
    }

    /* Choose optimal location--radius defined as 10 */
    let value = borg_launch_bolt(st, rad, dam, typ, max_range(), 0);

    /* Big Penalize charge usage */
    let b_n = device_attack_score(DeviceScore::Staff(value), value - 50);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Cast the prayer */
    let _ = borg_use_staff(st, sval);

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of using a "normal" attack rod
/// (`borg_attack_aux_rod_bolt`).
fn borg_attack_aux_rod_bolt(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Not likely to be successful in the activation */
    let failure = borg_activate_failure(st, TV_ROD as i32, sval);
    if !device_attack_check(DeviceCheck::DeviceFailure(failure), failure <= 500) {
        return 0;
    }

    /* Look for that rod */
    if !borg_equips_rod(st, sval) {
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt(st, rad, dam, typ, max_range(), 0);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Zap the rod */
    let _ = borg_zap_rod(st, sval);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* Value */
    b_n
}

/// `borg_keypress('b' + selection)` for a breath choice (`selection` is
/// -1 for none).
fn select_effect(st: &mut BorgState, selection: i32) {
    if selection != -1 {
        borg_keypress(st, (i32::from(b'b') + selection) as keycode_t);
    }
}

/// Simulate/Apply the optimal result of using a "normal" attack wand
/// (`borg_attack_aux_wand_bolt`).
fn borg_attack_aux_wand_bolt(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Dont use wands in town, charges are too spendy */
    let depth = tr(st, BI_CDEPTH);
    if !device_attack_check(DeviceCheck::WandDepth(depth), depth != 0) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Look for that wand */
    let i = borg_slot(st, TV_WAND as i32, sval);

    /* None available */
    if i < 0 {
        return 0;
    }

    /* No charges */
    let charges = i32::from(st.items.items[i as usize].pval);
    if !device_attack_check(DeviceCheck::Charges(charges), charges != 0) {
        return 0;
    }

    /* Not likely to be successful in the activation */
    let failure = borg_activate_failure(st, TV_WAND as i32, sval);
    if !device_attack_check(DeviceCheck::DeviceFailure(failure), failure <= 500) {
        return 0;
    }

    /* Choose optimal location */
    let value = borg_launch_bolt(st, rad, dam, typ, max_range(), 0);

    /* Penalize charge usage */
    let level = tr(st, BI_CLEVEL);
    let mut b_n = device_attack_score(
        DeviceScore::Wand { value, level },
        if level > 5 { value - 5 } else { value },
    );

    /* Wands of wonder are used in last ditch efforts.  They behave
     * randomly, so the best use of them is an emergency.  I have seen
     * borgs die from hill orcs with fully charged wonder wands.  Odds
     * are he could have taken the orcs with the wand.  So use them in
     * an emergency after all the borg_caution() steps have failed
     */
    if sval == st.item_val.sv_wand_wonder {
        /* check the danger */
        if b_n > 0 && {
            let danger = danger_here(st, 1, true);
            let avoidance = avoid(st);
            device_attack_check(DeviceCheck::WonderDanger { danger, avoidance }, danger >= avoidance * 7 / 10)
        } {
            /* make the wand appear deadly */
            b_n = 999;

            /* note the use of the wand in the emergency */
            borg_note(st, "# Emergency use of a Wand of Wonder.");
        } else {
            b_n = 0;
        }
    }

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Aim the wand */
    let _ = borg_aim_wand(st, sval);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /*  select the correct effect */
    select_effect(st, selection);

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of using an un-id'd wand or rod
/// (`borg_attack_aux_wand_bolt_unknown`, `borg_attack_aux_rod_bolt_unknown`):
/// the same code with the tval, the "tried" test (rods), the command key
/// and the `trying_unknown` flag (wands).
fn borg_attack_aux_bolt_unknown(st: &mut BorgState, dam: i32, typ: i32, rod: bool) -> i32 {
    let mut b_i: i32 = -1;

    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 5) {
        return 0;
    }

    let tval = if rod { TV_ROD } else { TV_WAND };

    /* Look for an un-id'd wand */
    for i in 0..i32::from(engine::z_info().pack_size) {
        let item = &st.items.items[i as usize];
        let present = item.iqty != 0;
        let matching_type = u32::from(item.tval) == tval;
        let aware = item.aware;
        let charged = item.pval != 0;
        if !device_attack_check(
            DeviceCheck::UnknownSlot { present, matching_type, aware, charged },
            present && matching_type && !aware && charged,
        ) {
            continue;
        }

        /* A rod marked tried was found unsuitable for attacking. */
        let tried = rod && contains(&desc(item), b"tried");
        if !device_attack_check(DeviceCheck::UnknownName { rod, tried }, !tried) {
            continue;
        }

        /* Select this wand */
        b_i = i;
    }

    /* None available */
    if b_i < 0 {
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt(st, 0, dam, typ, max_range(), 0);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Log the message */
    let mut m = if rod { b"# Aiming unknown rod '".to_vec() } else { b"# Aiming unknown wand '".to_vec() };
    m.extend_from_slice(&desc(&st.items.items[b_i as usize]));
    m.extend_from_slice(b".'");
    borg_note_bytes(st, &m);

    /* Perform the action */
    borg_keypress(st, key(if rod { b'z' } else { b'a' }));
    borg_keypress(st, keycode_t::from(engine::all_letters_nohjkl(b_i)));

    /* Use target */
    borg_keypress(st, key(b'5'));

    if !rod {
        st.borg.trying_unknown = true;
    }

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    if rod {
        st.borg.trying_unknown = true;
    }

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of ACTIVATING an attack artifact
/// (`borg_attack_aux_activation`).
fn borg_attack_aux_activation(
    st: &mut BorgState,
    activation: i32,
    rad: i32,
    dam: i32,
    typ: i32,
    aim: bool,
    selection: i32,
) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Look for and item with that activation and to see if it is charged */
    if !borg_equips_item(st, activation, true) {
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt(st, rad, dam, typ, max_range(), 0);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Activate the artifact */
    let _ = borg_activate_item(st, activation);

    /* Use target */
    if aim {
        borg_keypress(st, key(b'5'));

        /* Set our shooting flag */
        st.fight_attack.successful_target = -1;
    }

    /*  select the correct effect */
    select_effect(st, selection);

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of ACTIVATING an attack ring
/// (`borg_attack_aux_ring`).
fn borg_attack_aux_ring(st: &mut BorgState, ring_name: i32, rad: i32, dam: i32, typ: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Look for that ring and to see if it is charged */
    if !borg_equips_ring(st, ring_name) {
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt(st, rad, dam, typ, max_range(), 0);

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Activate the artifact */
    let _ = borg_activate_ring(st, ring_name);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* Value */
    b_n
}

/// Simulate/Apply the optimal result of ACTIVATING a DRAGON ARMOUR
/// (`borg_attack_aux_dragon`).
fn borg_attack_aux_dragon(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32) -> i32 {
    /* No firing while blind, confused, or hallucinating */
    if !may_aim_attack(st) {
        return 0;
    }

    /* Paranoia */
    if paranoia(st, 2) {
        return 0;
    }

    /* Randart dragon armors do not activate for breath */
    let artifact = st.items.items[(inven_wield() + 6) as usize].art_idx != 0;
    if !device_attack_check(DeviceCheck::DragonArmour { artifact }, !artifact) {
        return 0;
    }

    /* Look for that scale mail and charged*/
    if !borg_equips_dragon(st, sval) {
        return 0;
    }

    /* Choose optimal location */
    let b_n = borg_launch_arc(st, rad, dam, typ, max_range());

    /* Simulation */
    if simulating(st) {
        return b_n;
    }

    /* Activate the scale mail */
    let _ = borg_activate_dragon(st, sval);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /*  select the correct effect */
    select_effect(st, selection);

    /* Value */
    b_n
}

/// trying the Whirlwind Attack spell (`borg_attack_aux_whirlwind_attack`)
fn borg_attack_aux_whirlwind_attack(st: &mut BorgState) -> i32 {
    let mut total_d = 0;

    /* Can I do it */
    let unique = st.borg.near.unique != 0;
    let failure = spell_attack_failure(unique, if unique { 40 } else { 25 });
    if !borg_spell_okay_fail(st, WHIRLWIND_ATTACK, failure) {
        return 0;
    }

    let level = tr(st, BI_CLEVEL);
    let blows = special_melee_blows(Blows::Whirlwind(level), (level + 10) / 15);

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        let distance = dist_to(st, x, y);
        if !check_special_melee(SpecialMelee::Reach { distance, limit: 1 }, distance <= 1) {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(st, x, y).kill);

        /* Calculate "average" damage */
        let d = borg_thrust_damage_one(st, k);

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* get to do "blows" attacks */
        let d = d * blows;

        let Some(d) = melee_score(st, k, x, y, d) else {
            continue;
        };

        total_d += d;
    }

    /* Nothing to attack */
    if total_d < 0 {
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return total_d;
    }

    /* try the spell */
    if borg_spell(st, WHIRLWIND_ATTACK) {
        return total_d;
    }
    0
}

/// trying the Leap into Battle spell (`borg_attack_aux_leap_into_battle`)
fn borg_attack_aux_leap_into_battle(st: &mut BorgState) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Can I do it */
    let unique = st.borg.near.unique != 0;
    let failure = spell_attack_failure(unique, if unique { 40 } else { 25 });
    if !borg_spell_okay_fail(st, LEAP_INTO_BATTLE, failure) {
        return 0;
    }

    /* Too afraid to attack */
    let afraid = tr(st, BI_ISAFRAID) != 0;
    let cursed = !afraid && tr(st, BI_CRSFEAR) != 0;
    if check_special_melee(SpecialMelee::Fear { afraid, cursed }, afraid || cursed) {
        return 0;
    }

    let closest = st.fight_attack.target_closest;
    if !check_special_melee(SpecialMelee::LeapReadiness(closest), closest >= 10) {
        return 0;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require up to distance 4 */
        let m_dist = dist_to(st, x, y);
        if !check_special_melee(SpecialMelee::Reach { distance: m_dist, limit: 4 }, m_dist <= 4) {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(st, x, y).kill);

        if k == 0 {
            continue;
        }

        /* Calculate "average" damage */
        let mut d = borg_thrust_damage_one(st, k);
        let level = tr(st, BI_CLEVEL);
        let blows = special_melee_blows(Blows::Leap { level, distance: m_dist }, (((level + 5) / 15 * m_dist + 2) / 4) + 1);
        d *= blows;

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(st.kills.kills[k as usize].r_idx) {
            continue;
        }

        let Some(d) = melee_score(st, k, x, y, d) else {
            continue;
        };

        /* Ignore lower damage */
        let target = MeleeTarget { previous: (b_i >= 0).then_some(b_d), score: d };
        if !crate::track_r::melee_target(target, native_melee_target) {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return b_d;
    }

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.g.x = tx;
    st.borg.goal.g.y = ty;

    let g = st.borg.goal.g;
    let kill = st.kills.kills[usize::from(grid(st, g.x, g.y).kill)];

    /* Note */
    let mut m = b"# Leaping at ".to_vec();
    m.extend_from_slice(borg_race_name(i32::from(kill.r_idx)).to_bytes());
    m.extend_from_slice(
        format!(
            " at ({},{} dist {}) who has {} Hit Points.",
            g.y,
            g.x,
            engine::distance(st.borg.c, g),
            kill.power
        )
        .as_bytes(),
    );
    borg_note_bytes(st, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(st, &m);

    /* Attack the grid */
    let _ = borg_target(st, g, true);
    let _ = borg_spell(st, LEAP_INTO_BATTLE);

    /* Use target */
    borg_keypress(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* Success */
    b_d
}

/// trying the Maim Foe spell (`borg_attack_aux_maim_foe`): this is a
/// thrust but you get 1 blow/15 levels; it also has a chance to stun but
/// ignoring that for now.
///
/// A real call returns `d`, the score of the *last* target looked at (or
/// -1, or the damage of a skipped one), not the best one's `b_d`, as C.
fn borg_attack_aux_maim_foe(st: &mut BorgState) -> i32 {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;
    let mut d: i32 = -1;

    /* Too afraid to attack */
    let afraid = tr(st, BI_ISAFRAID) != 0;
    let cursed = !afraid && tr(st, BI_CRSFEAR) != 0;
    if check_special_melee(SpecialMelee::Fear { afraid, cursed }, afraid || cursed) {
        return 0;
    }

    /* Can I do it */
    let unique = st.borg.near.unique != 0;
    let failure = spell_attack_failure(unique, if unique { 40 } else { 25 });
    if !borg_spell_okay_fail(st, MAIM_FOE, failure) {
        return 0;
    }

    let level = tr(st, BI_CLEVEL);
    let blows = special_melee_blows(Blows::Maim(level), level / 15);

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        let distance = dist_to(st, x, y);
        if !check_special_melee(SpecialMelee::Reach { distance, limit: 1 }, distance <= 1) {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(st, x, y).kill);

        /* Calculate "average" damage */
        d = borg_thrust_damage_one(st, k) * blows;

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(st.kills.kills[k as usize].r_idx) {
            continue;
        }

        let Some(dd) = melee_score(st, k, x, y, d) else {
            continue;
        };
        d = dd;

        /* Ignore lower damage */
        let target = MeleeTarget { previous: (b_i >= 0).then_some(b_d), score: d };
        if !crate::track_r::melee_target(target, native_melee_target) {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return b_d;
    }

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.g.x = tx;
    st.borg.goal.g.y = ty;

    /* Get a direction for attacking */
    let g = st.borg.goal.g;
    let dir = borg_extract_dir(st.borg.c.y, st.borg.c.x, g.y, g.x);

    /* Simulation */
    if simulating(st) {
        return d;
    }

    let _ = borg_spell(st, MAIM_FOE);
    borg_keypress(st, i2d(dir));

    b_d
}

/// trying the Vampire Strike spell (`borg_attack_aux_vampire_strike`)
fn borg_attack_aux_vampire_strike(st: &mut BorgState) -> i32 {
    let mut b_i: i32 = -1;
    let mut best_dist = max_range();

    /* Can I do it */
    let unique = st.borg.near.unique != 0;
    let failure = spell_attack_failure(unique, if unique { 40 } else { 25 });
    if !borg_spell_okay_fail(st, VAMPIRE_STRIKE, failure) {
        return 0;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);

        /* closest distance */
        let dist = dist_to(st, x, y);
        if check_special_melee(
            SpecialMelee::VampireRank { distance: dist, best_distance: best_dist },
            dist <= best_dist,
        ) {
            best_dist = dist;
            b_i = i;
        }
        i += 1;
    }

    /* if we didn't find anyone, done */
    if b_i == -1 {
        return 0;
    }

    /* Nothing to attack, require relatively close */
    if !check_special_melee(SpecialMelee::Reach { distance: best_dist, limit: 19 }, best_dist < 20) {
        return 0;
    }

    let (y, x) = st.flow.temp_at(b_i as usize);

    /* Consider each adjacent spot to the monster */
    /* there must be an empty spot */
    let mut found = false;
    let mut o_x = -1;
    while o_x <= 1 && !found {
        let mut o_y = -1;
        while o_y <= 1 && !found {
            /* but not the monsters location */
            if o_x != 0 || o_y != 0 {
                /* Acquire location */
                let x2 = x + o_x;
                let y2 = y + o_y;

                let ag = grid(st, x2, y2);
                let occupied = ag.kill != 0;
                let floor = u32::from(ag.feat) == FEAT_FLOOR;
                let player_grid = y2 == st.borg.c.y && x2 == st.borg.c.x;
                if check_special_melee(
                    SpecialMelee::VampireLanding { occupied, floor, web: ag.web, glyph: ag.glyph, player_grid },
                    !occupied && floor && !ag.web && !ag.glyph && !player_grid,
                ) {
                    found = true;
                }
            }
            o_y += 1;
        }
        o_x += 1;
    }
    /* must have an empty square next to the monster */
    if !found {
        return 0;
    }

    /* Check the projectable, assume unknown grids are walls */
    if !borg_offset_projectable(st, st.borg.c.y, st.borg.c.x, y, x) {
        return 0;
    }

    /* Acquire grid */
    let k = i32::from(grid(st, x, y).kill);

    /* Calculate "average" damage */
    let mut d = tr(st, BI_CLEVEL) * 2;

    /* Obtain the monster */
    let kill = st.kills.kills[k as usize];

    /* "player ghosts" */
    if is_ghost(kill.r_idx) {
        return 0;
    }

    if rf(kill.r_idx, RF_NONLIVING) || rf(kill.r_idx, RF_UNDEAD) {
        return 0;
    }

    /* Avoid waking most "hard" sleeping monsters */
    if !kill.awake && d <= i32::from(kill.power) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, y, x, 1, k, true, true);

        let avoidance = avoid(st);
        if check_special_melee(SpecialMelee::VampireSleeper { danger: p, avoidance }, p > avoidance * 2) {
            return 0;
        }
    }

    /* Calculate "danger" to player */
    let mut p = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    if d <= i32::from(kill.power) && tr(st, BI_MAXCLEVEL) > 15 {
        p /= 10;
    }

    /* Add the danger-bonus to the damage */
    d += p;

    /* never vampire strike if we previously missed a vampire strike (or other shot) */
    let target = st.fight_attack.target_closest;
    if check_special_melee(SpecialMelee::PreviousMiss { target, score: d }, target < 0 && d > 0) {
        st.fight_attack.target_closest = 0;
        return 0;
    }

    /* Simulation */
    if simulating(st) {
        return d;
    }

    /* cast the spell */
    let _ = borg_spell(st, VAMPIRE_STRIKE);

    /* Success */
    d
}

/// The danger at the Borg's grid (radius 4, average) without and with a
/// borg-trait.c spell flag: `(p1, p2)`, the flag cleared afterwards.
fn danger_with_flag(st: &mut BorgState, f: SpellFlag) -> (i32, i32) {
    /* Obtain initial danger */
    set_flag(st, f, false);
    let p1 = danger_here(st, 4, true);

    /* What effect is there? */
    set_flag(st, f, true);
    let p2 = danger_here(st, 4, true);
    set_flag(st, f, false);
    (p1, p2)
}

fn area_spell_value(st: &BorgState, before: i32, after: i32, mana: i32) -> i32 {
    let below_half = tr(st, BI_CURSP) - mana < tr(st, BI_MAXSP) / 2;
    let input = AreaSpellCost { before, after, mana, below_half };
    let mut native = before - after;
    native -= mana;
    if below_half {
        native -= mana * 10;
    }
    area_spell_cost(input, native)
}

/// trying the Crush spell (`borg_attack_aux_crush`): right now it is coded
/// so that if a monster is partially crushed, it is still fully a danger
fn borg_attack_aux_crush(st: &mut BorgState) -> i32 {
    /* Can I do it */
    if !borg_spell_okay(st, CRUSH) {
        return 0;
    }

    /* don't kill yourself or leave less than 10hp */
    let hp = tr(st, BI_CURHP);
    let level = tr(st, BI_CLEVEL);
    if !spell_attack_check(SpellCheck::CrushHealth { hp, level }, hp + 10 >= level * 4) {
        return 0;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::Crush);

    let new_hp = tr(st, BI_CURHP) - tr(st, BI_CLEVEL) * 2;
    let simulation = simulating(st);
    if !spell_attack_check(
        SpellCheck::CrushProjected { simulation, danger: p2, hp: new_hp },
        !(simulation && (p2 >= new_hp * 2 || new_hp <= 50)),
    ) {
        return 0;
    }

    let spell_power = borg_get_spell_power(st, CRUSH);
    let d = area_spell_value(st, p1, p2, spell_power);

    /* Simulation */
    if simulating(st) {
        return d;
    }

    /* Cast the spell */
    if borg_spell(st, CRUSH) {
        d
    } else {
        0
    }
}

/// Try to sleep an adjacent bad guy (`borg_attack_aux_trance`).
/// This had been a defense maneuver, which explains the format.
/// This is used for the sleep ii spell and the sanctuary prayer,
/// also the holcolleth activation.
///
/// There is a slight concern with the level of the artifact and the
/// savings throw.  Currently the borg uses his own level to determine
/// the save.  The artifact level may be lower and the borg will have
/// the false impression that spell will work when in fact the monster
/// may easily save against the attack.
fn borg_attack_aux_trance(st: &mut BorgState) -> i32 {
    /* Can I do it */
    if !borg_spell_okay(st, TRANCE) {
        return 0;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    let spell_power = borg_get_spell_power(st, TRANCE);
    let d = area_spell_value(st, p1, p2, spell_power);

    /* Simulation */
    if simulating(st) {
        return d;
    }

    /* Cast the spell */
    if borg_spell(st, TRANCE) {
        return d;
    }

    0
}

/// The sleep ii activation of Holcolleth (`borg_attack_aux_artifact_holcolleth`).
fn borg_attack_aux_artifact_holcolleth(st: &mut BorgState) -> i32 {
    if !borg_equips_item(st, st.act.sleepii, true) {
        return 0;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    /* value is d, enhance the value for rogues and rangers so that
     * they can use their critical hits.
     */
    let d = p1 - p2;

    /* Simulation */
    if simulating(st) {
        return d;
    }

    /* Cast the spell */
    if borg_activate_item(st, st.act.sleepii) {
        /* Value */
        d
    } else {
        borg_note(st, "# Failed to properly activate the artifact");
        0
    }
}

/// The breath weapons with several effects: simulate each effect (with
/// `borg_simulate` forced on), keep the first best, and for a real call
/// perform that one (`value[biggest]` in C).
fn best_of(st: &mut BorgState, types: &[u32], mut f: impl FnMut(&mut BorgState, i32, i32) -> i32) -> i32 {
    let mut value = [0i32; 5];
    let tmp_simulate = simulating(st);

    if !simulating(st) {
        st.traits.simulate = true;
    }
    for (x, &t) in types.iter().enumerate() {
        value[x] = f(st, t as i32, x as i32);
    }

    let biggest = crate::track_r::breath_choice(&value[..types.len()], native_breath_choice);

    st.traits.simulate = tmp_simulate;
    if !simulating(st) {
        value[biggest] = f(st, types[biggest] as i32, biggest as i32);
    }

    value[biggest]
}

fn native_breath_choice(value: &[i32]) -> usize {
    let mut biggest = 0;
    for x in 1..value.len() {
        if value[x] > value[biggest] {
            biggest = x;
        }
    }
    biggest
}

/// Simulate/Apply the optimal result of using the given "type" of attack
/// (`borg_calculate_attack_effectiveness`).
pub fn borg_calculate_attack_effectiveness(st: &mut BorgState, attack_type: i32) -> i32 {
    use crate::track_r::spell_attack::Estimate;

    let cl = tr(st, BI_CLEVEL);
    let estimate = |kind, native| crate::track_r::spell_attack_estimate(kind, cl, native);
    let mr = max_range();
    let iv = st.item_val;
    let act = st.act;

    /* the wands, staffs, rings and dragon armour of this type */
    let wand = |st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: u32| {
        borg_attack_aux_wand_bolt(st, sval, rad, dam, typ as i32, -1)
    };
    let activation = |st: &mut BorgState, a: i32, rad: i32, dam: i32, typ: u32, aim: bool| {
        borg_attack_aux_activation(st, a, rad, dam, typ as i32, aim, -1)
    };
    let bolt = |st: &mut BorgState, spell: borg_spells, rad: i32, dam: i32, typ: u32, max: i32| {
        borg_attack_aux_spell_bolt(st, spell, rad, dam, typ as i32, max, false)
    };
    let dispel = |st: &mut BorgState, spell: borg_spells, dam: i32, typ: u32| {
        borg_attack_aux_spell_dispel(st, spell, dam, typ as i32)
    };
    let rod = |st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: u32| {
        borg_attack_aux_rod_bolt(st, sval, rad, dam, typ as i32)
    };
    let staff = |st: &mut BorgState, sval: i32, dam: i32, typ: u32| {
        borg_attack_aux_staff_dispel(st, sval, 10, dam, typ as i32)
    };
    let ring = |st: &mut BorgState, sval: i32, dam: i32, typ: u32| {
        borg_attack_aux_ring(st, sval, 2, dam, typ as i32)
    };
    let dragon = |st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: u32| {
        borg_attack_aux_dragon(st, sval, rad, dam, typ as i32, -1)
    };

    /* Analyze */
    match attack_type as u32 {
        /* Wait on grid for monster to approach me */
        BF_REST => borg_attack_aux_rest(st),

        /* Physical attack */
        BF_THRUST => borg_attack_aux_thrust(st),

        /* Fired missile attack */
        BF_LAUNCH => borg_attack_aux_launch(st),

        /* Object attack */
        BF_OBJECT => borg_attack_aux_object(st),

        /* Spell -- slow monster */
        BF_SPELL_SLOW_MONSTER => bolt(st, SLOW_MONSTER, 0, 10, BORG_ATTACK_OLD_SLOW, mr),

        /* Spell -- confuse monster */
        BF_SPELL_CONFUSE_MONSTER => bolt(st, CONFUSE_MONSTER, 0, 10, BORG_ATTACK_OLD_CONF, mr),

        BF_SPELL_SLEEP_III => dispel(st, MASS_SLEEP, 10, BORG_ATTACK_OLD_SLEEP),

        /* Spell -- magic missile */
        BF_SPELL_MAGIC_MISSILE => {
            bolt(st, MAGIC_MISSILE, 0, estimate(Estimate::MagicMissile, ((((cl - 1) / 5) + 3) * (4 + 1)) / 2), BORG_ATTACK_MISSILE, mr)
        }

        /* Spell -- magic missile EMERGENCY*/
        BF_SPELL_MAGIC_MISSILE_RESERVE => borg_attack_aux_spell_bolt_reserve(
            st,
            MAGIC_MISSILE,
            0,
            estimate(Estimate::ReserveMissile, (((cl - 1) / 5) + 3) * (4 + 1)),
            BORG_ATTACK_MISSILE as i32,
            mr,
        ),

        /* Spell -- cold bolt */
        BF_SPELL_COLD_BOLT => bolt(st, FROST_BOLT, 0, estimate(Estimate::FrostBolt, ((((cl - 5) / 3) + 6) * (8 + 1)) / 2), BORG_ATTACK_COLD, mr),

        /* Spell -- kill wall */
        BF_SPELL_STONE_TO_MUD => bolt(st, TURN_STONE_TO_MUD, 0, 20 + (30 / 2), BORG_ATTACK_KILL_WALL, mr),

        /* Spell -- light beam */
        BF_SPELL_LIGHT_BEAM => bolt(st, SPEAR_OF_LIGHT, -1, 6 * (8 + 1) / 2, BORG_ATTACK_LIGHT_WEAK, mr),

        /* Spell -- stinking cloud */
        BF_SPELL_STINK_CLOUD => bolt(st, STINKING_CLOUD, 2, estimate(Estimate::StinkingCloud, 10 + (cl / 2)), BORG_ATTACK_POIS, mr),

        /* Spell -- fire ball */
        BF_SPELL_FIRE_BALL => bolt(st, FIRE_BALL, 2, estimate(Estimate::FireBall, cl * 2), BORG_ATTACK_FIRE, mr),

        /* Spell -- Ice Storm */
        BF_SPELL_COLD_STORM => dispel(st, ICE_STORM, estimate(Estimate::IceStorm, (3 * ((cl * 3) + 1)) / 2), BORG_ATTACK_ICE),

        /* Spell -- Meteor Swarm */
        BF_SPELL_METEOR_SWARM => {
            bolt(st, METEOR_SWARM, 1, estimate(Estimate::MeteorSwarm, (30 + cl / 2) + (cl / 20) + 2), BORG_ATTACK_METEOR, mr)
        }

        /* Spell -- Rift */
        BF_SPELL_RIFT => bolt(st, RIFT, -1, estimate(Estimate::Rift, (cl * 3) + 40), BORG_ATTACK_GRAVITY, mr),

        /* Spell -- mana storm */
        BF_SPELL_MANA_STORM => bolt(st, MANA_STORM, 3, estimate(Estimate::ManaStorm, 300 + (cl * 2)), BORG_ATTACK_MANA, mr),

        /* Spell -- Shock Wave */
        BF_SPELL_SHOCK_WAVE => bolt(st, SHOCK_WAVE, 2, estimate(Estimate::ShockWave, cl * 2), BORG_ATTACK_SOUND, mr),

        /* Spell -- Explosion (hack pretend it is all shards) */
        BF_SPELL_EXPLOSION => bolt(st, EXPLOSION, 2, estimate(Estimate::Explosion, (cl * 2) + (cl / 5)), BORG_ATTACK_SHARD, mr),

        /* Prayer -- orb of draining */
        BF_PRAYER_HOLY_ORB_BALL => bolt(
            st,
            ORB_OF_DRAINING,
            estimate(Estimate::HolyOrbRadius, if cl >= 30 { 3 } else { 2 }),
            estimate(Estimate::OrbOfDraining, ((cl * 3) / 2) + (3 * (6 + 1)) / 2),
            BORG_ATTACK_HOLY_ORB,
            mr,
        ),

        /* Prayer -- blind creature */
        /* Frighten is a fear effect; scoring it as confusion made the
         * Borg expect a confused monster where the game applies fear. */
        BF_SPELL_BLIND_CREATURE => bolt(st, FRIGHTEN, 0, 10, BORG_ATTACK_TURN_ALL, mr),

        /* Druid - Trance */
        BF_SPELL_TRANCE => borg_attack_aux_trance(st),

        /* Prayer -- Dispel Undead */
        BF_PRAYER_DISP_UNDEAD => dispel(st, DISPEL_UNDEAD, estimate(Estimate::DispelUndead, ((cl * 5) + 1) / 2), BORG_ATTACK_DISP_UNDEAD),

        /* Prayer -- Dispel Evil */
        BF_PRAYER_DISP_EVIL => dispel(st, DISPEL_EVIL, estimate(Estimate::DispelEvil, ((cl * 5) + 1) / 2), BORG_ATTACK_DISP_EVIL),

        /* Prayer -- Dispel Undead */
        BF_PRAYER_DISP_SPIRITS => dispel(st, BANISH_SPIRITS, 100, BORG_ATTACK_DISP_SPIRITS),

        /* Prayer -- Banishment (teleport evil away)*/
        /* This is a defense spell:  done in borg_defense() */

        /* Prayer -- Holy Word also has heal effect and is considered in
         * borg_heal */
        BF_PRAYER_HOLY_WORD => {
            let missing = tr(st, BI_MAXHP) - tr(st, BI_CURHP);
            if spell_attack_check(SpellCheck::HolyWordMissingHp(missing), missing >= 300) {
                /* force him to think the spell is more deadly to get him to
                 * cast it.  This will provide some healing for him.
                 */
                dispel(st, HOLY_WORD, estimate(Estimate::HolyWord, cl * 10), BORG_ATTACK_DISP_EVIL)
            } else {
                /* If he is not wounded don't cast this, use Disp Evil
                 * instead. */
                dispel(st, DISPEL_EVIL, estimate(Estimate::HolyWordFallback, ((cl * 3) / 2) - 50), BORG_ATTACK_DISP_EVIL)
            }
        }

        /* Prayer -- Annihilate */
        BF_SPELL_ANNIHILATE => bolt(st, ANNIHILATE, 0, estimate(Estimate::Annihilate, cl * 4), BORG_ATTACK_OLD_DRAIN, mr),

        /* Spell -- Electric Arc */
        BF_SPELL_ELECTRIC_ARC => bolt(st, ELECTRIC_ARC, 0, estimate(Estimate::ElectricArc, ((((cl - 1) / 5) + 3) * (6 + 1)) / 2), BORG_ATTACK_ELEC, cl),

        BF_SPELL_ACID_SPRAY => borg_attack_aux_spell_bolt(
            st,
            ACID_SPRAY,
            60,
            estimate(Estimate::AcidSpray, ((cl / 2) * (8 + 1)) / 2),
            BORG_ATTACK_ACID as i32,
            10,
            true,
        ),

        /* Spell -- mana bolt */
        BF_SPELL_MANA_BOLT => bolt(st, MANA_BOLT, 0, estimate(Estimate::ManaBolt, (cl - 10) * (8 + 1) / 2), BORG_ATTACK_MANA, mr),

        /* Spell -- thrust away */
        BF_SPELL_THRUST_AWAY => bolt(st, THRUST_AWAY, 0, estimate(Estimate::ThrustAway, cl * (8 + 1) / 2), BORG_ATTACK_FORCE, estimate(Estimate::ThrustRange, (cl / 10) + 1)),

        /* Spell -- Lightning Strike (HACK pretend it is all elec) */
        BF_SPELL_LIGHTNING_STRIKE => bolt(
            st,
            LIGHTNING_STRIKE,
            0,
            estimate(Estimate::LightningStrike, ((cl / 4) * (4 + 1) / 2) + cl + 5),
            BORG_ATTACK_ELEC_STRIKE,
            mr,
        ),

        /* Spell -- Earth Rising */
        BF_SPELL_EARTH_RISING => bolt(
            st,
            EARTH_RISING,
            0,
            estimate(Estimate::EarthRising, (((cl / 3) + 2) * (6 + 1) / 2) + cl + 5),
            BORG_ATTACK_SHARD,
            estimate(Estimate::EarthRange, (cl / 5) + 4),
        ),

        /* Spell -- Volcanic Eruption */
        /* just count the damage.  The earthquake defense is a side bennie,
         * perhaps... */
        BF_SPELL_VOLCANIC_ERUPTION => {
            bolt(st, VOLCANIC_ERUPTION, 0, estimate(Estimate::VolcanicEruption, (((cl * 3) / 2) * ((cl * 3) + 1)) / 2), BORG_ATTACK_FIRE, mr)
        }

        /* Spell -- River of Lightning */
        BF_SPELL_RIVER_OF_LIGHTNING => borg_attack_aux_spell_bolt(
            st,
            RIVER_OF_LIGHTNING,
            20,
            estimate(Estimate::RiverOfLightning, (cl + 10) * (8 + 1) / 2),
            BORG_ATTACK_PLASMA as i32,
            20,
            true,
        ),

        /* spell -- Spear of Orom(e + diaresis) */
        BF_SPELL_SPEAR_OF_OROME => bolt(st, SPEAR_OF_OROME, 0, estimate(Estimate::SpearOfOrome, ((cl / 2) + (8 + 1)) / 2), BORG_ATTACK_HOLY_ORB, mr),

        /* spell -- Light of Varda */
        BF_SPELL_LIGHT_OF_VARDA => bolt(st, LIGHT_OF_VARDA, 0, estimate(Estimate::LightOfVarda, cl * 5 + 100), BORG_ATTACK_LIGHT, mr),

        /* spell -- Nether Bolt */
        BF_SPELL_NETHER_BOLT => bolt(st, NETHER_BOLT, 0, estimate(Estimate::NetherBolt, (((cl / 4) + 3) * (4 + 1)) / 2), BORG_ATTACK_NETHER, mr),

        /* spell -- Tap Unlife */
        BF_SPELL_TAP_UNLIFE => dispel(st, TAP_UNLIFE, estimate(Estimate::TapUnlife, (((cl / 4) + 3) * (4 + 1)) / 2), BORG_ATTACK_TAP_UNLIFE),

        /* Spell - Crush */
        BF_SPELL_CRUSH => borg_attack_aux_crush(st),

        BF_SPELL_SLEEP_EVIL => dispel(st, SLEEP_EVIL, estimate(Estimate::SleepEvil, cl * 10 + 500), BORG_ATTACK_SLEEP_EVIL),

        /* spell -- Disenchant */
        BF_SPELL_DISENCHANT => bolt(st, DISENCHANT, 0, estimate(Estimate::Disenchant, ((((cl * 2) + 10) + 1) / 2) * 2), BORG_ATTACK_DISEN, mr),

        /* spell -- Frighten */
        BF_SPELL_FRIGHTEN => bolt(st, FRIGHTEN, 0, estimate(Estimate::Frighten, cl), BORG_ATTACK_TURN_ALL, mr),

        /* Spell - Vampire Strike*/
        BF_SPELL_VAMPIRE_STRIKE => borg_attack_aux_vampire_strike(st),

        /* Spell - Dispel Life */
        BF_PRAYER_DISPEL_LIFE => bolt(st, DISPEL_LIFE, 0, estimate(Estimate::DispelLife, ((cl * 3) + 1) / 2), BORG_ATTACK_DRAIN_LIFE, mr),

        /* spell -- Dark Spear */
        BF_SPELL_DARK_SPEAR => bolt(st, DARK_SPEAR, 0, estimate(Estimate::DarkSpear, (((cl * 2) + 1) / 2) * 2), BORG_ATTACK_DARK, mr),

        /* spell -- Unleash Chaos */
        BF_SPELL_UNLEASH_CHAOS => bolt(st, UNLEASH_CHAOS, 0, estimate(Estimate::UnleashChaos, ((cl + 1) / 2) * 8), BORG_ATTACK_CHAOS, mr),

        /* Spell -- Storm of Darkness */
        BF_SPELL_STORM_OF_DARKNESS => bolt(st, STORM_OF_DARKNESS, 4, estimate(Estimate::StormOfDarkness, (((cl * 2) + 1) / 2) * 4), BORG_ATTACK_DARK, mr),

        /* Spell - Curse */
        BF_SPELL_CURSE => {
            /* costs 100hp to cast.  Don't kill yourself doing it */
            let hp = tr(st, BI_CURHP);
            if !spell_attack_check(SpellCheck::CurseHp(hp), hp >= 120) {
                return 0;
            }
            bolt(st, CURSE, 0, -1, BORG_ATTACK_CURSE, mr)
        }

        /* spell - Whirlwind Attack */
        BF_SPELL_WHIRLWIND_ATTACK => borg_attack_aux_whirlwind_attack(st),

        /* spell - Leap into Battle */
        BF_SPELL_LEAP_INTO_BATTLE => borg_attack_aux_leap_into_battle(st),

        /* spell - Maim Foe */
        BF_SPELL_MAIM_FOE => borg_attack_aux_maim_foe(st),

        /* spell - Howl of the Damned */
        BF_SPELL_HOWL_OF_THE_DAMNED => dispel(st, HOWL_OF_THE_DAMNED, estimate(Estimate::HowlOfTheDamned, cl), BORG_ATTACK_TURN_ALL),

        /* ROD -- slow monster */
        BF_ROD_SLOW_MONSTER => rod(st, iv.sv_rod_slow_monster, 0, 10, BORG_ATTACK_OLD_SLOW),

        /* ROD -- sleep monster */
        BF_ROD_SLEEP_MONSTER => rod(st, iv.sv_rod_sleep_monster, 0, 10, BORG_ATTACK_OLD_SLEEP),

        /* Rod -- elec bolt */
        BF_ROD_ELEC_BOLT => rod(st, iv.sv_rod_elec_bolt, -1, 6 * (6 + 1) / 2, BORG_ATTACK_ELEC),

        /* Rod -- cold bolt */
        BF_ROD_COLD_BOLT => rod(st, iv.sv_rod_cold_bolt, 0, 12 * (8 + 1) / 2, BORG_ATTACK_COLD),

        /* Rod -- acid bolt */
        BF_ROD_ACID_BOLT => rod(st, iv.sv_rod_acid_bolt, 0, 12 * (8 + 1) / 2, BORG_ATTACK_ACID),

        /* Rod -- fire bolt */
        BF_ROD_FIRE_BOLT => rod(st, iv.sv_rod_fire_bolt, 0, 12 * (8 + 1) / 2, BORG_ATTACK_FIRE),

        /* Rod -- light beam */
        BF_ROD_LIGHT_BEAM => rod(st, iv.sv_rod_light, -1, 6 * (8 + 1) / 2, BORG_ATTACK_LIGHT_WEAK),

        /* Rod -- drain life */
        BF_ROD_DRAIN_LIFE => rod(st, iv.sv_rod_drain_life, 0, 150, BORG_ATTACK_OLD_DRAIN),

        /* Rod -- elec ball */
        BF_ROD_ELEC_BALL => rod(st, iv.sv_rod_elec_ball, 2, 64, BORG_ATTACK_ELEC),

        /* Rod -- acid ball */
        BF_ROD_COLD_BALL => rod(st, iv.sv_rod_cold_ball, 2, 100, BORG_ATTACK_COLD),

        /* Rod -- acid ball */
        BF_ROD_ACID_BALL => rod(st, iv.sv_rod_acid_ball, 2, 120, BORG_ATTACK_ACID),

        /* Rod -- fire ball */
        BF_ROD_FIRE_BALL => rod(st, iv.sv_rod_fire_ball, 2, 144, BORG_ATTACK_FIRE),

        /* Rod -- unid'd rod */
        BF_ROD_UNKNOWN => borg_attack_aux_bolt_unknown(st, 75, BORG_ATTACK_MISSILE as i32, true),

        /* Wand -- unid'd wand */
        BF_WAND_UNKNOWN => borg_attack_aux_bolt_unknown(st, 75, BORG_ATTACK_MISSILE as i32, false),

        /* Wand -- magic missile */
        BF_WAND_MAGIC_MISSILE => wand(st, iv.sv_wand_magic_missile, 0, 3 * (4 + 1) / 2, BORG_ATTACK_MISSILE),

        /* Wand -- slow monster */
        BF_WAND_SLOW_MONSTER => wand(st, iv.sv_wand_slow_monster, 0, 10, BORG_ATTACK_OLD_SLOW),

        /* Wand -- sleep monster */
        BF_WAND_HOLD_MONSTER => wand(st, iv.sv_wand_hold_monster, 0, 10, BORG_ATTACK_OLD_SLEEP),

        /* Wand -- fear monster */
        BF_WAND_FEAR_MONSTER => wand(st, iv.sv_wand_fear_monster, 0, 2 * (6 + 1) / 2, BORG_ATTACK_TURN_ALL),

        /* Wand -- conf monster */
        BF_WAND_CONFUSE_MONSTER => wand(st, iv.sv_wand_confuse_monster, 0, 2 * (6 + 1) / 2, BORG_ATTACK_OLD_CONF),

        /* Wand -- elec bolt */
        BF_WAND_ELEC_BOLT => wand(st, iv.sv_wand_elec_bolt, -1, 6 * (6 + 1) / 2, BORG_ATTACK_ELEC),

        /* Wand -- cold bolt */
        BF_WAND_COLD_BOLT => wand(st, iv.sv_wand_cold_bolt, 0, 12 * (8 + 1) / 2, BORG_ATTACK_COLD),

        /* Wand -- acid bolt */
        BF_WAND_ACID_BOLT => wand(st, iv.sv_wand_acid_bolt, 0, 5 * (8 + 1) / 2, BORG_ATTACK_ACID),

        /* Wand -- fire bolt */
        BF_WAND_FIRE_BOLT => wand(st, iv.sv_wand_fire_bolt, 0, 12 * (8 + 1) / 2, BORG_ATTACK_FIRE),

        /* Wand -- light beam */
        BF_WAND_LIGHT_BEAM => wand(st, iv.sv_wand_light, -1, 6 * (8 + 1) / 2, BORG_ATTACK_LIGHT_WEAK),

        /* Wand -- stinking cloud */
        BF_WAND_STINKING_CLOUD => wand(st, iv.sv_wand_stinking_cloud, 2, 12, BORG_ATTACK_POIS),

        /* Wand -- elec ball */
        BF_WAND_ELEC_BALL => wand(st, iv.sv_wand_elec_ball, 2, 64, BORG_ATTACK_ELEC),

        /* Wand -- acid ball */
        BF_WAND_COLD_BALL => wand(st, iv.sv_wand_cold_ball, 2, 100, BORG_ATTACK_COLD),

        /* Wand -- acid ball */
        BF_WAND_ACID_BALL => wand(st, iv.sv_wand_acid_ball, 2, 120, BORG_ATTACK_ACID),

        /* Wand -- fire ball */
        BF_WAND_FIRE_BALL => wand(st, iv.sv_wand_fire_ball, 2, 144, BORG_ATTACK_FIRE),

        /* Wand -- dragon cold */
        BF_WAND_DRAGON_COLD => wand(st, iv.sv_wand_dragon_cold, 3, 160, BORG_ATTACK_COLD),

        /* Wand -- dragon fire */
        BF_WAND_DRAGON_FIRE => wand(st, iv.sv_wand_dragon_fire, 3, 200, BORG_ATTACK_FIRE),

        /* Wand -- annihilation */
        BF_WAND_ANNIHILATION => wand(st, iv.sv_wand_annihilation, 0, 250, BORG_ATTACK_OLD_DRAIN),

        /* Wand -- drain life */
        BF_WAND_DRAIN_LIFE => wand(st, iv.sv_wand_drain_life, 0, 150, BORG_ATTACK_OLD_DRAIN),

        /* Wand -- wand of wonder */
        BF_WAND_WONDER => wand(st, iv.sv_wand_wonder, 0, 35, BORG_ATTACK_MISSILE),

        /* Staff -- Sleep Monsters */
        BF_STAFF_SLEEP_MONSTERS => staff(st, iv.sv_staff_sleep_monsters, 60, BORG_ATTACK_OLD_SLEEP),

        /* Staff -- Slow Monsters */
        BF_STAFF_SLOW_MONSTERS => staff(st, iv.sv_staff_slow_monsters, 60, BORG_ATTACK_OLD_SLOW),

        /* Staff -- Dispel Evil */
        BF_STAFF_DISPEL_EVIL => staff(st, iv.sv_staff_dispel_evil, 60, BORG_ATTACK_DISP_EVIL),

        /* Staff -- Power */
        BF_STAFF_POWER => staff(st, iv.sv_staff_power, 120, BORG_ATTACK_TURN_ALL),

        /* Staff -- holiness */
        BF_STAFF_HOLINESS => {
            let hp = tr(st, BI_CURHP);
            let max_hp = tr(st, BI_MAXHP);
            let boosted = spell_attack_check(SpellCheck::HolinessBoost { hp, max_hp }, hp < max_hp / 2);
            let dam = if boosted { 500 } else { 120 };
            staff(st, iv.sv_staff_holiness, dam, BORG_ATTACK_DISP_EVIL)
        }

        /* Artifact -- Narthanc- fire bolt 9d8*/
        BF_ACT_FIRE_BOLT => activation(st, act.fire_bolt, 0, 9 * (8 + 1) / 2, BORG_ATTACK_FIRE, true),

        /* Artifact -- Anduril & Firestar- fire ball 72*/
        BF_ACT_FIRE_BALL72 => activation(st, act.fire_ball72, 2, 72, BORG_ATTACK_FIRE, true),

        /* Artifact -- Gothmog- FIRE BALL 144 */
        BF_ACT_FIRE_BALL => activation(st, act.fire_ball, 2, 144, BORG_ATTACK_FIRE, true),

        /* Artifact -- Nimthanc & Paurnimmen- frost bolt 6d8*/
        BF_ACT_COLD_BOLT => activation(st, act.cold_bolt, 0, 6 * (8 + 1) / 2, BORG_ATTACK_COLD, true),

        /* Artifact -- Belangil- frost ball 50 */
        BF_ACT_COLD_BALL50 => activation(st, act.cold_ball50, 2, 50, BORG_ATTACK_COLD, true),

        /* Artifact -- Aranr(u + acute accent)th- frost bolt 12d8*/
        BF_ACT_COLD_BOLT2 => activation(st, act.cold_bolt2, 0, 12 * (8 + 1) / 2, BORG_ATTACK_COLD, true),

        /* Artifact -- Ringil- frost ball 100*/
        BF_ACT_COLD_BALL100 => activation(st, act.cold_ball100, 2, 100, BORG_ATTACK_COLD, true),

        /* Artifact -- Dethanc- electric bolt 6d6*/
        BF_ACT_ELEC_BOLT => activation(st, act.elec_bolt, -1, 6 * (6 + 1) / 2, BORG_ATTACK_ELEC, true),

        /* Artifact -- Rilia- poison gas 12*/
        BF_ACT_STINKING_CLOUD => activation(st, act.stinking_cloud, 2, 12, BORG_ATTACK_POIS, true),

        /* Artifact -- Theoden- drain Life 120*/
        BF_ACT_DRAIN_LIFE2 => activation(st, act.drain_life2, 0, 120, BORG_ATTACK_OLD_DRAIN, true),

        /* Artifact -- Totila- confustion */
        BF_ACT_CONFUSE2 => activation(st, act.confuse2, 0, 20, BORG_ATTACK_OLD_CONF, true),

        /* Artifact -- Holcolleth -- sleep ii and sanctuary */
        BF_ACT_SLEEPII => borg_attack_aux_artifact_holcolleth(st),

        /* Artifact -- TURMIL- drain life 90 */
        BF_ACT_DRAIN_LIFE1 => activation(st, act.drain_life1, 0, 90, BORG_ATTACK_OLD_DRAIN, true),

        /* Artifact -- Fingolfin- spikes 150 */
        BF_ACT_ARROW => activation(st, act.arrow, 0, 150, BORG_ATTACK_MISSILE, true),

        /* Artifact -- Cammithrim- Magic Missile 3d4 */
        BF_ACT_MISSILE => activation(st, act.missile, 0, 3 * (4 + 1) / 2, BORG_ATTACK_MISSILE, true),

        /* Artifact -- Paurnen- ACID bolt 5d8 */
        BF_ACT_ACID_BOLT => activation(st, act.acid_bolt, 0, 5 * (8 + 1) / 2, BORG_ATTACK_ACID, true),

        /* Artifact -- INGWE- DISPEL EVIL X5 */
        BF_ACT_DISPEL_EVIL => activation(st, act.dispel_evil, 10, estimate(Estimate::ActivationDispelEvil, 10 + (cl * 5) / 2), BORG_ATTACK_DISP_EVIL, true),

        /* Artifact -- E(o + diaresis)l -- Mana Bolt 12d8 */
        BF_ACT_MANA_BOLT => activation(st, act.mana_bolt, 0, (12 * (8 + 1)) / 2, BORG_ATTACK_MANA, true),

        /* Artifact -- Razorback and Mediator */
        BF_ACT_STAR_BALL => activation(st, act.star_ball, 3, 150, BORG_ATTACK_ELEC, true),

        /* Artifact -- Gil-galad */
        BF_ACT_STARLIGHT2 => activation(st, act.starlight2, 7, (10 * (8 + 1)) / 2, BORG_ATTACK_LIGHT, false),

        /* Artifact -- randarts */
        BF_ACT_STARLIGHT => activation(st, act.starlight, 7, (6 * (8 + 1)) / 2, BORG_ATTACK_LIGHT, false),

        BF_ACT_MON_SLOW => activation(st, act.mon_slow, 0, 20, BORG_ATTACK_OLD_SLOW, true),

        BF_ACT_MON_CONFUSE => activation(st, act.mon_confuse, 0, 2 * (6 + 1) / 2, BORG_ATTACK_OLD_CONF, true),

        BF_ACT_SLEEP_ALL => activation(st, act.sleep_all, 0, 60, BORG_ATTACK_OLD_SLEEP, true),

        BF_ACT_FEAR_MONSTER => activation(st, act.mon_scare, 0, 2 * (6 + 1) / 2, BORG_ATTACK_TURN_ALL, true),

        BF_ACT_LIGHT_BEAM => activation(st, act.light_line, -1, 6 * (8 + 1) / 2, BORG_ATTACK_LIGHT_WEAK, true),

        BF_ACT_DRAIN_LIFE3 => activation(st, act.drain_life3, 0, 150, BORG_ATTACK_OLD_DRAIN, true),

        BF_ACT_DRAIN_LIFE4 => activation(st, act.drain_life4, 0, 250, BORG_ATTACK_OLD_DRAIN, true),

        BF_ACT_ELEC_BALL => activation(st, act.elec_ball, 2, 64, BORG_ATTACK_ELEC, true),

        BF_ACT_ELEC_BALL2 => activation(st, act.elec_ball2, 2, 250, BORG_ATTACK_ELEC, true),

        BF_ACT_ACID_BOLT2 => activation(st, act.acid_bolt2, 0, 10 * (8 + 1) / 2, BORG_ATTACK_ACID, true),

        BF_ACT_ACID_BOLT3 => activation(st, act.acid_bolt3, 0, 12 * (8 + 1) / 2, BORG_ATTACK_ACID, true),

        BF_ACT_ACID_BALL => activation(st, act.acid_ball, 2, 120, BORG_ATTACK_ACID, true),

        BF_ACT_COLD_BALL160 => activation(st, act.cold_ball160, 2, 160, BORG_ATTACK_COLD, true),

        BF_ACT_COLD_BALL2 => activation(st, act.cold_ball2, 2, 200, BORG_ATTACK_COLD, true),

        BF_ACT_FIRE_BALL2 => activation(st, act.fire_ball2, 2, 120, BORG_ATTACK_FIRE, true),

        BF_ACT_FIRE_BALL200 => activation(st, act.fire_ball200, 2, 200, BORG_ATTACK_FIRE, true),

        BF_ACT_FIRE_BOLT2 => activation(st, act.fire_bolt2, 0, 12 * (8 + 1) / 2, BORG_ATTACK_FIRE, true),

        BF_ACT_FIRE_BOLT3 => activation(st, act.fire_bolt3, 0, 16 * (8 + 1) / 2, BORG_ATTACK_FIRE, true),

        BF_ACT_DISPEL_EVIL60 => activation(st, act.dispel_evil60, 10, 60, BORG_ATTACK_DISP_EVIL, false),

        BF_ACT_DISPEL_UNDEAD => activation(st, act.dispel_undead, 10, 60, BORG_ATTACK_DISP_UNDEAD, false),

        BF_ACT_DISPEL_ALL => activation(st, act.dispel_all, 10, 60, BORG_ATTACK_DISP_ALL, false),

        BF_ACT_LOSSLOW => activation(st, act.losslow, 10, 20, BORG_ATTACK_OLD_SLOW, false),

        BF_ACT_LOSSLEEP => activation(st, act.lossleep, 10, 20, BORG_ATTACK_OLD_SLEEP, false),

        BF_ACT_LOSCONF => activation(st, act.losconf, 10, 5 + ((5 + 1) / 2), BORG_ATTACK_OLD_CONF, false),

        /* (rad is still 0 here) */
        BF_ACT_WONDER => activation(st, act.wonder, 0, 5 + ((5 + 1) / 2), BORG_ATTACK_MISSILE, true),

        BF_ACT_STAFF_HOLY => {
            let hp = tr(st, BI_CURHP);
            let max_hp = tr(st, BI_MAXHP);
            let boosted = spell_attack_check(SpellCheck::HolinessBoost { hp, max_hp }, hp < max_hp / 2);
            let dam = if boosted { 500 } else { 120 };
            /* The effect floods the area with goodness: an area-of-sight
             * dispel, not a single-target bolt. */
            activation(st, act.staff_holy, 10, dam, BORG_ATTACK_DISP_EVIL, false)
        }

        BF_ACT_RING_ACID => activation(st, act.ring_acid, 2, 70, BORG_ATTACK_ACID, true),

        BF_ACT_RING_FIRE => activation(st, act.ring_flames, 2, 80, BORG_ATTACK_FIRE, true),

        BF_ACT_RING_ICE => activation(st, act.ring_ice, 2, 75, BORG_ATTACK_ICE, true),

        BF_ACT_RING_LIGHTNING => activation(st, act.ring_lightning, 2, 85, BORG_ATTACK_ELEC, true),

        BF_ACT_DRAGON_BLUE => activation(st, act.dragon_blue, 2, 150, BORG_ATTACK_ELEC, true),

        BF_ACT_DRAGON_GREEN => activation(st, act.dragon_green, 2, 150, BORG_ATTACK_POIS, true),

        BF_ACT_DRAGON_RED => activation(st, act.dragon_red, 2, 200, BORG_ATTACK_FIRE, true),

        BF_ACT_DRAGON_MULTIHUED => best_of(
            st,
            &[BORG_ATTACK_ELEC, BORG_ATTACK_COLD, BORG_ATTACK_ACID, BORG_ATTACK_POIS, BORG_ATTACK_FIRE],
            |st, t, x| borg_attack_aux_activation(st, act.dragon_multihued, 2, 250, t, true, x),
        ),

        BF_ACT_DRAGON_GOLD => activation(st, act.dragon_gold, 2, 150, BORG_ATTACK_SOUND, true),

        BF_ACT_DRAGON_CHAOS => best_of(st, &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN], |st, t, x| {
            borg_attack_aux_activation(st, act.dragon_chaos, 2, 220, t, true, x)
        }),

        BF_ACT_DRAGON_LAW => best_of(st, &[BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], |st, t, x| {
            borg_attack_aux_activation(st, act.dragon_law, 2, 220, t, true, x)
        }),

        BF_ACT_DRAGON_BALANCE => best_of(
            st,
            &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN, BORG_ATTACK_SOUND, BORG_ATTACK_SHARD],
            |st, t, x| borg_attack_aux_activation(st, act.dragon_balance, 2, 250, t, true, x),
        ),

        BF_ACT_DRAGON_SHINING => best_of(st, &[BORG_ATTACK_LIGHT, BORG_ATTACK_DARK], |st, t, x| {
            borg_attack_aux_activation(st, act.dragon_shining, 2, 200, t, true, x)
        }),

        BF_ACT_DRAGON_POWER => activation(st, act.dragon_power, 2, 300, BORG_ATTACK_MISSILE, true),

        /* Ring of ACID */
        BF_RING_ACID => ring(st, iv.sv_ring_acid, 70, BORG_ATTACK_ACID),

        /* Ring of FLAMES */
        BF_RING_FIRE => ring(st, iv.sv_ring_flames, 80, BORG_ATTACK_FIRE),

        /* Ring of ICE */
        BF_RING_ICE => ring(st, iv.sv_ring_ice, 75, BORG_ATTACK_ICE),

        /* Ring of LIGHTNING */
        BF_RING_LIGHTNING => ring(st, iv.sv_ring_lightning, 85, BORG_ATTACK_ELEC),

        /* Dragon Scale Mail can be activated as well */
        BF_DRAGON_BLUE => dragon(st, iv.sv_dragon_blue, 20, 150, BORG_ATTACK_ELEC),

        BF_DRAGON_WHITE => dragon(st, iv.sv_dragon_white, 20, 100, BORG_ATTACK_COLD),

        BF_DRAGON_BLACK => dragon(st, iv.sv_dragon_black, 20, 120, BORG_ATTACK_ACID),

        BF_DRAGON_GREEN => dragon(st, iv.sv_dragon_green, 20, 150, BORG_ATTACK_POIS),

        BF_DRAGON_RED => dragon(st, iv.sv_dragon_red, 2, 200, BORG_ATTACK_FIRE),

        BF_DRAGON_MULTIHUED => best_of(
            st,
            &[BORG_ATTACK_ELEC, BORG_ATTACK_COLD, BORG_ATTACK_ACID, BORG_ATTACK_POIS, BORG_ATTACK_FIRE],
            |st, t, x| borg_attack_aux_dragon(st, iv.sv_dragon_multihued, 20, 250, t, x),
        ),

        BF_DRAGON_GOLD => dragon(st, iv.sv_dragon_gold, 20, 150, BORG_ATTACK_SOUND),

        BF_DRAGON_CHAOS => best_of(st, &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN], |st, t, x| {
            borg_attack_aux_dragon(st, iv.sv_dragon_chaos, 20, 220, t, x)
        }),

        BF_DRAGON_LAW => best_of(st, &[BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], |st, t, x| {
            borg_attack_aux_dragon(st, iv.sv_dragon_law, 20, 220, t, x)
        }),

        BF_DRAGON_BALANCE => best_of(
            st,
            &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN, BORG_ATTACK_SOUND, BORG_ATTACK_SHARD],
            |st, t, x| borg_attack_aux_dragon(st, iv.sv_dragon_balance, 20, 250, t, x),
        ),

        BF_DRAGON_SHINING => best_of(st, &[BORG_ATTACK_LIGHT, BORG_ATTACK_DARK], |st, t, x| {
            borg_attack_aux_dragon(st, iv.sv_dragon_shining, 20, 200, t, x)
        }),

        BF_DRAGON_POWER => dragon(st, iv.sv_dragon_power, 20, 300, BORG_ATTACK_MISSILE),

        /* Oops */
        _ => 0,
    }
}

/// Attack nearby monsters, in the best possible way, if any
/// (`borg_attack`).
///
/// We consider a variety of possible attacks, including physical attacks
/// on adjacent monsters, missile attacks on nearby monsters, spell/prayer
/// attacks on nearby monsters, and wand/rod attacks on nearby monsters.
///
/// Basically, for each of the known "types" of attack, we "simulate" the
/// "optimal" result of using that attack, and then we "apply" the "type"
/// of attack which appears to have the "optimal" result.
///
/// When calculating the "result" of using an attack, we only consider the
/// effect of the attack on visible, on-screen, known monsters, which are
/// within 16 grids of the player.  This prevents most "spurious" attacks,
/// but we can still be fooled by situations like creeping coins which die
/// while out of sight, leaving behind a pile of coins, which we then find
/// again, and attack with distance attacks, which have no effect.  Perhaps
/// we should "expect" certain results, and take note of failure to observe
/// those effects.  XXX XXX XXX
pub fn borg_attack(st: &mut BorgState, boosted_bravery: bool) -> bool {
    use crate::track_r::attack_target_check as check_target;
    use crate::track_r::attack_targets::Check;

    let mut best = CombatChoice::NONE;
    let mut adjacent_monster = false;

    /* Nobody around */
    if st.kills.cnt == 0 {
        return false;
    }

    /* Set the attacking flag so that danger is boosted for monsters */
    /* we want to attack first. */
    st.traits.attacking = true;

    /* Reset list */
    st.flow.temp_n = 0;

    /* Find "nearby" monsters */
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let k = i;
        i += 1;

        /* Monster */
        let kill = st.kills.kills[k as usize];
        let r = kill.r_idx;

        /* Skip dead monsters */
        if r == 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(r) {
            continue;
        }

        let age = borg_timer(st, kill.when);
        if !check_target(Check::Fresh(age), age <= 2) {
            continue;
        }

        let ignoring = st.borg.goal.ignoring;
        let afraid = ignoring && tr(st, BI_ISAFRAID) != 0;
        let multiplies = ignoring && !afraid && rf(r, RF_MULTIPLY);
        if check_target(
            Check::IgnoreBreeder { ignoring, afraid, multiplies },
            ignoring && !afraid && multiplies,
        ) {
            continue;
        }

        /* Low level mages conserve mana in town. */
        let name = engine::race_name(usize::from(r));
        let mage = tr(st, BI_CLASS) == CLASS_MAGE;
        let level = if mage { tr(st, BI_MAXCLEVEL) } else { 0 };
        let depth = if mage && level < 10 { tr(st, BI_CDEPTH) } else { 0 };
        let farmer = mage && level < 10 && depth == 0 && contains(name, b"Farmer");
        if check_target(
            Check::SpareFarmer { mage, level, depth, farmer },
            mage && level < 10 && depth == 0 && farmer,
        ) {
            continue;
        }

        let close_and_fast = i32::from(kill.speed) > tr(st, BI_SPEED) && {
            let distance = engine::distance(st.borg.c, kill.pos);
            check_target(Check::Close { distance, limit: 2 }, distance <= 2)
        };
        if close_and_fast || {
            let distance = engine::distance(st.borg.c, kill.pos);
            check_target(Check::Close { distance, limit: 1 }, distance <= 1)
        } {
            adjacent_monster = true;
        }

        if st.borg.mon.scary {
            if contains(name, b"Grip") || contains(name, b"Fang") {
                /* Fight Grip and Fang. */
            } else if {
                let depth = tr(st, BI_CDEPTH);
                let multiplies = depth <= 5 && depth != 0 && rf(r, RF_MULTIPLY);
                check_target(
                    Check::ShallowBreeder { depth, multiplies },
                    depth <= 5 && depth != 0 && multiplies,
                )
            } {
                /* Fight shallow worms and mice. */
            } else if {
                let level_age = borg_timer(st, st.borg.time.level);
                let town_age = if level_age < 2000 { borg_timer(st, st.borg.time.town) } else { 0 };
                check_target(
                    Check::Lingering { level_age, town_age },
                    level_age >= 2000 || town_age >= 3000,
                )
            } {
                /* Fight after spending too long in the area. */
            } else if {
                let no_retreat = i32::from(st.borg.no_retreat);
                let recalling = st.borg.goal.recalling != 0;
                let descending = st.borg.goal.descending != 0;
                check_target(
                    Check::Forced { boosted: boosted_bravery, no_retreat, recalling, descending },
                    boosted_bravery || no_retreat >= 1 || recalling || descending,
                )
            } {
                borg_note(st, "# Bored, or recalling and fighting a monster on Scaryguy Level.");
            } else if {
                let depth = tr(st, BI_CDEPTH);
                let level = tr(st, BI_CLEVEL);
                check_target(Check::HighLevel { depth, level }, depth * 4 <= level && level > 10)
            } {
                borg_note(st, "# High clevel fighting monster on Scaryguy Level.");
            } else if adjacent_monster {
                borg_note(st, "# Adjacent to monster on Scaryguy Level.");
            } else {
                continue;
            }
        }

        let ag = grid(st, kill.pos.x, kill.pos.y);
        let on_panel = ag.info & BORG_OKAY != 0;
        let in_view = ag.info & BORG_VIEW != 0;
        if !check_target(Check::OnScreen { on_panel, in_view }, on_panel && in_view) {
            continue;
        }

        let distance = engine::distance(st.borg.c, kill.pos);
        let limit = max_range();
        if !check_target(Check::Close { distance, limit }, distance <= limit) {
            continue;
        }

        /* Sometimes the borg can lose a monster index in the grid if there
         * are lots of monsters on screen.  If he does lose one, reinject the
         * index here. */
        if ag.kill == 0 {
            st.cave.grid_mut(kill.pos.x, kill.pos.y).kill = k as u8;
        }

        /* Save the location (careful) */
        st.flow.temp_push(kill.pos.y, kill.pos.x);
    }

    /* No destinations */
    if st.flow.temp_n == 0 {
        st.traits.attacking = false;
        return false;
    }

    /* Simulate */
    st.traits.simulate = true;

    /* some attacks are only possible for random artifacts */
    /* those are lumped at the end so people without random artifacts */
    /* don't look for them. */
    let max_attacks = if engine::player_opt(OPT_birth_randarts) {
        BF_MAX as i32
    } else {
        BF_ACT_STARLIGHT as i32
    };

    let domain = CombatDomain::Attack;
    let mut scores = crate::track_r::observing().then(OrderedPairs::new);
    for g in 0..max_attacks {
        let score = borg_calculate_attack_effectiveness(st, g);
        if let Some(scores) = &mut scores {
            scores.record(g, score);
        }
        best = crate::track_r::combat_selection(CombatSelection {
            domain, best, candidate: CombatChoice { index: g, score },
        });
    }
    /* Nothing good */
    if best.score <= 0 {
        observe_combat_scores(domain, scores, best, None);
        st.traits.attacking = false;
        return false;
    }

    /* Note */
    borg_note(st, &format!("# Performing attack type {} with value {}.", best.index, best.score));

    /* Instantiate */
    st.traits.simulate = false;

    /* Instantiate */
    let result = borg_calculate_attack_effectiveness(st, best.index);
    observe_combat_scores(domain, scores, best, Some(result));

    st.traits.attacking = false;

    /* Success */
    true
}

#[cfg(test)]
mod wait_tests {
    use super::{native_attack_wait, native_wait_effects, AttackWait, WaitDecision, WaitEffect, WaitEffects};

    #[test]
    fn track_r_attack_roll_keeps_strict_cutoff() {
        use super::{native_attack_roll, AttackRoll};

        for (draw, threshold, expected) in [(0, 0, false), (0, 1, true), (1, 1, false), (1, 2, true), (99, 2, false)] {
            let input = AttackRoll { draw, threshold };
            assert_eq!(native_attack_roll(input), expected);
            assert_eq!(input.skip(), expected);
        }
    }

    #[test]
    fn track_r_attack_wait_keeps_simulation_and_execution_effects() {
        for (input, expected) in [
            (AttackWait::BeforeScan { waiting: None }, WaitDecision::Scan),
            (AttackWait::BeforeScan { waiting: Some(false) }, WaitDecision::Scan),
            (AttackWait::BeforeScan { waiting: Some(true) }, WaitDecision::Clear),
            (AttackWait::AfterScan { simulation: None }, WaitDecision::Reject),
            (AttackWait::AfterScan { simulation: Some(true) }, WaitDecision::Score),
            (AttackWait::AfterScan { simulation: Some(false) }, WaitDecision::Execute),
        ] {
            assert_eq!(native_attack_wait(input), expected);
            assert_eq!(input.decision(), expected);
        }
        let effects = WaitEffects([WaitEffect::QueueWait, WaitEffect::NoteMonster, WaitEffect::SetWaiting]);
        assert_eq!(native_wait_effects(), effects);
        assert_eq!(WaitEffects::plan(), effects);
    }
}

#[cfg(test)]
mod projectile_tests {
    use super::{
        native_ammo_choice, native_projectile_damage, native_ranged_target, native_spell_cost,
        AmmoChoice, ManaReserves, ProjectileRule, RangedTarget, SpellCost,
    };

    #[test]
    fn track_r_spell_cost_keeps_primary_exemption_and_compound_reserves() {
        let mut cost = SpellCost {
            score: 100, mana: 10, uses_escape_reserve: true,
            ordinary: Some(ManaReserves { small_pool: false, below_half: true, below_third: true }),
        };
        assert_eq!(native_spell_cost(cost), -7490);
        assert_eq!(cost.score(), -7490);
        cost.ordinary = None;
        assert_eq!(native_spell_cost(cost), -7400);
        assert_eq!(cost.score(), -7400);
        let cost = SpellCost {
            score: 16, mana: 9, uses_escape_reserve: false,
            ordinary: Some(ManaReserves { small_pool: true, below_half: false, below_third: false }),
        };
        assert_eq!(native_spell_cost(cost), -2);
        assert_eq!(cost.score(), -2);
    }

    #[test]
    fn track_r_projectile_target_and_ammo_use_distinct_ties() {
        for (score, distance, expected) in [(7, 5, true), (7, 6, false), (8, 8, true), (6, 3, false)] {
            let target = RangedTarget { has_target: true, score, distance, best_score: 7, best_distance: 5 };
            assert_eq!(native_ranged_target(target), expected);
            assert_eq!(target.preferred(), expected);
        }
        for (score, value, expected) in [(7, 9, true), (7, 10, false), (8, 12, true), (6, 1, false)] {
            let ammo = AmmoChoice { score, value, best_score: 7, best_value: 10 };
            assert_eq!(native_ammo_choice(ammo), expected);
            assert_eq!(ammo.preferred(), expected);
        }
    }

    #[test]
    fn track_r_projectile_damage_preserves_arrow_cutoff_and_immunity_order() {
        use ProjectileRule::*;

        for (rule, expected) in [
            (Arrow { multiplier: 3, point_blank_nonunique: true, chance: 80, armor: 100 }, 10),
            (Arrow { multiplier: 3, point_blank_nonunique: false, chance: 79, armor: 100 }, 0),
            (Element { immune: true, vulnerable: true }, 0),
            (Element { immune: false, vulnerable: true }, 34),
            (DamageIf(false), 0),
            (DoubleIf(false), 17),
        ] {
            assert_eq!(native_projectile_damage(rule, 17), expected);
            assert_eq!(rule.damage(17), expected);
        }
    }
}

#[cfg(test)]
mod melee_tests {
    #[test]
    fn track_r_melee_damage_keeps_order_and_hit_cutoffs() {
        use super::{native_melee_damage, native_melee_hit, MeleeDamage, MeleeHit, MeleeSlays};

        let damage = MeleeDamage {
            dice: 3, sides: 4, slays: MeleeSlays { lesser: true, slay_or_brand: true, greater: false },
            weapon_bonus: 2, player_bonus: -1, blows: 2,
        };
        assert_eq!(native_melee_damage(damage), 44);
        assert_eq!(damage.damage(), 44);
        for (skill, armor, experienced, caster_with_mana, expected) in [
            (40, 100, false, false, 1),
            (60, 100, false, false, 60),
            (100, 10, true, false, 105),
            (100, 10, true, true, 95),
            (0, 0, false, true, 1),
        ] {
            let hit = MeleeHit { damage: 100, skill, player_to_hit: 0, weapon_to_hit: 0, armor, experienced, caster_with_mana };
            assert_eq!(native_melee_hit(hit), expected);
            assert_eq!(hit.expected_damage(), expected);
        }
    }

    #[test]
    fn track_r_melee_priority_preserves_caps_and_compound_bonuses() {
        use super::{native_melee_priority, MeleePriority};

        let mut input = MeleePriority {
            damage: 22, cap: Some(10), prefer_casting: true, dungeon_unique: false,
            town_unique_below_level_five: None, breeder: true, summoner: true, questor: true,
        };
        assert_eq!(native_melee_priority(input), 192);
        assert_eq!(input.score(), 192);
        input.town_unique_below_level_five = Some(true);
        assert_eq!(native_melee_priority(input), 0);
        assert_eq!(input.score(), 0);
    }

    #[test]
    fn track_r_melee_scoring_keeps_partial_bonus_and_last_equal_target() {
        use super::{native_melee_score, native_melee_target, MeleeScore, MeleeTarget};

        for (partial_at_high_level, expected) in [(true, 18), (false, -9)] {
            let input = MeleeScore { damage: 20, danger: -29, partial_at_high_level };
            assert_eq!(native_melee_score(input), expected);
            assert_eq!(input.score(), expected);
        }
        for (previous, score, expected) in [(None, -1, true), (Some(7), 6, false), (Some(7), 7, true)] {
            let input = MeleeTarget { previous, score };
            assert_eq!(native_melee_target(input), expected);
            assert_eq!(input.preferred(), expected);
        }
    }
}

#[cfg(test)]
mod town_oil_tests {
    use super::oil_reserved;
    #[test]
    fn throwing_oil_does_not_wait_for_unneeded_lantern_fuel_with_a_torch() {
        assert!(!oil_reserved(true, 0, 0, false));
        assert!(oil_reserved(true, 1, 1, false));
        assert!(!oil_reserved(true, 1, 2, false));
        assert!(!oil_reserved(true, 1, 1, true));
        assert!(oil_reserved(true, 3, 3, false), "a longer forecast can need several fuel bottles");
        assert!(!oil_reserved(true, 0, 1, false), "a filled lantern can cover the forecast already");
        assert!(oil_reserved(false, 0, 0, false), "control retains its original behaviour");
    }
}
