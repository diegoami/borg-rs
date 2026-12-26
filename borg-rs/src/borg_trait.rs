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

use crate::borg_home_notice::HomeState;
use core::ops::{Index, IndexMut};

use crate::borg_item_use::borg_equips_item_as;
use crate::borg_item_use::borg_activate_failure_as;
use crate::borg_item_use::borg_equips_ring_as;
use crate::borg_item_id::borg_item_note_needs_id_as;
use crate::borg_magic::borg_spell_legal_as;
use crate::borg_magic::borg_spell_legal_fail_as;
use crate::borg_home_notice::borg_notice_home_as;
use crate::borg_item::{borg_item_weight, inven_wield, quiver_end, quiver_start};
use crate::borg_item_analyze::borg_obj_has_effect;
use crate::borg_item_wear::borg_is_ammo;
use crate::borg_magic::{
    borg_cheat_spells_into, borg_get_book_num, borg_spell_stat,
};
use crate::borg::Borg;
use crate::borg_danger::Me;
use crate::borg_trait_swap::{borg_notice_armour_swap, borg_notice_weapon_swap, TraitSwapState};
use crate::borg_headers::borg_h::{
    BORG_ENCHANT_LIMIT, BORG_USES_SWAPS,
};
use crate::borg_headers::borg_item_h::*;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_effects_h::{EF_CRUNCH, EF_CURE, EF_NOURISH, EF_TIMED_INC};
use crate::headers::list_elements_h::{
    ELEM_ACID, ELEM_CHAOS, ELEM_COLD, ELEM_DARK, ELEM_DISEN, ELEM_ELEC, ELEM_FIRE, ELEM_LIGHT,
    ELEM_NETHER, ELEM_NEXUS, ELEM_POIS, ELEM_SHARD, ELEM_SOUND,
};
use crate::headers::list_mon_race_flags_h::{
    RF_ANIMAL, RF_DEMON, RF_DRAGON, RF_EVIL, RF_GIANT, RF_ORC, RF_TROLL, RF_UNDEAD,
};
use crate::headers::list_object_flags_h::*;
use crate::headers::list_object_modifiers_h::{
    OBJ_MOD_BLOWS, OBJ_MOD_DAM_RED, OBJ_MOD_INFRA, OBJ_MOD_LIGHT, OBJ_MOD_MIGHT, OBJ_MOD_MOVES,
    OBJ_MOD_SEARCH, OBJ_MOD_SHOTS, OBJ_MOD_SPEED, OBJ_MOD_STEALTH, OBJ_MOD_TUNNEL,
};
use crate::headers::list_options_h::OPT_birth_percent_damage;
use crate::headers::list_player_flags_h::{PF_BLESS_WEAPON, PF_BRAVERY_30, PF_FAST_SHOT};
use crate::headers::list_player_timed_h::*;
use crate::headers::list_stats_h::{
    OBJ_MOD_CON, OBJ_MOD_DEX, OBJ_MOD_INT, OBJ_MOD_STR, OBJ_MOD_WIS, STAT_CON, STAT_DEX,
    STAT_INT, STAT_STR, STAT_WIS,
};
use crate::headers::list_tvals_h::*;
use crate::headers::player_h::{
    SKILL_DEVICE, SKILL_DIGGING, SKILL_DISARM_MAGIC, SKILL_DISARM_PHYS, SKILL_SAVE,
    SKILL_SEARCH, SKILL_STEALTH, SKILL_TO_HIT_BOW, SKILL_TO_HIT_MELEE, SKILL_TO_HIT_THROW,
    STAT_MAX,
};
use crate::state::BorgState;

const CLASS_NECROMANCER: i32 = 4;

/// `BORG_DIG` (borg-flow.h): the digging skill below which a digger is
/// not worth carrying.
const BORG_DIG: i32 = 10;

/// The globals of borg-trait.c (`st.traits`).
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct TraitState {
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
    /// Equipment light before applying the Necromancer minimum.
    pub equipment_light: i32,
    /// `borg_game_ratio`: the ratio of Borg time to game time
    pub game_ratio: i16,
}

