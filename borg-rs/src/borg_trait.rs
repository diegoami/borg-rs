//! Port of `borg-trait.c`: the calculations that determine what items and
//! abilities the Borg has (`borg.trait`, `borg.has`, `borg.activation`).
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
//! `borg_notice` is called in what-if loops all over the Borg (store, wear,
//! junk, power), so the order of its steps and C's `int` arithmetic are
//! kept exactly. It also writes the items it looks at, as C does: the
//! "net-zero armour" hack sets `to_a = -20`, and an empty or cursed bow or
//! weapon slot is zeroed ("bare hands").
//!
//! Several C bugs are kept (see `docs/c-bugs.md`): the racial fire
//! resistance sets `BI_RACID`, a light's radius counts twice, the slay
//! traits are overwritten by every later equipment slot, and the ammo
//! "brand" need is counted twice.

use core::ops::{Index, IndexMut};

use crate::borg_home_notice::borg_notice_home;
use crate::borg_item::{borg_item_weight, inven_wield, quiver_end, quiver_start};
use crate::borg_item_analyze::borg_obj_has_effect;
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_item_use::{borg_activate_failure, borg_equips_item, borg_equips_ring};
use crate::borg_item_wear::borg_is_ammo;
use crate::borg_magic::{
    borg_cheat_spells, borg_get_book_num, borg_spell_legal, borg_spell_legal_fail, borg_spell_stat,
};
use crate::borg_trait_swap::{borg_notice_armour_swap, borg_notice_weapon_swap};
use crate::borg_headers::borg_h::{
    BORG_ENCHANT_LIMIT, BORG_USES_SWAPS,
};
use crate::borg_headers::borg_item_h::*;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_headers::borg_trait_h::*;
#[cfg(test)]
use crate::headers::list_elements_h::{ELEM_ACID, ELEM_FIRE, ELEM_POIS, ELEM_SHARD, ELEM_SOUND};
#[cfg(test)]
use crate::headers::list_mon_race_flags_h::{
    RF_ANIMAL, RF_DEMON, RF_DRAGON, RF_EVIL, RF_GIANT, RF_ORC, RF_TROLL, RF_UNDEAD,
};
use crate::headers::list_object_flags_h::*;
use crate::headers::list_object_modifiers_h::OBJ_MOD_BLOWS;
use crate::headers::list_options_h::OPT_birth_percent_damage;
use crate::headers::list_player_flags_h::{PF_BLESS_WEAPON, PF_BRAVERY_30, PF_FAST_SHOT};
use crate::headers::list_player_timed_h::*;
#[cfg(test)]
use crate::headers::list_stats_h::{OBJ_MOD_CON, OBJ_MOD_DEX, OBJ_MOD_INT, OBJ_MOD_STR, OBJ_MOD_WIS};
use crate::headers::list_stats_h::{
    STAT_CON, STAT_DEX,
    STAT_INT, STAT_STR, STAT_WIS,
};
use crate::headers::list_tvals_h::*;
use crate::headers::player_h::{
    SKILL_DEVICE, SKILL_DIGGING, SKILL_DISARM_MAGIC, SKILL_DISARM_PHYS, SKILL_SAVE,
    SKILL_SEARCH, SKILL_STEALTH, SKILL_TO_HIT_BOW, SKILL_TO_HIT_MELEE, SKILL_TO_HIT_THROW,
    STAT_MAX,
};
use crate::engine;
use crate::track_r::equipment_traits::{cursed_nonartifact, Write};
use crate::state::BorgState;

/// The globals of borg-trait.c (`st.traits`).
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct TraitState {
    /// `borg_simulate`: simulation flag (attacks are only rated)
    pub simulate: bool,
    /// `borg_attacking`: simulation flag
    pub attacking: bool,
    /// `borg_on_glyph`: the Borg is standing on a glyph of warding
    pub on_glyph: bool,
    /// `borg_create_door`: the Borg is going to create doors
    pub create_door: bool,
    /// `borg_sleep_spell`
    pub sleep_spell: bool,
    /// `borg_sleep_spell_ii`
    pub sleep_spell_ii: bool,
    /// `borg_crush_spell`
    pub crush_spell: bool,
    /// `borg_slow_spell`: the Borg is about to cast the spell
    pub slow_spell: bool,
    /// `borg_confuse_spell`
    pub confuse_spell: bool,
    /// `borg_fear_mon_spell`
    pub fear_mon_spell: bool,
    /// `borg_game_ratio`: the ratio of Borg time to game time
    pub game_ratio: i16,
}

/// `borg_adj_dex_blow`
const BORG_ADJ_DEX_BLOW: [i32; 38] = [
    0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 8, 9, 9,
    9, 10, 10, 11, 11, 11,
];

/// `borg_blows_table[P][D]`: energy per blow.
const BORG_BLOWS_TABLE: [[i32; 12]; 12] = [
    /* 0  */ [100, 100, 95, 85, 75, 60, 50, 42, 35, 30, 25, 23],
    /* 1  */ [100, 95, 85, 75, 60, 50, 42, 35, 30, 25, 23, 21],
    /* 2  */ [95, 85, 75, 60, 50, 42, 35, 30, 26, 23, 21, 20],
    /* 3  */ [85, 75, 60, 50, 42, 36, 32, 28, 25, 22, 20, 19],
    /* 4  */ [75, 60, 50, 42, 36, 33, 28, 25, 23, 21, 19, 18],
    /* 5  */ [60, 50, 42, 36, 33, 30, 27, 24, 22, 21, 19, 17],
    /* 6  */ [50, 42, 36, 33, 30, 27, 25, 23, 21, 20, 18, 17],
    /* 7  */ [42, 36, 33, 30, 28, 26, 24, 22, 20, 19, 18, 17],
    /* 8  */ [36, 33, 30, 28, 26, 24, 22, 21, 20, 19, 17, 16],
    /* 9  */ [35, 32, 29, 26, 24, 22, 21, 20, 19, 18, 17, 16],
    /* 10 */ [34, 30, 27, 25, 23, 22, 21, 20, 19, 18, 17, 16],
    /* 11+ */ [33, 29, 26, 24, 22, 21, 20, 19, 18, 17, 16, 15],
];

/// `borg_adj_dex_dis`
const BORG_ADJ_DEX_DIS: [i32; 38] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5, 6, 7, 8, 9, 10, 10, 11, 12, 13,
    14, 15, 16, 17, 18, 19, 19, 19,
];

/// `borg_adj_int_dis`
const BORG_ADJ_INT_DIS: [i32; 38] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5, 6, 7, 8, 9, 10, 10, 11, 12, 13,
    14, 15, 16, 17, 18, 19, 19, 19,
];

/// `borg_adj_int_dev`
const BORG_ADJ_INT_DEV: [i32; 38] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9,
    10, 10, 11, 11, 12, 13,
];

/// `borg_adj_wis_sav`
const BORG_ADJ_WIS_SAV: [i32; 38] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15, 16, 17, 18, 19,
];

/// The names of the `BI_*` traits (`prefix_pref`, without C's NULL end
/// entry). NOTE: This must exactly match the enum in borg-trait.h.
pub const PREFIX_PREF: [&[u8]; BI_MAX as usize] = [
    // personal attributes
    b"str",
    b"int",
    b"wis",
    b"dex",
    b"con",
    b"str adj",
    b"int adj",
    b"wis adj",
    b"dex adj",
    b"con adj",
    b"cur str",
    b"cur int",
    b"cur wis",
    b"cur dex",
    b"cur con",
    b"str index",
    b"int index",
    b"wis index",
    b"dex index",
    b"con index",
    b"sust str",
    b"sust int",
    b"sust wis",
    b"sust dex",
    b"sust con",
    b"class",
    b"light",
    b"cur hp",
    b"max hp",
    b"hp adj",
    b"cur sp",
    b"max sp",
    b"sp adj",
    b"SFAIL1",
    b"SFAIL2",
    b"clevel",
    b"max clevel",
    b"esp",
    b"recall",
    b"food",
    b"food high",
    b"food low",
    b"food cure conf",
    b"food cure blind",
    b"speed",
    b"gold",
    b"extra moves",
    b"damage reduction",
    b"slow dig",
    b"feather fall",
    b"regen",
    b"see inv",
    b"infravision",
    b"fast shots",
    b"disarm ph",
    b"disarm mag",
    b"use device",
    b"save",
    b"stealth",
    b"search",
    b"to hit normal",
    b"to hit bow",
    b"to hit throw",
    b"dig",
    b"immune fire",
    b"immune acid",
    b"immune cold",
    b"immune elec",
    b"immune poison",
    b"resist fire",
    b"resist cold",
    b"resist elec",
    b"resist acid",
    b"resist poison",
    b"resist fear",
    b"resist lite",
    b"resist dark",
    b"resist blind",
    b"resist conf",
    b"resist sound",
    b"resist shards",
    b"resist nexus",
    b"resist nether",
    b"resist chaos",
    b"resist dis",
    b"prot stun",
    b"hold life",
    b"free action",
    b"resist fire with swap",
    b"resist cold with swap",
    b"resist elec with swap",
    b"resist acid with swap",
    b"resist poison with swap",
    b"resist fear with swap",
    b"resist lite with swap",
    b"resist dark with swap",
    b"resist blind with swap",
    b"resist conf with swap",
    b"resist sound with swap",
    b"resist shards with swap",
    b"resist nexus with swap",
    b"resist nether with swap",
    b"resist chaos with swap",
    b"resist dis with swap",
    b"hold life with swap",
    b"free action with swap",
    // random extra variable
    b"depth",
    b"max depth",
    b"king",
    // player state things
    b"is weak",
    b"is hungry",
    b"is full",
    b"is gorged",
    b"is blind",
    b"is afraid",
    b"is confused",
    b"is poisoned",
    b"is cut",
    b"is stun",
    b"is heavystun",
    b"is paralyzed",
    b"is image",
    b"is forget",
    b"is encumb",
    b"is study",
    b"is fixlev",
    b"is fixexp",
    b"has fixexp",
    b"is fixstr",
    b"is fixint",
    b"is fixwis",
    b"is fixdex",
    b"is fixcon",
    b"is fixall",
    // some combat stuff
    b"armor",
    b"to hit",
    b"to damage",
    b"wep to hit",
    b"wep to damage",
    b"wep id",
    b"wep damage dice",
    b"wep damage sides",
    b"bow id",
    b"bow to hit",
    b"bow to damage",
    b"bow is sling",
    b"bow artifact",
    b"blows",
    b"EXTRA_BLOWS",
    b"shots",
    b"heavy weapon",
    b"heavy bow",
    b"ammo count",
    b"ammo tval",
    b"ammo sides",
    b"ammo power",
    b"amt missiles",
    b"amt ego missiles",
    b"amt cursed missiles",
    b"quiver slots",
    b"first cursed",
    b"where cursed",
    // curses
    b"enveloping",
    b"irritation",
    b"teleport",
    b"curse poison",
    b"siren",
    b"hallucinate",
    b"paralysis",
    b"summon demon",
    b"summon dragon",
    b"summon undead",
    b"curse stone",
    b"no teleport",
    b"treach wep",
    b"aggravate",
    b"vulnerable",
    b"dullness",
    b"sickness",
    b"weakness",
    b"clumsiness",
    b"slowness",
    b"annoyance",
    b"impair hp",
    b"CRSMPIMP",
    b"curse steel",
    b"air swing",
    b"fear",
    b"drain xp",
    b"vuln fire",
    b"vuln elec",
    b"vuln cold",
    b"vuln acid",
    b"unresisted vuln fire", /* Vulnerable, no permanent resistance left */
    b"unresisted vuln elec",
    b"unresisted vuln cold",
    b"unresisted vuln acid",
    b"unknown curse",
    // weapon attributes
    b"wep slay animal",
    b"wep slay evil",
    b"wep slay undead",
    b"wep slay demon",
    b"wep slay orc",
    b"wep slay troll",
    b"wep slay giant",
    b"wep slay dragon",
    b"wep kill undead",
    b"wep kill demon",
    b"wep kill dragon",
    b"wep impact",
    if crate::track_r::PATCHED_V17 { b"wep brand acid2" } else { b"wep brand acid" },
    if crate::track_r::PATCHED_V17 { b"wep brand elec2" } else { b"wep brand elec" },
    if crate::track_r::PATCHED_V17 { b"wep brand fire2" } else { b"wep brand fire" },
    if crate::track_r::PATCHED_V17 { b"wep brand cold2" } else { b"wep brand cold" },
    if crate::track_r::PATCHED_V17 { b"wep brand poison2" } else { b"wep brand poison" },
    // amounts
    b"amt phase",
    b"amt teleport",
    b"amt escape",
    b"fuel",
    b"amt heal",
    b"amt ezheal",
    b"amt life",
    b"amt id",
    b"amt speed",
    b"amt staff magi",
    b"amt staff destruction",
    b"amt teleport other",
    b"amt cure poison",
    b"amt detect traps",
    b"amt detect door",
    b"amt detect evil",
    b"amt magic map",
    b"amt recharge",
    b"amt call lite",
    b"amt prot evil",
    b"amt glyph",
    b"amt potion ccw",
    b"amt potion csw",
    b"amt potion clw",
    b"amt ench to hit",
    b"amt ench to dam",
    b"amt *ench to wep*",
    b"amt ench to armor",
    b"amt *ench to armor*",
    b"amt brand",
    b"need ench to armor",
    b"need ench to hit",
    b"need ench to dam",
    b"need brand",
    b"amt resist heat",
    b"amt resist cold",
    b"amt resist poison",
    b"amt teleport level",
    b"holy word",
    b"mass banishment",
    b"amt cool shroom",
    b"amt attack rods1",
    b"amt attack rods2",
    b"worn need id",
    b"amt need id",
    b"amt diggers",
    b"amt good staff chg",
    b"amt good wand chg",
    b"multi bonus",
    b"detect inv",
    b"weight",
    b"carry",
    b"empty slots",
    b"sauron dead",
    b"prep big fight",
    #[cfg(all(feature = "patched-v17", not(feature = "vanilla-angband")))]
    b"wep brand acid3",
    #[cfg(all(feature = "patched-v17", not(feature = "vanilla-angband")))]
    b"wep brand elec3",
    #[cfg(all(feature = "patched-v17", not(feature = "vanilla-angband")))]
    b"wep brand fire3",
    #[cfg(all(feature = "patched-v17", not(feature = "vanilla-angband")))]
    b"wep brand cold3",
    #[cfg(all(feature = "patched-v17", not(feature = "vanilla-angband")))]
    b"wep brand poison3",
];

