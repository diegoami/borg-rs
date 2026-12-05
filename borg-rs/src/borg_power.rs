//! Port of `borg-power.c`: the calculations to determine how powerful the
//! Borg thinks it is given the value arrays (`borg.trait`/`has`/`activation`).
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
//! Integer semantics: `value` is an `int32_t`. A C `value += x` with `x` a
//! `long` expression is done in i64 and truncated back (`add`/`sub`); with
//! `x` an `int` expression it is a wrapping i32 add (`addi`/`subi`).
//! Products are formed in the width C forms them (`int` products wrap,
//! `... * 100L` products are i64), and divisions are done after them in
//! that same width. The callers compare the results for ties (what-if
//! loops in wear/junk/store code), so the order of additions is kept too.

use crate::borg_formulas::borg_power_dynamic;
use crate::borg_item::borg_item_weight;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_magic::{borg_get_spell_entry, borg_spell_stat};
use crate::borg_headers::borg_h::{
    BORG_USES_DYNAMIC_CALCS, BORG_WORSHIPS_AC,
    BORG_WORSHIPS_DAMAGE, BORG_WORSHIPS_HP, BORG_WORSHIPS_MANA, BORG_WORSHIPS_SPEED,
};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_player_flags_h::PF_ZERO_FAIL;
use crate::headers::list_tvals_h::{TV_ARROW, TV_DIGGING, TV_POTION, TV_SCROLL};
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::equipment_details::{
    ArmorWeight, EquipmentCurses, EquipmentProtection,
    LowStrengthArmorWeights, ScoringClass,
};
use crate::track_r::inventory_power::{InventorySupplies, SupplyCounts, SupplyPlayer};
use crate::track_r::inventory_valuation::{
    BookPower, BookSpell, DiggerPower, Encumbrance, Enchantment, ImmediateUse, PackUtility, StatPower,
};
use crate::track_r::power::{
    AttributePower, CastingPower, ElementalProtection, EquipmentFlags, LauncherPower, MobilityPower, Resistances,
    SkillPower, WeaponModifiers, WeaponPower,
};
use crate::engine;

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;
const CLASS_ROGUE: i32 = 6;
const CLASS_RANGER: i32 = 7;
const CLASS_BLACKGUARD: i32 = 8;

/// `INVEN_WIELD + off` (`z_info->pack_size + off`): an equipment slot of
/// `borg_items`.
fn inven(off: usize) -> usize {
    usize::from(engine::z_info().pack_size) + off
}

pub(crate) const WIELD: usize = 0;
const BOW: usize = 1;
const BODY: usize = 6;
pub(crate) const OUTER: usize = 7;
const ARM: usize = 8;
const HEAD: usize = 9;
const HANDS: usize = 10;
const FEET: usize = 11;

/// `value += x` with `x` a C `long` expression.
fn add(value: i32, x: i64) -> i32 {
    (i64::from(value) + x) as i32
}

/// `value -= x` with `x` a C `long` expression.
#[cfg(test)]
fn sub(value: i32, x: i64) -> i32 {
    (i64::from(value) - x) as i32
}

/// `value += x` with `x` a C `int` expression.
#[cfg(test)]
fn addi(value: i32, x: i32) -> i32 {
    value.wrapping_add(x)
}

/// `value -= x` with `x` a C `int` expression.
#[cfg(test)]
fn subi(value: i32, x: i32) -> i32 {
    value.wrapping_sub(x)
}

/// `for (; k < lim && k < n; k++) value += each;` (`each` a C `long`
/// constant). `k` carries over, as C reuses it between loops.
#[cfg(test)]
fn count_up(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = add(*value, each);
        *k += 1;
    }
}

/// `for (; k < lim && k < n; k++) value -= each;`
#[cfg(test)]
fn count_down(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = sub(*value, each);
        *k += 1;
    }
}