/// MAJOR HACK copied in because it is static in the main code
/// (`borg_adj_mag_mana`).
const BORG_ADJ_MAG_MANA: [i32; 38] = [
    0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200,
    225, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 800, 800, 800, 800,
];

/// `borg_adj_dex_ta`
const BORG_ADJ_DEX_TA: [i32; 38] = [
    -4, -3, -2, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 4, 5, 6, 7, 8, 9, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

/// Stat Table (STR) -- bonus to dam (`borg_adj_str_td`)
pub const BORG_ADJ_STR_TD: [i32; 38] = [
    -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 5, 5, 6, 7, 8, 9, 10,
    11, 12, 13, 14, 15, 16, 18, 20,
];

/// Stat Table (DEX) -- bonus to hit (`borg_adj_dex_th`)
pub const BORG_ADJ_DEX_TH: [i32; 38] = [
    -3, -2, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 6, 7, 8, 9, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

/// Stat Table (STR) -- bonus to hit (`borg_adj_str_th`)
const BORG_ADJ_STR_TH: [i32; 38] = [
    -3, -2, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4, 5, 6, 7, 8, 9,
    10, 11, 12, 13, 14, 15, 15, 15,
];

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

/// `borg_adj_str_dig`
const BORG_ADJ_STR_DIG: [i32; 38] = [
    0, 0, 1, 2, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 10, 12, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60,
    65, 70, 75, 80, 85, 90, 95, 100, 100, 100,
];

/// `borg_adj_wis_sav`
const BORG_ADJ_WIS_SAV: [i32; 38] = [
    0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15, 16, 17, 18, 19,
];

/// `borg_adj_str_wgt`
const BORG_ADJ_STR_WGT: [i32; 38] = [
    5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 22, 24, 26, 28, 30, 30, 30, 30, 30,
    30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
];

/// `borg_adj_con_mhp`
const BORG_ADJ_CON_MHP: [i32; 38] = [
    -250, -150, -100, -75, -50, -25, -10, -5, 0, 5, 10, 25, 50, 75, 100, 150, 175, 200, 225, 250,
    275, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 900, 1000, 1100, 1250, 1250, 1250,
];

/// Stat Table (INT/WIS) -- Minimum failure rate (percentage)
/// (`borg_adj_mag_fail`)
const BORG_ADJ_MAG_FAIL: [i32; 38] = [
    99, 99, 99, 99, 99, 50, 30, 20, 15, 12, 11, 10, 9, 8, 7, 6, 6, 5, 5, 5, 4, 4, 4, 4, 3, 3, 2, 2,
    2, 2, 1, 1, 1, 1, 1, 0, 0, 0,
];

/// Stat Table (INT/WIS) -- failure rate adjustment (`borg_adj_mag_stat`)
const BORG_ADJ_MAG_STAT: [i32; 38] = [
    -5, -4, -3, -3, -2, -1, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 18, 21, 24,
    27, 30, 33, 36, 39, 42, 45, 48, 51, 54, 57,
];

/// The weak (x2) brand traits' names. The vanilla build keeps the stock
/// reading of brands (carry 0153), which lands on these five traits, and so
/// keeps the stock Borg's names for them: the stock `borg.txt` of Angband
/// `c14fa18b0` names them in its dynamic formulas (#496).
const fn wb_name(stock: &'static [u8], patched: &'static [u8]) -> &'static [u8] {
    if cfg!(feature = "vanilla-angband") { stock } else { patched }
}
const WB_ACID2: &[u8] = wb_name(b"wep brand acid", b"wep brand acid2");
const WB_ELEC2: &[u8] = wb_name(b"wep brand elec", b"wep brand elec2");
const WB_FIRE2: &[u8] = wb_name(b"wep brand fire", b"wep brand fire2");
const WB_COLD2: &[u8] = wb_name(b"wep brand cold", b"wep brand cold2");
const WB_POIS2: &[u8] = wb_name(b"wep brand poison", b"wep brand poison2");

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
    WB_ACID2,
    WB_ELEC2,
    WB_FIRE2,
    WB_COLD2,
    WB_POIS2,
    b"wep brand acid3",
    b"wep brand elec3",
    b"wep brand fire3",
    b"wep brand cold3",
    b"wep brand poison3",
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
];