/// The name of trait `i` (`prefix_pref[i]`); panics for `i >= BI_MAX`
/// (C's NULL end entry).
pub fn trait_name(i: usize) -> &'static [u8] {
    PREFIX_PREF[i]
}

/// `borg.trait` indexed by the `BI_*` constants.
struct Traits<'a>(&'a mut [i32]);

impl Traits<'_> {
    fn apply_write(&mut self, write: Write) {
        match write {
            Write::Set(index, value) => self[index] = value,
            Write::Add(index, value) => self[index] += value,
        }
    }
}

impl Index<u32> for Traits<'_> {
    type Output = i32;
    fn index(&self, i: u32) -> &i32 {
        &self.0[i as usize]
    }
}

impl IndexMut<u32> for Traits<'_> {
    fn index_mut(&mut self, i: u32) -> &mut i32 {
        &mut self.0[i as usize]
    }
}

fn tr(st: &mut BorgState) -> Traits<'_> {
    Traits(&mut st.borg.trait_)
}

/// `borg.trait[i]` (read).
fn t(st: &BorgState, i: u32) -> i32 {
    st.borg.trait_[i as usize]
}

/// `of_has(flags, flag)`
fn of_has(flags: &[u8], flag: u32) -> bool {
    engine::flag_has(flags, flag as i32)
}

/// `borg_equips_item(act_<name>, false)`
macro_rules! equips {
    ($st:expr, $act:ident) => {{
        let a = $st.act.$act;
        borg_equips_item($st, a, false)
    }};
}

/// Helper to turn off swap items when deeper than depth 90
/// (`borg_uses_swaps`).
pub fn borg_uses_swaps(st: &BorgState) -> bool {
    st.core.cfg[BORG_USES_SWAPS as usize] != 0 && t(st, BI_MAXDEPTH) < 90
}

/// Calculate the blows a player would get (`borg_calc_blows`).
///
/// copied and adjusted from player-calcs.c
pub fn borg_calc_blows(st: &BorgState, item: &borg_item) -> i32 {
    let class = engine::player_class_info();

    /* The engine weighs one weapon (object_weight_one): blows per
     * weapon must not depend on how many weapons are stacked. */
    let weight = i32::from(item.weight);
    let min_weight = class.min_weight;

    /* Enforce a minimum "weight" (tenth pounds) */
    let div = if weight < min_weight { min_weight } else { weight };

    /* Get the strength vs weight */
    let mut str_index =
        engine::adj_str_blow(t(st, BI_STR_INDEX) as usize) * class.att_multiply / div;

    /* Maximal value */
    if str_index > 11 {
        str_index = 11;
    }

    /* Index by dexterity */
    let dex_index = BORG_ADJ_DEX_BLOW[t(st, BI_DEX_INDEX) as usize].min(11);

    /* Use the blows table to get energy per blow */
    let blow_energy = BORG_BLOWS_TABLE[str_index as usize][dex_index as usize];

    let blows = (10000 / blow_energy).min(100 * class.max_attacks);

    /* Require at least one blow, two for O-combat */
    let min = if engine::player_opt(OPT_birth_percent_damage) { 200 } else { 100 };
    (blows + 100 * (i32::from(item.modifiers[OBJ_MOD_BLOWS as usize]) + t(st, BI_EXTRA_BLOWS)))
        .max(min)
        / 100
}

/*
 * Note that we assume that any item with quantity zero does not exist,
 * thus, when simulating possible worlds, we do not actually have to
 * "optimize" empty slots.
 *
 * The "notice" functions examine various aspects of the player inventory,
 * the player equipment, or the home contents, and extract various numerical
 * quantities based on those aspects, adjusting them for various "abilities",
 * such as the ability to cast certain spells, etc.
 */

/// Helper function -- notice one slot of ammo (`borg_notice_ammo`).
fn borg_notice_ammo(st: &mut BorgState, slot: i32) {
    let item = st.items.items[slot as usize];

    if !crate::track_r::ammo_scan(st, &item, slot, quiver_start, t, |st, write| {
        tr(st).apply_write(write);
    }) {
        return;
    }

    crate::track_r::ammo_enchantments(
        st,
        &item,
        t,
        |st| equips!(st, firebrand) || borg_spell_legal_fail(st, BRAND_AMMUNITION, 65),
        |st| borg_spell_legal_fail(st, ENCHANT_WEAPON, 65),
        |st, write| tr(st).apply_write(write),
    );
}

fn notice_main_weapon(
    st: &mut BorgState,
    wield: i32,
    hold: i32,
    calc_blows: impl FnOnce(&BorgState, &borg_item) -> i32,
) -> borg_item {
    use crate::track_r::main_weapon::MainWeapon;

    let (weapon, weapon_traits) = {
        let BorgState { borg, items, .. } = &mut *st;
        let item = &mut items.items[wield as usize];
        let mut t = Traits(&mut borg.trait_);
        let out = crate::track_r::main_weapon(MainWeapon::from_item(item, hold));
        out.reset_item(item);
        for write in out.writes() {
            t.apply_write(write);
        }
        (*item, out)
    };
    if let Some(writes) = weapon_traits.held_writes(|| calc_blows(st, &weapon)) {
        let mut t = tr(st);
        for write in writes {
            t.apply_write(write);
        }
    }
    weapon
}

/// The skill of the race plus the class (`rb_ptr->r_skills[s] +
/// cb_ptr->c_skills[s]`).
fn base_skill(s: u32) -> i32 {
    engine::player_race_info().r_skills[s as usize] + engine::player_class_info().c_skills[s as usize]
}

/// `cb_ptr->x_skills[s] * borg.trait[BI_MAXCLEVEL] / 10`
fn level_skill(st: &BorgState, s: u32) -> i32 {
    engine::player_class_info().x_skills[s as usize] * t(st, BI_MAXCLEVEL) / 10
}

/// Publish counts for borg_notice_inventory and return the end of equipment.
fn notice_equipment_activations(st: &mut BorgState, wield: i32) -> i32 {
    use crate::track_r::equipment_activations::EquipmentActivations;
    let total = wield + 12;
    let activations = EquipmentActivations::from_sources(
        &st.items.items,
        wield as usize..total as usize,
        &st.act,
    );
    if let Some(write) = crate::track_r::equipment_activations(activations, &mut st.borg.activation) {
        tr(st).apply_write(write);
    }
    total
}

fn notice_equipped_item(st: &mut BorgState, slot: i32) -> bool {
    use crate::track_r::equipment_item::EquipmentItem;

    // The note can refer to another slot's live description.
    let item = &st.items.items[slot as usize];
    let needs_id = borg_item_note_needs_id(st, item);
    let mut traits = Traits(&mut st.borg.trait_);
    let notice = crate::track_r::equipment_item(
        EquipmentItem::from_item(item, slot, needs_id),
        |index| traits[index],
    );
    let scan_modifiers = notice.scan_modifiers();
    for write in notice.writes() {
        traits.apply_write(write);
    }
    scan_modifiers
}

fn notice_equipped_item_stats(st: &mut BorgState, slot: i32, known_modifiers: &[i16; 16]) -> bool {
    use crate::track_r::equipment_stats_slays::EquipmentStatsSlays;

    if crate::track_r::PATCHED_V19 {
        let item = &st.items.items[slot as usize];
        let mut traits = Traits(&mut st.borg.trait_);
        crate::track_r::equipment_curses::worn_stat_curses(item, |write| traits.apply_write(write));
    }

    if !notice_equipped_item(st, slot) {
        return false;
    }

    let item = &st.items.items[slot as usize];
    let mut traits = Traits(&mut st.borg.trait_);
    let contribution = crate::track_r::equipment_stats_slays(
        EquipmentStatsSlays::from_item(item, known_modifiers),
        |index| traits[index],
    );
    for write in contribution.writes() {
        traits.apply_write(write);
    }
    true
}

fn notice_equipment_defences(
    item: &borg_item,
    traits: &mut Traits<'_>,
    temp: &mut crate::borg::BorgTemp,
) {
    use crate::track_r::equipment_defences::EquipmentDefences;

    crate::track_r::equipment_defences(
        EquipmentDefences::from_item(item),
        |write| traits.apply_write(write),
        |resistance| resistance.apply(temp),
        of_has,
    );
}

fn apply_equipment_curse_penalties(st: &mut BorgState) {
    crate::track_r::equipment_curse_penalties(st, t, |st, write| {
        tr(st).apply_write(write);
    });
}

fn project_equipment_stats(
    st: &mut BorgState,
    stat_cur: [i16; STAT_MAX as usize],
    race: [i32; STAT_MAX as usize],
    class: [i32; STAT_MAX as usize],
    base_hp: impl FnOnce() -> i32,
    mut modify: impl FnMut(i32, i32) -> i32,
) {
    let mut traits = tr(st);
    for i in 0..STAT_MAX {
        let index = i as usize;
        let current = i32::from(stat_cur[index]);
        let stat = crate::track_r::equipment_stat_projection(
            current, traits[BI_ASTR + i], race[index], class[index],
            &mut modify,
        );
        traits[BI_STR_INDEX + i] = stat.index;
        traits[BI_STR + i] = stat.effective;
        traits[BI_CSTR + i] = current;
    }
    traits[BI_HP_ADJ] = crate::track_r::equipment_hp_adjustment(
        base_hp(),
        traits[BI_CON_INDEX], traits[BI_CLEVEL],
    );
}

fn apply_equipment_spells(st: &mut BorgState, spell_stat: i32, spell_first: i32) {
    if spell_stat >= 0 {
        let mut traits = tr(st);
        let spell = crate::track_r::equipment_spell_adjustments(
            traits[BI_STR_INDEX + spell_stat as u32], traits[BI_CLEVEL], spell_first,
        );
        traits[BI_SP_ADJ] = spell.mana;
        traits[BI_FAIL1] = spell.failure_adjustment;
        traits[BI_FAIL2] = spell.minimum_failure;
    }
}

