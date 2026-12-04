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

use crate::borg_types::{Dir, EffectChoice, Slot};
use crate::borg::BorgTime;
use crate::borg_cave::{BorgGrid, DUNGEON_HGT, DUNGEON_WID};
use crate::borg_cave_util::{borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_danger::{borg_danger, borg_danger_as, borg_danger_one_kill, borg_danger_one_kill_as, Me};
use crate::borg_trait::TraitState;
use crate::borg_flow_kill::borg_race_name;
use crate::borg_flow_misc::borg_extract_dir;
use crate::borg_inventory::{borg_slot, borg_wield_slot};
use crate::borg_execute::{borg_execute, Command};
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
use crate::headers::ui_event_h::keycode_t;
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
fn set_temp_list(st: &mut BorgState, list: &[(i32, i32)]) {
    st.flow.temp_n = 0;
    for &(y, x) in list {
        st.flow.temp_push(y, x);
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
                FightEvent::TempList(list) => set_temp_list(st, &list),
                FightEvent::ClearWaiting => st.borg.goal.set_waiting(false),
                FightEvent::NoteWhenPerforming(_) | FightEvent::Target(..) => {}
            }
        }
    }

    /// Write back what the repeated score changed, then write its notes and
    /// aim at its targets, in order, as the donor's second pass did.
    pub(crate) fn end_performing(self, st: &mut BorgState) {
        st.fight_attack.successful_target = self.successful_target;
        st.fight_attack.target_closest = self.target_closest;
        for event in self.events {
            match event {
                FightEvent::Note(what) | FightEvent::NoteWhenPerforming(what) => borg_note_bytes(&st.log, &what),
                FightEvent::TempList(list) => set_temp_list(st, &list),
                FightEvent::ClearWaiting => st.borg.goal.set_waiting(false),
                FightEvent::Target(g, require_monster) => {
                    /* Save the location */
                    st.borg.goal.aim(g);

                    /* Target the location */
                    let _ = borg_target(st, g, require_monster);
                }
            }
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
fn grid(cave: &crate::borg_cave::CaveState, x: i32, y: i32) -> BorgGrid {
    *cave.grid(x, y)
}

/// `z_info->max_range`
fn max_range() -> i32 {
    i32::from(crate::knowledge::z_info().max_range)
}

/// `kill->r_idx >= z_info->r_max - 1` ("player ghosts").
fn is_ghost(r_idx: u16) -> bool {
    i32::from(r_idx) >= i32::from(crate::knowledge::z_info().r_max) - 1
}

/// `rf_has(r_info[r_idx].flags, flag)`
fn rf(r_idx: u16, flag: u32) -> bool {
    crate::knowledge::race_flag_has(usize::from(r_idx), flag)
}

/// `rsf_has(r_info[r_idx].spell_flags, flag)`
fn rsf(r_idx: u16, flag: u32) -> bool {
    crate::knowledge::flag_has(&crate::knowledge::race(usize::from(r_idx)).spell_flags, flag as i32)
}

/// `r_ptr->friends || r_ptr->friends_base`
fn has_friends(r_idx: u16) -> bool {
    let r = crate::knowledge::race(usize::from(r_idx));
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

/// "Paranoia": `borg_simulate && randint0(100) < pct` (the RNG is drawn
/// only while simulating).
fn paranoia(sc: &FightScratch, pct: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    sc.roll_paranoia && rng.randint0(100) < pct
}

/// "Not if low on food": no food, weak and able to cure it by magic.
fn low_on_food(st: &BorgState) -> bool {
    tr(&st.borg, BI_FOOD) == 0
        && (tr(&st.borg, BI_ISWEAK) != 0
            && (borg_spell_legal(st, REMOVE_HUNGER) || borg_spell_legal(st, HERBAL_CURING)))
}

/// `borg_danger_one_kill(borg.c.y, borg.c.x, c, i, true, full)`
fn danger_one_here(st: &BorgState, c: i32, i: i32, full_damage: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger_one_kill(st, y, x, c, i, true, full_damage)
}

/// `borg_danger(borg.c.y, borg.c.x, c, average, false)`
fn danger_here(st: &BorgState, c: i32, average: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, y, x, c, average, false)
}

/// `distance(borg.c, loc(x, y))`
fn dist_to(borg: &crate::borg::Borg, x: i32, y: i32) -> i32 {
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
pub fn borg_thrust_damage_one(borg: &crate::borg::Borg, items: &crate::borg_item::ItemState, kills: &crate::borg_flow_kill::KillState, i: i32) -> i32 {
    /* Examine current weapon */
    let item = &items.items[inven_wield() as usize];

    /* Monster record */
    let kill = &kills.kills[i as usize];

    /* Monster race */
    let r = kill.r_idx;

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }
    let r_ptr = crate::knowledge::race(usize::from(r));

    /* Damage */
    let mut dam = i32::from(item.dd) * (i32::from(item.ds) + 1) / 2;

    /* here is the place for slays and such */
    let mut mult = 1;

    if (tr(&borg, BI_WS_ANIMAL) != 0 && rf(r, RF_ANIMAL)) || (tr(&borg, BI_WS_EVIL) != 0 && rf(r, RF_EVIL))
    {
        mult = 2;
    }
    if (tr(&borg, BI_WS_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(&borg, BI_WS_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(&borg, BI_WS_ORC) != 0 && rf(r, RF_ORC))
        || (tr(&borg, BI_WS_TROLL) != 0 && rf(r, RF_TROLL))
        || (tr(&borg, BI_WS_GIANT) != 0 && rf(r, RF_GIANT))
        || (tr(&borg, BI_WS_DRAGON) != 0 && rf(r, RF_DRAGON))
        || (tr(&borg, BI_WB_ACID) != 0 && !rf(r, RF_IM_ACID))
        || (tr(&borg, BI_WB_FIRE) != 0 && !rf(r, RF_IM_FIRE))
        || (tr(&borg, BI_WB_COLD) != 0 && !rf(r, RF_IM_COLD))
        || (tr(&borg, BI_WB_POIS) != 0 && !rf(r, RF_IM_POIS))
        || (tr(&borg, BI_WB_ELEC) != 0 && !rf(r, RF_IM_ELEC))
    {
        mult = 3;
    }
    if (tr(&borg, BI_WK_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(&borg, BI_WK_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(&borg, BI_WK_DRAGON) != 0 && rf(r, RF_DRAGON))
    {
        mult = 5;
    }

    /* add the multiplier */
    dam *= mult;

    /* add weapon bonuses */
    dam += i32::from(item.to_d);

    /* add player bonuses */
    dam += tr(&borg, BI_TODAM);

    /* multiply the damage for the whole round of attacks */
    dam *= tr(&borg, BI_BLOWS);

    /* Bonuses for combat */
    let mut chance = tr(&borg, BI_THN) + ((tr(&borg, BI_TOHIT) + i32::from(item.to_h)) * 3);

    /* Chance of hitting the monsters AC */
    if chance < (r_ptr.ac * 3 / 4) * 8 / 10 {
        dam = 0;
    }

    /* 5% automatic success/fail */
    chance = chance.clamp(5, 95);

    /* add 10% to chance to give a bit more weight to weapons */
    if tr(&borg, BI_CLEVEL) > 15 {
        chance += 10;
    }

    /* Mages with Mana do not get that bonus, they should cast */
    if (tr(&borg, BI_CLASS) == CLASS_MAGE || tr(&borg, BI_CLASS) == CLASS_NECROMANCER)
        && tr(&borg, BI_CURSP) > 1
    {
        chance -= 10;
    }

    /* reduce damage by the % chance to hit */
    dam = (dam * chance) / 100;

    /* Try to place a minimal amount of damage */
    if dam <= 0 {
        dam = 1;
    }

    /* Limit damage to twice maximal hitpoints */
    if !rf(r, RF_UNIQUE) {
        // A monster can still be alive at zero HP.
        dam = dam.min(monster_damage_cap(kill.power));
    }

    /*
     * Reduce the damage if a mage, they should not melee if they can avoid it
     */
    if (tr(&borg, BI_CLASS) == CLASS_MAGE || tr(&borg, BI_CLASS) == CLASS_NECROMANCER)
        && tr(&borg, BI_MAXCLEVEL) < 40
        && tr(&borg, BI_CURSP) > 1
    {
        dam = (dam * 8 / 10) + 1;
    }

    /*
     * Enhance the perceived damage on Uniques.  This way we target them
     * Keep in mind that he should hit the uniques but if he has a
     * x5 great bane of dragons, he will tend attack the dragon since the
     * perceived (and actual) damage is higher.  But don't select
     * the town uniques (maggot does no damage)
     */
    if rf(r, RF_UNIQUE) && tr(&borg, BI_CDEPTH) >= 1 {
        dam += dam * 5;
    }

    /* Ignore Maggot until later.  Player will chase Maggot
     * down all across the screen waking up all the monsters.  Then
     * he is stuck in a compromised situation.
     */
    if rf(r, RF_UNIQUE) && tr(&borg, BI_CDEPTH) == 0 {
        dam = dam * 2 / 3;

        /* Dont hunt maggot until later */
        if tr(&borg, BI_CLEVEL) < 5 {
            dam = 0;
        }
    }

    /* give a small bonus for whacking a breeder */
    if rf(r, RF_MULTIPLY) {
        dam = dam * 3 / 2;
    }

    /* Enhance the perceived damage to summoner in order to influence the
     * choice of targets.
     */
    if is_summoner(r, false) {
        dam += (dam * 3) / 2;
    }

    /*
     * Apply massive damage bonus to Questor monsters to
     * encourage borg to strike them.
     */
    if rf(r, RF_QUESTOR) {
        dam += dam * 5;
    }

    /* Damage */
    dam
}

/// The usual melee target scoring of thrust-like attacks: for an adjacent
/// (or reachable) monster with damage `d` at `(x, y)`, `None` to skip it
/// ("hard" sleeping monsters, sleeping town monsters), else the damage
/// plus the danger bonus.
fn melee_score(st: &BorgState, k: i32, x: i32, y: i32, mut d: i32) -> Option<i32> {
    /* Avoid waking most "hard" sleeping monsters */
    if !st.kills.kills[k as usize].awake && d <= power(&st.kills, k as usize) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, y, x, 1, k, true, true);

        if p > avoid(&st.borg) * 2 {
            return None;
        }
    }

    /* Ignore sleeping town monsters */
    if tr(&st.borg, BI_CDEPTH) == 0 && !st.kills.kills[k as usize].awake {
        return None;
    }

    /* Calculate "danger" to player */
    let mut p = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    if d <= power(&st.kills, k as usize) && tr(&st.borg, BI_MAXCLEVEL) > 15 {
        p /= 10;
    }

    /* Add the danger-bonus to the damage */
    d += p;
    Some(d)
}

/// Simulate/Apply the optimal result of making a physical attack
/// (`borg_attack_aux_thrust`).
fn borg_attack_aux_thrust(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_thrust_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_i, b_d, ))) = scored else {
        return 0;
    };

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.aim_x(tx);
    st.borg.goal.aim_y(ty);

    let g = st.borg.goal.g;
    let kill = st.kills.kills[usize::from(grid(&st.cave, g.x, g.y).kill)];

    /* Note */
    let mut m = b"# Facing ".to_vec();
    m.extend_from_slice(borg_race_name(i32::from(kill.r_idx)).to_bytes());
    m.extend_from_slice(format!(" at ({},{}) who has {} Hit Points.", g.y, g.x, kill.power).as_bytes());
    borg_note_bytes(&st.log, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Get a direction for attacking */
    let dir = borg_extract_dir(st.borg.c.y, st.borg.c.x, g.y, g.x);

    /* Attack the grid */
    borg_execute(&st.cmds, Command::Alter(Dir(dir)));

    /* Success */
    b_d
}

/// The score of `borg_attack_aux_thrust` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_thrust_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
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
        let k = i32::from(grid(&st.cave, x, y).kill);

        /* Calculate "average" damage */
        let d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k);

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
        if b_i >= 0 && d < b_d {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return None;
    }

    Some((b_d, (b_i, b_d, )))
}