fn weapon_inputs(st: &BorgState, item: &borg_item) -> WeaponPower {
    let tr = |i| st.borg.tr(i);
    WeaponPower {
        current_depth: tr(BI_CDEPTH),
        max_depth: tr(BI_MAXDEPTH),
        level: tr(BI_CLEVEL),
        max_level: tr(BI_MAXCLEVEL),
        unidentified: item.iqty != 0 && !item.ident,
        dice: item.dd,
        sides: item.ds,
        blows: tr(BI_BLOWS),
        player_hit: tr(BI_TOHIT),
        weapon_hit: i32::from(item.to_h),
        player_damage: tr(BI_TODAM),
        weapon_damage: i32::from(item.to_d),
        worships_damage: st.cfg(BORG_WORSHIPS_DAMAGE) != 0,
        modifiers: WeaponModifiers {
            slay_animal: tr(BI_WS_ANIMAL) != 0,
            slay_evil: tr(BI_WS_EVIL) != 0,
            slay_undead: tr(BI_WS_UNDEAD) != 0,
            slay_demon: tr(BI_WS_DEMON) != 0,
            slay_dragon: tr(BI_WS_DRAGON) != 0,
            slay_giant: tr(BI_WS_GIANT) != 0,
            slay_orc: tr(BI_WS_ORC) != 0,
            slay_troll: tr(BI_WS_TROLL) != 0,
            brand_acid: tr(BI_WB_ACID) != 0,
            brand_electricity: tr(BI_WB_ELEC) != 0,
            brand_fire: tr(BI_WB_FIRE) != 0,
            brand_cold: tr(BI_WB_COLD) != 0,
            kill_undead: tr(BI_WK_UNDEAD) != 0,
            kill_demon: tr(BI_WK_DEMON) != 0,
            kill_dragon: tr(BI_WK_DRAGON) != 0,
        },
        impact: tr(BI_W_IMPACT) != 0,
        heavy: tr(BI_HEAVYWEPON) != 0,
    }
}

fn launcher_inputs(st: &BorgState, item: &borg_item, hold: i32) -> LauncherPower {
    let tr = |i| st.borg.tr(i);
    LauncherPower {
        current_depth: tr(BI_CDEPTH),
        level: tr(BI_CLEVEL),
        max_level: tr(BI_MAXCLEVEL),
        unidentified: item.iqty != 0 && !item.ident,
        launcher_damage: i32::from(item.to_d),
        ammo_sides: tr(BI_AMMO_SIDES),
        ammo_power: tr(BI_AMMO_POWER),
        shots: tr(BI_SHOTS),
        worships_damage: st.cfg(BORG_WORSHIPS_DAMAGE) != 0,
        sling: i32::from(item.sval) == st.item_val.sv_sling,
        artifact: item.art_idx != 0,
        strength: tr(BI_STR),
        player_hit: tr(BI_TOHIT),
        launcher_hit: i32::from(item.to_h),
        fast_arrow_shots: tr(BI_FAST_SHOTS) != 0 && tr(BI_AMMO_TVAL) == TV_ARROW as i32,
        hold,
        weight: i32::from(item.weight),
    }
}

fn mobility_inputs(st: &BorgState) -> MobilityPower {
    let tr = |i| st.borg.tr(i);
    MobilityPower {
        necromancer: tr(BI_CLASS) == CLASS_NECROMANCER,
        light: tr(BI_LIGHT),
        moves: tr(BI_MOD_MOVES),
        damage_reduction: tr(BI_DAM_RED),
        speed: tr(BI_SPEED),
        worships_speed: st.cfg(BORG_WORSHIPS_SPEED) != 0,
    }
}

fn attribute_inputs(st: &BorgState) -> AttributePower {
    let tr = |i| st.borg.tr(i);
    let strength_index = tr(BI_STR_INDEX);
    let spell_stat = borg_spell_stat();
    let casting = (spell_stat >= 0).then(|| CastingPower {
        stat_index: tr(BI_STR_INDEX + spell_stat as u32),
        worships_mana: st.cfg(BORG_WORSHIPS_MANA) != 0,
        mana_adjustment: tr(BI_SP_ADJ),
        first_spell_chance: engine::spell_chance(0),
        zero_fail_chance: engine::player_has(PF_ZERO_FAIL).then(|| engine::spell_chance(0)),
    });

    AttributePower {
        strength_index,
        casting,
        dexterity_index: tr(BI_DEX_INDEX),
        constitution_index: tr(BI_CON_INDEX),
        hp_adjustment: tr(BI_HP_ADJ),
        worships_hp: st.cfg(BORG_WORSHIPS_HP) != 0,
        stat_modifiers: std::array::from_fn(|i| tr(BI_ASTR + i as u32)),
        skills: SkillPower {
            physical_disarm: tr(BI_DISP),
            magical_disarm: tr(BI_DISM),
            device: tr(BI_DEV),
            saving_throw: tr(BI_SAV),
            stealth: tr(BI_STL),
            search: tr(BI_SRCH),
            melee: tr(BI_THN),
            shooting: tr(BI_THB),
            throwing: tr(BI_THT),
            digging: tr(BI_DIG),
        },
    }
}