/// Helper function -- notice the player equipment (`borg_notice_equipment`).
fn borg_notice_equipment(st: &mut BorgState) {
    let rb = engine::player_race_info();
    let cb = engine::player_class_info();
    let p = engine::player_notice();

    use crate::track_r::equipment_modifiers::{EquipmentModifiers, LauncherBonuses};

    let mut launcher_bonuses = LauncherBonuses::default();

    /* Start with a single shot per turn */
    let my_num_fire = 1i32;

    let res = |e: u32| i32::from(rb.el_info[e as usize].res_level);
    let timed_speed = st.borg.temp.speed;

    {
        let mut t = tr(st);

        /* Base infravision (purely racial) */
        t[BI_INFRA] = rb.infra;

        /* Base skill -- disarming */
        t[BI_DISP] = base_skill(SKILL_DISARM_PHYS);
        t[BI_DISM] = base_skill(SKILL_DISARM_MAGIC);

        /* Base skill -- magic devices */
        t[BI_DEV] = base_skill(SKILL_DEVICE);

        /* Base skill -- saving throw */
        t[BI_SAV] = base_skill(SKILL_SAVE);

        /* Base skill -- stealth */
        t[BI_STL] = base_skill(SKILL_STEALTH);

        /* Base skill -- searching ability */
        t[BI_SRCH] = base_skill(SKILL_SEARCH);

        /* Base skill -- combat (normal) */
        t[BI_THN] = base_skill(SKILL_TO_HIT_MELEE);

        /* Base skill -- combat (shooting) */
        t[BI_THB] = base_skill(SKILL_TO_HIT_BOW);

        /* Base skill -- combat (throwing) */
        t[BI_THT] = base_skill(SKILL_TO_HIT_THROW);

        /* Affect Skill -- digging (STR) */
        t[BI_DIG] = base_skill(SKILL_DIGGING);

        /* Racial Skills */

        /* Extract the player flags */
        let f = engine::player_flags();

        /* The race's flags, vulnerabilities, immunities, resistances,
         * protections and sustains. The rules are typed policy; the adapter
         * reads and writes in the donor's order. */
        use crate::track_r::racial_traits::{Racial, ORDER};
        let racial = crate::track_r::racial_traits(Racial::from_sources(
            |flag| of_has(&f, flag),
            res,
        ));
        for which in ORDER {
            if racial.contains(which) {
                t[which.index()] = 1;
            }
        }

        if let Some(write) = crate::track_r::equipment_speed(timed_speed, engine::player_timed) {
            t.apply_write(write);
        }
    }

    let wield = inven_wield();
    let total = notice_equipment_activations(st, wield);

    /* Scan the usable inventory */
    let class = t(st, BI_CLASS);
    for i in wield..total {
        if !notice_equipped_item_stats(st, i, &p.obj_k_modifiers) {
            continue;
        }
        let BorgState { borg, items, .. } = &mut *st;
        let item = &mut items.items[i as usize];
        let mut t = Traits(&mut borg.trait_);

        let brands = crate::track_r::weapon_brands::WeaponBrands::from_item(
            &item.brands, crate::track_r::PATCHED_V17,
        );
        for bi in brands.present_traits() {
            t[bi] = 1;
        }
        if of_has(&item.flags, OF_IMPACT) {
            t[BI_W_IMPACT] = 1;
        }

        crate::track_r::equipment_modifiers(
            EquipmentModifiers::from_item(item, i, wield, class),
            &mut launcher_bonuses,
            |write| t.apply_write(write),
            of_has,
        );

        crate::track_r::equipment_curses(
            crate::track_r::equipment_curses::EquipmentCurses::from_item(item),
            |write| t.apply_write(write),
            of_has,
        );

        notice_equipment_defences(item, &mut t, &mut borg.temp);

        let bonuses = crate::track_r::equipment_armour(
            crate::track_r::equipment_armour::EquipmentArmour::from_item(item, i, wield),
        );
        bonuses.apply(item, |write| t.apply_write(write));
    }

    if crate::track_r::PATCHED_V19 {
        st.light.equipment_strength = st.borg.tr(BI_LIGHT);
    }
    apply_equipment_curse_penalties(st);

    project_equipment_stats(
        st, p.stat_cur, rb.r_adj, cb.c_adj,
        || i32::from(p.player_hp[(i32::from(p.lev) - 1) as usize]),
        |value, adjustment| i32::from(engine::modify_stat_value(value, adjustment)),
    );
    apply_equipment_spells(st, borg_spell_stat(), cb.magic.spell_first);

    let hold = {
        use crate::track_r::stat_modifiers::StatModifiers;

        let mut t = tr(st);
        crate::track_r::stat_modifiers(
            StatModifiers::from_values(|index| t[index]),
            |write| t.apply_write(write),
            engine::adj_str_hold,
        )
    };

    /* Examine the "current bow" */
    {
        use crate::track_r::bow_shots::Bow;

        let BorgState { borg, items, item_val, .. } = &mut *st;
        let item = &mut items.items[(wield + 1) as usize];
        let mut t = Traits(&mut borg.trait_);

        /* attacking with bare hands */
        if item.iqty == 0 || cursed_nonartifact(item) {
            item.ds = 0;
            item.dd = 0;
            item.to_d = 0;
            item.to_h = 0;
            item.weight = 0;
            item.ident = true;
            item.sval = 0;
        }

        /* The rules, the item fields, the traits read and the trait writes are
         * typed policy. The fast shot flag is read only when a bow is held, as
         * before. */
        let out = crate::track_r::bow_shots(
            Bow::from_sources(
                item,
                item_val,
                |index| t[index],
                hold,
                launcher_bonuses.might,
                launcher_bonuses.shots,
                my_num_fire,
            ),
            || engine::player_has(PF_FAST_SHOT),
        );
        for write in out.writes() {
            t.apply_write(write);
        }
    }

    let weapon = notice_main_weapon(st, wield, hold, borg_calc_blows);

    {
        use crate::track_r::equipment_closeout::{ClassSkills, Closeout, StatBonuses, Traits};

        /* The engine reads keep their original order: the bravery flag, the
         * nine class skills scaled by level, then the priest's weapon flag.
         * The donor read the weapon flag after the arithmetic. It is read here
         * before it, which no trait value can change. */
        let bravery_at_30 = engine::player_has(PF_BRAVERY_30);
        let character_level = t(st, BI_CLEVEL);
        let level = ClassSkills {
            disarm_phys: level_skill(st, SKILL_DISARM_PHYS),
            disarm_magic: level_skill(st, SKILL_DISARM_MAGIC),
            device: level_skill(st, SKILL_DEVICE),
            save: level_skill(st, SKILL_SAVE),
            stealth: level_skill(st, SKILL_STEALTH),
            search: level_skill(st, SKILL_SEARCH),
            melee: level_skill(st, SKILL_TO_HIT_MELEE),
            bow: level_skill(st, SKILL_TO_HIT_BOW),
            throw: level_skill(st, SKILL_TO_HIT_THROW),
        };
        let priest_weapon_adjustment = engine::player_has(PF_BLESS_WEAPON)
            && (u32::from(weapon.tval) == TV_HAFTED || of_has(&weapon.flags, OF_BLESSED));

        let mut t = tr(st);
        let before = Traits {
            stealth: t[BI_STL],
            disarm_phys: t[BI_DISP],
            disarm_magic: t[BI_DISM],
            device: t[BI_DEV],
            save: t[BI_SAV],
            search: t[BI_SRCH],
            melee: t[BI_THN],
            bow: t[BI_THB],
            throw: t[BI_THT],
            dig: t[BI_DIG],
            to_hit: t[BI_TOHIT],
            to_dam: t[BI_TODAM],
            armor: t[BI_ARMOR],
            resist_fear: t[BI_RFEAR],
        };
        let after = crate::track_r::equipment_closeout(Closeout {
            current: before,
            level,
            stats: StatBonuses {
                dex_disarm: BORG_ADJ_DEX_DIS[t[BI_DEX_INDEX] as usize],
                int_disarm: BORG_ADJ_INT_DIS[t[BI_INT_INDEX] as usize],
                int_device: BORG_ADJ_INT_DEV[t[BI_INT_INDEX] as usize],
                wis_save: BORG_ADJ_WIS_SAV[t[BI_WIS_INDEX] as usize],
            },
            character_level,
            bravery_at_30,
            afraid: t[BI_ISAFRAID] != 0 || t[BI_CRSFEAR] != 0,
            priest_weapon_adjustment,
        });

        /* Write only what changed, as the donor did, so a later section of this
         * function never has a trait it set overwritten by a stale copy. */
        for (index, was, now) in [
            (BI_STL, before.stealth, after.stealth),
            (BI_DISP, before.disarm_phys, after.disarm_phys),
            (BI_DISM, before.disarm_magic, after.disarm_magic),
            (BI_DEV, before.device, after.device),
            (BI_SAV, before.save, after.save),
            (BI_SRCH, before.search, after.search),
            (BI_THN, before.melee, after.melee),
            (BI_THB, before.bow, after.bow),
            (BI_THT, before.throw, after.throw),
            (BI_DIG, before.dig, after.dig),
            (BI_TOHIT, before.to_hit, after.to_hit),
            (BI_TODAM, before.to_dam, after.to_dam),
            (BI_ARMOR, before.armor, after.armor),
            (BI_RFEAR, before.resist_fear, after.resist_fear),
        ] {
            if was != now {
                t[index] = now;
            }
        }
    }

    let limit = st.core.cfg[BORG_ENCHANT_LIMIT as usize];
    for (index, slot) in crate::track_r::equipment_enchantments::Slot::equipped(wield) {
        let writes = crate::track_r::equipment_enchantments(
            slot,
            &st.items.items[index as usize],
            limit,
            |spell, fail| borg_spell_legal_fail(st, spell, fail),
            |index| t(st, index),
        );
        for write in writes.into_iter().flatten() {
            tr(st).apply_write(write);
        }
    }

    let see_inv = st.borg.see_inv;
    crate::track_r::equipment_senses(
        st,
        see_inv,
        t,
        |st| borg_spell_legal(st, SENSE_INVISIBLE),
        |st, write| tr(st).apply_write(write),
    );

    crate::track_r::equipment_vulnerabilities(st, t, |st, write| {
        tr(st).apply_write(write);
    });

    /*** Quiver needs to be evaluated ***/

    /* Ignore invalid missiles */
    for i in quiver_start()..quiver_end() {
        borg_notice_ammo(st, i);
    }
}

/// The food part of the inventory scan (C's `case TV_FOOD:`, also reached
/// by falling through from `case TV_MUSHROOM:`).
fn notice_food(st: &mut BorgState, item: &borg_item) {
    let capability_mode = st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
    let mut traits = Traits(&mut st.borg.trait_);
    crate::track_r::inventory_food(
        item,
        &st.item_val,
        capability_mode,
        |effect, subtype| borg_obj_has_effect(item.kind, effect, subtype),
        |write| traits.apply_write(write),
    );
}

fn notice_pack_scroll(st: &mut BorgState, item: &borg_item, remove_hunger: &mut i32) {
    let mut traits = Traits(&mut st.borg.trait_);
    crate::track_r::inventory_scrolls(
        i32::from(item.sval),
        i32::from(item.iqty),
        &st.item_val,
        remove_hunger,
        |write| traits.apply_write(write),
    );
}

fn notice_pack_book(
    st: &mut BorgState,
    item: &borg_item,
    can_browse: impl FnOnce(usize) -> bool,
    book_index: impl FnOnce(i32) -> i32,
) {
    crate::track_r::inventory_books(
        &mut st.borg.amt_book,
        i32::from(item.iqty),
        || can_browse(item.kind as usize),
        || book_index(i32::from(item.sval)),
    );
}

fn notice_pack_wand(st: &mut BorgState, item: &borg_item) {
    let mut traits = Traits(&mut st.borg.trait_);
    crate::track_r::inventory_wands(
        &mut traits,
        &st.item_val,
        i32::from(item.sval),
        i32::from(item.pval),
        |traits| traits[BI_MAXDEPTH],
        |traits, write| traits.apply_write(write),
    );
}

fn notice_pack_digger(st: &mut BorgState, item: &borg_item) {
    if let Some(write) = crate::track_r::inventory_diggers(item, || t(st, BI_DIG)) {
        tr(st).apply_write(write);
    }
}

fn equipped_light(items: &[borg_item], equipment_start: usize) -> &borg_item {
    &items[equipment_start + 5]
}