/// The best brand/slay multiplier of an object (or of the player's
/// temporary brands and slays for an empty slot) against a race
/// (`borg_best_mult`, adapted from player_attack.c make_ranged_shot()).
fn borg_best_mult(game: &crate::game_view::GameView, obj: &borg_item, r_idx: u16) -> i32 {
    let flags = &crate::knowledge::race(usize::from(r_idx)).flags;
    let mut max_mult = 1;

    /* Brands */
    for i in 1..i32::from(crate::knowledge::z_info().brand_max) {
        let (resist_flag, vuln_flag, multiplier) = crate::knowledge::brand_resist_vuln_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Brand is on an object */
            if !obj.brands[i as usize] {
                continue;
            }
        } else {
            /* Temporary brand */
            if !game.has_temporary_brand(i) {
                continue;
            }
        }

        /* Is the monster vulnerable? */
        if !crate::knowledge::flag_has(flags, resist_flag) {
            let mut mult = multiplier;
            if vuln_flag != 0 && crate::knowledge::flag_has(flags, vuln_flag) {
                mult *= 2;
            }
            max_mult = mult.max(max_mult);
        }
    }

    /* Slays */
    for i in 1..i32::from(crate::knowledge::z_info().slay_max) {
        let (race_flag, multiplier) = crate::knowledge::slay_race_flag_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Slay is on an object */
            if obj.slays[i as usize] == 0 {
                continue;
            }
        } else {
            /* Temporary slay */
            if !game.has_temporary_slay(i) {
                continue;
            }
        }

        if crate::knowledge::flag_has(flags, race_flag) {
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
fn too_high_level(borg: &crate::borg::Borg, level: i16) -> bool {
    let cl = tr(&borg, BI_CLEVEL);
    i32::from(level) > if cl < 13 { 10 } else { (((cl - 10) / 4) * 3) + 10 }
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
fn set_flag(traits: &mut TraitState, f: SpellFlag, v: bool) {
    match f {
        SpellFlag::Confuse => traits.confuse_spell = v,
        SpellFlag::FearMon => traits.fear_mon_spell = v,
        SpellFlag::Slow => traits.slow_spell = v,
        SpellFlag::Sleep => traits.sleep_spell = v,
        SpellFlag::SleepII => traits.sleep_spell_ii = v,
        SpellFlag::Crush => traits.crush_spell = v,
    }
}

/// The trait flags with spell flag `f` set to `v` (Track O, O3). The donor
/// set the flag on the live state and cleared it afterwards; the six spell
/// flags are set nowhere else, so they are clear outside these scores.
fn traits_with(known: &crate::borg_trait::TraitState, f: SpellFlag, v: bool) -> TraitState {
    let mut traits = known.clone();
    set_flag(&mut traits, f, v);
    traits
}

/// The danger of monster `i` without and with the spell flag `f`, as C:
/// `flag = false; p1 = ...; [afraid bonus]; flag = true; p2 = ...;
/// flag = false; dam = p1 - p2`.
fn commission_value(st: &BorgState, sc: &FightScratch, i: i32, f: SpellFlag, afraid_bonus: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let without = traits_with(&st.traits, f, false);
    let me = Me::of(st).with_traits(&without).with_tp_other(&sc.tp_other);
    let mut p1 = borg_danger_one_kill_as(st, &me, y, x, 1, i, true, true);
    /* Make certain monsters appear to have more danger so the borg is more
     * likely to use this attack */
    if afraid_bonus && st.kills.kills[i as usize].afraid && tr(&st.borg, BI_CLEVEL) <= 10 {
        p1 += 20;
    }
    let with = traits_with(&st.traits, f, true);
    let me = Me::of(st).with_traits(&with).with_tp_other(&sc.tp_other);
    let p2 = borg_danger_one_kill_as(st, &me, y, x, 1, i, true, true);
    p1 - p2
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
fn borg_launch_damage_one(st: &BorgState, sc: &mut FightScratch, i: i32, mut dam: i32, typ: i32, ammo_location: i32) -> i32 {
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
    let r_ptr = crate::knowledge::race(usize::from(r));

    /* How far away is the target? */
    let cur_dis = crate::knowledge::distance(st.borg.c, kill.pos);

    /* Calculation our chance of hitting.  Player bonuses, Bow bonuses, Ammo
     * Bonuses */
    let bow = st.items.items[(inven_wield() + 1) as usize];
    let ammo = st.items.items[ammo_location as usize];
    let bonus = tr(&st.borg, BI_TOHIT) + i32::from(bow.to_h) + i32::from(ammo.to_h);
    let chance = tr(&st.borg, BI_THB) + (bonus * BTH_PLUS_ADJ);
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
            let mut mult = borg_best_mult(&st.game, &bow, r);
            mult = mult.max(borg_best_mult(&st.game, &ammo, r));
            dam *= mult;
            /* don't point blank non-uniques */
            if cur_dis == 1 && !rf(r, RF_UNIQUE) {
                dam /= 5;
            }
            /* Do I hit regularly? (80%)*/
            if chance < armor * 8 / 10 {
                dam = 0;
            }
        }

        /* Pure damage */
        BORG_ATTACK_MANA => {
            if st.borg.near.unique != 0
                && st.borg.has[st.item_val.kv_potion_restore_mana as usize] > 3
            {
                dam *= 2;
            }
        }

        /* Meteor -- powerful magic missile */
        BORG_ATTACK_METEOR => {}

        /* Acid */
        BORG_ATTACK_ACID => {
            if rf(r, RF_IM_ACID) {
                dam = 0;
            }
        }

        /* Electricity */
        BORG_ATTACK_ELEC => {
            if rf(r, RF_IM_ELEC) {
                dam = 0;
            }
        }

        /* Fire damage */
        BORG_ATTACK_FIRE => {
            if rf(r, RF_IM_FIRE) {
                dam = 0;
            }
            if rf(r, RF_HURT_FIRE) {
                dam *= 2;
            }
        }

        /* Cold */
        BORG_ATTACK_COLD => {
            if rf(r, RF_IM_COLD) {
                dam = 0;
            }
            if rf(r, RF_HURT_COLD) {
                dam *= 2;
            }
        }

        /* Poison */
        BORG_ATTACK_POIS => {
            if rf(r, RF_IM_POIS) {
                dam = 0;
            }
        }

        /* Ice */
        BORG_ATTACK_ICE => {
            if rf(r, RF_IM_COLD) {
                dam = 0;
            }
        }

        /* Holy Orb */
        BORG_ATTACK_HOLY_ORB => {
            if rf(r, RF_EVIL) {
                dam *= 2;
            }
        }

        /* dispel undead */
        BORG_ATTACK_DISP_UNDEAD => {
            if !rf(r, RF_UNDEAD) {
                dam = 0;
            }
        }

        /* dispel spirits */
        BORG_ATTACK_DISP_SPIRITS => {
            if !rf(r, RF_SPIRIT) {
                dam = 0;
            }
        }

        /*  Dispel Evil */
        BORG_ATTACK_DISP_EVIL => {
            if !rf(r, RF_EVIL) {
                dam = 0;
            }
        }

        /*  Dispel life: the game's drain only hurts living monsters
         * (nonliving is undead or nonliving). */
        BORG_ATTACK_DRAIN_LIFE => {
            if rf(r, RF_NONLIVING) || rf(r, RF_UNDEAD) {
                dam = 0;
            }
        }

        /*  Holy Word */
        BORG_ATTACK_HOLY_WORD => {
            if !rf(r, RF_EVIL) {
                dam = 0;
            }
        }

        /* Weak Lite */
        BORG_ATTACK_LIGHT_WEAK => {
            if !rf(r, RF_HURT_LIGHT) {
                dam = 0;
            }
        }

        /* Drain Life */
        BORG_ATTACK_OLD_DRAIN => {
            if crate::knowledge::distance(st.borg.c, kill.pos) == 1 {
                dam /= 5;
            }
            if rf(r, RF_UNDEAD) || rf(r, RF_DEMON) || strchr_egv(r_ptr.d_char) {
                dam = 0;
            }
        }

        /* Stone to Mud */
        BORG_ATTACK_KILL_WALL => {
            if !rf(r, RF_HURT_ROCK) {
                dam = 0;
            }
        }

        /* New mage spell */
        BORG_ATTACK_NETHER => {
            if rf(r, RF_UNDEAD) {
                dam = 0;
            } else if rsf(r, RSF_BR_NETH) {
                dam *= 3;
                dam /= 9;
            } else if rf(r, RF_EVIL) {
                dam /= 2;
            }
        }

        /* New mage spell */
        BORG_ATTACK_CHAOS => {
            if rsf(r, RSF_BR_CHAO) {
                dam *= 3;
                dam /= 9;
            }
            /* If the monster is Unique full damage ok.
             * Otherwise, polymorphing will reset HP
             */
            if !rf(r, RF_UNIQUE) {
                dam = -999;
            }
        }

        /* New mage spell */
        BORG_ATTACK_GRAVITY => breath_third(&mut dam, r, RSF_BR_GRAV),
        /* New mage spell */
        BORG_ATTACK_SHARD => breath_third(&mut dam, r, RSF_BR_SHAR),
        /* New mage spell */
        BORG_ATTACK_SOUND => breath_third(&mut dam, r, RSF_BR_SOUN),
        /* Weird attacks */
        BORG_ATTACK_PLASMA => breath_third(&mut dam, r, RSF_BR_PLAS),

        BORG_ATTACK_CONFU => {
            if rf(r, RF_NO_CONF) {
                dam = 0;
            }
        }

        BORG_ATTACK_DISEN => breath_third(&mut dam, r, RSF_BR_DISE),
        BORG_ATTACK_NEXUS => breath_third(&mut dam, r, RSF_BR_NEXU),
        BORG_ATTACK_FORCE => breath_third(&mut dam, r, RSF_BR_WALL),
        BORG_ATTACK_INERTIA => breath_third(&mut dam, r, RSF_BR_INER),
        BORG_ATTACK_TIME => breath_third(&mut dam, r, RSF_BR_TIME),
        BORG_ATTACK_LIGHT => breath_third(&mut dam, r, RSF_BR_LIGHT),
        BORG_ATTACK_DARK => breath_third(&mut dam, r, RSF_BR_DARK),

        BORG_ATTACK_WATER => {
            breath_third(&mut dam, r, RSF_BA_WATE);
            dam /= 2;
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
                } else if dam > avoid(&st.borg) * 13 / 10 && tr(&st.borg, BI_CDEPTH) <= 98 {
                    /* If this unique is causing the danger, get rid of it */
                    tp_other_add(&st.kills, sc, i);
                } else if st.borg.near.unique >= 2 && st.borg.near.unique <= 8 {
                    /* If fighting multiple uniques, get rid of one */
                    tp_other_add(&st.kills, sc, i);
                } else if tr(&st.borg, BI_CLASS) == CLASS_MAGE && crate::knowledge::distance(st.borg.c, kill.pos) <= 2 {
                    /* Unique is adjacent to Borg */
                    tp_other_add(&st.kills, sc, i);
                } else if st.borg.status.vault {
                    /* Unique in a vault, get rid of it, clean vault */
                    /* Scan grids adjacent to monster */
                    for ii in 0..8 {
                        let x = kill.pos.x + i32::from(crate::knowledge::ddx_ddd(ii));
                        let y = kill.pos.y + i32::from(crate::knowledge::ddy_ddd(ii));

                        /* Access the grid */
                        let ag = grid(&st.cave, x, y);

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
                        tp_other_add(&st.kills, sc, i);
                    }
                } else {
                    dam = -999;
                }
            } else {
                /* not a unique: get rid of this non-unique by storing his
                 * info */
                tp_other_add(&st.kills, sc, i);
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
                let y2 = kill.pos.y + i32::from(crate::knowledge::ddy_ddd(j));
                let x2 = kill.pos.x + i32::from(crate::knowledge::ddx_ddd(j));

                /* If its touching a glyph grid, nail it. */
                if grid(&st.cave, x2, y2).glyph {
                    /* get rid of this one by storing his info */
                    tp_other_add(&st.kills, sc, i);
                    dam = 300;
                }
            }

            /* If the borg is not in a good position, do it */
            if st.borg.near.morgoth && !st.borg.morgoth_position {
                /* get rid of this one by storing his info */
                tp_other_add(&st.kills, sc, i);
                dam = 100;
            }

            /* If the borg does not have enough Mana to attack this
             * round and cast Teleport Away next round, then do it now.
             */
            if tr(&st.borg, BI_CURSP) <= 35 {
                /* get rid of this unique by storing his info */
                tp_other_add(&st.kills, sc, i);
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

        BORG_ATTACK_OLD_CONF => {
            dam = 0;
            if !(rf(r, RF_NO_CONF)
                || rf(r, RF_MULTIPLY)
                || i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Confuse, true);
                }
            }
        }

        BORG_ATTACK_TURN_ALL => {
            dam = 0;
            if !(i32::from(kill.speed) < r_ptr.speed - 5
                || rf(r, RF_NO_FEAR)
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::FearMon, true);
                }
            }
        }

        BORG_ATTACK_OLD_SLOW => {
            dam = 0;
            if !(i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Slow, true);
                }
            }
        }

        BORG_ATTACK_OLD_SLEEP | BORG_ATTACK_SLEEP_EVIL => {
            dam = 0;
            if !(rf(r, RF_NO_SLEEP)
                || (!rf(r, RF_EVIL) && typ as u32 == BORG_ATTACK_SLEEP_EVIL)
                || i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Sleep, true);
                }
            }
        }

        BORG_ATTACK_OLD_POLY => {
            dam = 0;
            if !too_high_level(&st.borg, kill.level) {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = danger_one_here(st, 2, i, true);
                    /* don't bother unless he is a scary monster */
                    if dam < avoid(&st.borg) * 2 && !kill.afraid {
                        dam = 0;
                    }
                }
            }
        }

        BORG_ATTACK_TURN_UNDEAD => {
            if rf(r, RF_UNDEAD) {
                dam = 0;
                if !(kill.confused
                    || i32::from(kill.speed) < r_ptr.speed - 5
                    || !kill.awake
                    || i32::from(kill.level) > tr(&st.borg, BI_CLEVEL) - 5)
                {
                    dam = commission_value(st, sc, i, SpellFlag::FearMon, false);
                }
            } else {
                dam = 0;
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
            /* for now ignore the gain in sp */
            if !rf(r, RF_UNDEAD) {
                dam = 0;
            } else {
                /* (C subtracts the current SP from itself: always 0) */
                let sp_drain = tr(&st.borg, BI_CURSP) - tr(&st.borg, BI_CURSP);
                if sp_drain < i32::from(kill.power) {
                    dam = i32::from(kill.power) - sp_drain;
                }
            }
        }

        BORG_ATTACK_CURSE => {
            dam = ((tr(&st.borg, BI_CLEVEL) / 12) * ((50 + i32::from(kill.injury)) + 1)) / 2;
        }

        BORG_ATTACK_ELEC_STRIKE => {
            if rf(r, RF_IM_ELEC) {
                dam = 0;
            } else if !borg_projectable_pure(&st.cave, st.borg.c.y, st.borg.c.x, kill.pos.y, kill.pos.x) {
                /* don't let lightning strike pass through unknown squares */
                dam = 0;
            }
        }

        _ => {}
    }

    /* use Missiles on certain types of monsters */
    if tr(&st.borg, BI_CDEPTH) >= 1
        && (borg_danger_one_kill(st, kill.pos.y, kill.pos.x, 1, i, true, true) > avoid(&st.borg) * 2 / 10
            || (has_friends(r) /* monster has friends*/
                && i32::from(kill.level) >= tr(&st.borg, BI_CLEVEL) - 5/* close levels */)
            || kill.ranged_attack != 0 /* monster has a ranged attack */
            || rf(r, RF_UNIQUE)
            || rf(r, RF_MULTIPLY)
            || gold_eater /* Monster can steal gold */
            || rf(r, RF_NEVER_MOVE) /* monster never moves */
            || tr(&st.borg, BI_CLEVEL) <= 20/* stil very weak */)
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

    /* Limit damage to twice maximal hitpoints */
    if !rf(r, RF_UNIQUE) {
        // A monster can still be alive at zero HP.
        dam = dam.min(monster_damage_cap(kill.power));
    }

    /* give a small bonus for whacking a unique */
    /* this should be just enough to give preference to whacking uniques */
    if rf(r, RF_UNIQUE) && tr(&st.borg, BI_CDEPTH) >= 1 {
        dam *= 3;
    }

    /* Ignore Maggot until later.  Player will chase Maggot
     * down all across the screen waking up all the monsters.  Then
     * he is stuck in a compromised situation.
     */
    if rf(r, RF_UNIQUE) && tr(&st.borg, BI_CDEPTH) == 0 {
        dam = dam * 2 / 3;

        /* Don't hunt maggot until later */
        if tr(&st.borg, BI_CLEVEL) < 5 {
            dam = 0;
        }
    }

    /* give a small bonus for whacking a breeder */
    if rf(r, RF_MULTIPLY) {
        dam = dam * 3 / 2;
    }

    /* Enhance the perceived damage to summoner in order to influence the
     * choice of targets.
     */
    if is_summoner(r, true) {
        dam += (dam * 3) / 2;
    }

    /*
     * Apply massive damage bonus to Questor monsters to
     * encourage borg to strike them.
     */
    if rf(r, RF_QUESTOR) {
        dam += dam * 9;
    }

    /*  Try to conserve missiles.
     */
    if typ as u32 == BORG_ATTACK_ARROW && !borg_use_missile {
        /* set damage to zero, force borg to melee attack */
        dam = 0;
    }

    /* Damage */
    dam
}