fn equipment_flags(st: &BorgState) -> EquipmentFlags {
    let tr = |i| st.borg.tr(i);
    let has = |i| tr(i) != 0;
    EquipmentFlags {
        max_depth: tr(BI_MAXDEPTH),
        max_level: tr(BI_MAXCLEVEL),
        speed: tr(BI_SPEED),
        warrior: tr(BI_CLASS) == CLASS_WARRIOR,
        mage: tr(BI_CLASS) == CLASS_MAGE,
        slow_digestion: has(BI_SDIG),
        hungry: has(BI_ISHUNGRY),
        weak: has(BI_ISWEAK),
        feather_fall: has(BI_FEATH),
        light: has(BI_LIGHT),
        telepathy: has(BI_ESP),
        see_invisible: has(BI_SINV),
        detects_invisible: has(BI_DINV),
        free_action: has(BI_FRACT),
        hold_life: has(BI_HLIFE),
        regeneration: has(BI_REG),
        immunities: ElementalProtection {
            cold: has(BI_ICOLD),
            electricity: has(BI_IELEC),
            acid: has(BI_IACID),
            fire: has(BI_IFIRE),
        },
        resistances: Resistances {
            elemental: ElementalProtection {
                cold: has(BI_RCOLD),
                electricity: has(BI_RELEC),
                acid: has(BI_RACID),
                fire: has(BI_RFIRE),
            },
            poison: has(BI_RPOIS),
            sound: has(BI_RSND),
            light: has(BI_RLITE),
            dark: has(BI_RDARK),
            chaos: has(BI_RKAOS),
            confusion: has(BI_RCONF),
            disenchantment: has(BI_RDIS),
            shards: has(BI_RSHRD),
            nexus: has(BI_RNXUS),
            blindness: has(BI_RBLIND),
            nether: has(BI_RNTHR),
            fear: has(BI_RFEAR),
        },
        sustains: [BI_SSTR, BI_SINT, BI_SWIS, BI_SDEX, BI_SCON].map(has),
    }
}

fn scoring_class(class: i32) -> ScoringClass {
    match class {
        CLASS_WARRIOR => ScoringClass::Warrior,
        CLASS_MAGE => ScoringClass::Mage,
        CLASS_DRUID => ScoringClass::Druid,
        CLASS_PRIEST => ScoringClass::Priest,
        CLASS_NECROMANCER => ScoringClass::Necromancer,
        CLASS_PALADIN => ScoringClass::Paladin,
        CLASS_ROGUE => ScoringClass::Rogue,
        CLASS_RANGER => ScoringClass::Ranger,
        CLASS_BLACKGUARD => ScoringClass::Blackguard,
        _ => ScoringClass::Other,
    }
}

pub(crate) fn armor_weight(st: &BorgState, slot: impl Fn(usize) -> usize) -> ArmorWeight {
    let tr = |i| st.borg.tr(i);
    let weight = |off| i32::from(borg_item_weight(&st.items.items[slot(off)]));
    let low_strength = (tr(BI_STR_INDEX) < 15).then(|| LowStrengthArmorWeights {
        body: weight(BODY),
        head: weight(HEAD),
        shield: weight(ARM),
        feet: weight(FEET),
    });
    // Compute the total armor weight
    let mut cur_wgt: i32 = 0;
    cur_wgt += weight(BODY);
    cur_wgt += weight(HEAD);
    cur_wgt += weight(ARM);
    cur_wgt += weight(OUTER);
    cur_wgt += weight(HANDS);
    cur_wgt += weight(FEET);

    // Determine the weight allowance
    let max_wgt = engine::class_spell_weight();

    let casts_spells = engine::class_total_spells() != 0;

    ArmorWeight {
        low_strength,
        total: cur_wgt,
        class_allowance: max_wgt,
        casts_spells,
        mana_adjustment: tr(BI_SP_ADJ),
    }
}