/// The name of trait `i` (`prefix_pref[i]`); panics for `i >= BI_MAX`
/// (C's NULL end entry).
pub fn trait_name(i: usize) -> &'static [u8] {
    PREFIX_PREF[i]
}

/// The Borg's equipment and pack and the records computed from them
/// (Track O, O4): the player record with its traits (`borg.trait`, `has`,
/// `activation`, ...), the swap weapon and armour, and the trait flags.
/// `borg_notice` computes into a kit; the live refresh moves the live
/// records into one ([`Kit::take`]) and back ([`Kit::put`]), so nothing
/// reads the live records while they are recomputed; a trial computes on a
/// copy with a candidate loadout and leaves the live inventory alone.
#[derive(Clone)]
pub(crate) struct Kit {
    pub borg: Borg,
    pub items: Vec<borg_item>,
    pub trait_swap: TraitSwapState,
    pub traits: TraitState,
    /// What the home notice found (`borg_notice_home`): the notice and the
    /// preparedness compute it with the loadout's traits.
    pub home: HomeState,
}

impl Kit {
    /// Move the live records out of the state (it keeps empty ones).
    pub(crate) fn take(st: &mut BorgState) -> Kit {
        Kit {
            borg: std::mem::take(&mut st.borg),
            items: std::mem::take(&mut st.items.items),
            trait_swap: std::mem::take(&mut st.trait_swap),
            traits: std::mem::take(&mut st.traits),
            home: std::mem::take(&mut st.home),
        }
    }

    /// Move the records back into the state.
    pub(crate) fn put(self, st: &mut BorgState) {
        st.borg = self.borg;
        st.items.items = self.items;
        st.trait_swap = self.trait_swap;
        st.traits = self.traits;
        st.home = self.home;
    }

    /// A copy of the live records, to examine a candidate loadout.
    pub(crate) fn copy_of(st: &BorgState) -> Kit {
        Kit {
            borg: st.borg.clone(),
            items: st.items.items.clone(),
            trait_swap: st.trait_swap.clone(),
            traits: st.traits.clone(),
            home: st.home.clone(),
        }
    }