/// `if (rsf_has(r_ptr->spell_flags, flag)) { dam *= 3; dam /= 9; }`
fn breath_third(dam: &mut i32, r: u16, flag: u32) {
    if rsf(r, flag) {
        *dam *= 3;
        *dam /= 9;
    }
}

/// `r_ptr->blow[k].effect ? r_ptr->blow[k].effect->name : NULL` for the
/// gold-eater scan (blows past the race's last one have no effect).
fn blow_effect_name(r_idx: usize, k: usize) -> Option<&'static [u8]> {
    crate::knowledge::race_blow_effect_name(r_idx, k)
}

/// Simulate / Invoke the launching of a bolt at a monster
/// (`borg_launch_bolt_aux_hack`).
fn borg_launch_bolt_aux_hack(st: &BorgState, sc: &mut FightScratch, i: i32, dam: i32, typ: i32, ammo_location: i32) -> i32 {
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
    if borg_timer(&st.borg, kill.when) > 2 {
        return 0;
    }

    /* Acquire location */
    let x = kill.pos.x;
    let y = kill.pos.y;

    /* Acquire the grid */
    let ag = grid(&st.cave, x, y);

    /* Never shoot walls/doors */
    if !borg_cave_floor_grid(&ag) {
        return 0;
    }

    /* dont shoot at ghosts if not on known floor grid */
    let feat = u32::from(ag.feat);
    if rf(r, RF_PASS_WALL) && (feat != FEAT_FLOOR && feat != FEAT_OPEN && feat != FEAT_BROKEN && !ag.trap)
    {
        return 0;
    }

    /* dont shoot at ghosts in walls, not perfect */
    if rf(r, RF_PASS_WALL) {
        /* if 2 walls and 1 unknown skip this monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let ag = grid(&st.cave, kill.pos.x + o_x, kill.pos.y + o_y);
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
        if walls >= 2 && unknown >= 1 {
            return 0;
        }
    }

    /* Calculate damage */
    let mut d = borg_launch_damage_one(st, sc, i, dam, typ, ammo_location);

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
    if !kill.awake && p2 > avoid(&st.borg) / 2 && d <= i32::from(kill.power) {
        return -999;
    }

    /* Ignore sleeping town monsters */
    if tr(&st.borg, BI_CDEPTH) == 0 && !kill.awake {
        return 0;
    }

    /* Calculate "danger" to player */
    let p1 = danger_one_here(st, 1, i, false);

    /* Extra bonus for damage that takes the monster below zero HP. */
    if d > i32::from(kill.power)
        || (cfg!(feature = "vanilla-angband") && d == i32::from(kill.power))
    {
        d *= 2;
    }

    /* Add in dangers */
    d + p1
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
    let k_ptr = crate::knowledge::kind(take.kidx as usize);
    let iv = &st.item_val;

    match typ as u32 {
        BORG_ATTACK_ACID => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_BOOTS as i32 && !st.game.kind_aware(take.kidx as usize) {
                return 20;
            }
        }
        BORG_ATTACK_ELEC => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_RING as i32 && !st.game.kind_aware(take.kidx as usize) {
                return 20;
            }
            if k_ptr.tval == TV_RING as i32 && k_ptr.sval == iv.sv_ring_speed {
                return 2000;
            }
        }
        BORG_ATTACK_FIRE => {
            /* rings/boots cost extra (might be speed!) */
            if k_ptr.tval == TV_BOOTS as i32 && !st.game.kind_aware(take.kidx as usize) {
                return 20;
            }
        }
        BORG_ATTACK_COLD => {
            if k_ptr.tval == TV_POTION as i32 {
                let need = &st.borg.need_statgain;
                /* Extra penalty for cool potions */
                if !st.game.kind_aware(take.kidx as usize)
                    || k_ptr.sval == iv.sv_potion_healing
                    || k_ptr.sval == iv.sv_potion_star_healing
                    || k_ptr.sval == iv.sv_potion_life
                    || (k_ptr.sval == iv.sv_potion_inc_str && need[STAT_STR as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_int && need[STAT_INT as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_wis && need[STAT_WIS as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_dex && need[STAT_DEX as usize])
                    || (k_ptr.sval == iv.sv_potion_inc_con && need[STAT_CON as usize])
                {
                    return 2000;
                }

                return 20;
            }
        }
        /* Used against uniques, allow the stuff to burn */
        BORG_ATTACK_MANA => {}
        _ => {}
    }

    0
}

/// The "stop here" result of the path scans: beams (`rad == -1`) and
/// "dispels" (`rad == 10`) keep what they collected, everything else
/// scores 0.
fn path_stop(rad: i32, n: i32) -> i32 {
    if rad != -1 && rad != 10 {
        0
    } else {
        n
    }
}

/// "Stop at unseen walls / we just shot and missed": with
/// `successful_target < 0` the shot is skipped (a miss of -12 or worse is
/// forgotten, so only one round is skipped). `true` = stop.
fn missed_before(sc: &mut FightScratch) -> bool {
    if sc.successful_target < 0 {
        /* When throwing things, it is common to just 'miss' */
        /* Skip only one round in this case */
        if sc.successful_target <= -12 {
            sc.successful_target = 0;
        }
        return true;
    }
    false
}

/// "if this area has been magic mapped, ok to shoot in the dark" is
/// false: no wall detection in the four panels around `(q_x, q_y)` and
/// the region's fear below `avoidance / 20` (C's `&&` order).
fn not_mapped(borg: &crate::borg::Borg, danger: &crate::borg_danger::DangerState, update: &crate::borg_update::UpdateState, q_x: i32, q_y: i32) -> bool {
    !update.detect(Detect::Wall, q_y, q_x)
        && !update.detect(Detect::Wall, q_y, q_x + 1)
        && !update.detect(Detect::Wall, q_y + 1, q_x)
        && !update.detect(Detect::Wall, q_y + 1, q_x + 1)
        && i32::from(danger.fear_region[(borg.c.y / 11) as usize][(borg.c.x / 11) as usize])
            < avoid(&borg) / 20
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
    st: &BorgState,
    sc: &mut FightScratch,
    y: i32,
    x: i32,
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid(&st.game);
    let q_y = st.core.w_y / borg_panel_hgt(&st.game);

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !st.game.in_bounds_fully(x, y) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(&st.cave, x2, y2).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = crate::knowledge::race(usize::from(kill_r)).light;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);

        /* Bounds Check */
        if !st.game.in_bounds_fully(x, y) {
            break;
        }

        /* Get the grid of the pathway */
        let ag = grid(&st.cave, x, y);

        /* Stop at walls */
        /* note if beam, this is the end of the beam */
        /* dispel spells act like beams (sort of) */
        if !borg_cave_floor_grid(&ag) || u32::from(ag.feat) == FEAT_PASS_RUBBLE {
            return path_stop(rad, n);
        }

        /* Collect damage (bolts/beams) */
        if rad <= 0 {
            n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam, typ, ammo_location);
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
        if tr(&st.borg, BI_ESP) == 0 {
            /* Check the missile path--no Infra, no HAS_LIGHT */
            if tr(&st.borg, BI_INFRA) <= 0 && r_light <= 0 {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(sc) {
                return path_stop(rad, n);
            }
        } else {
            /* I do have ESP */
            /* if this area has been magic mapped,
             * ok to shoot in the dark
             */
            if not_mapped(&st.borg, &st.danger, &st.update, q_x, q_y) {
                /* Stop at unknown grids (see above) */
                /* note if beam, dispel, this is the end of the beam */
                if u32::from(ag.feat) == FEAT_NONE {
                    return path_stop(rad, n);
                }
                /* Stop at unseen walls */
                /* We just shot and missed, this is our next shot */
                if missed_before(sc) {
                    return path_stop(rad, n);
                }
            }

            /* Stop at unseen walls */
            /* We just shot and missed, this is our next shot */
            if missed_before(sc) {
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
            if !st.game.in_bounds(rx, ry) {
                continue;
            }

            /* Get the grid */
            let ag = grid(&st.cave, rx, ry);

            /* Check distance */
            let mut r = borg_distance(y2, x2, ry, rx);

            /* Maximal distance */
            if r > rad {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(&st.cave, &st.game, y2, x2, ry, rx) {
                continue;
            }

            /*  dispel spells should hurt the same no matter the rad: make r= y
             * and x */
            if rad == 10 {
                r = 0;
            }

            /* Collect damage, lowered by distance */
            n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam / (r + 1), typ, ammo_location);

            /* probable damage int was just changed by b_l_b_a_h*/

            /* check destroyed stuff. */
            let ag = grid(&st.cave, rx, ry);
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
/// Score of launching a bolt or ball at the best location of the target list
/// (`borg_launch_bolt`, Track O, O3): its value, with the location the
/// donor's second pass aimed at recorded in `sc`.
pub(crate) fn borg_launch_bolt_score(
    st: &BorgState,
    sc: &mut FightScratch,
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
    let targets: Vec<(i32, i32)> = (0..usize::from(st.flow.temp_n as u16)).map(|i| st.flow.temp_at(i)).collect();
    borg_launch_bolt_score_on(st, sc, &targets, rad, dam, typ, max, ammo_location)
}

/// `borg_launch_bolt` over the given target list (`borg_temp_*`), which
/// the Teleport Other defences fill themselves.
#[allow(clippy::too_many_arguments)]
pub(crate) fn borg_launch_bolt_score_on(
    st: &BorgState,
    sc: &mut FightScratch,
    targets: &[(i32, i32)],
    rad: i32,
    dam: i32,
    typ: i32,
    max: i32,
    ammo_location: i32,
) -> i32 {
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
    while (i as usize) < targets.len() {
        let (ty, tx) = targets[i as usize];

        /* Consider each adjacent spot to and on top of the monster */
        for o_x in -1..=1 {
            for o_y in -1..=1 {
                /* Acquire location */
                let x = tx + o_x;
                let y = ty + o_y;

                /* Reset Teleport Other variables */
                sc.tp_other.n = 0;
                let mut n = 0;

                /* Bounds check */
                if !st.game.in_bounds(x, y) {
                    continue;
                }

                /* Remember how far away the monster is */
                let d = dist_to(&st.borg, tx, ty);

                /* Skip certain types of Offset attacks */
                if (x != tx || y != ty) && typ as u32 == BORG_ATTACK_AWAY_ALL {
                    continue;
                }

                /* Skip places that are out of range */
                if dist_to(&st.borg, x, y) > max {
                    continue;
                }

                /* Consider it if its a ball spell or right on top of it */
                if (rad >= 2 && u32::from(grid(&st.cave, x, y).feat) != FEAT_NONE) || (y == ty && x == tx) {
                    n = borg_launch_bolt_at_location(st, sc, y, x, rad, dam, typ, max, ammo_location);
                }

                /* Teleport Other is now considered */
                if typ as u32 == BORG_ATTACK_AWAY_ALL && n > 0 {
                    /* Consider danger with certain monsters removed
                     * from the danger check.  They were removed from the list
                     * of considered monsters (borg_tp_other array)
                     */
                    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
                    let me = Me::of(st).with_tp_other(&sc.tp_other);
                    n = borg_danger_as(st, &me, cy, cx, 1, true, false);

                    /* since this is the danger after monster removal */
                    /* and dam for tel away is the previous danger */
                    /* we want the biggest reduction in danger */
                    n = dam - n;
                }

                /* Reset Teleport Other variables */
                sc.tp_other.n = 0;

                /* Skip useless attacks */
                if n <= 0 {
                    continue;
                }

                /* The game forbids targeting the outside walls */
                if x == 0 || y == 0 || x == DUNGEON_WID - 1 || y == DUNGEON_HGT - 1 {
                    continue;
                }

                /* Collect best attack */
                if b_i >= 0 && n < b_n {
                    continue;
                }

                /* Skip attacking farther monster if rewards are equal. */
                if n == b_n && d > b_d {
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
    sc.tp_other.n = 0;

    /* The donor's second pass saved this location and targeted it */
    let (ty, tx) = targets[b_i as usize];
    let g = loc { x: tx + b_o_x, y: ty + b_o_y };

    /* will need to add SINGLE COMBAT and COMMAND if those end up coded */
    let require_monster = typ as u32 == BORG_ATTACK_CURSE;
    sc.events.push(FightEvent::Target(g, require_monster));

    /* Result */
    b_n
}

/// Determine the "reward" of launching an arc/spray/cone at a location
/// (`borg_launch_arc_at_location`).
///
/// This code is copied from borg_launch_bolt_at_location
/// both need to be optimized for shared code !FIX
fn borg_launch_arc_at_location(st: &BorgState, sc: &mut FightScratch, y: i32, x: i32, degrees: i32, dam: i32, typ: i32, max: i32) -> i32 {
    let mut path_grids = [loc { x: 0, y: 0 }; 256];

    /* Extract panel */
    let q_x = st.core.w_x / borg_panel_wid(&st.game);
    let q_y = st.core.w_y / borg_panel_hgt(&st.game);

    /* Reset damage */
    let mut n = 0;

    /* Initial location */
    let x1 = st.borg.c.x;
    let y1 = st.borg.c.y;

    /* Final location */
    let x2 = x;
    let y2 = y;

    /* Bounds Check */
    if !st.game.in_bounds_fully(x, y) {
        return 0;
    }

    /* Start over */
    let mut x = x1;
    let mut y = y1;

    /* Get the grid of the targetted monster */
    let kill_r = st.kills.kills[usize::from(grid(&st.cave, x2, y2).kill)].r_idx;

    /* "player ghosts" */
    if is_ghost(kill_r) {
        return 0;
    }
    let r_light = crate::knowledge::race(usize::from(kill_r)).light;

    /* starting square is always good */
    path_grids[0].x = x;
    path_grids[0].y = y;

    /* Simulate the spell/missile path */
    let mut dist = 1;
    while dist < max {
        /* Calculate the new location */
        borg_inc_motion(&mut y, &mut x, y1, x1, y2, x2);

        /* Bounds Check */
        if !st.game.in_bounds_fully(x, y) {
            break;
        }

        let ag = grid(&st.cave, x, y);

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
            if tr(&st.borg, BI_ESP) != 0 {
                /* no Infra, no HAS_LIGHT */
                if tr(&st.borg, BI_INFRA) <= 0 && r_light <= 0 {
                    break;
                }
            } else {
                /* no ESP */
                /* if this area has been magic mapped,
                 * ok to shoot in the dark
                 */
                if not_mapped(&st.borg, &st.danger, &st.update, q_x, q_y) {
                    break;
                }
            }

            /* Stop if we missed previously */
            if missed_before(sc) {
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
            if !st.game.in_bounds(rx, ry) {
                continue;
            }

            /* Get the grid */
            let ag = grid(&st.cave, rx, ry);

            /* Check distance */
            let r = borg_distance(y1, x1, ry, rx);

            /* Maximal distance */
            if r > max {
                continue;
            }

            /* Never pass through walls*/
            if !borg_los(&st.cave, &st.game, y1, x1, ry, rx) {
                continue;
            }

            /* check on angle */
            /* Reorient current grid for table access. */
            let n2y = ry - y1 + 20;
            let n2x = rx - x1 + 20;

            /* Find the angular difference (/2) between the lines to
             * the end of the arc's center-line and to the current grid.
             */
            let rotate = 90 - i32::from(crate::knowledge::get_angle_to_grid(n1y as usize, n1x as usize));
            let tmp = (i32::from(crate::knowledge::get_angle_to_grid(n2y as usize, n2x as usize)) + rotate).abs() % 180;
            let diff = (90 - tmp).abs();

            /* If difference is greater then that allowed, skip it,
             * unless it's on the target path */
            if diff >= (degrees + 6) / 4 {
                continue;
            }

            if ag.kill != 0 {
                /* Collect damage, lowered by distance */
                n += borg_launch_bolt_aux_hack(st, sc, i32::from(ag.kill), dam / (r + 1), typ, 0);
            }

            let ag = grid(&st.cave, rx, ry);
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
fn borg_launch_arc_score(st: &BorgState, sc: &mut FightScratch, degrees: i32, dam: i32, typ: i32, mut max: i32) -> i32 {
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
        let d = dist_to(&st.borg, x, y);

        /* Skip places that are out of range */
        if d > max {
            continue;
        }

        /* Consider it if its a ball spell or right on top of it */
        let n = borg_launch_arc_at_location(st, sc, y, x, degrees, dam, typ, max);

        /* Skip useless attacks */
        if n <= 0 {
            continue;
        }

        /* Collect best attack */
        if b_i >= 0 && n < b_n {
            continue;
        }

        /* Skip attacking farther monster if rewards are equal. */
        if n == b_n && d > b_d {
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

    /* The donor's second pass saved this location and targeted it */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    sc.events.push(FightEvent::Target(loc { x: tx + b_o_x, y: ty + b_o_y }, false));

    /* Result */
    b_n
}

/// Simulate/Apply the optimal result of launching a missile
/// (`borg_attack_aux_launch`).
///
/// When no missile is chosen (every `borg_launch_bolt` finds no target)
/// `b_k` stays -1 and nothing is used.
pub fn borg_attack_aux_launch(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_launch_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_n, b_k, ))) = scored else {
        return 0;
    };

    /* Do it */
    let mut m = b"# Firing missile '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Fire */
    /* Use the missile from the quiver */
    borg_execute(&st.cmds, Command::Fire(Slot(b_k)));

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    st.fight_attack.successful_target = -2;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_launch` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(crate) fn borg_attack_aux_launch_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_n = 0;
    let mut b_k: i32 = -1;
    let mut b_v: i32 = -1;

    let bow = st.items.items[(inven_wield() + 1) as usize];

    /* skip if we don't have a bow */
    if bow.iqty == 0 {
        return None;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Scan the quiver */
    for k in quiver_start()..quiver_end() {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            break;
        }

        /* Skip missiles that don't match the bow */
        if i32::from(item.tval) != tr(&st.borg, BI_AMMO_TVAL) {
            continue;
        }

        /* Skip worthless missiles */
        if item.value <= 0 {
            continue;
        }

        /* Determine average damage */
        let mut d = i32::from(item.dd) * (i32::from(item.ds) + 1) / 2;
        d = d + i32::from(item.to_d) + i32::from(bow.to_d);
        d = d * tr(&st.borg, BI_AMMO_POWER) * tr(&st.borg, BI_SHOTS);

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
        let power = 6 + 2 * tr(&st.borg, BI_AMMO_POWER);
        let n = borg_launch_bolt_score(st, sc, 0, d, BORG_ATTACK_ARROW as i32, power, k);

        /* if two attacks are equal, pick the cheaper ammo */
        if n == b_n && v >= b_v {
            continue;
        }

        if n >= b_n {
            b_n = n;
            b_v = v;
            b_k = k;
        }
    }

    /* Nothing to use: no candidate missile was chosen, and b_n never goes
     * negative once initialized to zero (candidates only raise it). */
    if b_k < 0 {
        return None;
    }

    Some((b_n, (b_n, b_k, )))
}

/// Attempt to rest on the grid to allow the monster to approach me
/// (`borg_attack_aux_rest`). Make sure the monster does not have a ranged
/// attack and that I am inclined to attack him.
fn borg_attack_aux_rest(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_rest_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (i, ))) = scored else {
        return 0;
    };

    /* Rest */
    borg_execute(&st.cmds, Command::Hold);
    let mut m = b"# Waiting for monster '".to_vec();
    m.extend_from_slice(crate::knowledge::race_name(usize::from(st.kills.kills[i as usize].r_idx)));
    m.extend_from_slice(b"' to approach.");
    borg_note_bytes(&st.log, &m);
    st.borg.goal.set_waiting(true);

    /* All done */
    1
}

/// The score of `borg_attack_aux_rest` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_rest_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* don't wait twice in a row */
    /* this is only checked and reset here which means if something else is */
    /* done before trying an attack this won't get reset. While not perfect */
    /* that should be fine */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if st.borg.goal.waiting {
        sc.events.push(FightEvent::ClearWaiting);
        return None;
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
            if borg_timer(&st.borg, kill.when) > 10 {
                break 'check false;
            }

            /* Skip monsters that dont chase */
            if rf(kill.r_idx, RF_NEVER_MOVE) {
                break 'check false;
            }

            /* Monster better not be faster than me */
            if i32::from(kill.speed) - tr(&st.borg, BI_SPEED) >= 5 {
                break 'check false;
            }

            /* Monster can't have a status that prevents approach */
            if kill.afraid || kill.confused || kill.stunned {
                break 'check false;
            }

            /* Should be flowing towards the monster */
            if st.borg.goal.type_0 != GOAL_KILL || i32::from(st.flow.queue_first.0) != kill.pos.y {
                break 'check false;
            }

            /* Cant have an obstacle between us */
            if !borg_los(&st.cave, &st.game, st.borg.c.y, st.borg.c.x, kill.pos.y, kill.pos.x) {
                break 'check false;
            }

            /* Might be a little dangerous to just wait here */
            if my_danger > tr(&st.borg, BI_CURHP) {
                break 'check false;
            }

            true
        };
        if ok {
            break;
        }
        i += 1;
    }

    /* Not a good idea */
    if i >= i32::from(st.kills.nxt) {
        return None;
    }

    /* Return some value for this rest */
    Some((1, (i, )))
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
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_object_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_k, b_n, ))) = scored else {
        return 0;
    };

    /* Do it */
    let mut m = b"# Throwing painful object '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Fire */
    /* Use the object */
    borg_execute(&st.cmds, Command::Throw(Slot(b_k)));

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    st.fight_attack.successful_target = -2;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_object` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_object_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    // The shopping supply estimate is needed only for a throwable flask
    // while a fuel-burning lantern is worn. It is independent of the return
    // policy and reused within this evaluation.
    let mut supply_journey: Option<crate::borg_town_utility::Journey> = None;
    let mut b_k: i32 = -1;
    let mut b_d: i32 = -1;

    /* Scan the pack */
    for k in 0..i32::from(crate::knowledge::z_info().pack_size) {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip my spell/prayer book */
        if st.game.can_browse(item.kind as usize) {
            continue;
        }

        /* Skip "equipment" items (not ammo) */
        if borg_wield_slot(&item) >= 0 {
            continue;
        }

        /* Determine average damage from object */
        let kind = crate::knowledge::kind(item.kind as usize);
        let d = kind.dd * (kind.ds + 1) / 2;

        /* Skip things that are worth money unless they do a lot of damage */
        if item.value > 100 && d < 5 {
            continue;
        }

        /* Skip useless stuff */
        if d <= 0 {
            continue;
        }

        /* Save Heals and cool stuff */
        if u32::from(item.tval) == TV_POTION {
            continue;
        }

        /* Save last flasks for fuel, if needed */
        if u32::from(item.tval) == TV_FLASK {
            let light = st.items.items[(crate::borg_item::inven_wield() + 5) as usize];
            let lantern = u32::from(light.tval) == crate::headers::list_tvals_h::TV_LIGHT
                && i32::from(light.sval) == st.item_val.sv_light_lantern
                && !crate::knowledge::flag_has(&light.flags, crate::headers::list_object_flags_h::OF_NO_FUEL as i32);
            let policy = st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
            let reserve = if policy && lantern {
                let journey = supply_journey.get_or_insert_with(||
                    crate::borg_town_utility::Journey::of(st));
                ((journey.turns - i64::from(light.timeout)).max(0) as u64)
                    .div_ceil(i64::from(item.pval).max(1) as u64) as i32
            } else { 0 };
            if oil_reserved(policy, reserve, tr(&st.borg, BI_AFUEL), st.borg.near.unique != 0) { continue; }
        }

        /* Dont throw wands or rods */
        if u32::from(item.tval) == TV_WAND || u32::from(item.tval) == TV_ROD {
            continue;
        }

        /* Ignore worse damage */
        if b_k >= 0 && d <= b_d {
            continue;
        }

        /* Track */
        b_k = k;
        b_d = d;

        /* (C also computes a throwing range here, `b_r`, which is never
         * used; it only reads `adj_str_blow`) */
        let _ = crate::knowledge::adj_str_blow(tr(&st.borg, BI_STR_INDEX) as usize);
    }

    /* Nothing to use */
    if b_k < 0 {
        return None;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Choose optimal location */
    let power = 6 + 2 * tr(&st.borg, BI_AMMO_POWER);
    let b_n = borg_launch_bolt_score(st, sc, 0, b_d, BORG_ATTACK_ARROW as i32, power, b_k);

    Some((b_n, (b_k, b_n, )))
}

/// The experimental supply model may stock oil for throwing with a torch.
/// Preserve the control's gate; reserve fuel only for a fuel-burning lantern
/// under the new policy. The unique-fight emergency exception stays intact.
fn oil_reserved(capability_policy: bool, required: i32, fuel: i32, unique: bool) -> bool {
    !unique && fuel <= if capability_policy { required } else { 1 } && (!capability_policy || required > 0)
}

/// The class's main attack spell, which is not penalized for its mana
/// (`primary_spell_for_class`).
fn primary_spell_for_class(borg: &crate::borg::Borg) -> borg_spells {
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
fn class_penalty(borg: &crate::borg::Borg) -> i32 {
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
    st: &mut BorgState,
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
    st.fight_attack.successful_target = -1;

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
    if low_on_food(st) {
        return None;
    }

    /* Require ability (right now) */
    if !borg_spell_okay_fail(st, spell, if st.borg.near.unique != 0 { 40 } else { 25 }) {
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
        && (!borg_spell_legal_fail(st, TELEPORT_SELF, 15) || tr(&st.borg, BI_MAXCLEVEL) <= 30);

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
fn borg_attack_aux_spell_bolt_reserve(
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
    borg_queue_direction(st, key(b'5'));

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* restore true mana */
    st.borg.trait_[BI_CURSP as usize] = 0;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_spell_bolt_reserve` (Track O, O3): the
/// donor's simulation of it. It takes the state mutably because, as the
/// donor, it scores with the mana raised to the maximum on the live state
/// (the spell checks read it there) and restores it before returning.
fn borg_attack_aux_spell_bolt_reserve_score(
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
    if tr(&st.borg, BI_FOOD) == 0 && (tr(&st.borg, BI_ISWEAK) != 0 && borg_spell_legal(st, REMOVE_HUNGER)) {
        return None;
    }

    /* Must not have enough mana right now */
    if borg_spell_okay_fail(st, spell, 25) {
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
    if !borg_spell_okay_fail(st, spell, 25) {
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
fn borg_attack_aux_spell_dispel(st: &mut BorgState, spell: borg_spells, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
fn borg_attack_aux_spell_dispel_score(st: &BorgState, sc: &mut FightScratch, spell: borg_spells, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Not if low on food */
    if low_on_food(st) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Require ability */
    if !borg_spell_okay_fail(st, spell, 25) {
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

    /* never tap if we previously missed a tap */
    if sc.target_closest < 0 && BORG_ATTACK_TAP_UNLIFE as i32 == typ && b_n > 0 {
        sc.target_closest = 0;
        return None;
    }

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of using a "dispel" staff
/// (`borg_attack_aux_staff_dispel`): dispel evil, power, holiness.
/// Genocide handled later.
fn borg_attack_aux_staff_dispel(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
fn borg_attack_aux_staff_dispel_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* look for the staff */
    if !borg_equips_staff_fail(st, sval) {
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
fn borg_attack_aux_rod_bolt(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
    st.fight_attack.successful_target = -1;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_rod_bolt` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_rod_bolt_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Not likely to be successful in the activation */
    if 500 < borg_activate_failure(st, TV_ROD as i32, sval) {
        return None;
    }

    /* Look for that rod */
    if !borg_equips_rod(st, sval) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// `borg_keypress('b' + selection)` for a breath choice (`selection` is
/// -1 for none).
fn select_effect(cmds: &crate::borg_execute::CommandLog, selection: i32) {
    if selection != -1 {
        borg_execute(&cmds, Command::ChooseEffect(EffectChoice(selection)));
    }
}

/// Simulate/Apply the optimal result of using a "normal" attack wand
/// (`borg_attack_aux_wand_bolt`).
fn borg_attack_aux_wand_bolt(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
    st.fight_attack.successful_target = -1;

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_wand_bolt` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_wand_bolt_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, _selection: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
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
    let i = borg_slot(st, TV_WAND as i32, sval);

    /* None available */
    if i < 0 {
        return None;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return None;
    }

    /* Not likely to be successful in the activation */
    if 500 < borg_activate_failure(st, TV_WAND as i32, sval) {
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
fn borg_attack_aux_bolt_unknown(st: &mut BorgState, dam: i32, typ: i32, rod: bool, rng: &mut dyn crate::rng::Draw) -> i32 {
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
    borg_execute(&st.cmds, if rod { Command::Zap(Slot(b_i)) } else { Command::Aim(Slot(b_i)) });

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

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

/// The score of `borg_attack_aux_bolt_unknown` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_bolt_unknown_score(st: &BorgState, sc: &mut FightScratch, dam: i32, typ: i32, rod: bool, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, i32, ))> {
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
fn borg_attack_aux_activation(
    st: &mut BorgState,
    activation: i32,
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
        st.fight_attack.successful_target = -1;
    }

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_activation` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_activation_score(
    st: &BorgState, sc: &mut FightScratch,
    activation: i32,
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
    if !borg_equips_item(st, activation, true) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of ACTIVATING an attack ring
/// (`borg_attack_aux_ring`).
fn borg_attack_aux_ring(st: &mut BorgState, ring_name: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
    st.fight_attack.successful_target = -1;

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_ring` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_ring_score(st: &BorgState, sc: &mut FightScratch, ring_name: i32, rad: i32, dam: i32, typ: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Look for that ring and to see if it is charged */
    if !borg_equips_ring(st, ring_name) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_bolt_score(st, sc, rad, dam, typ, max_range(), 0);

    Some((b_n, (b_n, )))
}

/// Simulate/Apply the optimal result of ACTIVATING a DRAGON ARMOUR
/// (`borg_attack_aux_dragon`).
fn borg_attack_aux_dragon(st: &mut BorgState, sval: i32, rad: i32, dam: i32, typ: i32, selection: i32, rng: &mut dyn crate::rng::Draw) -> i32 {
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
    st.fight_attack.successful_target = -1;

    /*  select the correct effect */
    select_effect(&st.cmds, selection);

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_dragon` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_dragon_score(st: &BorgState, sc: &mut FightScratch, sval: i32, rad: i32, dam: i32, typ: i32, _selection: i32, rng: &mut dyn crate::rng::Draw) -> Option<(i32, (i32, ))> {
    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Paranoia */
    if paranoia(sc, 2, rng) {
        return None;
    }

    /* Randart dragon armors do not activate for breath */
    if st.items.items[(inven_wield() + 6) as usize].art_idx != 0 {
        return None;
    }

    /* Look for that scale mail and charged*/
    if !borg_equips_dragon(st, sval) {
        return None;
    }

    /* Choose optimal location */
    let b_n = borg_launch_arc_score(st, sc, rad, dam, typ, max_range());

    Some((b_n, (b_n, )))
}

/// trying the Whirlwind Attack spell (`borg_attack_aux_whirlwind_attack`)
fn borg_attack_aux_whirlwind_attack(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_whirlwind_attack_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (total_d, ))) = scored else {
        return 0;
    };

    /* try the spell */
    if borg_spell(st, WHIRLWIND_ATTACK) {
        return total_d;
    }
    0
}

/// The score of `borg_attack_aux_whirlwind_attack` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_whirlwind_attack_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    let mut total_d = 0;

    /* Can I do it */
    if !borg_spell_okay_fail(st, WHIRLWIND_ATTACK, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    let blows = (tr(&st.borg, BI_CLEVEL) + 10) / 15;

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        if dist_to(&st.borg, x, y) > 1 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, x, y).kill);

        /* Calculate "average" damage */
        let d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k);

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
        return None;
    }

    Some((total_d, (total_d, )))
}

/// trying the Leap into Battle spell (`borg_attack_aux_leap_into_battle`)
fn borg_attack_aux_leap_into_battle(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_leap_into_battle_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_i, b_d, ))) = scored else {
        return 0;
    };

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.aim_x(tx);
    st.borg.goal.aim_y(ty);

    let g = st.borg.goal.g;
    let kill = st.kills.kills[usize::from(grid(&st.cave, g.x, g.y).kill)];

    /* Note */
    let mut m = b"# Leaping at ".to_vec();
    m.extend_from_slice(borg_race_name(i32::from(kill.r_idx)).to_bytes());
    m.extend_from_slice(
        format!(
            " at ({},{} dist {}) who has {} Hit Points.",
            g.y,
            g.x,
            crate::knowledge::distance(st.borg.c, g),
            kill.power
        )
        .as_bytes(),
    );
    borg_note_bytes(&st.log, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Attack the grid */
    let _ = borg_target(st, g, true);
    let _ = borg_spell(st, LEAP_INTO_BATTLE);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    st.fight_attack.successful_target = -1;

    /* Success */
    b_d
}

/// The score of `borg_attack_aux_leap_into_battle` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_leap_into_battle_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Can I do it */
    if !borg_spell_okay_fail(st, LEAP_INTO_BATTLE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
    }

    if sc.target_closest < 10 {
        return None;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require up to distance 4 */
        let m_dist = dist_to(&st.borg, x, y);
        if m_dist > 4 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, x, y).kill);

        if k == 0 {
            continue;
        }

        /* Calculate "average" damage */
        let mut d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k);
        let mut blows = (tr(&st.borg, BI_CLEVEL) + 5) / 15;
        blows = ((blows * m_dist + 2) / 4) + 1;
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
        if b_i >= 0 && d < b_d {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return None;
    }

    Some((b_d, (b_i, b_d, )))
}

/// trying the Maim Foe spell (`borg_attack_aux_maim_foe`): this is a
/// thrust but you get 1 blow/15 levels; it also has a chance to stun but
/// ignoring that for now.
///
/// A real call returns `d`, the score of the *last* target looked at (or
/// -1, or the damage of a skipped one), not the best one's `b_d`, as C.
fn borg_attack_aux_maim_foe(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_maim_foe_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_i, b_d, ))) = scored else {
        return 0;
    };

    /* Save the location */
    let (ty, tx) = st.flow.temp_at(b_i as usize);
    st.borg.goal.aim_x(tx);
    st.borg.goal.aim_y(ty);

    /* Get a direction for attacking */
    let g = st.borg.goal.g;
    let dir = borg_extract_dir(st.borg.c.y, st.borg.c.x, g.y, g.x);

    /* (the donor checked the simulation again here; only the second pass
     * gets this far) */
    let _ = borg_spell(st, MAIM_FOE);
    borg_execute(&st.cmds, Command::Direction(Dir(dir)));

    b_d
}

/// The score of `borg_attack_aux_maim_foe` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_maim_foe_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;
    let mut d: i32 = -1;

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
    }

    /* Can I do it */
    if !borg_spell_okay_fail(st, MAIM_FOE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    let blows = tr(&st.borg, BI_CLEVEL) / 15;

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        if dist_to(&st.borg, x, y) > 1 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, x, y).kill);

        /* Calculate "average" damage */
        d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k) * blows;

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
        if b_i >= 0 && d < b_d {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return None;
    }

    Some((b_d, (b_i, b_d, )))
}