/// Helper function -- calculate "power" of equipment.
pub(crate) fn borg_power_equipment(st: &BorgState) -> i32 {
    let tr = |i: u32| st.borg.tr(i);
    let cfg = |i: u32| st.cfg(i) != 0;
    let items = &st.items.items;

    let hold = engine::adj_str_hold(tr(BI_STR_INDEX) as usize);
    let weapon = &items[inven(WIELD)];
    let weapon_power = track_r::weapon_power(
        || weapon_inputs(st, weapon),
    );
    let launcher = &items[inven(BOW)];
    let launcher_power = track_r::launcher_power(
        || launcher_inputs(st, launcher, hold),
    );
    let mut value = weapon_power.wrapping_add(launcher_power);

    value = value.wrapping_add(track_r::mobility_power(
        || mobility_inputs(st),
    ));

    value = value.wrapping_add(track_r::attribute_power(
        attribute_inputs(st),
    ));

    value = value.wrapping_add(track_r::equipment_flags(
        || equipment_flags(st),
    ));

    let class = scoring_class(tr(BI_CLASS));
    let act_max = usize::from(engine::z_info().act_max);
    let activation_counts = &st.borg.activation[..act_max];
    let level = tr(BI_CLEVEL);
    let activation = track_r::activation_power(
        &st.act, class, level, activation_counts,
    );

    let unidentified_random_cloak = if items[inven(OUTER)].iqty != 0 {
        let item = &items[inven(OUTER)];
        borg_ego_has_random_power(usize::from(item.ego_idx)) && !item.ident
    } else {
        false
    };

    let armor_weight = armor_weight(st, inven);

    let has = |i| tr(i) != 0;
    let input = EquipmentProtection {
        class,
        speed: tr(BI_SPEED),
        armor: tr(BI_ARMOR),
        worships_armor: cfg(BORG_WORSHIPS_AC),
        curses: EquipmentCurses {
            aggravation: has(BI_CRSAGRV),
            impaired_hp: has(BI_CRSHPIMP),
            impaired_mana: has(BI_CRSMPIMP),
            fear: has(BI_CRSFEAR),
            drain_experience: has(BI_CRSDRAIN_XP),
            teleport: has(BI_CRSTELE),
            enveloping: has(BI_CRSENVELOPING),
            irritation: has(BI_CRSIRRITATION),
            poison: has(BI_CRSPOIS),
            siren: has(BI_CRSSIREN),
            hallucination: has(BI_CRSHALU),
            paralysis: has(BI_CRSPARA),
            summon_demons: has(BI_CRSSDEM),
            summon_dragons: has(BI_CRSSDRA),
            summon_undead: has(BI_CRSSUND),
            stone: has(BI_CRSSTONE),
            steel_skin: has(BI_CRSSTEELSKIN),
            prevent_teleport: has(BI_CRSNOTEL),
            treacherous_weapon: has(BI_CRSTWEP),
            air_swing: has(BI_CRSAIRSWING),
            unknown: has(BI_CRSUNKNO),
            vulnerabilities: ElementalProtection {
                cold: has(BI_CRSCVULN),
                electricity: has(BI_CRSEVULN),
                acid: has(BI_CRSAVULN),
                fire: has(BI_CRSFVULN),
            },
        },
        multiple_bonuses: tr(BI_MULTIPLE_BONUSES),
        worn_needing_id: tr(BI_WORN_NEED_ID),
        unidentified_random_cloak,
        armor_weight,
    };
    value.wrapping_add(activation)
        .wrapping_add(track_r::equipment_protection(input))
}