    /// The kit as the Borg's own records, for the functions that read them.
    pub(crate) fn me(&self) -> Me<'_> {
        Me::new(&self.borg, &self.traits, &self.items, &self.trait_swap, &self.home)
    }

    /// The records a trial starts from: the live ones, with the loadout an
    /// earlier trial left (`last`) where the donor's live records would
    /// still hold it (the traits it computed, the swap traits, the trait
    /// globals and the home counts). The items are the live ones: the
    /// donor restored them after each trial.
    pub(crate) fn effective(st: &BorgState, last: Option<&Kit>) -> Kit {
        let mut kit = Kit::copy_of(st);
        if let Some(l) = last {
            kit.borg.trait_.clone_from(&l.borg.trait_);
            kit.borg.has.clone_from(&l.borg.has);
            kit.borg.activation.clone_from(&l.borg.activation);
            kit.borg.amt_book = l.borg.amt_book;
            kit.borg.need_statgain = l.borg.need_statgain;
            kit.borg.amt_statgain = l.borg.amt_statgain;
            kit.trait_swap.clone_from(&l.trait_swap);
            kit.traits.clone_from(&l.traits);
            kit.home.clone_from(&l.home);
        }
        kit
    }

    /// Leave this trial's loadout in the live records (not the items): the
    /// donor left a trial's traits there when it returned without a
    /// restoring notice, until the next think's notice.
    pub(crate) fn leave(self, st: &mut BorgState) {
        st.borg.trait_ = self.borg.trait_;
        st.borg.has = self.borg.has;
        st.borg.activation = self.borg.activation;
        st.borg.amt_book = self.borg.amt_book;
        st.borg.need_statgain = self.borg.need_statgain;
        st.borg.amt_statgain = self.borg.amt_statgain;
        st.trait_swap = self.trait_swap;
        st.traits = self.traits;
        st.home = self.home;
    }

    /// The view the donor's code read after a trial: the trial's loadout
    /// (`last`) or the live records.
    pub(crate) fn view<'a>(st: &'a BorgState, last: &'a Option<Kit>) -> Me<'a> {
        match last {
            // The donor's live records held the trial's traits, but its live
            // inventory was restored after the trial: the live items, not the
            // candidate's.
            Some(k) => Me::new(&k.borg, &k.traits, &st.items.items, &k.trait_swap, &k.home),
            None => Me::of(st),
        }
    }

    /// A trial's `borg_notice` on a candidate loadout. When it cheats the
    /// spells (`do_spell`), the book locations it finds go to the live
    /// record, as the donor's did: no restoring notice recomputes them.
    pub(crate) fn notice(&mut self, st: &mut BorgState, notice_swap: bool) {
        let cheat = st.think.do_spell;
        borg_notice_into(st, self, notice_swap);
        if cheat {
            st.borg.book_idx = self.borg.book_idx;
        }
        keep_player_marks(st, self);
    }

    /// A trial's `borg_power` on a candidate loadout (its home counts go
    /// into the loadout; `ready_morgoth` and the preparedness buffer into
    /// the live state, as the donor's did).
    pub(crate) fn power(&mut self, st: &mut BorgState) -> i32 {
        let (me, home) = self.split();
        crate::borg_power::borg_power_as(st, &me, home)
    }

    /// The view and the home counts, to compute the home counts from the
    /// loadout.
    pub(crate) fn split(&mut self) -> (Me<'_>, &mut HomeState) {
        (Me::new(&self.borg, &self.traits, &self.items, &self.trait_swap, &crate::borg_danger::NO_HOME), &mut self.home)
    }
}

/// A sequence of trials on candidate loadouts (Track O, O4), for the trial
/// code whose item changes are interleaved (the store trials): `items` is
/// the inventory as the donor's live one was during the trials (the
/// donor's code writes it instead of the live inventory), `last` the
/// loadout of the last notice (what the donor's live records held). The
/// live inventory goes back at the end, with the marks the donor's restores
/// left on it (borg-rs#264, kept for the store trials: borg-rs#462).
pub(crate) struct Trials {
    pub items: Vec<crate::borg_item::BorgItem>,
    pub last: Option<Kit>,
    /// The home counts as the donor's live ones were: a trial's notice and
    /// power (preparedness) and the home notices of the trial code write
    /// them.
    pub home: crate::borg_home_notice::HomeState,
}

impl Trials {
    /// The trials start from the live inventory and home counts (kitcheck
    /// shows that the trial code reads them and the traits only through
    /// `view` and `home`).
    pub(crate) fn new(st: &BorgState) -> Trials {
        Trials { items: st.items.items.clone(), last: None, home: st.home.clone() }
    }

    /// The Borg's records as the donor's code read them during the trials.
    pub(crate) fn view<'a>(&'a self, st: &'a BorgState) -> Me<'a> {
        match &self.last {
            Some(k) => Me::new(&k.borg, &k.traits, &self.items, &k.trait_swap, &self.home),
            None => Me::new(&st.borg, &st.traits, &self.items, &st.trait_swap, &self.home),
        }
    }

    /// `&borg_items[i]` on the trials' inventory.
    pub(crate) fn item_mut(&mut self, i: i32) -> &mut crate::borg_item::BorgItem {
        &mut self.items[i as usize]
    }

    /// The home counts as the donor's code read them during the trials.
    pub(crate) fn home(&self) -> &crate::borg_home_notice::HomeState {
        &self.home
    }