/// One pack item of `borg_notice_inventory` (the `switch (item->tval)`).
/// `remove_hunger` is C's local count of Remove Hunger scrolls.
fn notice_pack_item(st: &mut BorgState, item: &borg_item, remove_hunger: &mut i32) {
    let iqty = i32::from(item.iqty);
    let sval = i32::from(item.sval);
    let pval = i32::from(item.pval);
    let tval = u32::from(item.tval);
    let equipment_start = inven_wield() as usize;

    /* Analyze the item */
    match tval {
        /* Books */
        TV_MAGIC_BOOK | TV_PRAYER_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK => {
            notice_pack_book(st, item, engine::obj_kind_can_browse, borg_get_book_num);
        }

        /* Food */
        TV_MUSHROOM => {
            /* The munchkin start counted some mushrooms (Purging, Restoring,
             * Clear Mind kept out until the munchkin level, the six combat
             * mushrooms in BI_ASHROOM after it). Without the mode neither
             * rule applies: no mushroom is skipped and BI_ASHROOM stays 0,
             * exactly as with borg_munchkin_start = FALSE (borg-rs#60). */
            /* fall through */
            notice_food(st, item);
        }
        TV_FOOD => notice_food(st, item),

        /* Potions */
        TV_POTION => {
            let b = &mut st.borg;
            let mut traits = Traits(&mut b.trait_);
            crate::track_r::inventory_potions(
                sval,
                iqty,
                &st.item_val,
                &mut b.amt_statgain,
                |write| traits.apply_write(write),
            );
        }

        /* Scrolls */
        TV_SCROLL => notice_pack_scroll(st, item, remove_hunger),

        /* Rods */
        TV_ROD => {
            let kinds = crate::track_r::inventory_devices::rod_svals(&st.item_val);
            crate::track_r::inventory_rods(
                st, &kinds, sval, iqty,
                |st| borg_activate_failure(st, TV_ROD as i32, sval),
                |st, write| tr(st).apply_write(write),
            );
        }

        /* Wands */
        TV_WAND => notice_pack_wand(st, item),

        /* Staves */
        TV_STAFF => {
            let kinds = crate::track_r::inventory_devices::staff_svals(&st.item_val);
            crate::track_r::inventory_staves(
                st, &kinds, sval, iqty, pval,
                |st| borg_activate_failure(st, TV_STAFF as i32, sval),
                |st, write| tr(st).apply_write(write),
            );
        }

        /* Fuel */
        TV_FLASK | TV_LIGHT => {
            use crate::track_r::inventory_pack_supplies::Fuel;

            let source = if tval == TV_FLASK {
                Fuel::Oil { lantern_sval: st.item_val.sv_light_lantern }
            } else {
                Fuel::Torch { torch_sval: st.item_val.sv_light_torch, item }
            };
            if let Some(write) = crate::track_r::inventory_fuel(source, equipped_light(&st.items.items, equipment_start), iqty) {
                tr(st).apply_write(write);
            }
        }

        /* Weapons */
        TV_HAFTED | TV_POLEARM | TV_SWORD => {
            /* These items are checked a bit later in a sub routine
             * to notice the flags.  It is done outside this switch.
             */
        }

        /* Shovels and such */
        TV_DIGGING => notice_pack_digger(st, item),

        _ => {}
    }
}

fn inventory_activation_id(
    ids: &crate::borg_item_activation::ActivationIds,
    activation: crate::track_r::inventory_capabilities::Activation,
) -> i32 {
    use crate::track_r::inventory_capabilities::Activation;

    match activation {
        Activation::Enlightenment => ids.enlightenment,
        Activation::Clairvoyance => ids.clairvoyance,
        Activation::DetectAll => ids.detect_all,
        Activation::Mapping => ids.mapping,
        Activation::Light => ids.light,
        Activation::Illumination => ids.illumination,
        Activation::Protevil => ids.protevil,
        Activation::StaffHoly => ids.staff_holy,
        Activation::Glyph => ids.glyph,
        Activation::EnchantWeapon => ids.enchant_weapon,
        Activation::EnchantTohit => ids.enchant_tohit,
        Activation::EnchantTodam => ids.enchant_todam,
        Activation::Firebrand => ids.firebrand,
        Activation::EnchantArmor => ids.enchant_armor,
        Activation::EnchantArmor2 => ids.enchant_armor2,
        Activation::StoneToMud => ids.stone_to_mud,
        Activation::Recall => ids.recall,
        Activation::TelePhase => ids.tele_phase,
        Activation::TeleLong => ids.tele_long,
        Activation::Haste => ids.haste,
        Activation::Haste1 => ids.haste1,
        Activation::Haste2 => ids.haste2,
        Activation::CureLight => ids.cure_light,
        Activation::CureSerious => ids.cure_serious,
        Activation::CureCritical => ids.cure_critical,
        Activation::CureFull => ids.cure_full,
        Activation::CureFull2 => ids.cure_full2,
        Activation::CureNonorlybig => ids.cure_nonorlybig,
        Activation::Heal1 => ids.heal1,
        Activation::Heal2 => ids.heal2,
        Activation::Heal3 => ids.heal3,
        Activation::RestoreExp => ids.restore_exp,
        Activation::RestoreStLev => ids.restore_st_lev,
        Activation::RestoreLife => ids.restore_life,
        Activation::Recharge => ids.recharge,
    }
}

fn inventory_capability(st: &mut BorgState, probe: crate::track_r::inventory_capabilities::Probe) -> bool {
    use crate::track_r::inventory_capabilities::Probe;

    match probe {
        Probe::Spell(spell) => borg_spell_legal(st, spell),
        Probe::SpellFailure(spell, limit) => borg_spell_legal_fail(st, spell, limit),
        Probe::Activation(activation) => {
            let id = inventory_activation_id(&st.act, activation);
            borg_equips_item(st, id, false)
        }
        Probe::HolyStaff => st.borg.has[st.item_val.kv_staff_holiness as usize] != 0,
        Probe::DiggingRing => {
            let subtype = st.item_val.sv_ring_digging;
            borg_equips_ring(st, subtype)
        }
        Probe::FinalDepth => t(st, BI_CDEPTH) == 100,
    }
}

/// Helper function -- notice the player inventory (`borg_notice_inventory`).
fn borg_notice_inventory(st: &mut BorgState) {
    let mut remove_hunger = 0;

    /*** Reset counters ***/

    /* Reset stat potions */
    for i in 0..STAT_MAX as usize {
        st.borg.need_statgain[i] = false;
        st.borg.amt_statgain[i] = 0;
    }

    /* Reset books */
    st.borg.amt_book.fill(0);

    /*** Process the inventory ***/

    /* Scan the inventory (PACK_SLOTS is re-read at each step, as C's
     * macro) */
    let mut i = 0i32;
    while i < i32::from(engine::z_info().pack_size) - t(st, BI_QUIVER_SLOTS) {
        let item = st.items.items[i as usize];
        i += 1;
        let slot = i - 1;

        /* Skip empty items */
        if item.iqty == 0 {
            tr(st)[BI_EMPTY] += 1;
            continue;
        }

        /* special case for ammo outside the quiver. */
        /* this happens when we are deciding what to buy so items */
        /* are put in empty slots */
        if borg_is_ammo(i32::from(item.tval)) {
            borg_notice_ammo(st, slot);
            continue;
        }

        {
            let needs_id = borg_item_note_needs_id(st, &item);
            let mut t = tr(st);

            /* total up the weight of the items */
            t[BI_WEIGHT] += i32::from(borg_item_weight(&item));

            /* Does the borg need to get an ID for it? */
            if needs_id {
                t[BI_ALL_NEED_ID] += 1;
            }

            /* track first uncursable item */
            if item.uncursable {
                t[BI_WHERE_CURSED] |= BORG_INVEN as i32;
                if t[BI_FIRST_CURSED] == 0 {
                    t[BI_FIRST_CURSED] = slot + 1;
                }
            }
        }

        /* Skip un-aware items */
        if !item.aware {
            continue;
        }

        /* count up the items on the borg (do not count artifacts  */
        /* that are not being wielded) */
        st.borg.has[item.kind as usize] += i32::from(item.iqty);

        /* skip cursed non-artifacts */
        if cursed_nonartifact(&item) {
            continue;
        }

        notice_pack_item(st, &item, &mut remove_hunger);
    }

    notice_oil_ammo(st);

    /*** Process the Spells and Prayers ***/
    /*    artifact activations are accounted here
     *  But some artifacts are not counted for two reasons .
     *  1.  Some spells-powers are needed instantly and are considered in
     *  the borg preparation code.  An artifact maybe non-charged at the
     *  moment he needs it.  Then he would need the spell and not be able
     *  to cast it. (ie. teleport, phase)
     *  2.  An artifact may grant a power then he assumes he has infinite
     *  amounts.  He then sells off his scrolls with the duplicate power.
     *  When it comes time to upgrade and swap out the artifact, he won't
     *  because his power drops since he does not have the scrolls anymore.
     *  and he does not buy items first.
     *
     *  A possible solution would be to have him keep a few scrolls as a
     *  back-up, or to remove the bonus for level preparation from borg_power.
     *  Right now I think it is better that he not consider the artifacts
     *  Whose powers are considered in borg_prep.
     */

    crate::track_r::inventory_utility_capabilities(st, inventory_capability, |st, write| {
        tr(st).apply_write(write);
    });
    crate::track_r::inventory_safety_capabilities(st, inventory_capability, |st, write| {
        tr(st).apply_write(write);
    });

    finish_inventory_needs(st, remove_hunger, inven_wield() as usize);
}

fn notice_oil_ammo(st: &mut BorgState) {
    let oil = st.borg.has[st.item_val.kv_flask_oil as usize];
    if let Some(ammo) = crate::track_r::inventory_oil_ammo(oil, t(st, BI_CLEVEL)) {
        tr(st)[BI_AMISSILES] += ammo;
    }
}

fn finish_inventory_needs(st: &mut BorgState, remove_hunger: i32, equipment_start: usize) {
    use crate::track_r::inventory_closeout::Needs;

    let light = equipped_light(&st.items.items, equipment_start);
    let no_fuel_flag = of_has(&light.flags, OF_NO_FUEL);
    let stats = [
        (BI_CSTR, STAT_STR),
        (BI_CINT, STAT_INT),
        (BI_CWIS, STAT_WIS),
        (BI_CDEX, STAT_DEX),
        (BI_CCON, STAT_CON),
    ];
    let adjustments = crate::track_r::inventory_supply_needs(Needs {
        no_fuel_flag,
        class: t(st, BI_CLASS),
        current_stats: stats.map(|(trait_id, _)| t(st, trait_id)),
        experience_drained: t(st, BI_ISFIXEXP) != 0,
        food: t(st, BI_FOOD),
        high_calorie_food: t(st, BI_FOOD_HI),
        low_calorie_food: t(st, BI_FOOD_LO),
        remove_hunger,
        weak: t(st, BI_ISWEAK) != 0,
    });
    if let Some(fuel) = adjustments.fuel_bonus {
        tr(st)[BI_AFUEL] += fuel;
    }
    for ((_, stat), needed) in stats.into_iter().zip(adjustments.need_stat_gain) {
        if needed {
            st.borg.need_statgain[stat as usize] = true;
        }
    }
    let mut traits = tr(st);
    if adjustments.has_experience_repair {
        traits[BI_HASFIXEXP] = 1;
    }
    traits[BI_FOOD] = adjustments.food;
}

/// Analyze the equipment and inventory (`borg_notice`).
pub fn borg_notice(st: &mut BorgState, notice_swap: bool) {
    /* Clear out trait arrays (each is allocated with its full C size) */
    st.borg.has.fill(0);
    st.borg.trait_[..BI_MAX as usize].fill(0);
    st.borg.activation.fill(0);

    {
        let mut t = tr(st);

        /* Start with a single blow per turn */
        t[BI_BLOWS] = 1;

        /* speed starts at 110 */
        t[BI_SPEED] = 110;

        /* Reset the "ammo" attributes */
        t[BI_AMMO_TVAL] = -1;
        t[BI_AMMO_SIDES] = 4;
    }

    /* Many of our variables are tied to borg.trait[], which is erased at the
     * the start of borg_notice().  So we must update the frame the cheat in
     * all the non inventory skills.
     */
    borg_notice_player(st);

    /*** Process books/spells ***/
    if st.think.do_spell {
        borg_cheat_spells(st);
        st.think.do_spell = false;
    }

    /* Notice the equipment */
    borg_notice_equipment(st);

    /* Notice the inventory */
    borg_notice_inventory(st);

    /* Notice and locate my swap weapon */
    if notice_swap {
        borg_notice_weapon_swap(st);
        borg_notice_armour_swap(st);
    }

    finish_notice_resistances(st, borg_spell_legal_fail);
    finish_notice_pace(st);
    finish_final_fight_stock(st, |st| borg_notice_home(st, None, false));
}