fn inventory_supplies(st: &BorgState) -> InventorySupplies {
    let tr = |i| st.borg.tr(i);
    let has = |kv: i32| st.borg.has[kv as usize];
    let iv = &st.item_val;
    InventorySupplies {
        player: SupplyPlayer {
            strength: tr(BI_STR),
            level: tr(BI_CLEVEL),
            max_level: tr(BI_MAXCLEVEL),
            depth: tr(BI_CDEPTH),
            max_depth: tr(BI_MAXDEPTH),
            max_mana: tr(BI_MAXSP),
            class: scoring_class(tr(BI_CLASS)),
            hungry: tr(BI_ISHUNGRY) != 0,
            weak: tr(BI_ISWEAK) != 0,
            regenerates: tr(BI_REG) != 0,
            cut: tr(BI_ISCUT) != 0,
            poisoned: tr(BI_ISPOISONED) != 0,
            immune_poison: tr(BI_IPOIS) != 0,
            immune_fire: tr(BI_IFIRE) != 0,
            immune_cold: tr(BI_ICOLD) != 0,
            preparing_for_final_fight: tr(BI_PREP_BIG_FIGHT) != 0,
            sauron_dead: tr(BI_SAURON_DEAD) != 0,
            resists_confusion: tr(BI_RCONF) != 0,
            resists_blindness: tr(BI_RBLIND) != 0,
            resists_poison: tr(BI_RPOIS) != 0,
            telepathy: tr(BI_ESP) != 0,
        },
        stock: SupplyCounts {
            fuel: tr(BI_AFUEL),
            food: tr(BI_FOOD),
            high_calorie_food: tr(BI_FOOD_HI),
            low_calorie_food: tr(BI_FOOD_LO),
            cure_critical: tr(BI_ACCW),
            cure_light: tr(BI_ACLW),
            cure_serious: tr(BI_ACSW),
            healing: tr(BI_AHEAL),
            cure_poison: tr(BI_ACUREPOIS),
            resist_poison: tr(BI_ARESPOIS),
            resist_heat: tr(BI_ARESHEAT),
            resist_cold: tr(BI_ARESCOLD),
            identify: tr(BI_AID),
            items_needing_id: tr(BI_ALL_NEED_ID),
            protection_from_evil: tr(BI_APFE),
            glyphs: tr(BI_AGLYPH),
            mass_banishment: tr(BI_AMASSBAN),
            recall: tr(BI_RECALL),
            phase_door: tr(BI_APHASE),
            escape: tr(BI_AESCAPE),
            teleport: tr(BI_ATELEPORT),
            teleport_level: tr(BI_ATELEPORTLVL),
            star_healing: tr(BI_AEZHEAL),
            speed: tr(BI_ASPEED),
            life: tr(BI_ALIFE),
            staff_magi_charges: tr(BI_ASTFMAGI),
            food_cure_confusion: tr(BI_FOOD_CURE_CONF),
            food_cure_blindness: tr(BI_FOOD_CURE_BLIND),
            detect_traps: tr(BI_ADETTRAP),
            detect_doors: tr(BI_ADETDOOR),
            detect_evil: tr(BI_ADETEVIL),
            magic_mapping: tr(BI_AMAGICMAP),
            light: tr(BI_ALITE),
            recharge: tr(BI_ARECHARGE),
            missiles: tr(BI_AMISSILES),
            quiver_slots: tr(BI_QUIVER_SLOTS),
            cursed_missiles: tr(BI_AMISSILES_CURSED),
            special_missiles: tr(BI_AMISSILES_SPECIAL),
            destruction_staff_charges: tr(BI_ASTFDEST),
            teleport_other: tr(BI_ATPORTOTHER),
            attack_wand_charges: tr(BI_GOOD_W_CHG),
            attack_staff_charges: tr(BI_GOOD_S_CHG),
            attack_rods: tr(BI_AROD1),
            strong_attack_rods: tr(BI_AROD2),
            recall_rods: has(iv.kv_rod_recall),
            healing_rods: has(iv.kv_rod_healing),
            healing_potions: has(iv.kv_potion_healing),
            restore_mana_potions: has(iv.kv_potion_restore_mana),
            stoneskin_mushrooms: has(iv.kv_mush_stoneskin),
            mass_banishment_scrolls: has(iv.kv_scroll_mass_banishment),
            magic_missile_wands: has(iv.kv_wand_magic_missile),
            annihilation_wands: has(iv.kv_wand_annihilation),
            stinking_cloud_wands: has(iv.kv_wand_stinking_cloud),
        },
    }
}