/// trying the Vampire Strike spell (`borg_attack_aux_vampire_strike`)
fn borg_attack_aux_vampire_strike(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_vampire_strike_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* cast the spell */
    let _ = borg_spell(st, VAMPIRE_STRIKE);

    /* Success */
    d
}

/// The score of `borg_attack_aux_vampire_strike` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_vampire_strike_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    let mut b_i: i32 = -1;
    let mut best_dist = max_range();

    /* Can I do it */
    if !borg_spell_okay_fail(st, VAMPIRE_STRIKE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.flow.temp_n) {
        let (y, x) = st.flow.temp_at(i as usize);

        /* closest distance */
        let dist = dist_to(&st.borg, x, y);
        if dist <= best_dist {
            best_dist = dist;
            b_i = i;
        }
        i += 1;
    }

    /* if we didn't find anyone, done */
    if b_i == -1 {
        return None;
    }

    /* Nothing to attack, require relatively close */
    if best_dist >= 20 {
        return None;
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

                let ag = grid(&st.cave, x2, y2);
                if ag.kill == 0
                    && u32::from(ag.feat) == FEAT_FLOOR
                    && !ag.web
                    && !ag.glyph
                    && (y2 != st.borg.c.y || x2 != st.borg.c.x)
                {
                    found = true;
                }
            }
            o_y += 1;
        }
        o_x += 1;
    }
    /* must have an empty square next to the monster */
    if !found {
        return None;
    }

    /* Check the projectable, assume unknown grids are walls */
    if !borg_offset_projectable(&st.cave, st.borg.c.y, st.borg.c.x, y, x) {
        return None;
    }

    /* Acquire grid */
    let k = i32::from(grid(&st.cave, x, y).kill);

    /* Calculate "average" damage */
    let mut d = tr(&st.borg, BI_CLEVEL) * 2;

    /* Obtain the monster */
    let kill = st.kills.kills[k as usize];

    /* "player ghosts" */
    if is_ghost(kill.r_idx) {
        return None;
    }

    if rf(kill.r_idx, RF_NONLIVING) || rf(kill.r_idx, RF_UNDEAD) {
        return None;
    }

    /* Avoid waking most "hard" sleeping monsters */
    if !kill.awake && d <= i32::from(kill.power) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, y, x, 1, k, true, true);

        if p > avoid(&st.borg) * 2 {
            return None;
        }
    }

    /* Calculate "danger" to player */
    let mut p = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    if d <= i32::from(kill.power) && tr(&st.borg, BI_MAXCLEVEL) > 15 {
        p /= 10;
    }

    /* Add the danger-bonus to the damage */
    d += p;

    /* never vampire strike if we previously missed a vampire strike (or other shot) */
    if sc.target_closest < 0 && d > 0 {
        sc.target_closest = 0;
        return None;
    }

    Some((d, (d, )))
}