fn finish_notice_resistances(
    st: &mut BorgState,
    spell_legal: impl FnMut(&BorgState, borg_spells, i32) -> bool,
) {
    let (weapon, armour) = (st.trait_swap.weapon, st.trait_swap.armour);
    crate::track_r::notice_swap_resistances(
        st, &armour, &weapon, t, spell_legal,
        |st, trait_id, value| tr(st)[trait_id] = value,
    );
}

fn finish_notice_pace(st: &mut BorgState) {
    let pace = crate::track_r::notice_encumbrance(
        t(st, BI_STR_INDEX), t(st, BI_WEIGHT), t(st, BI_SPEED),
    );
    tr(st)[BI_CARRY] = pace.carry;
    tr(st)[BI_SPEED] = pace.speed;
    st.traits.game_ratio = pace.game_ratio;
}

fn finish_final_fight_stock(st: &mut BorgState, refresh_home: impl FnOnce(&mut BorgState)) {
    tr(st)[BI_PREP_BIG_FIGHT] = 0;
    let max_depth = t(st, BI_MAXDEPTH);
    if crate::track_r::notice_final_fight_stock(
        st,
        max_depth,
        |st| {
            refresh_home(st);
            [
                st.borg.has[st.item_val.kv_potion_healing as usize],
                t(st, BI_AEZHEAL),
                t(st, BI_ALIFE),
                i32::from(st.home.num_heal_true),
                i32::from(st.home.num_ezheal_true),
                i32::from(st.home.num_life_true),
            ]
        },
        |st| (i32::from(st.home.num_speed), t(st, BI_ASPEED)),
    ) {
        tr(st)[BI_PREP_BIG_FIGHT] = 1;
    }
}

/// Update the Borg based on the current player values
/// (`borg_notice_player`).
pub fn borg_notice_player(st: &mut BorgState) {
    use crate::track_r::observations::{experience_drained, observed_recall, Nutrition};
    let p = engine::player_notice();
    let timed = |i: u32| i32::from(engine::player_timed(i));
    let food_levels = engine::py_food_levels();

    {
        let mut t = tr(st);

        /*** Extract class Cheat ***/
        t[BI_CLASS] = engine::class_cidx() as i32;

        /* Assume level is fine */
        t[BI_ISFIXLEV] = 0;

        /* Note "Lev" vs "LEV" */
        if p.lev < p.max_lev {
            t[BI_ISFIXLEV] = 1;
        }

        /* Extract "LEVEL xxxxxx" */
        t[BI_CLEVEL] = i32::from(p.lev);

        /* cheat the max clevel */
        t[BI_MAXCLEVEL] = i32::from(p.max_lev);

        /* Note "Winner" */
        t[BI_KING] = i32::from(p.total_winner);

        /* Assume experience is fine */
        t[BI_ISFIXEXP] = 0;

        /* Access depth Cheat */
        t[BI_CDEPTH] = i32::from(p.depth);

        /* Access max depth Cheat */
        t[BI_MAXDEPTH] = i32::from(p.max_depth);

        /* Note "Exp" vs "EXP"; a level-50 player can restore in town. */
        if experience_drained(p.exp, p.max_exp, t[BI_CLEVEL], t[BI_CDEPTH]) {
            t[BI_ISFIXEXP] = 1;
        }

        /* Extract "AU xxxxxxxxx" */
        t[BI_GOLD] = p.au;
    }

    /* A quick cheat to see if I missed a message about my status on some */
    /* timed spells */
    let b = &mut st.borg;
    if let Some(recalling) = observed_recall(b.goal.recalling, p.word_recall) {
        b.goal.recalling = recalling;
    }
    if !b.temp.prot_from_evil && timed(TMD_PROTEVIL) != 0 {
        b.temp.prot_from_evil = timed(TMD_PROTEVIL) != 0;
    }
    let speed = &mut b.temp.speed;
    if crate::track_r::PATCHED_V17 {
        for (flag, effect) in [
            (&mut speed.fast, TMD_FAST),
            (&mut speed.sprint, TMD_SPRINT),
            (&mut speed.terror, TMD_TERROR),
            (&mut speed.stone_skin, TMD_STONESKIN),
            (&mut speed.slow, TMD_SLOW),
        ] {
            if crate::track_r::PATCHED_V19 {
                *flag = timed(effect) != 0;
            } else if !*flag && timed(effect) != 0 {
                *flag = true;
            }
        }
    } else {
        let fast = || timed(TMD_FAST) != 0 || timed(TMD_SPRINT) != 0 || timed(TMD_TERROR) != 0;
        if !speed.fast && fast() {
            speed.fast = fast();
        }
    }
    b.temp.res_acid = timed(TMD_OPP_ACID) != 0;
    b.temp.res_elec = timed(TMD_OPP_ELEC) != 0;
    b.temp.res_fire = timed(TMD_OPP_FIRE) != 0;
    b.temp.res_cold = timed(TMD_OPP_COLD) != 0;
    b.temp.res_pois = timed(TMD_OPP_POIS) != 0;
    b.temp.bless = timed(TMD_BLESSED) != 0;
    b.temp.shield = timed(TMD_SHIELD) != 0 || timed(TMD_STONESKIN) != 0;
    b.temp.fastcast = timed(TMD_FASTCAST) != 0;
    b.temp.hero = timed(TMD_HERO) != 0;
    b.temp.berserk = timed(TMD_SHERO) != 0;
    b.temp.regen = timed(TMD_HEAL) != 0;
    b.temp.venom = timed(TMD_ATT_POIS) != 0;
    b.temp.smite_evil = timed(TMD_ATT_EVIL) != 0;
    if b.see_inv == 0 && timed(TMD_SINVIS) != 0 {
        b.see_inv = 1000;
    }

    let sauron_dead = i32::from(st.kills.race_death[st.borg.id.sauron as usize]);
    let mut t = tr(st);

    /* Extract "Cur HP xxxxx" */
    t[BI_CURHP] = i32::from(p.chp);

    /* Extract "Max HP xxxxx" */
    t[BI_MAXHP] = i32::from(p.mhp);

    /* Extract "Cur SP xxxxx" (or zero) */
    t[BI_CURSP] = i32::from(p.csp);

    /* Extract "Max SP xxxxx" (or zero) */
    t[BI_MAXSP] = i32::from(p.msp);

    /* Clear all the "state flags" */
    for bi in [
        BI_ISWEAK,
        BI_ISHUNGRY,
        BI_ISFULL,
        BI_ISGORGED,
        BI_ISBLIND,
        BI_ISCONFUSED,
        BI_ISAFRAID,
        BI_ISPOISONED,
        BI_ISCUT,
        BI_ISSTUN,
        BI_ISHEAVYSTUN,
        BI_ISIMAGE,
        BI_ISSTUDY,
        BI_ISPARALYZED,
        BI_ISFORGET,
    ] {
        t[bi] = 0;
    }

    match Nutrition::observe(timed(TMD_FOOD), food_levels) {
        Nutrition::Weak => {
            t[BI_ISWEAK] = 1;
            t[BI_ISHUNGRY] = 1;
        }
        Nutrition::Hungry => t[BI_ISHUNGRY] = 1,
        Nutrition::Normal => {}
        Nutrition::Full => t[BI_ISFULL] = 1,
        Nutrition::Gorged => {
            t[BI_ISGORGED] = 1;
            t[BI_ISFULL] = 1;
        }
    }

    /* Check for "Blind" */
    if timed(TMD_BLIND) != 0 {
        t[BI_ISBLIND] = 1;
    }

    /* Check for "Confused" */
    if timed(TMD_CONFUSED) != 0 {
        t[BI_ISCONFUSED] = 1;
    }

    /* Check for "Afraid" */
    if timed(TMD_AFRAID) != 0 {
        t[BI_ISAFRAID] = 1;
    }

    /* Check for "Poisoned" */
    if timed(TMD_POISONED) != 0 {
        t[BI_ISPOISONED] = 1;
    }

    /* Check for any text */
    if timed(TMD_CUT) != 0 {
        t[BI_ISCUT] = 1;
    }

    /* Check for Stun */
    if timed(TMD_STUN) != 0 && timed(TMD_STUN) <= 50 {
        t[BI_ISSTUN] = 1;
    }

    /* Check for Heavy Stun */
    if timed(TMD_STUN) > 50 {
        t[BI_ISHEAVYSTUN] = 1;
    }

    /* Check for Paralyze */
    if timed(TMD_PARALYZED) > 50 {
        t[BI_ISPARALYZED] = 1;
    }

    /* Check for "Hallucinating" */
    if timed(TMD_IMAGE) != 0 {
        t[BI_ISIMAGE] = 1;
    }

    /* Check for "Amnesia" */
    if timed(TMD_AMNESIA) != 0 {
        t[BI_ISFORGET] = 1;
    }

    /* Check for "Study" */
    if p.new_spells != 0 {
        t[BI_ISSTUDY] = 1;
    }

    /* Parse stats */
    for i in 0..5u32 {
        let s = (STAT_STR + i) as usize;
        t[BI_ISFIXSTR + i] = i32::from(p.stat_cur[s] < p.stat_max[s]);
        t[BI_CSTR + i] = i32::from(p.stat_cur[s]);
    }

    /* Track if Sauron is dead Cheat */
    t[BI_SAURON_DEAD] = sauron_dead;
}

/// Allocate the trait arrays (`borg_trait_init`).
pub fn borg_trait_init(st: &mut BorgState) {
    borg_trait_free(st);

    let z = engine::z_info();
    st.borg.has = vec![0; usize::from(z.k_max)];
    st.borg.trait_ = vec![0; BI_MAX as usize];
    st.borg.activation = vec![0; usize::from(z.act_max)];
}

