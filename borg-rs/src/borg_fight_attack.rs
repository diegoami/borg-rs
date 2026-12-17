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
//! type (`borg_calculate_attack_effectiveness`, scoring only),
//! and performs the best one. Most attacks go through `borg_launch_bolt`,
//! which scores bolts, beams, balls and "dispels" at every target (and the
//! grids next to it), or `borg_launch_arc` for arcs and cones.

use crate::borg_danger::Means;
use crate::borg_types::{Dir, EffectChoice, Slot};
use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, DUNGEON_HGT, DUNGEON_WID};
use crate::borg_cave_util::{borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_danger::{borg_danger, borg_danger_as, borg_danger_one_kill, borg_danger_one_kill_as, Me};
use crate::borg_trait::TraitState;
use crate::borg_flow_kill::borg_race_name;
use crate::borg_flow_misc::borg_extract_dir;
use crate::borg_inventory::{borg_slot, borg_wield_slot};
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_goal::GoalChange;
use crate::borg_io::{borg_note, borg_note_bytes, borg_queue_direction, Notes};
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
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// The module's globals (borg-fight-attack.c).
pub struct FightAttackState {
    /// `successful_target`: zero is "haven't shot", positive is "good to
    /// shoot current target", negative is "shot and missed", -12 and lower
    /// is "do not shoot".
    pub successful_target: i32,
    /// `target_closest`
    pub target_closest: i32,
}

impl Default for FightAttackState {
    fn default() -> Self {
        FightAttackState { successful_target: 0, target_closest: 0 }
    }
}

/// The Teleport Other list (`borg_tp_other_*`): the monsters in the line of
/// a Teleport Other being scored, which the danger leaves out. The donor
/// kept it in the live state, filled it while scoring a location and
/// emptied it before `borg_launch_bolt` returned, so outside a score it was
/// always empty; a score keeps it in its [`FightScratch`] (Track O, O3).
#[derive(Clone)]
pub struct TpOther {
    /// `borg_tp_other_n`
    pub n: i16,
    /// `borg_tp_other_x`
    pub x: [u8; 255],
    /// `borg_tp_other_y`
    pub y: [u8; 255],
    /// `borg_tp_other_index`
    pub index: [i32; 255],
}

impl TpOther {
    pub const fn empty() -> Self {
        TpOther { n: 0, x: [0; 255], y: [0; 255], index: [0; 255] }
    }
}

/// What a fight score may change while it scores (Track O, O3). The donor
/// changed these on the live state while simulating; a score takes the
/// state as `&BorgState` and changes them here instead.
pub(crate) struct FightScratch {
    /// `successful_target`, copied in; a score resets a long miss streak
    /// (`missed_before`), which is written back to the state afterwards.
    pub successful_target: i32,
    /// `target_closest`, copied in; a score resets a missed tap, which is
    /// written back to the state afterwards.
    pub target_closest: i32,
    /// The Teleport Other list of the location being scored.
    pub tp_other: TpOther,
    /// Draw the paranoia rolls: the donor drew them only while simulating,
    /// so a score for a decision draws them and the score a perform repeats
    /// (the donor's second pass) does not.
    pub roll_paranoia: bool,
    /// What the donor did while scoring that shows: the notes it wrote, and
    /// (when not simulating, in its second pass) the locations
    /// `borg_launch_bolt` and `borg_launch_arc` targeted, in order.
    pub events: Vec<FightEvent>,
}

/// A note or a target a fight score records (see [`FightScratch`]).
pub(crate) enum FightEvent {
    /// A note the donor wrote while scoring (in both passes).
    Note(Vec<u8>),
    /// A note the donor wrote only in its second pass.
    NoteWhenPerforming(Vec<u8>),
    /// A location the donor targeted in its second pass, and whether a
    /// monster was required there.
    Target(loc, bool),
    /// The target list (`borg_temp_*`) the donor left in the live state:
    /// the Teleport Other defences fill it, and `borg_has_distance_attack`
    /// reads whatever was left there.
    TempList(Vec<(i32, i32)>),
    /// The wait for an approaching monster is over (`borg.goal.waiting`).
    ClearWaiting,
}

/// Write a target list into the live `borg_temp_*`, as the donor left it.
fn set_temp_list(w: &mut crate::borg_flow::FlowWork, list: &[(i32, i32)]) {
    w.temp_n = 0;
    for &(y, x) in list {
        w.temp_push(loc { y: y, x: x });
    }
}

impl FightScratch {
    /// The scratch of the scores that choose a fight move.
    pub(crate) fn scoring(st: &BorgState) -> Self {
        FightScratch {
            successful_target: st.fight_attack.successful_target,
            target_closest: st.fight_attack.target_closest,
            tp_other: TpOther::empty(),
            roll_paranoia: true,
            events: Vec::new(),
        }
    }

    /// The scratch of the score a perform repeats.
    pub(crate) fn performing(st: &BorgState) -> Self {
        FightScratch { roll_paranoia: false, ..FightScratch::scoring(st) }
    }

    /// Ask for a note.
    pub(crate) fn note(&mut self, what: &str) {
        self.events.push(FightEvent::Note(what.as_bytes().to_vec()));
    }

    /// Add the notes a score asked for, in order.
    pub(crate) fn add_notes(&mut self, notes: Notes) {
        for (when_performing, what) in notes.into_entries() {
            self.events.push(if when_performing {
                FightEvent::NoteWhenPerforming(what)
            } else {
                FightEvent::Note(what)
            });
        }
    }

    /// Write back what the scores changed and write their notes.
    pub(crate) fn end_scoring(self, st: &mut BorgState) {
        st.fight_attack.successful_target = self.successful_target;
        st.fight_attack.target_closest = self.target_closest;
        for event in self.events {
            match event {
                FightEvent::Note(what) => borg_note_bytes(&st.log, &what),
                FightEvent::TempList(list) => set_temp_list(st.work.get_mut(), &list),
                FightEvent::ClearWaiting => st.borg.goal.set_waiting(false),
                FightEvent::NoteWhenPerforming(_) | FightEvent::Target(..) => {}
            }
        }
    }

    /// Write back what the repeated score changed, then write its notes and
    /// aim at its targets, in order, as the donor's second pass did. The
    /// writes are records (Track O3, O20): the executor makes them after the
    /// check, and nothing in the check reads them before. Returns the last
    /// location targeted, which the Teleport Other defences log as the
    /// donor read it back from `borg_target_loc`.
    pub(crate) fn end_performing(self, st: &BorgState) -> Option<loc> {
        borg_record(
            &st.cmds,
            Record::FightTargets { successful: self.successful_target, closest: self.target_closest },
        );
        let mut last = None;
        for event in self.events {
            match event {
                FightEvent::Note(what) | FightEvent::NoteWhenPerforming(what) => borg_note_bytes(&st.log, &what),
                FightEvent::TempList(list) => borg_record(&st.cmds, Record::TempList(list)),
                FightEvent::ClearWaiting => borg_record(&st.cmds, Record::Goal(GoalChange::Waiting(false))),
                FightEvent::Target(g, require_monster) => {
                    /* Save the location */
                    borg_record(&st.cmds, Record::Goal(GoalChange::Aim(g)));

                    /* Target the location */
                    let _ = borg_target(st, g, require_monster);
                    last = Some(g);
                }
            }
        }
        last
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

/// `borg.trait[i]`
fn tr(borg: &crate::borg::Borg, i: u32) -> i32 {
    borg.tr(i)
}

/// `borg.avoidance` (promoted to `int`).
fn avoid(borg: &crate::borg::Borg) -> i32 {
    i32::from(borg.avoidance)
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// A copy of `borg_grids[y][x]`.
fn grid(cave: &crate::borg_cave::CaveState, at: loc) -> BorgGrid {
    let (x, y) = (at.x, at.y);
    *cave.grid(loc { x: x, y: y })
}

/// `z_info->max_range`
fn max_range() -> i32 {
    i32::from(crate::knowledge::z_info().max_range)
}

/// `kill->r_idx >= z_info->r_max - 1` ("player ghosts").
fn is_ghost(r_idx: crate::borg_types::RaceIdx) -> bool {
    i32::from(r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf(r_idx: crate::borg_types::RaceIdx, flag: u32) -> bool {
    crate::knowledge::race_flag_has(r_idx, flag)
}

/// `rsf_has(r_info[r_idx].spell_flags, flag)`
fn rsf(r_idx: crate::borg_types::RaceIdx, flag: u32) -> bool {
    crate::knowledge::flag_has(&crate::knowledge::race(r_idx).spell_flags, flag as i32)
}

/// `r_ptr->friends || r_ptr->friends_base`
fn has_friends(r_idx: crate::borg_types::RaceIdx) -> bool {
    let r = crate::knowledge::race(r_idx);
    r.has_friends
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
fn cant_aim(borg: &crate::borg::Borg) -> bool {
    tr(&borg, BI_ISBLIND) != 0 || tr(&borg, BI_ISCONFUSED) != 0 || tr(&borg, BI_ISIMAGE) != 0
}

/// "Paranoia": the donor's `borg_simulate && randint0(100) < pct`; the
/// scratch's `roll_paranoia` stands for the flag (the RNG is drawn only
/// while scoring).
fn paranoia(sc: &FightScratch, pct: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    sc.roll_paranoia && rng.randint0(100) < pct
}

/// "Not if low on food": no food, weak and able to cure it by magic.
fn low_on_food(m: &Means) -> bool {
    tr(m.borg, BI_FOOD) == 0
        && (tr(m.borg, BI_ISWEAK) != 0
            && (borg_spell_legal(m, REMOVE_HUNGER) || borg_spell_legal(m, HERBAL_CURING)))
}

/// `borg_danger_one_kill(borg.c.y, borg.c.x, c, i, true, full)`
fn danger_one_here(st: &BorgState, c: i32, i: i32, full_damage: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger_one_kill(st, loc { y: y, x: x }, c, i, true, full_damage)
}

/// `borg_danger(borg.c.y, borg.c.x, c, average, false)`
fn danger_here(st: &BorgState, c: i32, average: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, loc { y: y, x: x }, c, average, false)
}

/// `distance(borg.c, loc(x, y))`
fn dist_to(borg: &crate::borg::Borg, at: loc) -> i32 {
    let (x, y) = (at.x, at.y);
    crate::knowledge::distance(borg.c, loc { x, y })
}

/// The "power" of a monster, promoted to `int`.
fn power(kills: &crate::borg_flow_kill::KillState, i: usize) -> i32 {
    i32::from(kills.kills[i].power)
}

/// Record monster `i` in the Teleport Other list (`borg_tp_other_*`).
/// Panics past the 255 entries, where C writes past the arrays.
fn tp_other_add(kills: &crate::borg_flow_kill::KillState, sc: &mut FightScratch, i: i32) {
    let pos = kills.kills[i as usize].pos;
    let tp = &mut sc.tp_other;
    let n = tp.n as usize;
    tp.index[n] = i;
    tp.y[n] = pos.y as u8;
    tp.x[n] = pos.x as u8;
    tp.n = tp.n.wrapping_add(1);
}

/// The summoner test (`rsf_has(.., RSF_S_*) || ...`); `hi_dragon` adds
/// `RSF_S_HI_DRAGON`, which the melee version leaves out.
fn is_summoner(r_idx: crate::borg_types::RaceIdx, hi_dragon: bool) -> bool {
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

/// One attack move of the catalogue, with its parameters (the arms of the
/// donor's `borg_calculate_attack_effectiveness`, Track O, O3).
#[derive(Clone, Copy)]
enum AttackMove {
    Nothing,
    Rest,
    Thrust,
    Launch,
    Object,
    Bolt { spell: borg_spells, rad: i32, dam: i32, typ: i32, max: i32, is_arc: bool },
    BoltReserve { spell: borg_spells, rad: i32, dam: i32, typ: i32, max: i32 },
    Dispel { spell: borg_spells, dam: i32, typ: i32 },
    Rod { sval: i32, rad: i32, dam: i32, typ: i32 },
    Staff { sval: i32, dam: i32, typ: i32 },
    Ring { sval: i32, dam: i32, typ: i32 },
    Dragon { sval: i32, rad: i32, dam: i32, typ: i32, selection: i32 },
    Wand { sval: i32, rad: i32, dam: i32, typ: i32, selection: i32 },
    Activation { activation: crate::borg_types::ActIdx, rad: i32, dam: i32, typ: i32, aim: bool, selection: i32 },
    Unknown { dam: i32, typ: i32, rod: bool },
    Crush,
    Trance,
    VampireStrike,
    Whirlwind,
    Leap,
    Maim,
    Holcolleth,
    /// A breath weapon with several effects: the best of them.
    BestOf { types: &'static [u32], each: Breath },
}

/// The breath weapon a [`AttackMove::BestOf`] uses for each effect.
#[derive(Clone, Copy)]
enum Breath {
    Activation { activation: crate::borg_types::ActIdx, rad: i32, dam: i32 },
    Dragon { sval: i32, rad: i32, dam: i32 },
}

impl Breath {
    /// The move for effect `typ`, the `selection`th of the list.
    fn effect(self, typ: u32, selection: i32) -> AttackMove {
        match self {
            Breath::Activation { activation, rad, dam } => {
                AttackMove::Activation { activation, rad, dam, typ: typ as i32, aim: true, selection }
            }
            Breath::Dragon { sval, rad, dam } => {
                AttackMove::Dragon { sval, rad, dam, typ: typ as i32, selection }
            }
        }
    }
}

/// The attack move of the given "type" (the catalogue of the donor's
/// `borg_calculate_attack_effectiveness`).
fn attack_move(acts: &crate::borg_item_activation::ActivationIds, borg: &crate::borg::Borg, item_val: &crate::borg_item_val::ItemValState, attack_type: i32) -> AttackMove {
    let cl = tr(&borg, BI_CLEVEL);
    let mr = max_range();
    let iv = item_val;
    let act = acts;

    /* Analyze */
    match attack_type as u32 {
        /* Wait on grid for monster to approach me */
        BF_REST => AttackMove::Rest,

        /* Physical attack */
        BF_THRUST => AttackMove::Thrust,

        /* Fired missile attack */
        BF_LAUNCH => AttackMove::Launch,

        /* Object attack */
        BF_OBJECT => AttackMove::Object,

        /* Spell -- slow monster */
        BF_SPELL_SLOW_MONSTER => AttackMove::Bolt { spell: SLOW_MONSTER, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_SLOW as i32, max: mr, is_arc: false },

        /* Spell -- confuse monster */
        BF_SPELL_CONFUSE_MONSTER => AttackMove::Bolt { spell: CONFUSE_MONSTER, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_CONF as i32, max: mr, is_arc: false },

        BF_SPELL_SLEEP_III => AttackMove::Dispel { spell: MASS_SLEEP, dam: 10, typ: BORG_ATTACK_OLD_SLEEP as i32 },

        /* Spell -- magic missile */
        BF_SPELL_MAGIC_MISSILE => {
            AttackMove::Bolt { spell: MAGIC_MISSILE, rad: 0, dam: ((((cl - 1) / 5) + 3) * (4 + 1)) / 2, typ: BORG_ATTACK_MISSILE as i32, max: mr, is_arc: false }
        }

        /* Spell -- magic missile EMERGENCY*/
        BF_SPELL_MAGIC_MISSILE_RESERVE => AttackMove::BoltReserve { spell: MAGIC_MISSILE, rad: 0, dam: (((cl - 1) / 5) + 3) * (4 + 1), typ: BORG_ATTACK_MISSILE as i32, max: mr },

        /* Spell -- cold bolt */
        BF_SPELL_COLD_BOLT => AttackMove::Bolt { spell: FROST_BOLT, rad: 0, dam: ((((cl - 5) / 3) + 6) * (8 + 1)) / 2, typ: BORG_ATTACK_COLD as i32, max: mr, is_arc: false },

        /* Spell -- kill wall */
        BF_SPELL_STONE_TO_MUD => AttackMove::Bolt { spell: TURN_STONE_TO_MUD, rad: 0, dam: 20 + (30 / 2), typ: BORG_ATTACK_KILL_WALL as i32, max: mr, is_arc: false },

        /* Spell -- light beam */
        BF_SPELL_LIGHT_BEAM => AttackMove::Bolt { spell: SPEAR_OF_LIGHT, rad: -1, dam: 6 * (8 + 1) / 2, typ: BORG_ATTACK_LIGHT_WEAK as i32, max: mr, is_arc: false },

        /* Spell -- stinking cloud */
        BF_SPELL_STINK_CLOUD => AttackMove::Bolt { spell: STINKING_CLOUD, rad: 2, dam: 10 + (cl / 2), typ: BORG_ATTACK_POIS as i32, max: mr, is_arc: false },

        /* Spell -- fire ball */
        BF_SPELL_FIRE_BALL => AttackMove::Bolt { spell: FIRE_BALL, rad: 2, dam: cl * 2, typ: BORG_ATTACK_FIRE as i32, max: mr, is_arc: false },

        /* Spell -- Ice Storm */
        BF_SPELL_COLD_STORM => AttackMove::Dispel { spell: ICE_STORM, dam: (3 * ((cl * 3) + 1)) / 2, typ: BORG_ATTACK_ICE as i32 },

        /* Spell -- Meteor Swarm */
        BF_SPELL_METEOR_SWARM => {
            AttackMove::Bolt { spell: METEOR_SWARM, rad: 1, dam: (30 + cl / 2) + (cl / 20) + 2, typ: BORG_ATTACK_METEOR as i32, max: mr, is_arc: false }
        }

        /* Spell -- Rift */
        BF_SPELL_RIFT => AttackMove::Bolt { spell: RIFT, rad: -1, dam: (cl * 3) + 40, typ: BORG_ATTACK_GRAVITY as i32, max: mr, is_arc: false },

        /* Spell -- mana storm */
        BF_SPELL_MANA_STORM => AttackMove::Bolt { spell: MANA_STORM, rad: 3, dam: 300 + (cl * 2), typ: BORG_ATTACK_MANA as i32, max: mr, is_arc: false },

        /* Spell -- Shock Wave */
        BF_SPELL_SHOCK_WAVE => AttackMove::Bolt { spell: SHOCK_WAVE, rad: 2, dam: cl * 2, typ: BORG_ATTACK_SOUND as i32, max: mr, is_arc: false },

        /* Spell -- Explosion (hack pretend it is all shards) */
        BF_SPELL_EXPLOSION => AttackMove::Bolt { spell: EXPLOSION, rad: 2, dam: (cl * 2) + (cl / 5), typ: BORG_ATTACK_SHARD as i32, max: mr, is_arc: false },

        /* Prayer -- orb of draining */
        BF_PRAYER_HOLY_ORB_BALL => AttackMove::Bolt { spell: ORB_OF_DRAINING, rad: if cl >= 30 { 3 } else { 2 }, dam: ((cl * 3) / 2) + (3 * (6 + 1)) / 2, typ: BORG_ATTACK_HOLY_ORB as i32, max: mr, is_arc: false },

        /* Prayer -- blind creature */
        /* Frighten is a fear effect; scoring it as confusion made the
         * Borg expect a confused monster where the game applies fear. */
        BF_SPELL_BLIND_CREATURE => AttackMove::Bolt { spell: FRIGHTEN, rad: 0, dam: 10, typ: if cfg!(feature = "vanilla-angband") { BORG_ATTACK_OLD_CONF } else { BORG_ATTACK_TURN_ALL } as i32, max: mr, is_arc: false },

        /* Druid - Trance */
        BF_SPELL_TRANCE => AttackMove::Trance,

        /* Prayer -- Dispel Undead */
        BF_PRAYER_DISP_UNDEAD => AttackMove::Dispel { spell: DISPEL_UNDEAD, dam: ((cl * 5) + 1) / 2, typ: BORG_ATTACK_DISP_UNDEAD as i32 },

        /* Prayer -- Dispel Evil */
        BF_PRAYER_DISP_EVIL => AttackMove::Dispel { spell: DISPEL_EVIL, dam: ((cl * 5) + 1) / 2, typ: BORG_ATTACK_DISP_EVIL as i32 },

        /* Prayer -- Dispel Undead */
        BF_PRAYER_DISP_SPIRITS => AttackMove::Dispel { spell: BANISH_SPIRITS, dam: 100, typ: BORG_ATTACK_DISP_SPIRITS as i32 },

        /* Prayer -- Banishment (teleport evil away)*/
        /* This is a defense spell:  done in borg_defense() */

        /* Prayer -- Holy Word also has heal effect and is considered in
         * borg_heal */
        BF_PRAYER_HOLY_WORD => {
            if tr(&borg, BI_MAXHP) - tr(&borg, BI_CURHP) >= 300 {
                /* force him to think the spell is more deadly to get him to
                 * cast it.  This will provide some healing for him.
                 */
                AttackMove::Dispel { spell: HOLY_WORD, dam: cl * 10, typ: BORG_ATTACK_DISP_EVIL as i32 }
            } else {
                /* If he is not wounded don't cast this, use Disp Evil
                 * instead. */
                AttackMove::Dispel { spell: DISPEL_EVIL, dam: ((cl * 3) / 2) - 50, typ: BORG_ATTACK_DISP_EVIL as i32 }
            }
        }

        /* Prayer -- Annihilate */
        BF_SPELL_ANNIHILATE => AttackMove::Bolt { spell: ANNIHILATE, rad: 0, dam: cl * 4, typ: BORG_ATTACK_OLD_DRAIN as i32, max: mr, is_arc: false },

        /* Spell -- Electric Arc */
        BF_SPELL_ELECTRIC_ARC => AttackMove::Bolt { spell: ELECTRIC_ARC, rad: 0, dam: ((((cl - 1) / 5) + 3) * (6 + 1)) / 2, typ: BORG_ATTACK_ELEC as i32, max: cl, is_arc: false },

        BF_SPELL_ACID_SPRAY => AttackMove::Bolt { spell: ACID_SPRAY, rad: 60, dam: ((cl / 2) * (8 + 1)) / 2, typ: BORG_ATTACK_ACID as i32, max: 10, is_arc: true },

        /* Spell -- mana bolt */
        BF_SPELL_MANA_BOLT => AttackMove::Bolt { spell: MANA_BOLT, rad: 0, dam: (cl - 10) * (8 + 1) / 2, typ: BORG_ATTACK_MANA as i32, max: mr, is_arc: false },

        /* Spell -- thrust away */
        BF_SPELL_THRUST_AWAY => AttackMove::Bolt { spell: THRUST_AWAY, rad: 0, dam: cl * (8 + 1) / 2, typ: BORG_ATTACK_FORCE as i32, max: (cl / 10) + 1, is_arc: false },

        /* Spell -- Lightning Strike (HACK pretend it is all elec) */
        BF_SPELL_LIGHTNING_STRIKE => AttackMove::Bolt { spell: LIGHTNING_STRIKE, rad: 0, dam: ((cl / 4) * (4 + 1) / 2) + cl + 5, typ: BORG_ATTACK_ELEC_STRIKE as i32, max: mr, is_arc: false },

        /* Spell -- Earth Rising */
        BF_SPELL_EARTH_RISING => AttackMove::Bolt { spell: EARTH_RISING, rad: 0, dam: (((cl / 3) + 2) * (6 + 1) / 2) + cl + 5, typ: BORG_ATTACK_SHARD as i32, max: (cl / 5) + 4, is_arc: false },

        /* Spell -- Volcanic Eruption */
        /* just count the damage.  The earthquake defense is a side bennie,
         * perhaps... */
        BF_SPELL_VOLCANIC_ERUPTION => {
            AttackMove::Bolt { spell: VOLCANIC_ERUPTION, rad: 0, dam: (((cl * 3) / 2) * ((cl * 3) + 1)) / 2, typ: BORG_ATTACK_FIRE as i32, max: mr, is_arc: false }
        }

        /* Spell -- River of Lightning */
        BF_SPELL_RIVER_OF_LIGHTNING => AttackMove::Bolt { spell: RIVER_OF_LIGHTNING, rad: 20, dam: (cl + 10) * (8 + 1) / 2, typ: BORG_ATTACK_PLASMA as i32, max: 20, is_arc: true },

        /* spell -- Spear of Orom(e + diaresis) */
        BF_SPELL_SPEAR_OF_OROME => AttackMove::Bolt { spell: SPEAR_OF_OROME, rad: 0, dam: ((cl / 2) + (8 + 1)) / 2, typ: BORG_ATTACK_HOLY_ORB as i32, max: mr, is_arc: false },

        /* spell -- Light of Varda */
        BF_SPELL_LIGHT_OF_VARDA => AttackMove::Bolt { spell: LIGHT_OF_VARDA, rad: 0, dam: cl * 5 + 100, typ: BORG_ATTACK_LIGHT as i32, max: mr, is_arc: false },

        /* spell -- Nether Bolt */
        BF_SPELL_NETHER_BOLT => AttackMove::Bolt { spell: NETHER_BOLT, rad: 0, dam: (((cl / 4) + 3) * (4 + 1)) / 2, typ: BORG_ATTACK_NETHER as i32, max: mr, is_arc: false },

        /* spell -- Tap Unlife */
        BF_SPELL_TAP_UNLIFE => AttackMove::Dispel { spell: TAP_UNLIFE, dam: (((cl / 4) + 3) * (4 + 1)) / 2, typ: BORG_ATTACK_TAP_UNLIFE as i32 },

        /* Spell - Crush */
        BF_SPELL_CRUSH => AttackMove::Crush,

        BF_SPELL_SLEEP_EVIL => AttackMove::Dispel { spell: SLEEP_EVIL, dam: cl * 10 + 500, typ: BORG_ATTACK_SLEEP_EVIL as i32 },

        /* spell -- Disenchant */
        BF_SPELL_DISENCHANT => AttackMove::Bolt { spell: DISENCHANT, rad: 0, dam: ((((cl * 2) + 10) + 1) / 2) * 2, typ: BORG_ATTACK_DISEN as i32, max: mr, is_arc: false },

        /* spell -- Frighten */
        BF_SPELL_FRIGHTEN => AttackMove::Bolt { spell: FRIGHTEN, rad: 0, dam: cl, typ: BORG_ATTACK_TURN_ALL as i32, max: mr, is_arc: false },

        /* Spell - Vampire Strike*/
        BF_SPELL_VAMPIRE_STRIKE => AttackMove::VampireStrike,

        /* Spell - Dispel Life */
        BF_PRAYER_DISPEL_LIFE => AttackMove::Bolt { spell: DISPEL_LIFE, rad: 0, dam: ((cl * 3) + 1) / 2, typ: BORG_ATTACK_DRAIN_LIFE as i32, max: mr, is_arc: false },

        /* spell -- Dark Spear */
        BF_SPELL_DARK_SPEAR => AttackMove::Bolt { spell: DARK_SPEAR, rad: 0, dam: (((cl * 2) + 1) / 2) * 2, typ: BORG_ATTACK_DARK as i32, max: mr, is_arc: false },

        /* spell -- Unleash Chaos */
        BF_SPELL_UNLEASH_CHAOS => AttackMove::Bolt { spell: UNLEASH_CHAOS, rad: 0, dam: ((cl + 1) / 2) * 8, typ: BORG_ATTACK_CHAOS as i32, max: mr, is_arc: false },

        /* Spell -- Storm of Darkness */
        BF_SPELL_STORM_OF_DARKNESS => AttackMove::Bolt { spell: STORM_OF_DARKNESS, rad: 4, dam: (((cl * 2) + 1) / 2) * 4, typ: BORG_ATTACK_DARK as i32, max: mr, is_arc: false },

        /* Spell - Curse */
        BF_SPELL_CURSE => {
            /* costs 100hp to cast.  Don't kill yourself doing it */
            if tr(&borg, BI_CURHP) < 120 {
                return AttackMove::Nothing;
            }
            AttackMove::Bolt { spell: CURSE, rad: 0, dam: -1, typ: BORG_ATTACK_CURSE as i32, max: mr, is_arc: false }
        }

        /* spell - Whirlwind Attack */
        BF_SPELL_WHIRLWIND_ATTACK => AttackMove::Whirlwind,

        /* spell - Leap into Battle */
        BF_SPELL_LEAP_INTO_BATTLE => AttackMove::Leap,

        /* spell - Maim Foe */
        BF_SPELL_MAIM_FOE => AttackMove::Maim,

        /* spell - Howl of the Damned */
        BF_SPELL_HOWL_OF_THE_DAMNED => AttackMove::Dispel { spell: HOWL_OF_THE_DAMNED, dam: cl, typ: BORG_ATTACK_TURN_ALL as i32 },

        /* ROD -- slow monster */
        BF_ROD_SLOW_MONSTER => AttackMove::Rod { sval: iv.sv_rod_slow_monster, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_SLOW as i32 },

        /* ROD -- sleep monster */
        BF_ROD_SLEEP_MONSTER => AttackMove::Rod { sval: iv.sv_rod_sleep_monster, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_SLEEP as i32 },

        /* Rod -- elec bolt */
        BF_ROD_ELEC_BOLT => AttackMove::Rod { sval: iv.sv_rod_elec_bolt, rad: -1, dam: 6 * (6 + 1) / 2, typ: BORG_ATTACK_ELEC as i32 },

        /* Rod -- cold bolt */
        BF_ROD_COLD_BOLT => AttackMove::Rod { sval: iv.sv_rod_cold_bolt, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_COLD as i32 },

        /* Rod -- acid bolt */
        BF_ROD_ACID_BOLT => AttackMove::Rod { sval: iv.sv_rod_acid_bolt, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32 },

        /* Rod -- fire bolt */
        BF_ROD_FIRE_BOLT => AttackMove::Rod { sval: iv.sv_rod_fire_bolt, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32 },

        /* Rod -- light beam */
        BF_ROD_LIGHT_BEAM => AttackMove::Rod { sval: iv.sv_rod_light, rad: -1, dam: 6 * (8 + 1) / 2, typ: BORG_ATTACK_LIGHT_WEAK as i32 },

        /* Rod -- drain life */
        BF_ROD_DRAIN_LIFE => AttackMove::Rod { sval: iv.sv_rod_drain_life, rad: 0, dam: 150, typ: BORG_ATTACK_OLD_DRAIN as i32 },

        /* Rod -- elec ball */
        BF_ROD_ELEC_BALL => AttackMove::Rod { sval: iv.sv_rod_elec_ball, rad: 2, dam: 64, typ: BORG_ATTACK_ELEC as i32 },

        /* Rod -- acid ball */
        BF_ROD_COLD_BALL => AttackMove::Rod { sval: iv.sv_rod_cold_ball, rad: 2, dam: 100, typ: BORG_ATTACK_COLD as i32 },

        /* Rod -- acid ball */
        BF_ROD_ACID_BALL => AttackMove::Rod { sval: iv.sv_rod_acid_ball, rad: 2, dam: 120, typ: BORG_ATTACK_ACID as i32 },

        /* Rod -- fire ball */
        BF_ROD_FIRE_BALL => AttackMove::Rod { sval: iv.sv_rod_fire_ball, rad: 2, dam: 144, typ: BORG_ATTACK_FIRE as i32 },

        /* Rod -- unid'd rod */
        BF_ROD_UNKNOWN => AttackMove::Unknown { dam: 75, typ: BORG_ATTACK_MISSILE as i32, rod: true },

        /* Wand -- unid'd wand */
        BF_WAND_UNKNOWN => AttackMove::Unknown { dam: 75, typ: BORG_ATTACK_MISSILE as i32, rod: false },

        /* Wand -- magic missile */
        BF_WAND_MAGIC_MISSILE => AttackMove::Wand { sval: iv.sv_wand_magic_missile, rad: 0, dam: 3 * (4 + 1) / 2, typ: BORG_ATTACK_MISSILE as i32, selection: -1 },

        /* Wand -- slow monster */
        BF_WAND_SLOW_MONSTER => AttackMove::Wand { sval: iv.sv_wand_slow_monster, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_SLOW as i32, selection: -1 },

        /* Wand -- sleep monster */
        BF_WAND_HOLD_MONSTER => AttackMove::Wand { sval: iv.sv_wand_hold_monster, rad: 0, dam: 10, typ: BORG_ATTACK_OLD_SLEEP as i32, selection: -1 },

        /* Wand -- fear monster */
        BF_WAND_FEAR_MONSTER => AttackMove::Wand { sval: iv.sv_wand_fear_monster, rad: 0, dam: 2 * (6 + 1) / 2, typ: BORG_ATTACK_TURN_ALL as i32, selection: -1 },

        /* Wand -- conf monster */
        BF_WAND_CONFUSE_MONSTER => AttackMove::Wand { sval: iv.sv_wand_confuse_monster, rad: 0, dam: 2 * (6 + 1) / 2, typ: BORG_ATTACK_OLD_CONF as i32, selection: -1 },

        /* Wand -- elec bolt */
        BF_WAND_ELEC_BOLT => AttackMove::Wand { sval: iv.sv_wand_elec_bolt, rad: -1, dam: 6 * (6 + 1) / 2, typ: BORG_ATTACK_ELEC as i32, selection: -1 },

        /* Wand -- cold bolt */
        BF_WAND_COLD_BOLT => AttackMove::Wand { sval: iv.sv_wand_cold_bolt, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_COLD as i32, selection: -1 },

        /* Wand -- acid bolt */
        BF_WAND_ACID_BOLT => AttackMove::Wand { sval: iv.sv_wand_acid_bolt, rad: 0, dam: 5 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32, selection: -1 },

        /* Wand -- fire bolt */
        BF_WAND_FIRE_BOLT => AttackMove::Wand { sval: iv.sv_wand_fire_bolt, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, selection: -1 },

        /* Wand -- light beam */
        BF_WAND_LIGHT_BEAM => AttackMove::Wand { sval: iv.sv_wand_light, rad: -1, dam: 6 * (8 + 1) / 2, typ: BORG_ATTACK_LIGHT_WEAK as i32, selection: -1 },

        /* Wand -- stinking cloud */
        BF_WAND_STINKING_CLOUD => AttackMove::Wand { sval: iv.sv_wand_stinking_cloud, rad: 2, dam: 12, typ: BORG_ATTACK_POIS as i32, selection: -1 },

        /* Wand -- elec ball */
        BF_WAND_ELEC_BALL => AttackMove::Wand { sval: iv.sv_wand_elec_ball, rad: 2, dam: 64, typ: BORG_ATTACK_ELEC as i32, selection: -1 },

        /* Wand -- acid ball */
        BF_WAND_COLD_BALL => AttackMove::Wand { sval: iv.sv_wand_cold_ball, rad: 2, dam: 100, typ: BORG_ATTACK_COLD as i32, selection: -1 },

        /* Wand -- acid ball */
        BF_WAND_ACID_BALL => AttackMove::Wand { sval: iv.sv_wand_acid_ball, rad: 2, dam: 120, typ: BORG_ATTACK_ACID as i32, selection: -1 },

        /* Wand -- fire ball */
        BF_WAND_FIRE_BALL => AttackMove::Wand { sval: iv.sv_wand_fire_ball, rad: 2, dam: 144, typ: BORG_ATTACK_FIRE as i32, selection: -1 },

        /* Wand -- dragon cold */
        BF_WAND_DRAGON_COLD => AttackMove::Wand { sval: iv.sv_wand_dragon_cold, rad: 3, dam: 160, typ: BORG_ATTACK_COLD as i32, selection: -1 },

        /* Wand -- dragon fire */
        BF_WAND_DRAGON_FIRE => AttackMove::Wand { sval: iv.sv_wand_dragon_fire, rad: 3, dam: 200, typ: BORG_ATTACK_FIRE as i32, selection: -1 },

        /* Wand -- annihilation */
        BF_WAND_ANNIHILATION => AttackMove::Wand { sval: iv.sv_wand_annihilation, rad: 0, dam: 250, typ: BORG_ATTACK_OLD_DRAIN as i32, selection: -1 },

        /* Wand -- drain life */
        BF_WAND_DRAIN_LIFE => AttackMove::Wand { sval: iv.sv_wand_drain_life, rad: 0, dam: 150, typ: BORG_ATTACK_OLD_DRAIN as i32, selection: -1 },

        /* Wand -- wand of wonder */
        BF_WAND_WONDER => AttackMove::Wand { sval: iv.sv_wand_wonder, rad: 0, dam: 35, typ: BORG_ATTACK_MISSILE as i32, selection: -1 },

        /* Staff -- Sleep Monsters */
        BF_STAFF_SLEEP_MONSTERS => AttackMove::Staff { sval: iv.sv_staff_sleep_monsters, dam: 60, typ: BORG_ATTACK_OLD_SLEEP as i32 },

        /* Staff -- Slow Monsters */
        BF_STAFF_SLOW_MONSTERS => AttackMove::Staff { sval: iv.sv_staff_slow_monsters, dam: 60, typ: BORG_ATTACK_OLD_SLOW as i32 },

        /* Staff -- Dispel Evil */
        BF_STAFF_DISPEL_EVIL => AttackMove::Staff { sval: iv.sv_staff_dispel_evil, dam: 60, typ: BORG_ATTACK_DISP_EVIL as i32 },

        /* Staff -- Power */
        BF_STAFF_POWER => AttackMove::Staff { sval: iv.sv_staff_power, dam: 120, typ: BORG_ATTACK_TURN_ALL as i32 },

        /* Staff -- holiness */
        BF_STAFF_HOLINESS => {
            let dam = if tr(&borg, BI_CURHP) < tr(&borg, BI_MAXHP) / 2 { 500 } else { 120 };
            AttackMove::Staff { sval: iv.sv_staff_holiness, dam: dam, typ: BORG_ATTACK_DISP_EVIL as i32 }
        }

        /* Artifact -- Narthanc- fire bolt 9d8*/
        BF_ACT_FIRE_BOLT => AttackMove::Activation { activation: act.fire_bolt, rad: 0, dam: 9 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        /* Artifact -- Anduril & Firestar- fire ball 72*/
        BF_ACT_FIRE_BALL72 => AttackMove::Activation { activation: act.fire_ball72, rad: 2, dam: 72, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        /* Artifact -- Gothmog- FIRE BALL 144 */
        BF_ACT_FIRE_BALL => AttackMove::Activation { activation: act.fire_ball, rad: 2, dam: 144, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        /* Artifact -- Nimthanc & Paurnimmen- frost bolt 6d8*/
        BF_ACT_COLD_BOLT => AttackMove::Activation { activation: act.cold_bolt, rad: 0, dam: 6 * (8 + 1) / 2, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        /* Artifact -- Belangil- frost ball 50 */
        BF_ACT_COLD_BALL50 => AttackMove::Activation { activation: act.cold_ball50, rad: 2, dam: 50, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        /* Artifact -- Aranr(u + acute accent)th- frost bolt 12d8*/
        BF_ACT_COLD_BOLT2 => AttackMove::Activation { activation: act.cold_bolt2, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        /* Artifact -- Ringil- frost ball 100*/
        BF_ACT_COLD_BALL100 => AttackMove::Activation { activation: act.cold_ball100, rad: 2, dam: 100, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        /* Artifact -- Dethanc- electric bolt 6d6*/
        BF_ACT_ELEC_BOLT => AttackMove::Activation { activation: act.elec_bolt, rad: -1, dam: 6 * (6 + 1) / 2, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        /* Artifact -- Rilia- poison gas 12*/
        BF_ACT_STINKING_CLOUD => AttackMove::Activation { activation: act.stinking_cloud, rad: 2, dam: 12, typ: BORG_ATTACK_POIS as i32, aim: true, selection: -1 },

        /* Artifact -- Theoden- drain Life 120*/
        BF_ACT_DRAIN_LIFE2 => AttackMove::Activation { activation: act.drain_life2, rad: 0, dam: 120, typ: BORG_ATTACK_OLD_DRAIN as i32, aim: true, selection: -1 },

        /* Artifact -- Totila- confustion */
        BF_ACT_CONFUSE2 => AttackMove::Activation { activation: act.confuse2, rad: 0, dam: 20, typ: BORG_ATTACK_OLD_CONF as i32, aim: true, selection: -1 },

        /* Artifact -- Holcolleth -- sleep ii and sanctuary */
        BF_ACT_SLEEPII => AttackMove::Holcolleth,

        /* Artifact -- TURMIL- drain life 90 */
        BF_ACT_DRAIN_LIFE1 => AttackMove::Activation { activation: act.drain_life1, rad: 0, dam: 90, typ: BORG_ATTACK_OLD_DRAIN as i32, aim: true, selection: -1 },

        /* Artifact -- Fingolfin- spikes 150 */
        BF_ACT_ARROW => AttackMove::Activation { activation: act.arrow, rad: 0, dam: 150, typ: BORG_ATTACK_MISSILE as i32, aim: true, selection: -1 },

        /* Artifact -- Cammithrim- Magic Missile 3d4 */
        BF_ACT_MISSILE => AttackMove::Activation { activation: act.missile, rad: 0, dam: 3 * (4 + 1) / 2, typ: BORG_ATTACK_MISSILE as i32, aim: true, selection: -1 },

        /* Artifact -- Paurnen- ACID bolt 5d8 */
        BF_ACT_ACID_BOLT => AttackMove::Activation { activation: act.acid_bolt, rad: 0, dam: 5 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        /* Artifact -- INGWE- DISPEL EVIL X5 */
        BF_ACT_DISPEL_EVIL => AttackMove::Activation { activation: act.dispel_evil, rad: 10, dam: 10 + (cl * 5) / 2, typ: BORG_ATTACK_DISP_EVIL as i32, aim: true, selection: -1 },

        /* Artifact -- E(o + diaresis)l -- Mana Bolt 12d8 */
        BF_ACT_MANA_BOLT => AttackMove::Activation { activation: act.mana_bolt, rad: 0, dam: (12 * (8 + 1)) / 2, typ: BORG_ATTACK_MANA as i32, aim: true, selection: -1 },

        /* Artifact -- Razorback and Mediator */
        BF_ACT_STAR_BALL => AttackMove::Activation { activation: act.star_ball, rad: 3, dam: 150, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        /* Artifact -- Gil-galad */
        BF_ACT_STARLIGHT2 => AttackMove::Activation { activation: act.starlight2, rad: 7, dam: (10 * (8 + 1)) / 2, typ: BORG_ATTACK_LIGHT as i32, aim: false, selection: -1 },

        /* Artifact -- randarts */
        BF_ACT_STARLIGHT => AttackMove::Activation { activation: act.starlight, rad: 7, dam: (6 * (8 + 1)) / 2, typ: BORG_ATTACK_LIGHT as i32, aim: false, selection: -1 },

        BF_ACT_MON_SLOW => AttackMove::Activation { activation: act.mon_slow, rad: 0, dam: 20, typ: BORG_ATTACK_OLD_SLOW as i32, aim: true, selection: -1 },

        BF_ACT_MON_CONFUSE => AttackMove::Activation { activation: act.mon_confuse, rad: 0, dam: 2 * (6 + 1) / 2, typ: BORG_ATTACK_OLD_CONF as i32, aim: true, selection: -1 },

        BF_ACT_SLEEP_ALL => AttackMove::Activation { activation: act.sleep_all, rad: 0, dam: 60, typ: BORG_ATTACK_OLD_SLEEP as i32, aim: true, selection: -1 },

        BF_ACT_FEAR_MONSTER => AttackMove::Activation { activation: act.mon_scare, rad: 0, dam: 2 * (6 + 1) / 2, typ: BORG_ATTACK_TURN_ALL as i32, aim: true, selection: -1 },

        BF_ACT_LIGHT_BEAM => AttackMove::Activation { activation: act.light_line, rad: -1, dam: 6 * (8 + 1) / 2, typ: BORG_ATTACK_LIGHT_WEAK as i32, aim: true, selection: -1 },

        BF_ACT_DRAIN_LIFE3 => AttackMove::Activation { activation: act.drain_life3, rad: 0, dam: 150, typ: BORG_ATTACK_OLD_DRAIN as i32, aim: true, selection: -1 },

        BF_ACT_DRAIN_LIFE4 => AttackMove::Activation { activation: act.drain_life4, rad: 0, dam: 250, typ: BORG_ATTACK_OLD_DRAIN as i32, aim: true, selection: -1 },

        BF_ACT_ELEC_BALL => AttackMove::Activation { activation: act.elec_ball, rad: 2, dam: 64, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        BF_ACT_ELEC_BALL2 => AttackMove::Activation { activation: act.elec_ball2, rad: 2, dam: 250, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        BF_ACT_ACID_BOLT2 => AttackMove::Activation { activation: act.acid_bolt2, rad: 0, dam: 10 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        /* the stock Borg activates the acid bolt 2 here (#502) */
        BF_ACT_ACID_BOLT3 => AttackMove::Activation { activation: if cfg!(feature = "vanilla-angband") { act.acid_bolt2 } else { act.acid_bolt3 }, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        BF_ACT_ACID_BALL => AttackMove::Activation { activation: act.acid_ball, rad: 2, dam: 120, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        BF_ACT_COLD_BALL160 => AttackMove::Activation { activation: act.cold_ball160, rad: 2, dam: 160, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        BF_ACT_COLD_BALL2 => AttackMove::Activation { activation: act.cold_ball2, rad: 2, dam: 200, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BALL2 => AttackMove::Activation { activation: act.fire_ball2, rad: 2, dam: 120, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BALL200 => AttackMove::Activation { activation: act.fire_ball200, rad: 2, dam: 200, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BOLT2 => AttackMove::Activation { activation: act.fire_bolt2, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BOLT3 => AttackMove::Activation { activation: act.fire_bolt3, rad: 0, dam: 16 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_DISPEL_EVIL60 => AttackMove::Activation { activation: act.dispel_evil60, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_EVIL as i32, aim: false, selection: -1 },

        BF_ACT_DISPEL_UNDEAD => AttackMove::Activation { activation: act.dispel_undead, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_UNDEAD as i32, aim: false, selection: -1 },

        /* the stock Borg activates the dispel undead here (#502) */
        BF_ACT_DISPEL_ALL => AttackMove::Activation { activation: if cfg!(feature = "vanilla-angband") { act.dispel_undead } else { act.dispel_all }, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_ALL as i32, aim: false, selection: -1 },

        BF_ACT_LOSSLOW => AttackMove::Activation { activation: act.losslow, rad: 10, dam: 20, typ: BORG_ATTACK_OLD_SLOW as i32, aim: false, selection: -1 },

        BF_ACT_LOSSLEEP => AttackMove::Activation { activation: act.lossleep, rad: 10, dam: 20, typ: BORG_ATTACK_OLD_SLEEP as i32, aim: false, selection: -1 },

        BF_ACT_LOSCONF => AttackMove::Activation { activation: act.losconf, rad: 10, dam: 5 + ((5 + 1) / 2), typ: BORG_ATTACK_OLD_CONF as i32, aim: false, selection: -1 },

        /* (rad is still 0 here) */
        BF_ACT_WONDER => AttackMove::Activation { activation: act.wonder, rad: 0, dam: 5 + ((5 + 1) / 2), typ: BORG_ATTACK_MISSILE as i32, aim: true, selection: -1 },

        BF_ACT_STAFF_HOLY => {
            let dam = if tr(&borg, BI_CURHP) < tr(&borg, BI_MAXHP) / 2 { 500 } else { 120 };
            /* The effect floods the area with goodness: an area-of-sight
             * dispel, not a single-target bolt. */
            /* the stock Borg's `rad` is still 0 here (#502) */
            AttackMove::Activation { activation: act.staff_holy, rad: if cfg!(feature = "vanilla-angband") { 0 } else { 10 }, dam: dam, typ: BORG_ATTACK_DISP_EVIL as i32, aim: false, selection: -1 }
        }

        BF_ACT_RING_ACID => AttackMove::Activation { activation: act.ring_acid, rad: 2, dam: 70, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        BF_ACT_RING_FIRE => AttackMove::Activation { activation: act.ring_flames, rad: 2, dam: 80, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_RING_ICE => AttackMove::Activation { activation: act.ring_ice, rad: 2, dam: 75, typ: BORG_ATTACK_ICE as i32, aim: true, selection: -1 },

        BF_ACT_RING_LIGHTNING => AttackMove::Activation { activation: act.ring_lightning, rad: 2, dam: 85, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        BF_ACT_DRAGON_BLUE => AttackMove::Activation { activation: act.dragon_blue, rad: 2, dam: 150, typ: BORG_ATTACK_ELEC as i32, aim: true, selection: -1 },

        BF_ACT_DRAGON_GREEN => AttackMove::Activation { activation: act.dragon_green, rad: 2, dam: 150, typ: BORG_ATTACK_POIS as i32, aim: true, selection: -1 },

        BF_ACT_DRAGON_RED => AttackMove::Activation { activation: act.dragon_red, rad: 2, dam: 200, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_DRAGON_MULTIHUED => AttackMove::BestOf { types: &[BORG_ATTACK_ELEC, BORG_ATTACK_COLD, BORG_ATTACK_ACID, BORG_ATTACK_POIS, BORG_ATTACK_FIRE], each: Breath::Activation { activation: act.dragon_multihued, rad: 2, dam: 250 } },

        BF_ACT_DRAGON_GOLD => AttackMove::Activation { activation: act.dragon_gold, rad: 2, dam: 150, typ: BORG_ATTACK_SOUND as i32, aim: true, selection: -1 },

        BF_ACT_DRAGON_CHAOS => AttackMove::BestOf { types: &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN], each: Breath::Activation { activation: act.dragon_chaos, rad: 2, dam: 220 } },

        BF_ACT_DRAGON_LAW => AttackMove::BestOf { types: &[BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], each: Breath::Activation { activation: act.dragon_law, rad: 2, dam: 220 } },

        BF_ACT_DRAGON_BALANCE => AttackMove::BestOf { types: &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN, BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], each: Breath::Activation { activation: act.dragon_balance, rad: 2, dam: 250 } },

        BF_ACT_DRAGON_SHINING => AttackMove::BestOf { types: &[BORG_ATTACK_LIGHT, BORG_ATTACK_DARK], each: Breath::Activation { activation: act.dragon_shining, rad: 2, dam: 200 } },

        BF_ACT_DRAGON_POWER => AttackMove::Activation { activation: act.dragon_power, rad: 2, dam: 300, typ: BORG_ATTACK_MISSILE as i32, aim: true, selection: -1 },

        /* Ring of ACID */
        BF_RING_ACID => AttackMove::Ring { sval: iv.sv_ring_acid, dam: 70, typ: BORG_ATTACK_ACID as i32 },

        /* Ring of FLAMES */
        BF_RING_FIRE => AttackMove::Ring { sval: iv.sv_ring_flames, dam: 80, typ: BORG_ATTACK_FIRE as i32 },

        /* Ring of ICE */
        BF_RING_ICE => AttackMove::Ring { sval: iv.sv_ring_ice, dam: 75, typ: BORG_ATTACK_ICE as i32 },

        /* Ring of LIGHTNING */
        BF_RING_LIGHTNING => AttackMove::Ring { sval: iv.sv_ring_lightning, dam: 85, typ: BORG_ATTACK_ELEC as i32 },

        /* Dragon Scale Mail can be activated as well */
        BF_DRAGON_BLUE => AttackMove::Dragon { sval: iv.sv_dragon_blue, rad: 20, dam: 150, typ: BORG_ATTACK_ELEC as i32, selection: -1 },

        BF_DRAGON_WHITE => AttackMove::Dragon { sval: iv.sv_dragon_white, rad: 20, dam: 100, typ: BORG_ATTACK_COLD as i32, selection: -1 },

        BF_DRAGON_BLACK => AttackMove::Dragon { sval: iv.sv_dragon_black, rad: 20, dam: 120, typ: BORG_ATTACK_ACID as i32, selection: -1 },

        BF_DRAGON_GREEN => AttackMove::Dragon { sval: iv.sv_dragon_green, rad: 20, dam: 150, typ: BORG_ATTACK_POIS as i32, selection: -1 },

        BF_DRAGON_RED => AttackMove::Dragon { sval: iv.sv_dragon_red, rad: 2, dam: 200, typ: BORG_ATTACK_FIRE as i32, selection: -1 },

        BF_DRAGON_MULTIHUED => AttackMove::BestOf { types: &[BORG_ATTACK_ELEC, BORG_ATTACK_COLD, BORG_ATTACK_ACID, BORG_ATTACK_POIS, BORG_ATTACK_FIRE], each: Breath::Dragon { sval: iv.sv_dragon_multihued, rad: 20, dam: 250 } },

        BF_DRAGON_GOLD => AttackMove::Dragon { sval: iv.sv_dragon_gold, rad: 20, dam: 150, typ: BORG_ATTACK_SOUND as i32, selection: -1 },

        BF_DRAGON_CHAOS => AttackMove::BestOf { types: &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN], each: Breath::Dragon { sval: iv.sv_dragon_chaos, rad: 20, dam: 220 } },

        BF_DRAGON_LAW => AttackMove::BestOf { types: &[BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], each: Breath::Dragon { sval: iv.sv_dragon_law, rad: 20, dam: 220 } },

        BF_DRAGON_BALANCE => AttackMove::BestOf { types: &[BORG_ATTACK_CHAOS, BORG_ATTACK_DISEN, BORG_ATTACK_SOUND, BORG_ATTACK_SHARD], each: Breath::Dragon { sval: iv.sv_dragon_balance, rad: 20, dam: 250 } },

        BF_DRAGON_SHINING => AttackMove::BestOf { types: &[BORG_ATTACK_LIGHT, BORG_ATTACK_DARK], each: Breath::Dragon { sval: iv.sv_dragon_shining, rad: 20, dam: 200 } },

        BF_DRAGON_POWER => AttackMove::Dragon { sval: iv.sv_dragon_power, rad: 20, dam: 300, typ: BORG_ATTACK_MISSILE as i32, selection: -1 },

        /* Oops */
        _ => AttackMove::Nothing,
    }
}

/// The score of an attack move (the donor's simulation of it).
fn attack_score(st: &BorgState, sc: &mut FightScratch, mv: AttackMove, rng: &mut dyn crate::rng::Draw) -> i32 {
    match mv {
        AttackMove::Nothing => 0,
        AttackMove::Rest => borg_attack_aux_rest_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Thrust => borg_attack_aux_thrust_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Launch => borg_attack_aux_launch_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Object => borg_attack_aux_object_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Bolt { spell, rad, dam, typ, max, is_arc } => {
            borg_attack_aux_spell_bolt_score(st, sc, spell, rad, dam, typ, max, is_arc, rng).map_or(0, |(value, _)| value)
        }
        AttackMove::BoltReserve { .. } => unreachable!("scored by attack_score_mut"),
        AttackMove::Dispel { spell, dam, typ } => borg_attack_aux_spell_dispel_score(st, sc, spell, dam, typ, rng).map_or(0, |(value, _)| value),
        AttackMove::Rod { sval, rad, dam, typ } => borg_attack_aux_rod_bolt_score(st, sc, sval, rad, dam, typ, rng).map_or(0, |(value, _)| value),
        AttackMove::Staff { sval, dam, typ } => borg_attack_aux_staff_dispel_score(st, sc, sval, 10, dam, typ, rng).map_or(0, |(value, _)| value),
        AttackMove::Ring { sval, dam, typ } => borg_attack_aux_ring_score(st, sc, sval, 2, dam, typ, rng).map_or(0, |(value, _)| value),
        AttackMove::Dragon { sval, rad, dam, typ, selection } => {
            borg_attack_aux_dragon_score(st, sc, sval, rad, dam, typ, selection, rng).map_or(0, |(value, _)| value)
        }
        AttackMove::Wand { sval, rad, dam, typ, selection } => {
            borg_attack_aux_wand_bolt_score(st, sc, sval, rad, dam, typ, selection, rng).map_or(0, |(value, _)| value)
        }
        AttackMove::Activation { activation, rad, dam, typ, aim, selection } => {
            borg_attack_aux_activation_score(st, sc, activation, rad, dam, typ, aim, selection, rng).map_or(0, |(value, _)| value)
        }
        AttackMove::Unknown { dam, typ, rod } => borg_attack_aux_bolt_unknown_score(st, sc, dam, typ, rod, rng).map_or(0, |(value, _)| value),
        AttackMove::Crush => borg_attack_aux_crush_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Trance => borg_attack_aux_trance_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::VampireStrike => borg_attack_aux_vampire_strike_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Whirlwind => borg_attack_aux_whirlwind_attack_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Leap => borg_attack_aux_leap_into_battle_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Maim => borg_attack_aux_maim_foe_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::Holcolleth => borg_attack_aux_artifact_holcolleth_score(st, sc).map_or(0, |(value, _)| value),
        AttackMove::BestOf { types, each } => best_of_scores(st, sc, types, each, rng).1,
    }
}

/// The score of an attack move, for the one move whose score fakes the mana
/// on the live state ([`borg_attack_aux_spell_bolt_reserve_score`]).
fn attack_score_mut(st: &mut BorgState, sc: &mut FightScratch, mv: AttackMove, rng: &mut dyn crate::rng::Draw) -> i32 {
    match mv {
        AttackMove::BoltReserve { spell, rad, dam, typ, max } => borg_attack_aux_spell_bolt_reserve_score(
            st, sc, spell, rad, dam, typ, max,
        )
        .map_or(0, |(value, _)| value),
        _ => attack_score(st, sc, mv, rng),
    }
}

/// The best effect of a breath weapon and its score (the donor's
/// `best_of` while simulating: each effect simulated, the first best kept).
fn best_of_scores(st: &BorgState, sc: &mut FightScratch, types: &[u32], each: Breath, rng: &mut dyn crate::rng::Draw) -> (usize, i32) {
    let mut value = [0i32; 5];
    let mut biggest = 0;
    for (x, &t) in types.iter().enumerate() {
        value[x] = attack_score(st, sc, each.effect(t, x as i32), rng);
    }
    for x in 1..types.len() {
        if value[x] > value[biggest] {
            biggest = x;
        }
    }
    (biggest, value[biggest])
}

/// Perform an attack move (the donor's second pass over it).
fn attack_perform(st: &mut BorgState, mv: AttackMove, rng: &mut dyn crate::rng::Draw) -> i32 {
    match mv {
        AttackMove::Nothing => 0,
        AttackMove::Rest => borg_attack_aux_rest(st),
        AttackMove::Thrust => borg_attack_aux_thrust(st),
        AttackMove::Launch => borg_attack_aux_launch(st),
        AttackMove::Object => borg_attack_aux_object(st),
        AttackMove::Bolt { spell, rad, dam, typ, max, is_arc } => {
            borg_attack_aux_spell_bolt(st, spell, rad, dam, typ, max, is_arc, rng)
        }
        AttackMove::BoltReserve { spell, rad, dam, typ, max } => {
            borg_attack_aux_spell_bolt_reserve(st, spell, rad, dam, typ, max)
        }
        AttackMove::Dispel { spell, dam, typ } => borg_attack_aux_spell_dispel(st, spell, dam, typ, rng),
        AttackMove::Rod { sval, rad, dam, typ } => borg_attack_aux_rod_bolt(st, sval, rad, dam, typ, rng),
        AttackMove::Staff { sval, dam, typ } => borg_attack_aux_staff_dispel(st, sval, 10, dam, typ, rng),
        AttackMove::Ring { sval, dam, typ } => borg_attack_aux_ring(st, sval, 2, dam, typ, rng),
        AttackMove::Dragon { sval, rad, dam, typ, selection } => borg_attack_aux_dragon(st, sval, rad, dam, typ, selection, rng),
        AttackMove::Wand { sval, rad, dam, typ, selection } => borg_attack_aux_wand_bolt(st, sval, rad, dam, typ, selection, rng),
        AttackMove::Activation { activation, rad, dam, typ, aim, selection } => {
            borg_attack_aux_activation(st, activation, rad, dam, typ, aim, selection, rng)
        }
        AttackMove::Unknown { dam, typ, rod } => borg_attack_aux_bolt_unknown(st, dam, typ, rod, rng),
        AttackMove::Crush => borg_attack_aux_crush(st),
        AttackMove::Trance => borg_attack_aux_trance(st),
        AttackMove::VampireStrike => borg_attack_aux_vampire_strike(st),
        AttackMove::Whirlwind => borg_attack_aux_whirlwind_attack(st),
        AttackMove::Leap => borg_attack_aux_leap_into_battle(st),
        AttackMove::Maim => borg_attack_aux_maim_foe(st),
        AttackMove::Holcolleth => borg_attack_aux_artifact_holcolleth(st),
        AttackMove::BestOf { types, each } => {
            /* The donor's second pass simulated every effect again (rolls
             * included), then performed the best one. */
            let mut sc = FightScratch::scoring(st);
            let (biggest, _) = best_of_scores(st, &mut sc, types, each, rng);
            sc.end_scoring(st);
            attack_perform(st, each.effect(types[biggest], biggest as i32), rng)
        }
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
pub fn borg_attack(st: &mut BorgState, boosted_bravery: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    let mut b_n = 0;
    let mut b_g: i32 = -1;
    let mut adjacent_monster = false;

    /* Nobody around */
    if st.kills.cnt == 0 {
        return false;
    }

    /* Set the attacking flag so that danger is boosted for monsters */
    /* we want to attack first. */
    st.traits.attacking = true;

    /* Reset list */
    st.work.get_mut().temp_n = 0;

    /* Find "nearby" monsters */
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let k = i;
        i += 1;

        /* Monster */
        let kill = st.kills.kills[k as usize];
        let r = kill.r_idx;

        /* Skip dead monsters */
        if r == crate::borg_types::RaceIdx(0) {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(r) {
            continue;
        }

        /* Require current knowledge */
        if borg_timer(&st.borg, kill.when) > 2 {
            continue;
        }

        /* Ignore multiplying monsters and when fleeing from scaries*/
        if st.borg.goal.ignoring && tr(&st.borg, BI_ISAFRAID) == 0 && rf(r, RF_MULTIPLY) {
            continue;
        }

        /* Low level mages need to conserve the mana in town. These guys
         * don't fight back */
        let name = crate::knowledge::race_name(r);
        if tr(&st.borg, BI_CLASS) == CLASS_MAGE
            && tr(&st.borg, BI_MAXCLEVEL) < 10
            && tr(&st.borg, BI_CDEPTH) == 0
            && contains(name, b"Farmer")
        {
            continue;
        }

        /* Check if there is a monster adjacent to me or he's close and
         * fast. */
        if (i32::from(kill.speed) > tr(&st.borg, BI_SPEED) && crate::knowledge::distance(st.borg.c, kill.pos) <= 2)
            || crate::knowledge::distance(st.borg.c, kill.pos) <= 1
        {
            adjacent_monster = true;
        }

        /* no attacking most scaryguys, try to get off the level */
        if st.borg.mon.scary {
            if contains(name, b"Grip") || contains(name, b"Fang") {
                /* probably Grip or Fang. Try to fight Grip and Fang. */
            } else if tr(&st.borg, BI_CDEPTH) <= 5 && tr(&st.borg, BI_CDEPTH) != 0 && rf(r, RF_MULTIPLY) {
                /* Try to fight single worms and mice. */
            } else if borg_timer(&st.borg, st.borg.time.level) >= 2000 || borg_timer(&st.borg, st.borg.time.town) >= 3000 {
                /* Try to fight been there too long. */
            } else if boosted_bravery
                || st.borg.no_retreat >= 1
                || st.borg.goal.recalling != 0
                || st.borg.goal.descending != 0
            {
                /* Try to fight if being Boosted or recall engaged. */
                borg_note(&st.log, "# Bored, or recalling and fighting a monster on Scaryguy Level.");
            } else if tr(&st.borg, BI_CDEPTH) * 4 <= tr(&st.borg, BI_CLEVEL) && tr(&st.borg, BI_CLEVEL) > 10 {
                /* Try to fight anyway. */
                borg_note(&st.log, "# High clevel fighting monster on Scaryguy Level.");
            } else if adjacent_monster {
                /* Try to fight if there is a monster next to me */
                borg_note(&st.log, "# Adjacent to monster on Scaryguy Level.");
            } else {
                /* Flee from other scary guys */
                continue;
            }
        }

        /* Get grid */
        let ag = grid(&st.cave, kill.pos);

        /* Never shoot off-screen */
        if ag.info & BORG_OKAY == 0 {
            continue;
        }

        /* Never shoot through walls */
        if ag.info & BORG_VIEW == 0 {
            continue;
        }

        /* Check the distance XXX XXX XXX */
        if crate::knowledge::distance(st.borg.c, kill.pos) > max_range() {
            continue;
        }

        /* Sometimes the borg can lose a monster index in the grid if there
         * are lots of monsters on screen.  If he does lose one, reinject the
         * index here. */
        if ag.kill == 0 {
            st.cave.grid_mut(kill.pos).kill = k as u8;
        }

        /* Save the location (careful) */
        st.work.get_mut().temp_push(kill.pos);
    }

    /* No destinations */
    if st.work.get().temp_n == 0 {
        st.traits.attacking = false;
        return false;
    }

    /* some attacks are only possible for random artifacts */
    /* those are lumped at the end so people without random artifacts */
    /* don't look for them. */
    let max_attacks = if st.game.opt(OPT_birth_randarts) {
        BF_MAX as i32
    } else {
        BF_ACT_STARLIGHT as i32
    };

    /* Analyze the possible attacks */
    let mut sc = FightScratch::scoring(st);
    for g in 0..max_attacks {
        /* Simulate */
        let n = attack_score_mut(st, &mut sc, attack_move(&st.act, &st.borg, &st.item_val, g), rng);

        /* Track "best" attack  <= */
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
        st.traits.attacking = false;
        return false;
    }

    /* Note */
    borg_note(&st.log, &format!("# Performing attack type {} with value {}.", b_g, b_n));

    /* Instantiate */
    let _ = attack_perform(st, attack_move(&st.act, &st.borg, &st.item_val, b_g), rng);

    st.traits.attacking = false;

    /* Success */
    true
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

/// The choice of attack on recorded game facts, without the engine (Track
/// O, O9): a bare-handed level 10 Warrior in the test room
/// (`test_state`), monsters of monster.txt beside it.
#[cfg(test)]
mod engine_free_tests {
    use crate::borg_execute::Command;
    use crate::test_state::{add_monster, warrior_in_a_room};
    use crate::test_tables::{FLOATING_EYE, GRIP};

    fn test_attack(st: &mut crate::state::BorgState) -> (bool, Vec<Command>) {
        crate::borg_trait::borg_notice(st, true);
        let mut rng = crate::rng::QuickRng { value: 1 };
        let acted = super::borg_attack(st, false, &mut rng);
        (acted, st.cmds.recorded())
    }

    #[test]
    fn nothing_to_attack_in_an_empty_room() {
        let mut st = warrior_in_a_room();
        assert_eq!(test_attack(&mut st), (false, vec![]));
    }

    #[test]
    fn the_more_dangerous_of_two_neighbours_is_hit_first() {
        // A blow scores its damage plus the target's danger over two
        // turns: Grip's is 16, the floating eye's paralysing gaze 400.
        let mut st = warrior_in_a_room();
        add_monster(&mut st, crate::borg_types::RaceIdx(GRIP), 51, 30, 25, true);
        add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 49, 30, 11, true);
        assert_eq!(test_attack(&mut st), (true, vec![Command::Alter(crate::borg_types::Dir(4))]));
        // and the other way round, the eye recorded first
        let mut st = warrior_in_a_room();
        add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 51, 30, 11, true);
        add_monster(&mut st, crate::borg_types::RaceIdx(GRIP), 49, 30, 25, true);
        assert_eq!(test_attack(&mut st), (true, vec![Command::Alter(crate::borg_types::Dir(6))]));
    }

    /// The score of a magic missile of `dam` at a floating eye three grids
    /// away with `power` tracked hit points (`borg_launch_bolt_aux_hack`),
    /// and the danger the eye adds to it.
    fn missile_score(power: i16, dam: i32, awake: bool) -> (i32, i32) {
        let mut st = warrior_in_a_room();
        let i = add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 53, 30, power, awake) as i32;
        crate::borg_trait::borg_notice(&mut st, true);
        let mut sc = super::FightScratch::scoring(&st);
        let p1 = super::danger_one_here(&st, 1, i, false);
        let n = super::borg_launch_bolt_aux_hack(&st, &mut sc, i, dam, crate::borg_headers::borg_fight_attack_h::BORG_ATTACK_MISSILE as i32, 0);
        sc.end_scoring(&mut st);
        (n, p1)
    }

    /// Patched carry 0148 (patched-borg-c; neo-angband-tracker#681, a
    /// follow-up to 0147): a monster at 0 hit points is alive, so the
    /// damage cap is twice at least 1, and a bolt scores the kill bonus only
    /// for damage above the tracked hit points. The decision observed is
    /// the score of the attack on the monster, through the Borg's own
    /// scoring (`borg_launch_bolt_aux_hack`, `borg_attack`).
    #[test]
    fn attacks_on_a_monster_at_zero_hit_points_score() {
        let patched = !cfg!(feature = "vanilla-angband");
        // A magic missile of 5 damage at an awake floating eye three grids
        // away: (tracked hit points, score). The danger it adds is 0 here.
        let seen: Vec<i32> = [0i16, 5, 4, 11].iter().map(|&power| missile_score(power, 5, true).0).collect();
        // 0 hp: the cap is 2, doubled for the kill; 5 hp: the damage only
        // equals them, no kill; 4 hp: damage above them, a kill; 11 hp:
        // the control, unchanged. The stock Borg caps at twice 0, scores
        // nothing, and counts equal damage as a kill.
        assert_eq!(seen, if patched { vec![4, 5, 10, 5] } else { vec![0, 10, 10, 5] });

        // The same at melee range: the Borg attacks the eye at 0 hp (the
        // stock Borg does not, the cap scores its blow 0), and the eye at
        // 11 hp, the control, in both
        let melee = |hp: i16| {
            let mut st = warrior_in_a_room();
            add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 51, 30, hp, true);
            test_attack(&mut st)
        };
        assert_eq!(melee(0), if patched { (true, vec![Command::Alter(crate::borg_types::Dir(6))]) } else { (false, vec![]) });
        assert_eq!(melee(11), (true, vec![Command::Alter(crate::borg_types::Dir(6))]));
    }

    /// The sleeping-monster check of the same scoring: a dangerous sleeper
    /// the damage does not exceed is left asleep (`d <= power`).
    #[test]
    fn a_dangerous_sleeper_is_left_when_the_damage_does_not_exceed_its_hit_points() {
        let score = |power: i16| {
            let mut st = warrior_in_a_room();
            let i = add_monster(&mut st, crate::borg_types::RaceIdx(crate::test_tables::CAVE_SPIDER), 51, 30, power, false) as i32;
            crate::borg_trait::borg_notice(&mut st, true);
            st.borg.avoidance = 1;
            let mut sc = super::FightScratch::scoring(&st);
            let n = super::borg_launch_bolt_aux_hack(&st, &mut sc, i, 5, crate::borg_headers::borg_fight_attack_h::BORG_ATTACK_MISSILE as i32, 0);
            sc.end_scoring(&mut st);
            n
        };
        // damage 5 against 5 hit points: left alone; against 4: attacked.
        // Only the carried Borg is observed: in the vanilla build the stock
        // hit-chance formula gives this monster no danger (`p2` is 0), so
        // the sleeper branch is not entered there whatever its test is, and
        // the score is the kill bonus's alone.
        assert!(score(4) > 0);
        if !cfg!(feature = "vanilla-angband") {
            assert_eq!(score(5), -999);
        }
    }

    #[test]
    fn a_monster_two_grids_away_is_not_hit() {
        let mut st = warrior_in_a_room();
        add_monster(&mut st, crate::borg_types::RaceIdx(FLOATING_EYE), 52, 30, 11, true);
        assert_eq!(test_attack(&mut st), (false, vec![]));
    }
}

// The parts of this module (Track O2, O14).
mod borg_fight_attack_melee;
#[allow(unused_imports)]
pub use borg_fight_attack_melee::*;
mod borg_fight_attack_damage;
#[allow(unused_imports)]
pub use borg_fight_attack_damage::*;
mod borg_fight_attack_launch;
#[allow(unused_imports)]
pub use borg_fight_attack_launch::*;
mod borg_fight_attack_missile;
#[allow(unused_imports)]
pub use borg_fight_attack_missile::*;
mod borg_fight_attack_spell;
#[allow(unused_imports)]
pub use borg_fight_attack_spell::*;
mod borg_fight_attack_device;
#[allow(unused_imports)]
pub use borg_fight_attack_device::*;
mod borg_fight_attack_class;
#[allow(unused_imports)]
pub use borg_fight_attack_class::*;