/// The danger at the Borg's grid (radius 4, average) without and with a
/// borg-trait.c spell flag: `(p1, p2)`, the flag cleared afterwards.
fn danger_with_flag(st: &BorgState, f: SpellFlag) -> (i32, i32) {
    let (y, x) = (st.borg.c.y, st.borg.c.x);

    /* Obtain initial danger */
    let without = traits_with(&st.traits, f, false);
    let me = Me::of(st).with_traits(&without);
    let p1 = borg_danger_as(st, &me, y, x, 4, true, false);

    /* What effect is there? */
    let with = traits_with(&st.traits, f, true);
    let me = Me::of(st).with_traits(&with);
    let p2 = borg_danger_as(st, &me, y, x, 4, true, false);
    (p1, p2)
}

/// trying the Crush spell (`borg_attack_aux_crush`): right now it is coded
/// so that if a monster is partially crushed, it is still fully a danger
fn borg_attack_aux_crush(st: &mut BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_crush_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    if borg_spell(st, CRUSH) {
        d
    } else {
        0
    }
}

/// The score of `borg_attack_aux_crush` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_crush_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* Can I do it */
    if !borg_spell_okay(st, CRUSH) {
        return None;
    }

    /* don't kill yourself or leave less than 10hp */
    if (tr(&st.borg, BI_CURHP) + 10) < (tr(&st.borg, BI_CLEVEL) * 4) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::Crush);

    /* damage is reduction in danger */
    let mut d = p1 - p2;

    /* if there is still danger afterward, make sure the reductioning in HP */
    /* doesn't make this put us in danger */
    let new_hp = tr(&st.borg, BI_CURHP) - (tr(&st.borg, BI_CLEVEL) * 2);
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if p2 >= (new_hp * 2) || new_hp <= 50 {
        return None;
    }

    let spell_power = borg_get_spell_power(&st.game, &st.magic, CRUSH);

    /* Penalize mana usage */
    d -= spell_power;

    /* Penalize use of reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
        d -= spell_power * 10;
    }

    Some((d, (d, )))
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
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_trance_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    if borg_spell(st, TRANCE) {
        return d;
    }

    0
}

/// The score of `borg_attack_aux_trance` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
fn borg_attack_aux_trance_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* Can I do it */
    if !borg_spell_okay(st, TRANCE) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    /* value is d, enhance the value for rogues and rangers so that
     * they can use their critical hits.
     */
    let mut d = p1 - p2;

    let spell_power = borg_get_spell_power(&st.game, &st.magic, TRANCE);

    /* Penalize mana usage */
    d -= spell_power;

    /* Penalize use of reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
        d -= spell_power * 10;
    }

    Some((d, (d, )))
}

/// The sleep ii activation of Holcolleth (`borg_attack_aux_artifact_holcolleth`).
fn borg_attack_aux_artifact_holcolleth(st: &mut BorgState) -> i32 {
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
fn borg_attack_aux_artifact_holcolleth_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    if !borg_equips_item(st, st.act.sleepii, true) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    /* value is d, enhance the value for rogues and rangers so that
     * they can use their critical hits.
     */
    let d = p1 - p2;

    Some((d, (d, )))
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
    Activation { activation: i32, rad: i32, dam: i32, typ: i32, aim: bool, selection: i32 },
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
    Activation { activation: i32, rad: i32, dam: i32 },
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
        BF_SPELL_BLIND_CREATURE => AttackMove::Bolt { spell: FRIGHTEN, rad: 0, dam: 10, typ: BORG_ATTACK_TURN_ALL as i32, max: mr, is_arc: false },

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

        BF_ACT_ACID_BOLT3 => AttackMove::Activation { activation: act.acid_bolt3, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        BF_ACT_ACID_BALL => AttackMove::Activation { activation: act.acid_ball, rad: 2, dam: 120, typ: BORG_ATTACK_ACID as i32, aim: true, selection: -1 },

        BF_ACT_COLD_BALL160 => AttackMove::Activation { activation: act.cold_ball160, rad: 2, dam: 160, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        BF_ACT_COLD_BALL2 => AttackMove::Activation { activation: act.cold_ball2, rad: 2, dam: 200, typ: BORG_ATTACK_COLD as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BALL2 => AttackMove::Activation { activation: act.fire_ball2, rad: 2, dam: 120, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BALL200 => AttackMove::Activation { activation: act.fire_ball200, rad: 2, dam: 200, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BOLT2 => AttackMove::Activation { activation: act.fire_bolt2, rad: 0, dam: 12 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_FIRE_BOLT3 => AttackMove::Activation { activation: act.fire_bolt3, rad: 0, dam: 16 * (8 + 1) / 2, typ: BORG_ATTACK_FIRE as i32, aim: true, selection: -1 },

        BF_ACT_DISPEL_EVIL60 => AttackMove::Activation { activation: act.dispel_evil60, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_EVIL as i32, aim: false, selection: -1 },

        BF_ACT_DISPEL_UNDEAD => AttackMove::Activation { activation: act.dispel_undead, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_UNDEAD as i32, aim: false, selection: -1 },

        BF_ACT_DISPEL_ALL => AttackMove::Activation { activation: act.dispel_all, rad: 10, dam: 60, typ: BORG_ATTACK_DISP_ALL as i32, aim: false, selection: -1 },

        BF_ACT_LOSSLOW => AttackMove::Activation { activation: act.losslow, rad: 10, dam: 20, typ: BORG_ATTACK_OLD_SLOW as i32, aim: false, selection: -1 },

        BF_ACT_LOSSLEEP => AttackMove::Activation { activation: act.lossleep, rad: 10, dam: 20, typ: BORG_ATTACK_OLD_SLEEP as i32, aim: false, selection: -1 },

        BF_ACT_LOSCONF => AttackMove::Activation { activation: act.losconf, rad: 10, dam: 5 + ((5 + 1) / 2), typ: BORG_ATTACK_OLD_CONF as i32, aim: false, selection: -1 },

        /* (rad is still 0 here) */
        BF_ACT_WONDER => AttackMove::Activation { activation: act.wonder, rad: 0, dam: 5 + ((5 + 1) / 2), typ: BORG_ATTACK_MISSILE as i32, aim: true, selection: -1 },

        BF_ACT_STAFF_HOLY => {
            let dam = if tr(&borg, BI_CURHP) < tr(&borg, BI_MAXHP) / 2 { 500 } else { 120 };
            /* The effect floods the area with goodness: an area-of-sight
             * dispel, not a single-target bolt. */
            AttackMove::Activation { activation: act.staff_holy, rad: 10, dam: dam, typ: BORG_ATTACK_DISP_EVIL as i32, aim: false, selection: -1 }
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
        let name = crate::knowledge::race_name(usize::from(r));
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
        let ag = grid(&st.cave, kill.pos.x, kill.pos.y);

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
    st.traits.simulate = false;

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
        add_monster(&mut st, GRIP, 51, 30, 25, true);
        add_monster(&mut st, FLOATING_EYE, 49, 30, 11, true);
        assert_eq!(test_attack(&mut st), (true, vec![Command::Alter(crate::borg_types::Dir(4))]));
        // and the other way round, the eye recorded first
        let mut st = warrior_in_a_room();
        add_monster(&mut st, FLOATING_EYE, 51, 30, 11, true);
        add_monster(&mut st, GRIP, 49, 30, 25, true);
        assert_eq!(test_attack(&mut st), (true, vec![Command::Alter(crate::borg_types::Dir(6))]));
    }

    #[test]
    fn a_monster_two_grids_away_is_not_hit() {
        let mut st = warrior_in_a_room();
        add_monster(&mut st, FLOATING_EYE, 52, 30, 11, true);
        assert_eq!(test_attack(&mut st), (false, vec![]));
    }
}