pub(crate) fn digger_power(st: &BorgState, wield_slot: impl FnOnce() -> usize) -> i32 {
    let max_depth = st.borg.tr(BI_MAXDEPTH);
    let gold = st.borg.tr(BI_GOLD);
    let wielding_digger = (25..=40).contains(&max_depth) && gold < 100_000
        && u32::from(st.items.items[wield_slot()].tval) == TV_DIGGING;
    let input = DiggerPower {
        max_depth,
        gold,
        wielding_digger,
        diggers: st.borg.tr(BI_ADIGGER),
    };
    track_r::digger_power(input)
}

pub(crate) fn book_power(st: &BorgState) -> i32 {
    let mut score: i32 = 0;
    for (book, copies) in st.borg.amt_book.into_iter().enumerate() {
        if copies == 0 {
            continue;
        }
        let book = book as i32;
        let dungeon = engine::class_book_dungeon(book);
        let mut spells = [BookSpell { level: 0, mana: 0 }; 9];
        let mut count = 0;
        for (entry, spell) in spells.iter_mut().enumerate() {
            let Some(index) = borg_get_spell_entry(st, book, entry as i32) else {
                break;
            };
            let magic = &st.magic.magics[index];
            *spell = BookSpell { level: magic.level, mana: magic.power };
            count += 1;
        }
        let input = BookPower {
            dungeon,
            copies: i32::from(copies),
            spells: &spells[..count],
            max_level: st.borg.tr(BI_MAXCLEVEL),
            max_mana: st.borg.tr(BI_MAXSP),
            strength: st.borg.tr(BI_STR),
        };
        score = score.wrapping_add(track_r::book_power(input));
    }
    score
}

fn immediate_use(st: &BorgState, item: &borg_item) -> ImmediateUse {
    let iv = &st.item_val;
    let tr = |i| st.borg.tr(i);
    let scroll = u32::from(item.tval) == TV_SCROLL;
    let potion = u32::from(item.tval) == TV_POTION;
    let sval = i32::from(item.sval);
    ImmediateUse {
        aware: item.aware,
        stat_potion: potion && [
            iv.sv_potion_inc_str, iv.sv_potion_inc_int, iv.sv_potion_inc_wis,
            iv.sv_potion_inc_dex, iv.sv_potion_inc_con, iv.sv_potion_inc_all,
        ].contains(&sval),
        strong_enchantment: scroll
            && [iv.sv_scroll_star_enchant_weapon, iv.sv_scroll_star_enchant_armor].contains(&sval),
        enchant_armor: (scroll && sval == iv.sv_scroll_enchant_armor).then(|| Enchantment {
            available: tr(BI_AENCH_ARM),
            needed: tr(BI_NEED_ENCHANT_TO_A) != 0,
        }),
        enchant_to_hit: (scroll && sval == iv.sv_scroll_enchant_weapon_to_hit).then(|| Enchantment {
            available: tr(BI_AENCH_TOH),
            needed: tr(BI_NEED_ENCHANT_TO_H) != 0,
        }),
        enchant_damage: (scroll && sval == iv.sv_scroll_enchant_weapon_to_dam).then(|| Enchantment {
            available: tr(BI_AENCH_TOD),
            needed: tr(BI_NEED_ENCHANT_TO_D) != 0,
        }),
    }
}

pub(crate) fn pack_encumbrance(st: &BorgState, pack_size: impl FnOnce() -> i32) -> i32 {
    let weight = st.borg.tr(BI_WEIGHT);
    let capacity = st.borg.tr(BI_CARRY);
    if weight <= capacity / 2 {
        return 0;
    }
    // Trials can put the candidate in the last empty slot. The donor
    // starts one past the usable pack and walks backward to the first item.
    let last_slot = pack_size() - st.borg.tr(BI_QUIVER_SLOTS);
    let last_item = (0..=last_slot).rev().find_map(|slot| {
        let item = &st.items.items[slot as usize];
        (item.iqty != 0).then(|| immediate_use(st, item))
    });
    let input = Encumbrance { weight, capacity, last_item };
    track_r::pack_encumbrance(input)
}