    /// `borg_notice` on the trial's inventory.
    pub(crate) fn notice(&mut self, st: &mut BorgState, notice_swap: bool) {
        let mut kit = Kit::effective(st, self.last.as_ref());
        kit.items.clone_from(&self.items);
        kit.home.clone_from(&self.home);
        kit.notice(st, notice_swap);
        // The notice writes the equipment records it examines (the
        // "net-zero armour" hack, the bare-hands reset of an empty or
        // cursed weapon and bow); the donor's notice wrote the live ones.
        self.items.clone_from(&kit.items);
        self.home.clone_from(&kit.home);
        self.last = Some(kit);
    }

    /// `borg_power` after the trial's notice.
    pub(crate) fn power(&mut self, st: &mut BorgState) -> i32 {
        match &mut self.last {
            Some(k) => {
                let p = k.power(st);
                self.home.clone_from(&k.home);
                p
            }
            None => {
                let mut kit = Kit::copy_of(st);
                kit.items.clone_from(&self.items);
                kit.home.clone_from(&self.home);
                let p = kit.power(st);
                self.home = kit.home;
                p
            }
        }
    }

    /// `borg_notice_home` in the trial code: the home as the donor's code
    /// saw it, examined with the trial's records.
    pub(crate) fn notice_home(&mut self, st: &BorgState, in_item: Option<&crate::borg_item::BorgItem>, no_items: bool) {
        let mut home = std::mem::take(&mut self.home);
        crate::borg_home_notice::borg_notice_home_as(st, &self.view(st), &mut home, in_item, no_items);
        self.home = home;
    }

    /// The donor's restoring notice, on the trials' inventory and home
    /// counts: its records become the live ones (see [`restoring_refresh`]).
    pub(crate) fn end(&mut self, st: &mut BorgState) {
        let kit = restoring_refresh(st, self.last.as_ref(), Some((&self.items, &self.home)));
        self.items = kit.items;
        self.home = kit.home;
        self.last = None;
    }

    /// The end of the trial code: the inventory and the home counts take
    /// what the donor's code left in them, and the live records the last
    /// trial's traits when the donor's code returned without a restoring
    /// notice.
    pub(crate) fn finish(mut self, st: &mut BorgState) {
        st.items.items = std::mem::take(&mut self.items);
        leave_trials(st, &mut self.last);
        st.home = self.home;
    }
}

/// What `borg_notice`'s player part (`borg_notice_player`) writes into the
/// Borg record besides the trait arrays: the recall countdown, the
/// temporary effects and the see-invisible timer, each refreshed from the
/// game only in some states. The donor's notice wrote them into the live
/// record, so a trial's notice, made on a copy, hands them back.
fn keep_player_marks(st: &mut BorgState, trial: &Kit) {
    st.borg.goal.recall_in(trial.borg.goal.recalling);
    st.borg.temp = trial.borg.temp;
    st.borg.see_inv = trial.borg.see_inv;
}

/// The donor's restoring notice (Track O, O4): `borg_notice` on the live
/// records as the donor's were after the trials (the last trial's loadout,
/// `last`, see [`Kit::effective`]) and on the inventory and home counts it
/// examined (`at`, or the live ones). Its records become the live Borg
/// record, swap traits and trait globals: the traits, `has`, activations
/// and counts it recomputed, the player fields it refreshes (the recall
/// countdown, the temporary effects, the see-invisible timer) and, when a
/// spell refresh was pending (`do_spell`, which it clears), the book
/// locations. The returned loadout holds the inventory with the notice's
/// equipment writes (the "net-zero armour" hack, the bare-hands reset of an
/// empty or cursed weapon and bow) and the home counts (the last
/// trial's, or from max depth 99 recomputed by the notice), for the caller
/// to keep where the donor's live ones were.
fn restoring_refresh(
    st: &mut BorgState,
    last: Option<&Kit>,
    at: Option<(&Vec<crate::borg_item::BorgItem>, &crate::borg_home_notice::HomeState)>,
) -> Kit {
    let mut kit = Kit::effective(st, last);
    if let Some((items, home)) = at {
        kit.items.clone_from(items);
        kit.home.clone_from(home);
    }
    kit.notice(st, true);
    st.borg.clone_from(&kit.borg);
    st.trait_swap.clone_from(&kit.trait_swap);
    st.traits.clone_from(&kit.traits);
    kit
}