/// Free the trait arrays (`borg_trait_free`; empty = NULL).
pub fn borg_trait_free(st: &mut BorgState) {
    st.borg.has = Vec::new();
    st.borg.trait_ = Vec::new();
    st.borg.activation = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::{Cell, RefCell};

    use crate::borg_item::blank_item;
    use crate::track_r::stat_modifiers::StatModifiers;

    #[test]
    fn equipment_attributes_project_live_stats_hp_and_spells() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        tr(&mut st)[BI_CLEVEL] = 7;

        let current = [10, 11, 12, 13, 14];
        let adjustment = [1, 3, 3, 2, 6];
        let effective = [11, 14, 15, 15, 20];
        let indices = [8, 11, 12, 12, 15];
        for i in 0..STAT_MAX {
            tr(&mut st)[BI_ASTR + i] = i as i32 + 1;
            tr(&mut st)[BI_CSTR + i] = -1;
        }
        let calls = Cell::new(0);
        project_equipment_stats(
            &mut st,
            current,
            [0, 1, -1, 0, 1],
            [0, 0, 1, -2, 0],
            || {
                assert_eq!(calls.get(), STAT_MAX as usize);
                50
            },
            |value, added| {
                let i = calls.get();
                assert_eq!((value, added), (i32::from(current[i]), adjustment[i]));
                calls.set(i + 1);
                value + added
            },
        );
        for i in 0..STAT_MAX {
            assert_eq!(t(&st, BI_STR_INDEX + i), indices[i as usize]);
            assert_eq!(t(&st, BI_STR + i), effective[i as usize]);
            assert_eq!(t(&st, BI_CSTR + i), i32::from(current[i as usize]));
        }
        assert_eq!(t(&st, BI_HP_ADJ), 60);

        let spell_traits = |st: &BorgState| (t(st, BI_SP_ADJ), t(st, BI_FAIL1), t(st, BI_FAIL2));
        tr(&mut st)[BI_SP_ADJ] = 41;
        tr(&mut st)[BI_FAIL1] = 42;
        tr(&mut st)[BI_FAIL2] = 43;
        apply_equipment_spells(&mut st, -1, 3);
        assert_eq!(spell_traits(&st), (41, 42, 43));
        apply_equipment_spells(&mut st, 1, 3);
        assert_eq!(spell_traits(&st), (275, 1, 10));
    }

    #[test]
    fn equipment_attributes_apply_curse_totals_to_live_traits() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        let mut traits = tr(&mut st);
        traits[BI_CLASS] = crate::track_r::minimum::CLASS_NECROMANCER;
        traits[BI_CRSVULN] = 1;
        traits[BI_CRSSICK] = 1;
        traits[BI_CRSWEAK] = 1;
        traits[BI_CRSSLOW] = 1;
        traits[BI_CRSANNOY] = 1;
        traits[BI_ARMOR] = 100;
        traits[BI_CSTR] = 60;
        traits[BI_ASTR] = 60;
        traits[BI_SPEED] = 120;

        apply_equipment_curse_penalties(&mut st);

        assert_eq!(t(&st, BI_LIGHT), 1);
        assert_eq!(t(&st, BI_ARMOR), 50);
        if crate::track_r::PATCHED_V19 {
            assert_eq!(t(&st, BI_ASTR), 45);
            assert_eq!(t(&st, BI_CSTR), 60);
        } else {
            assert_eq!(t(&st, BI_ASTR), 60);
            assert_eq!(t(&st, BI_CSTR), 45);
        }
        assert_eq!(t(&st, BI_SPEED), 105);
        assert_eq!(t(&st, BI_CRSAGRV), 1);
    }

    #[test]
    fn notice_closeout_resistance_adapter_overwrites_existing_traits() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        tr(&mut st)[BI_RACID] = 2;
        st.trait_swap.armour.resist_elec = true;
        st.trait_swap.weapon.resist_fear = true;
        let cases = [
            (BI_SRACID, 1), (BI_SRELEC, 1), (BI_SRFIRE, 0), (BI_SRCOLD, 0),
            (BI_SRPOIS, 1), (BI_SRFEAR, 1), (BI_SRLITE, 0), (BI_SRDARK, 0),
            (BI_SRBLIND, 0), (BI_SRCONF, 0), (BI_SRSND, 0), (BI_SRSHRD, 0),
            (BI_SRNXUS, 0), (BI_SRNTHR, 0), (BI_SRKAOS, 0), (BI_SRDIS, 0),
            (BI_SHLIFE, 0), (BI_SFRACT, 0),
        ];
        for (trait_id, _) in cases {
            tr(&mut st)[trait_id] = 7;
        }

        let mut spells = Vec::new();
        finish_notice_resistances(&mut st, |_, spell, failure| {
            spells.push((spell, failure));
            spell == RESIST_POISON
        });

        for (trait_id, value) in cases {
            assert_eq!(t(&st, trait_id), value, "trait {trait_id}");
        }
        assert_eq!(spells, [(RESISTANCE, 15), (RESISTANCE, 15), (RESIST_POISON, 15)]);
        assert_eq!(t(&st, BI_RACID), 2);
    }

    #[test]
    fn notice_closeout_pace_adapter_uses_speed_and_weight_traits() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        tr(&mut st)[BI_STR_INDEX] = 15;
        tr(&mut st)[BI_WEIGHT] = 1200;
        tr(&mut st)[BI_SPEED] = 121;
        tr(&mut st)[BI_ASPEED] = 40;

        finish_notice_pace(&mut st);

        assert_eq!(t(&st, BI_CARRY), 2000);
        assert_eq!(t(&st, BI_SPEED), 120);
        assert_eq!(t(&st, BI_ASPEED), 40);
        assert_eq!(st.traits.game_ratio, 500);
    }

    #[test]
    fn notice_closeout_final_stock_adapter_counts_refreshed_home_and_pack() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.has = vec![0, 3];
        st.item_val.kv_potion_healing = 1;
        tr(&mut st)[BI_MAXDEPTH] = 98;
        tr(&mut st)[BI_PREP_BIG_FIGHT] = 1;
        finish_final_fight_stock(&mut st, |_| panic!("home must not be refreshed at depth 98"));
        assert_eq!(t(&st, BI_PREP_BIG_FIGHT), 0);

        tr(&mut st)[BI_MAXDEPTH] = 99;
        tr(&mut st)[BI_AEZHEAL] = 4;
        tr(&mut st)[BI_ALIFE] = 5;
        tr(&mut st)[BI_ASPEED] = 9;
        let refresh = |st: &mut BorgState| {
            assert_eq!(t(st, BI_PREP_BIG_FIGHT), 0);
            st.home.num_heal_true = 5;
            st.home.num_ezheal_true = 6;
            st.home.num_life_true = 7;
            st.home.num_speed = 6;
        };
        finish_final_fight_stock(&mut st, refresh);
        assert_eq!(t(&st, BI_PREP_BIG_FIGHT), 0);

        st.borg.has[1] = 2;
        finish_final_fight_stock(&mut st, refresh);
        assert_eq!(t(&st, BI_PREP_BIG_FIGHT), 1);

        st.borg.has[1] = 3;
        tr(&mut st)[BI_ASPEED] = 8;
        finish_final_fight_stock(&mut st, refresh);
        assert_eq!(t(&st, BI_PREP_BIG_FIGHT), 1);
    }

    #[test]
    fn inventory_oil_ammo_adapter_adds_eligible_flasks() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.item_val.kv_flask_oil = 2;
        st.borg.has = vec![17, 18, 19];

        for (level, flasks, added) in [(14, 19, 15), (14, 4, 4), (14, 0, 0), (15, 19, 0)] {
            st.borg.has[2] = flasks;
            tr(&mut st)[BI_CLEVEL] = level;
            tr(&mut st)[BI_AMISSILES] = 9;
            notice_oil_ammo(&mut st);
            assert_eq!(t(&st, BI_AMISSILES), 9 + added, "level {level}, flasks {flasks}");
        }
    }

    #[test]
    fn inventory_closeout_applies_needs_without_clearing_existing_sources() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        tr(&mut st)[BI_CSTR] = 118;
        tr(&mut st)[BI_CINT] = 117;
        tr(&mut st)[BI_CWIS] = 118;
        tr(&mut st)[BI_CDEX] = 118;
        tr(&mut st)[BI_CCON] = 118;
        tr(&mut st)[BI_ISFIXEXP] = 1;
        tr(&mut st)[BI_HASFIXEXP] = 3;
        tr(&mut st)[BI_AFUEL] = 2;
        tr(&mut st)[BI_FOOD] = 1000;
        tr(&mut st)[BI_FOOD_HI] = 2;
        tr(&mut st)[BI_FOOD_LO] = 3;
        tr(&mut st)[BI_ISWEAK] = 1;
        st.borg.need_statgain[STAT_WIS as usize] = true;

        let equipment_start = 23;
        st.items.items = vec![blank_item(); equipment_start + 12];
        let no_fuel_bit = (OF_NO_FUEL - 1) as usize;
        st.items.items[28].flags[no_fuel_bit / 8] |= 1 << (no_fuel_bit % 8);

        finish_inventory_needs(&mut st, 7, equipment_start);

        assert_eq!(t(&st, BI_AFUEL), 1002);
        assert_eq!(t(&st, BI_HASFIXEXP), 3);
        assert_eq!(t(&st, BI_FOOD), 5);
        assert!(!st.borg.need_statgain[STAT_STR as usize]);
        assert!(st.borg.need_statgain[STAT_INT as usize]);
        assert!(st.borg.need_statgain[STAT_WIS as usize]);
        assert!(!st.borg.need_statgain[STAT_DEX as usize]);
        assert!(!st.borg.need_statgain[STAT_CON as usize]);
    }

    #[test]
    fn inventory_activation_probes_read_the_corresponding_engine_ids() {
        use crate::borg_item_activation::ActivationIds;
        use crate::track_r::inventory_capabilities::Activation;

        let mut ids = ActivationIds::default();
        let fields = [
            (Activation::Enlightenment, &mut ids.enlightenment),
            (Activation::Clairvoyance, &mut ids.clairvoyance),
            (Activation::DetectAll, &mut ids.detect_all),
            (Activation::Mapping, &mut ids.mapping),
            (Activation::Light, &mut ids.light),
            (Activation::Illumination, &mut ids.illumination),
            (Activation::Protevil, &mut ids.protevil),
            (Activation::StaffHoly, &mut ids.staff_holy),
            (Activation::Glyph, &mut ids.glyph),
            (Activation::EnchantWeapon, &mut ids.enchant_weapon),
            (Activation::EnchantTohit, &mut ids.enchant_tohit),
            (Activation::EnchantTodam, &mut ids.enchant_todam),
            (Activation::Firebrand, &mut ids.firebrand),
            (Activation::EnchantArmor, &mut ids.enchant_armor),
            (Activation::EnchantArmor2, &mut ids.enchant_armor2),
            (Activation::StoneToMud, &mut ids.stone_to_mud),
            (Activation::Recall, &mut ids.recall),
            (Activation::TelePhase, &mut ids.tele_phase),
            (Activation::TeleLong, &mut ids.tele_long),
            (Activation::Haste, &mut ids.haste),
            (Activation::Haste1, &mut ids.haste1),
            (Activation::Haste2, &mut ids.haste2),
            (Activation::CureLight, &mut ids.cure_light),
            (Activation::CureSerious, &mut ids.cure_serious),
            (Activation::CureCritical, &mut ids.cure_critical),
            (Activation::CureFull, &mut ids.cure_full),
            (Activation::CureFull2, &mut ids.cure_full2),
            (Activation::CureNonorlybig, &mut ids.cure_nonorlybig),
            (Activation::Heal1, &mut ids.heal1),
            (Activation::Heal2, &mut ids.heal2),
            (Activation::Heal3, &mut ids.heal3),
            (Activation::RestoreExp, &mut ids.restore_exp),
            (Activation::RestoreStLev, &mut ids.restore_st_lev),
            (Activation::RestoreLife, &mut ids.restore_life),
            (Activation::Recharge, &mut ids.recharge),
        ];
        let mut next_id = 0;
        let expected = fields.map(|(activation, field)| {
            next_id += 1;
            *field = next_id;
            (activation, next_id)
        });

        for (activation, id) in expected {
            assert_eq!(inventory_activation_id(&ids, activation), id, "{activation:?}");
        }
    }

    #[test]
    fn pack_adapters_pass_book_quantities_wand_charges_and_digging_skill() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        let mut item = blank_item();
        item.iqty = 4;
        item.pval = 9;
        item.sval = 2;
        item.kind = 5;

        notice_pack_book(&mut st, &item, |kind| kind == 5, |sval| sval);
        assert_eq!(st.borg.amt_book[2], 4);

        st.item_val.sv_wand_teleport_away = 2;
        notice_pack_wand(&mut st, &item);
        assert_eq!(t(&st, BI_ATPORTOTHER), 9);

        item.value = 1;
        tr(&mut st)[BI_ASPEED] = 110;
        tr(&mut st)[BI_DIG] = 9;
        notice_pack_digger(&mut st, &item);
        assert_eq!(t(&st, BI_ADIGGER), 0);
        tr(&mut st)[BI_DIG] = 10;
        notice_pack_digger(&mut st, &item);
        assert_eq!(t(&st, BI_ADIGGER), 4);
    }

    #[test]
    fn notice_pack_scroll_counts_stacks() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.item_val.sv_scroll_satisfy_hunger = 3;
        st.item_val.sv_scroll_teleport_level = 7;

        let mut scroll = blank_item();
        scroll.tval = TV_SCROLL as u8;
        scroll.sval = 3;
        scroll.iqty = 4;
        let mut hunger = 2;
        notice_pack_scroll(&mut st, &scroll, &mut hunger);
        scroll.iqty = 5;
        notice_pack_scroll(&mut st, &scroll, &mut hunger);
        assert_eq!(hunger, 11);

        scroll.sval = 7;
        tr(&mut st)[BI_ATELEPORT] = 9;
        notice_pack_scroll(&mut st, &scroll, &mut hunger);
        assert_eq!(t(&st, BI_ATELEPORTLVL), 5);
        assert_eq!(t(&st, BI_ATELEPORT), 10);
        assert_eq!(hunger, 11);
    }

    #[test]
    fn notice_equipment_activations_counts_only_equipment_and_applies_magi_bonus() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.activation = vec![0; 5];
        st.act.staff_magi = 1;
        st.act.staff_holy = 2;

        let wield = 3;
        let mut items = vec![blank_item(); 16];
        items[2].activ_idx = 1; // Pack
        items[3].activ_idx = 2; // First equipment slot
        items[14].activ_idx = 3; // Last equipment slot
        items[15].activ_idx = 4; // Quiver
        st.items.items = items;
        tr(&mut st)[BI_ASTFMAGI] = 7;

        assert_eq!(notice_equipment_activations(&mut st, wield), 15);
        assert_eq!(st.borg.activation, [0, 0, 1, 1, 0]);
        assert_eq!(t(&st, BI_ASTFMAGI), 7);
        assert!(!borg_equips_item(&mut st, 1, false));
        assert!(borg_equips_item(&mut st, 2, false));

        st.borg.activation.fill(0);
        st.items.items[14].activ_idx = 1;
        st.items.items[4].activ_idx = 1;
        assert_eq!(notice_equipment_activations(&mut st, wield), 15);
        assert_eq!(st.borg.activation, [0, 2, 1, 0, 0]);
        assert_eq!(t(&st, BI_ASTFMAGI), 17);
        assert!(borg_equips_item(&mut st, 1, false));
    }

    // The donor's slot-admission block from 07af1400, with continues
    // recorded as false. The curse and weight helpers are expanded here.
    fn donor_equipped_item(
        item: &borg_item,
        i: i32,
        needs_id: bool,
        mut t: Traits<'_>,
    ) -> bool {
        /* Skip empty items */
        if item.iqty == 0 {
            return false;
        }

        /* track first uncursable item */
        if item.uncursable {
            t[BI_WHERE_CURSED] |= BORG_EQUIP as i32;
            if t[BI_FIRST_CURSED] == 0 {
                t[BI_FIRST_CURSED] = i + 1;
            }
        }

        /* skip cursed non-artifacts */
        if item.art_idx == 0 && !item.uncursable && item.cursed {
            return false;
        }

        /* total up the weight of the items */
        t[BI_WEIGHT] += i32::from((i32::from(item.iqty) * i32::from(item.weight)) as i16);

        if needs_id {
            t[BI_ALL_NEED_ID] += 1;
            t[BI_WORN_NEED_ID] += 1;
        }
        true
    }

    #[test]
    fn equipped_item_adapter_matches_the_donor_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328f;
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.items.items = vec![blank_item(); 12];
        for case in 0..30_000 {
            let slot = next_value(&mut seed, 12);
            let mut item = blank_item();
            item.iqty = next_value(&mut seed, 9) as u8;
            item.weight = (next_value(&mut seed, 65_536) - 32_768) as i16;
            item.cursed = next_value(&mut seed, 2) != 0;
            item.uncursable = next_value(&mut seed, 2) != 0;
            item.art_idx = next_value(&mut seed, 3) as u8;
            item.needs_ident = next_value(&mut seed, 2) != 0;
            item.ident = next_value(&mut seed, 2) != 0;
            let mut expected = [0; BI_MAX as usize];
            for index in [BI_WHERE_CURSED, BI_FIRST_CURSED, BI_WEIGHT, BI_ALL_NEED_ID, BI_WORN_NEED_ID] {
                expected[index as usize] = next_value(&mut seed, 8);
            }
            st.borg.trait_.clone_from_slice(&expected);
            st.items.items[slot as usize] = item;
            let expected_admitted = donor_equipped_item(
                &item, slot, !item.ident && item.needs_ident, Traits(&mut expected),
            );
            assert_eq!(notice_equipped_item(&mut st, slot), expected_admitted, "case {case}");
            assert_eq!(st.borg.trait_, expected, "case {case}");
        }
    }

    #[test]
    fn equipped_item_adapter_reads_the_live_note_origin() {
        use crate::borg_item::{set_item_note, NoteOrigin};

        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.items.items = vec![blank_item(); 2];
        st.items.items[1].iqty = 1;
        set_item_note(&mut st.items.items[1], NoteOrigin::Item(0), 2);
        for (index, byte) in b"{??}".iter().copied().enumerate() {
            st.items.items[0].desc[index + 2] = byte as core::ffi::c_char;
        }
        assert!(notice_equipped_item(&mut st, 1));
        assert_eq!(t(&st, BI_ALL_NEED_ID), 1);
        assert_eq!(t(&st, BI_WORN_NEED_ID), 1);
        st.items.items[0].desc[2] = 0;
        assert!(notice_equipped_item(&mut st, 1));
        assert_eq!(t(&st, BI_ALL_NEED_ID), 1);
        assert_eq!(t(&st, BI_WORN_NEED_ID), 1);
    }

    // Equipped stat and slay writes from the donor at 24ce0b8e.
    fn donor_equipped_stats_slays(
        item: &borg_item,
        known_modifiers: &[i16; 16],
        mut t: Traits<'_>,
    ) {
        let m = |k: u32| i32::from(item.modifiers[k as usize]);
        let known = |k: u32| i32::from(known_modifiers[k as usize]);

        /* Affect stats */
        t[BI_ASTR] += m(OBJ_MOD_STR) * known(OBJ_MOD_STR);
        t[BI_AINT] += m(OBJ_MOD_INT) * known(OBJ_MOD_INT);
        t[BI_AWIS] += m(OBJ_MOD_WIS) * known(OBJ_MOD_WIS);
        t[BI_ADEX] += m(OBJ_MOD_DEX) * known(OBJ_MOD_DEX);
        t[BI_ACON] += m(OBJ_MOD_CON) * known(OBJ_MOD_CON);

        /* various slays: keep the largest multiplier across slots.  Assigning them per
         * slot made the last occupied slot (usually the light or boots,
         * with no slays) erase the wielded weapon's slays. */
        t[BI_WS_ANIMAL] = t[BI_WS_ANIMAL].max(item.slays[RF_ANIMAL as usize]);
        t[BI_WS_EVIL] = t[BI_WS_EVIL].max(item.slays[RF_EVIL as usize]);
        t[BI_WS_UNDEAD] = t[BI_WS_UNDEAD].max(item.slays[RF_UNDEAD as usize]);
        t[BI_WS_DEMON] = t[BI_WS_DEMON].max(item.slays[RF_DEMON as usize]);
        t[BI_WS_ORC] = t[BI_WS_ORC].max(item.slays[RF_ORC as usize]);
        t[BI_WS_TROLL] = t[BI_WS_TROLL].max(item.slays[RF_TROLL as usize]);
        t[BI_WS_GIANT] = t[BI_WS_GIANT].max(item.slays[RF_GIANT as usize]);
        t[BI_WS_DRAGON] = t[BI_WS_DRAGON].max(item.slays[RF_DRAGON as usize]);

        /* the greater, race-destroying slays are stored under the same
         * race flag with the largest multiplier */
        if item.slays[RF_UNDEAD as usize] >= 5 {
            t[BI_WK_UNDEAD] = 1;
        }
        if item.slays[RF_DEMON as usize] >= 5 {
            t[BI_WK_DEMON] = 1;
        }
        if item.slays[RF_DRAGON as usize] >= 5 {
            t[BI_WK_DRAGON] = 1;
        }
    }

    #[test]
    fn equipped_stats_slays_adapter_matches_the_donor_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328f;
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.items.items = vec![blank_item(); 3];
        for case in 0..30_000 {
            let slot = next_value(&mut seed, 3);
            let mut item = blank_item();
            item.iqty = 1;
            for modifier in &mut item.modifiers {
                *modifier = (next_value(&mut seed, 65_536) - 32_768) as i16;
            }
            for slay in &mut item.slays {
                *slay = next_value(&mut seed, 14) - 3;
            }
            let known = std::array::from_fn(|_| (next_value(&mut seed, 65_536) - 32_768) as i16);
            let mut expected = [0; BI_MAX as usize];
            for index in [
                BI_ASTR, BI_AINT, BI_AWIS, BI_ADEX, BI_ACON,
                BI_WS_ANIMAL, BI_WS_EVIL, BI_WS_UNDEAD, BI_WS_DEMON,
                BI_WS_ORC, BI_WS_TROLL, BI_WS_GIANT, BI_WS_DRAGON,
                BI_WK_UNDEAD, BI_WK_DEMON, BI_WK_DRAGON,
            ] {
                expected[index as usize] = next_value(&mut seed, 14) - 3;
            }
            st.borg.trait_.clone_from_slice(&expected);
            st.items.items[slot as usize] = item;
            donor_equipped_stats_slays(&item, &known, Traits(&mut expected));
            assert!(notice_equipped_item_stats(&mut st, slot, &known));
            assert_eq!(st.borg.trait_, expected, "case {case}");
        }
    }

    #[test]
    fn equipped_stats_slays_adapter_keeps_rejected_slots_out_of_the_scan() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.items.items = vec![blank_item(); 2];
        let item = &mut st.items.items[1];
        item.iqty = 1;
        item.cursed = true;
        item.modifiers[OBJ_MOD_STR as usize] = 4;
        item.slays[RF_DEMON as usize] = 6;
        let mut known = [0; 16];
        known[OBJ_MOD_STR as usize] = 3;

        assert!(!notice_equipped_item_stats(&mut st, 1, &known));
        assert_eq!((t(&st, BI_ASTR), t(&st, BI_WS_DEMON), t(&st, BI_WK_DEMON)), (0, 0, 0));
        st.items.items[1].art_idx = 1;
        assert!(notice_equipped_item_stats(&mut st, 1, &known));
        assert_eq!((t(&st, BI_ASTR), t(&st, BI_WS_DEMON), t(&st, BI_WK_DEMON)), (12, 6, 1));
    }

    #[test]
    fn equipment_defences_adapter_applies_immunities_and_item_bonuses() {
        let mut item = blank_item();
        item.el_info[ELEM_FIRE as usize].res_level = 3;
        item.el_info[ELEM_ACID as usize].res_level = 4;
        item.el_info[ELEM_POIS as usize].res_level = 1;
        item.el_info[ELEM_SOUND as usize].res_level = 1;
        let mut traits = [0; BI_MAX as usize];
        let mut temp = crate::borg::BorgTemp { res_cold: true, ..Default::default() };
        let mut t = Traits(&mut traits);
        t[BI_MULTIPLE_BONUSES] = 10;

        notice_equipment_defences(&item, &mut t, &mut temp);
        assert!(temp.res_fire && temp.res_cold);
        assert!(!temp.res_acid && !temp.res_elec);
        assert_eq!((t[BI_IFIRE], t[BI_RFIRE], t[BI_IACID], t[BI_RACID]), (1, 1, 0, 1));
        assert_eq!(t[BI_MULTIPLE_BONUSES], 10);

        item.el_info[ELEM_SHARD as usize].res_level = 1;
        notice_equipment_defences(&item, &mut t, &mut temp);
        assert_eq!(t[BI_MULTIPLE_BONUSES], 13);
    }

    #[test]
    fn equipment_defences_adapter_binds_protection_resistance_and_sustain_traits() {
        use crate::headers::list_elements_h::*;

        let flags = [
            (OF_REGEN, BI_REG),
            (OF_TELEPATHY, BI_ESP),
            (OF_SEE_INVIS, BI_SINV),
            (OF_FEATHER, BI_FEATH),
            (OF_FREE_ACT, BI_FRACT),
            (OF_HOLD_LIFE, BI_HLIFE),
            (OF_PROT_CONF, BI_RCONF),
            (OF_PROT_BLIND, BI_RBLIND),
            (OF_PROT_STUN, BI_PSTUN),
            (OF_SUST_STR, BI_SSTR),
            (OF_SUST_INT, BI_SINT),
            (OF_SUST_WIS, BI_SWIS),
            (OF_SUST_DEX, BI_SDEX),
            (OF_SUST_CON, BI_SCON),
        ];
        let resistances = [
            (ELEM_ACID, BI_RACID),
            (ELEM_ELEC, BI_RELEC),
            (ELEM_FIRE, BI_RFIRE),
            (ELEM_COLD, BI_RCOLD),
            (ELEM_POIS, BI_RPOIS),
            (ELEM_SOUND, BI_RSND),
            (ELEM_LIGHT, BI_RLITE),
            (ELEM_DARK, BI_RDARK),
            (ELEM_CHAOS, BI_RKAOS),
            (ELEM_DISEN, BI_RDIS),
            (ELEM_SHARD, BI_RSHRD),
            (ELEM_NEXUS, BI_RNXUS),
            (ELEM_NETHER, BI_RNTHR),
        ];
        let check_write = |item: &crate::borg_item::BorgItem, index: u32| {
            let mut actual = [7; BI_MAX as usize];
            let mut expected = actual;
            expected[index as usize] = 1;
            let mut temp = crate::borg::BorgTemp::default();

            notice_equipment_defences(item, &mut Traits(&mut actual), &mut temp);

            assert_eq!(actual, expected, "expected only trait {index} to change");
            assert!(!temp.res_fire && !temp.res_acid && !temp.res_cold && !temp.res_elec);
        };
        for (flag, trait_index) in flags {
            let mut item = blank_item();
            let bit = (flag - 1) as usize;
            item.flags[bit / 8] |= 1 << (bit % 8);
            check_write(&item, trait_index);
        }
        for (element, trait_index) in resistances {
            let mut item = blank_item();
            item.el_info[element as usize].res_level = 1;
            check_write(&item, trait_index);
        }
    }

    // Copied from borg_trait.rs at donor a49552e2.
    const BORG_ADJ_DEX_TA: [i32; 38] = [
        -4, -3, -2, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 4, 5, 6, 7, 8, 9, 9,
        10, 11, 12, 13, 14, 15, 15, 15,
    ];

    const BORG_ADJ_STR_TD: [i32; 38] = [
        -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 5, 5, 6, 7, 8, 9, 10,
        11, 12, 13, 14, 15, 16, 18, 20,
    ];

    const BORG_ADJ_DEX_TH: [i32; 38] = [
        -3, -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 6, 7, 8, 9, 9,
        10, 11, 12, 13, 14, 15, 15, 15,
    ];

    const BORG_ADJ_STR_TH: [i32; 38] = [
        -3, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9,
        10, 11, 12, 13, 14, 15, 15, 15,
    ];

    const BORG_ADJ_STR_DIG: [i32; 38] = [
        0, 0, 1, 2, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 10, 12, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60,
        65, 70, 75, 80, 85, 90, 95, 100, 100, 100,
    ];

    // Copied from adj_str_hold in the donor's angband/src/player-calcs.c.
    const HOLD: [i32; 38] = [
        4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 30, 35, 40, 45, 50, 55, 60, 65, 70, 80, 80, 80, 80, 80, 90, 90, 90, 90, 90, 100, 100, 100,
    ];

    // The donor block with the engine lookup injected.
    fn donor_stat_modifiers(mut t: Traits<'_>, strength_hold: impl FnOnce(usize) -> i32) -> i32 {
        /* Bloating slows the player down (a little) */
        if t[BI_ISGORGED] != 0 {
            t[BI_SPEED] -= 10;
        }

        /* Actual Modifier Bonuses */
        t[BI_ARMOR] += BORG_ADJ_DEX_TA[t[BI_DEX_INDEX] as usize];
        t[BI_TODAM] += BORG_ADJ_STR_TD[t[BI_STR_INDEX] as usize];
        t[BI_TOHIT] += BORG_ADJ_DEX_TH[t[BI_DEX_INDEX] as usize];
        t[BI_TOHIT] += BORG_ADJ_STR_TH[t[BI_STR_INDEX] as usize];

        /* Obtain the "hold" value */
        let hold = strength_hold(t[BI_STR_INDEX] as usize);

        /* digging */
        t[BI_DIG] += BORG_ADJ_STR_DIG[t[BI_STR_INDEX] as usize];
        hold
    }

    // The donor's main-weapon block with the blows read injected.
    fn donor_main_weapon(
        st: &mut BorgState,
        wield: i32,
        hold: i32,
        calc_blows: impl FnOnce(&BorgState, &borg_item) -> i32,
    ) -> borg_item {
        let weapon = {
            let BorgState { borg, items, .. } = &mut *st;
            let item = &mut items.items[wield as usize];
            let mut t = Traits(&mut borg.trait_);

            /* attacking with bare hands */
            if item.iqty == 0 || donor_cursed_nonartifact(item) {
                item.ds = 0;
                item.dd = 0;
                item.to_d = 0;
                item.to_h = 0;
                item.weight = 0;
                item.ident = true;
            }

            /* Real values */
            t[BI_WTOHIT] = i32::from(item.to_h);
            t[BI_WTODAM] = i32::from(item.to_d);
            t[BI_WID] = i32::from(item.ident);
            t[BI_WDD] = i32::from(item.dd);
            t[BI_WDS] = i32::from(item.ds);

            let w10 = i32::from(item.weight) / 10;

            /* It is hard to hold a heavy weapon */
            if hold < w10 {
                t[BI_HEAVYWEPON] = 1;

                /* Hard to wield a heavy weapon */
                t[BI_TOHIT] += 2 * (hold - w10);
            }
            *item
        };

        /* Normal weapons */
        if weapon.iqty != 0 && hold >= i32::from(weapon.weight) / 10 {
            /* calculate the number of blows */
            let blows = calc_blows(st, &weapon);
            let mut t = tr(st);
            t[BI_BLOWS] = blows;

            /* Boost digging skill by weapon weight */
            t[BI_DIG] += i32::from(weapon.weight) / 10;
        }
        weapon
    }

    fn donor_cursed_nonartifact(item: &borg_item) -> bool {
        if item.iqty == 0 {
            return false;
        }

        if item.art_idx != 0 {
            return false;
        }

        if item.uncursable {
            return false;
        }

        item.cursed
    }

    fn next_value(seed: &mut u64, modulus: u64) -> i32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed % modulus) as i32
    }

    #[test]
    fn stat_modifiers_match_the_donor_on_30000_inputs() {
        let mut seed = 0x9e3779b97f4a7c15;
        for case in 0..30_000 {
            let mut initial = [0; BI_MAX as usize];
            for value in &mut initial {
                *value = next_value(&mut seed, 2001) - 1000;
            }
            initial[BI_ISGORGED as usize] = next_value(&mut seed, 3) - 1;
            initial[BI_DEX_INDEX as usize] = next_value(&mut seed, 38);
            initial[BI_STR_INDEX as usize] = next_value(&mut seed, 38);

            let mut expected = initial;
            let expected_read = Cell::new(None);
            let expected_hold = donor_stat_modifiers(Traits(&mut expected), |index| {
                assert!(expected_read.replace(Some(index)).is_none());
                HOLD[index]
            });

            let mut actual = initial;
            let actual_read = Cell::new(None);
            let mut traits = Traits(&mut actual);
            let actual_hold = crate::track_r::stat_modifiers(
                StatModifiers::from_values(|index| traits[index]),
                |write| traits.apply_write(write),
                |index| {
                    assert!(actual_read.replace(Some(index)).is_none());
                    HOLD[index]
                },
            );
            assert_eq!(actual_hold, expected_hold, "case {case}");
            assert_eq!(actual_read.get(), expected_read.get(), "case {case}");
            assert_eq!(actual, expected, "case {case}");
        }
    }

    #[test]
    fn stat_modifiers_bind_the_donor_traits_and_write_around_the_hold_read() {
        #[derive(Debug, PartialEq, Eq)]
        enum Event {
            Write(Write),
            Hold(usize),
        }

        let events = RefCell::new(Vec::new());
        let hold = crate::track_r::stat_modifiers(
            StatModifiers::from_values(|index| match index {
                BI_ISGORGED => -7,
                BI_DEX_INDEX => 15,
                BI_STR_INDEX => 24,
                _ => panic!("unexpected trait read {index}"),
            }),
            |write| events.borrow_mut().push(Event::Write(write)),
            |index| {
                events.borrow_mut().push(Event::Hold(index));
                71
            },
        );

        assert_eq!(hold, 71);
        assert_eq!(
            events.into_inner(),
            [
                Event::Write(Write::Add(BI_SPEED, -10)),
                Event::Write(Write::Add(BI_ARMOR, 2)),
                Event::Write(Write::Add(BI_TODAM, 5)),
                Event::Write(Write::Add(BI_TOHIT, 3)),
                Event::Write(Write::Add(BI_TOHIT, 4)),
                Event::Hold(24),
                Event::Write(Write::Add(BI_DIG, 45)),
            ],
        );
    }

    #[test]
    fn main_weapon_matches_the_donor_on_30000_inputs() {
        let mut seed = 0xc13fa9a902a6328f;
        let mut expected = BorgState::default();
        let mut actual = BorgState::default();
        expected.items.items = vec![blank_item(); 4];
        actual.items.items = expected.items.items.clone();
        expected.borg.trait_ = vec![0; BI_MAX as usize];
        actual.borg.trait_ = expected.borg.trait_.clone();
        let wield = 2;

        for case in 0..30_000 {
            let mut initial = [0; BI_MAX as usize];
            for value in &mut initial {
                *value = next_value(&mut seed, 2001) - 1000;
            }
            let mut item = blank_item();
            item.iqty = next_value(&mut seed, 4) as u8;
            item.weight = (next_value(&mut seed, 1200) - 100) as i16;
            item.dd = next_value(&mut seed, 14) as u8;
            item.ds = next_value(&mut seed, 21) as u8;
            item.to_h = (next_value(&mut seed, 201) - 100) as i16;
            item.to_d = (next_value(&mut seed, 201) - 100) as i16;
            item.ident = next_value(&mut seed, 2) != 0;
            item.art_idx = next_value(&mut seed, 3) as u8;
            item.uncursable = next_value(&mut seed, 2) != 0;
            item.cursed = next_value(&mut seed, 2) != 0;
            item.sval = next_value(&mut seed, 255) as u8;
            item.modifiers[0] = 17;
            item.flags[0] = 31;
            // Sample on both sides of and exactly at the weight threshold.
            let hold = i32::from(item.weight) / 10 + next_value(&mut seed, 5) - 2;
            let initial_blows = next_value(&mut seed, 12);

            expected.borg.trait_.clone_from_slice(&initial);
            actual.borg.trait_.clone_from_slice(&initial);
            expected.items.items[wield as usize] = item;
            actual.items.items[wield as usize] = item;

            let expected_read = Cell::new(None);
            let actual_read = Cell::new(None);
            let observe = |observation: &Cell<_>, st: &BorgState, weapon: &borg_item| {
                let snapshot = (
                    std::array::from_fn::<_, { BI_MAX as usize }, _>(|index| st.borg.trait_[index]),
                    *weapon,
                );
                assert!(observation.replace(Some(snapshot)).is_none());
                initial_blows
            };
            let expected_weapon = donor_main_weapon(&mut expected, wield, hold, |st, weapon| {
                observe(&expected_read, st, weapon)
            });
            let actual_weapon = notice_main_weapon(&mut actual, wield, hold, |st, weapon| {
                observe(&actual_read, st, weapon)
            });
            assert!(actual_read.get() == expected_read.get(), "blows read in case {case}");
            assert!(actual_weapon == expected_weapon, "returned weapon in case {case}");
            assert!(actual.items.items == expected.items.items, "equipment in case {case}");
            assert_eq!(actual.borg.trait_, expected.borg.trait_, "traits in case {case}");
        }
    }

    #[test]
    fn prefix_pref_matches_the_enum() {
        assert_eq!(PREFIX_PREF[BI_STR as usize], b"str");
        assert_eq!(PREFIX_PREF[BI_CON_INDEX as usize], b"con index");
        assert_eq!(PREFIX_PREF[BI_SFRACT as usize], b"free action with swap");
        assert_eq!(PREFIX_PREF[BI_ISFIXALL as usize], b"is fixall");
        assert_eq!(PREFIX_PREF[BI_WHERE_CURSED as usize], b"where cursed");
        assert_eq!(PREFIX_PREF[BI_CRSUNKNO as usize], b"unknown curse");
        let poison: &[u8] = if crate::track_r::PATCHED_V17 { b"wep brand poison2" } else { b"wep brand poison" };
        assert_eq!(PREFIX_PREF[BI_WB_POIS as usize], poison);
        assert_eq!(PREFIX_PREF[BI_PREP_BIG_FIGHT as usize], b"prep big fight");
    }

    #[test]
    fn blows_table_ends_as_in_c() {
        assert_eq!(BORG_BLOWS_TABLE[11][11], 15);
    }
}