/// Helper function -- calculate power of inventory
fn borg_power_inventory(st: &BorgState) -> i32 {
    let tr = |i| st.borg.tr(i);
    let has = |kv: i32| st.borg.has[kv as usize] != 0;
    let iv = &st.item_val;

    let supplies = track_r::inventory_supplies(
        || inventory_supplies(st),
    );
    let spell_stat = borg_spell_stat();
    let stats = StatPower {
        needed: st.borg.need_statgain,
        potions: st.borg.amt_statgain,
        current: std::array::from_fn(|stat| tr(BI_CSTR + stat as u32)),
        casting_stat: (spell_stat >= 0).then_some(spell_stat as usize),
    };
    let utility = PackUtility {
        cursed_item: tr(BI_FIRST_CURSED) != 0,
        strong_remove_curse: has(iv.kv_scroll_star_remove_curse),
        remove_curse: has(iv.kv_scroll_remove_curse),
        restore_experience: tr(BI_HASFIXEXP) != 0,
        strong_enchant_weapon: tr(BI_AENCH_SWEP) != 0,
        strong_enchant_armor: tr(BI_AENCH_SARM) != 0,
        enchant_armor: Enchantment {
            available: tr(BI_AENCH_ARM),
            needed: tr(BI_NEED_ENCHANT_TO_A) != 0,
        },
        enchant_to_hit: Enchantment {
            available: tr(BI_AENCH_TOH),
            needed: tr(BI_NEED_ENCHANT_TO_H) != 0,
        },
        enchant_damage: Enchantment {
            available: tr(BI_AENCH_TOD),
            needed: tr(BI_NEED_ENCHANT_TO_D) != 0,
        },
        empty_slots: tr(BI_EMPTY),
    };
    supplies
        .wrapping_add(track_r::inventory_stats(stats))
        .wrapping_add(track_r::inventory_utility(utility))
        .wrapping_add(digger_power(st, || inven(WIELD)))
        .wrapping_add(book_power(st))
        .wrapping_add(pack_encumbrance(st, || i32::from(engine::z_info().pack_size)))
}

/// Calculate the "power" of the Borg
pub fn borg_power(st: &mut BorgState) -> i32 {
    let mut value: i32 = 0;

    if st.cfg(BORG_USES_DYNAMIC_CALCS) != 0 {
        value = value.wrapping_add(borg_power_dynamic(st));
    } else {
        // Process the equipment
        value = value.wrapping_add(borg_power_equipment(st));

        // Process the inventory
        value = value.wrapping_add(borg_power_inventory(st));
    }

    // Add a bonus for deep level prep
    // Dump prep codes
    // Scan from surface to deep , stop when not preped
    // (`borg_prepared_c`, so `borg_prepared_buffer` is written as in C)
    let mut i = 1;
    while i <= st.borg.tr(BI_MAXDEPTH) + 50 {
        // Dump fear code
        if crate::borg_prepared::borg_prepared_c(st, i).is_some() {
            break;
        }
        i += 1;
    }
    value = add(value, i64::from(i - 1) * 40000);

    // Add the value for the swap items
    value = value.wrapping_add(st.trait_swap.weapon_swap_value);
    value = value.wrapping_add(st.trait_swap.armour_swap_value);

    // Return the value
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_int_adds() {
        assert_eq!(add(i32::MAX, 1), i32::MIN);
        assert_eq!(sub(0, 9999999), -9999999);
        assert_eq!(addi(i32::MAX, 1), i32::MIN);
        assert_eq!(subi(i32::MIN, 1), i32::MAX);
    }

    #[test]
    fn count_loops_carry_k() {
        let mut v = 0;
        let mut k = 0;
        count_up(&mut v, &mut k, 3, 10, 5);
        assert_eq!((v, k), (15, 3));
        count_up(&mut v, &mut k, 5, 4, 1);
        assert_eq!((v, k), (16, 4));
        count_down(&mut v, &mut k, 10, 6, 2);
        assert_eq!((v, k), (12, 6));
    }
}