/// The end of a sequence of trials, where the donor's restoring notice
/// recomputed the live records from the live inventory
/// ([`restoring_refresh`]): the live inventory takes the notice's equipment
/// writes, the home counts are the notice's, and the last trial's loadout
/// is dropped.
pub(crate) fn end_trials(st: &mut BorgState, last: &mut Option<Kit>, what: &str) {
    let kit = restoring_refresh(st, last.as_ref(), None);
    st.items.items = kit.items;
    st.home = kit.home;
    let _ = what;
    *last = None;
}

/// The donor returned after trials without a restoring notice: its live
/// records kept the last trial's traits until the next think's notice.
pub(crate) fn leave_trials(st: &mut BorgState, last: &mut Option<Kit>) {
    if let Some(k) = last.take() {
        k.leave(st);
    }
}

/// `borg.trait` indexed by the `BI_*` constants.
struct Traits<'a>(&'a mut [i32]);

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

/// `borg.trait[i]` as `me` records it.
fn tm(me: &Me, i: u32) -> i32 {
    me.borg.trait_[i as usize]
}

/// `of_has(flags, flag)`
fn of_has(flags: &[u8], flag: u32) -> bool {
    crate::knowledge::flag_has(flags, flag as i32)
}

/// `borg_equips_item(act_<name>, false)`
macro_rules! equips {
    ($st:expr, $kit:expr, $act:ident) => {{
        let a = $st.act.$act;
        borg_equips_item_as( &$kit.me(), a, false)
    }};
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

/// The rod svals `borg_notice_inventory` compares (copied, so the state
/// can be borrowed mutably for `borg_activate_failure` in between).
struct RodSvals {
    recall: i32,
    detection: i32,
    illumination: i32,
    speed: i32,
    tele_other: i32,
    mapping: i32,
    healing: i32,
    light: i32,
    fire_bolt: i32,
    elec_bolt: i32,
    cold_bolt: i32,
    acid_bolt: i32,
    drain_life: i32,
    fire_ball: i32,
    elec_ball: i32,
    cold_ball: i32,
    acid_ball: i32,
}

/// Allocate the trait arrays (`borg_trait_init`).
pub fn borg_trait_init(st: &mut BorgState) {
    borg_trait_free(st);

    let z = crate::knowledge::z_info();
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

    #[test]
    fn prefix_pref_matches_the_enum() {
        assert_eq!(PREFIX_PREF[BI_STR as usize], b"str");
        assert_eq!(PREFIX_PREF[BI_CON_INDEX as usize], b"con index");
        assert_eq!(PREFIX_PREF[BI_SFRACT as usize], b"free action with swap");
        assert_eq!(PREFIX_PREF[BI_ISFIXALL as usize], b"is fixall");
        assert_eq!(PREFIX_PREF[BI_WHERE_CURSED as usize], b"where cursed");
        assert_eq!(PREFIX_PREF[BI_CRSUNKNO as usize], b"unknown curse");
        // Weapon brands (patched carry 0153): weak (x2) and strong (x3) apart.
        // The vanilla build keeps the stock names for the weak ones (#496).
        let x2 = if cfg!(feature = "vanilla-angband") { "" } else { "2" };
        for (bi, name) in [
            (BI_WB_ACID2, format!("acid{x2}")), (BI_WB_ELEC2, format!("elec{x2}")), (BI_WB_FIRE2, format!("fire{x2}")),
            (BI_WB_COLD2, format!("cold{x2}")), (BI_WB_POIS2, format!("poison{x2}")),
            (BI_WB_ACID3, "acid3".into()), (BI_WB_ELEC3, "elec3".into()), (BI_WB_FIRE3, "fire3".into()),
            (BI_WB_COLD3, "cold3".into()), (BI_WB_POIS3, "poison3".into()),
        ] {
            assert_eq!(PREFIX_PREF[bi as usize], format!("wep brand {name}").as_bytes());
        }
        assert_eq!(PREFIX_PREF[BI_APHASE as usize], b"amt phase");
        assert_eq!(PREFIX_PREF[BI_PREP_BIG_FIGHT as usize], b"prep big fight");
    }

    /// The weapon-brand traits a Dagger holds when it carries exactly the
    /// game's brand `brand` (an index of brand.txt's table; `None` for an
    /// unbranded dagger), after the production `borg_notice` (the fixture of
    /// patched-borg-c carry 0153, `tools/brand-scenario.c`, official
    /// `d6649b9`). The traits are named by the Borg's own trait names.
    fn dagger_brand_traits(brand: Option<usize>) -> Vec<&'static str> {
        use crate::headers::list_tvals_h::TV_SWORD;
        let mut st = crate::test_state::warrior_in_a_room();
        let mut dagger = crate::borg_item::blank_item();
        dagger.iqty = 1;
        dagger.tval = TV_SWORD as u8;
        dagger.dd = 1;
        dagger.ds = 4;
        dagger.weight = 12;
        if let Some(i) = brand {
            dagger.set_brand(crate::borg_types::BrandIdx(i));
        }
        st.items.items[crate::borg_item::inven_wield() as usize] = dagger;
        crate::test_state::snapshot(&mut st);
        crate::test_state::think_before_dungeon(&mut st);
        PREFIX_PREF
            .iter()
            .enumerate()
            .filter(|(i, name)| name.starts_with(b"wep brand ") && st.borg.trait_[*i] != 0)
            .map(|(_, name)| std::str::from_utf8(name).unwrap())
            .collect()
    }

    /// The trait name the game's brand `i` should give: its element (the
    /// resist flag of brand.txt's entry) and multiplier.
    fn expected_brand_trait(i: usize) -> String {
        use crate::headers::list_mon_race_flags_h::{RF_IM_ACID, RF_IM_COLD, RF_IM_ELEC, RF_IM_FIRE, RF_IM_POIS};
        let (resist, _, multiplier) = crate::knowledge::brand_resist_vuln_multiplier(i);
        let element = [(RF_IM_ACID, "acid"), (RF_IM_ELEC, "elec"), (RF_IM_FIRE, "fire"), (RF_IM_COLD, "cold"), (RF_IM_POIS, "poison")]
            .into_iter()
            .find(|(f, _)| *f as i32 == resist)
            .unwrap()
            .1;
        format!("wep brand {element}{multiplier}")
    }

    /// 0153, decision level, unrestricted configuration (the Rust Borg has
    /// no munchkin or Lunal mode: both were removed, borg-rs#60, so those
    /// profiles of the C fixture are unreachable here). Case 0 is the
    /// unbranded control, cases 1 to 10 the game's ten brands; before the
    /// carry ten of eleven misread (the C record: 40 of 44 over four
    /// profiles), after it all eleven are right.
    #[cfg(not(feature = "vanilla-angband"))]
    #[test]
    fn a_dagger_with_one_brand_holds_exactly_that_brand_trait() {
        let _table = crate::test_state::warrior_in_a_room();
        assert_eq!(dagger_brand_traits(None), Vec::<&str>::new());
        for i in 1..usize::from(crate::knowledge::z_info().brand_max) {
            assert_eq!(dagger_brand_traits(Some(i)), vec![expected_brand_trait(i).as_str()], "game brand {i}");
        }
    }

    /// The vanilla build keeps the stock reading: every brand lands on the
    /// trait of the element enumeration's index, for no brand at all or one
    /// of the first five, whatever it is (the defect `d6649b9` fixes).
    #[cfg(feature = "vanilla-angband")]
    #[test]
    fn the_stock_borg_reads_brands_through_the_element_enumeration() {
        let _table = crate::test_state::warrior_in_a_room();
        assert_eq!(dagger_brand_traits(None), Vec::<&str>::new());
        // Brand 1 (weak poison) is read as element 1, lightning
        // (under the stock Borg's name for that trait, #496)
        assert_eq!(dagger_brand_traits(Some(1)), vec!["wep brand elec"]);
        // Brand 5 (weak acid) is not read at all
        assert_eq!(dagger_brand_traits(Some(5)), Vec::<&str>::new());
    }

    #[test]
    fn the_brand_table_is_the_games() {
        // test_state's brand table against brand.txt, which lists the
        // brands strongest first; the game numbers them from the end
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../angband/lib/gamedata/brand.txt")).unwrap();
        let mut entries: Vec<(String, i32)> = Vec::new();
        for line in text.lines() {
            if line.starts_with("code:") {
                entries.push((String::new(), 0));
            } else if let Some(v) = line.strip_prefix("resist-flag:") {
                entries.last_mut().unwrap().0 = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("multiplier:") {
                entries.last_mut().unwrap().1 = v.trim().parse().unwrap();
            }
        }
        entries.reverse();
        let table = crate::test_state::brands();
        assert_eq!(table.len(), entries.len() + 1);
        for (i, (flag, mult)) in entries.iter().enumerate() {
            let (resist, _, multiplier) = table[i + 1];
            let want = match flag.as_str() {
                "IM_ACID" => crate::headers::list_mon_race_flags_h::RF_IM_ACID,
                "IM_ELEC" => crate::headers::list_mon_race_flags_h::RF_IM_ELEC,
                "IM_FIRE" => crate::headers::list_mon_race_flags_h::RF_IM_FIRE,
                "IM_COLD" => crate::headers::list_mon_race_flags_h::RF_IM_COLD,
                "IM_POIS" => crate::headers::list_mon_race_flags_h::RF_IM_POIS,
                other => panic!("unknown resist flag {other}"),
            };
            assert_eq!((resist, multiplier), (want as i32, *mult), "brand {}", i + 1);
        }
    }

    /// After a trial, the donor's live records held the trial's traits
    /// but its inventory was the restored one: the view the trial code reads
    /// between trials is the trial's records with the live items (review
    /// of O4-O6, finding 1).
    #[test]
    fn the_view_after_a_trial_has_its_traits_and_the_live_items() {
        let mut st = BorgState::default();
        st.items.items = vec![crate::borg_item::blank_item(); 3];
        st.items.items[1].sval = 7;
        st.borg.trait_ = vec![0; BI_MAX as usize];
        let mut trial = Kit::copy_of(&st);
        trial.items[1].sval = 9;
        trial.borg.trait_[BI_LIGHT as usize] = 3;
        let last = Some(trial);
        let view = Kit::view(&st, &last);
        assert_eq!(view.items[1].sval, 7);
        assert_eq!(view.borg.tr(BI_LIGHT), 3);
        let none = None;
        let live = Kit::view(&st, &none);
        assert_eq!((live.items[1].sval, live.borg.tr(BI_LIGHT)), (7, 0));
    }

    #[test]
    fn stat_tables_have_38_entries_ending_as_in_c() {
        assert_eq!(BORG_ADJ_MAG_MANA[37], 800);
        assert_eq!(BORG_ADJ_CON_MHP[0], -250);
        assert_eq!(BORG_ADJ_MAG_STAT[37], 57);
        assert_eq!(BORG_ADJ_STR_WGT[15], 20);
        assert_eq!(BORG_BLOWS_TABLE[11][11], 15);
    }
}

// The parts of this module (Track O2, O14).
mod borg_trait_equipment;
#[allow(unused_imports)]
pub use borg_trait_equipment::*;
mod borg_trait_inventory;
#[allow(unused_imports)]
pub use borg_trait_inventory::*;
mod borg_trait_notice;
#[allow(unused_imports)]
pub use borg_trait_notice::*;
