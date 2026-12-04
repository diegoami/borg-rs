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
use crate::borg_item_activation::ActivationIds;
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_magic::{borg_get_spell_entry, borg_spell_stat};
use crate::borg_headers::borg_h::{
    BORG_USES_DYNAMIC_CALCS, BORG_WORSHIPS_AC,
    BORG_WORSHIPS_DAMAGE, BORG_WORSHIPS_HP, BORG_WORSHIPS_MANA, BORG_WORSHIPS_SPEED,
};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_player_flags_h::PF_ZERO_FAIL;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};
use crate::headers::list_tvals_h::{TV_ARROW, TV_DIGGING, TV_POTION, TV_SCROLL};
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::equipment_details::{
    ArmorWeight, EquipmentCurses, EquipmentProtection, EquipmentProtectionScore,
    LowStrengthArmorWeights, ScoringClass,
};
use crate::track_r::inventory_power::{InventorySupplies, SupplyCounts, SupplyPlayer, SupplyScore};
use crate::track_r::inventory_valuation::{
    BookPower, BookSpell, DiggerPower, Encumbrance, Enchantment, ImmediateUse, PackUtility, StatPower,
};
use crate::track_r::power::{
    AttributePower, AttributeScore, CastingPower, ElementalProtection, EquipmentFlags,
    EquipmentFlagScore, LauncherPower, LauncherScore, MobilityPower, MobilityScore, Resistances,
    SkillPower, WeaponModifiers, WeaponPower, WeaponScore,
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
fn sub(value: i32, x: i64) -> i32 {
    (i64::from(value) - x) as i32
}

/// `value += x` with `x` a C `int` expression.
fn addi(value: i32, x: i32) -> i32 {
    value.wrapping_add(x)
}

/// `value -= x` with `x` a C `int` expression.
fn subi(value: i32, x: i32) -> i32 {
    value.wrapping_sub(x)
}

/// `for (; k < lim && k < n; k++) value += each;` (`each` a C `long`
/// constant). `k` carries over, as C reuses it between loops.
fn count_up(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = add(*value, each);
        *k += 1;
    }
}

/// `for (; k < lim && k < n; k++) value -= each;`
fn count_down(value: &mut i32, k: &mut i32, lim: i32, n: i32, each: i64) {
    while *k < lim && *k < n {
        *value = sub(*value, each);
        *k += 1;
    }
}

fn native_weapon_power(st: &BorgState, item: &borg_item) -> WeaponScore {
    let tr = |i| st.borg.tr(i);
    let cfg = |i| st.cfg(i) != 0;
    let mut value = 0;

    // We give a bonus to wearing an unID'D sword in order to use it and
    // garner a pseudoID from it.  We do not do this late in the game though
    // because our weapon often has traits that we need in order to be deep
    // (FA, SeeInvis)
    if tr(BI_CDEPTH) < 10 && tr(BI_MAXCLEVEL) < 15 && item.iqty != 0 && !item.ident {
        value = addi(value, 1000000);
    }

    // Calculate "average" damage per "normal" blow
    // and assume we can enchant up to +8 if borg.trait[BI_CLEVEL] > 25
    let dd_ds = i32::from(item.dd) * i32::from(item.ds);
    let damage = (i64::from(dd_ds) * 20) as i32;

    // Reward "damage" and increased blows per round
    value = addi(value, damage.wrapping_mul(tr(BI_BLOWS) + 1));

    // Reward "bonus to hit"
    value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 100);

    // Reward "bonus to dam"
    value = add(value, i64::from(tr(BI_TODAM) + i32::from(item.to_d)) * 30);

    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 15);
    }

    // extra boost for deep dungeon
    if tr(BI_MAXDEPTH) >= 75 {
        value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 15);

        value = add(value, i64::from(dd_ds) * 20 * 2 * i64::from(tr(BI_BLOWS)));
    }

    let base = value;

    // assume 2x base damage for x% of creatures
    let dam = damage.wrapping_mul(2).wrapping_mul(tr(BI_BLOWS));
    let part = |n: i32| dam.wrapping_mul(n) / 2;
    if tr(BI_WS_ANIMAL) != 0 {
        value = addi(value, part(2));
    }
    if tr(BI_WS_EVIL) != 0 {
        value = addi(value, part(7));
    }

    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = addi(value, dam);
    }

    let double_end = value;

    // assume 3x base damage for x% of creatures
    let dam = damage.wrapping_mul(3).wrapping_mul(tr(BI_BLOWS));
    let part = |n: i32| dam.wrapping_mul(n) / 2;
    if tr(BI_WS_UNDEAD) != 0 && tr(BI_WK_UNDEAD) == 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WS_DEMON) != 0 && tr(BI_WK_DEMON) == 0 {
        value = addi(value, part(3));
    }
    if tr(BI_WS_DRAGON) != 0 && tr(BI_WK_DRAGON) == 0 {
        value = addi(value, part(6));
    }
    if tr(BI_WS_GIANT) != 0 {
        value = addi(value, part(4));
    }
    if tr(BI_WB_ACID) != 0 {
        value = addi(value, part(4));
    }
    if tr(BI_WB_ELEC) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WB_FIRE) != 0 {
        value = addi(value, part(3));
    }
    if tr(BI_WB_COLD) != 0 {
        value = addi(value, part(3));
    }
    // SOrc and STroll get 1/2 of reward now
    if tr(BI_WS_ORC) != 0 {
        value = addi(value, part(1));
    }
    if tr(BI_WS_TROLL) != 0 {
        value = addi(value, part(2));
    }
    // and the other 2/2 if SEvil not possessed
    if tr(BI_WS_ORC) != 0 && tr(BI_WS_EVIL) == 0 {
        value = addi(value, part(1));
    }
    if tr(BI_WS_TROLL) != 0 && tr(BI_WS_EVIL) == 0 {
        value = addi(value, part(1));
    }

    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = addi(value, dam);
    }

    let triple_end = value;

    // assume 5x base damage for x% of creatures
    let dam = damage.wrapping_mul(5).wrapping_mul(tr(BI_BLOWS));
    let part = |n: i32| dam.wrapping_mul(n) / 2;
    if tr(BI_WK_UNDEAD) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WK_DEMON) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WK_DRAGON) != 0 {
        value = addi(value, part(5));
    }
    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = addi(value, dam);
    }

    let quintuple_end = value;

    // It used to be only on Grond
    if tr(BI_W_IMPACT) != 0 {
        value = add(value, 50);
    }

    // It is hard to hold a heavy weapon
    if tr(BI_HEAVYWEPON) != 0 {
        value = sub(value, 500000);
    }

    // We want low level borgs to have high blows (dagger, whips)
    if tr(BI_CLEVEL) <= 10 {
        value = add(value, i64::from(tr(BI_BLOWS)) * 45000);
    }

    WeaponScore {
        base,
        double_damage: double_end.wrapping_sub(base),
        triple_damage: triple_end.wrapping_sub(double_end),
        quintuple_damage: quintuple_end.wrapping_sub(triple_end),
        handling: value.wrapping_sub(quintuple_end),
    }
}

fn native_launcher_power(st: &BorgState, item: &borg_item, hold: i32) -> LauncherScore {
    let tr = |i| st.borg.tr(i);
    let cfg = |i| st.cfg(i) != 0;
    let mut value = 0;

    // We give a bonus to wearing an unID'D bow in order to use it and
    // garner a pseudoID from it.  We do not do this late in the game though
    // because our weapon often has traits that we need in order to be deep
    // (FA, SeeInvis)
    if tr(BI_CDEPTH) < 10 && tr(BI_MAXCLEVEL) < 15 && item.iqty != 0 && !item.ident {
        value = addi(value, 6000000);
    }

    // Calculate "average" damage per "normal" shot (times 2)
    let damage = if i32::from(item.to_d) > 8 || tr(BI_CLEVEL) < 25 {
        (tr(BI_AMMO_SIDES) + i32::from(item.to_d)).wrapping_mul(tr(BI_AMMO_POWER))
    } else {
        (tr(BI_AMMO_SIDES) + 8).wrapping_mul(tr(BI_AMMO_POWER))
    };

    // Reward "damage"
    let shots_damage = tr(BI_SHOTS).wrapping_mul(damage);
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = add(value, i64::from(shots_damage) * 11);
    } else {
        value = add(value, i64::from(shots_damage) * 9);
    }

    // Extra bonus for low levels, they need a ranged weapon
    if tr(BI_CLEVEL) < 15 {
        value = add(value, i64::from(shots_damage) * 200);
    }

    let damage_score = value;

    // slings force you to carry heavy ammo.  Penalty for that unless you
    // have lots of str
    if i32::from(item.sval) == st.item_val.sv_sling && item.art_idx == 0 && tr(BI_STR) < 9 {
        value = sub(value, 5000);
    }

    // Bonus if level 1 to buy a sling, they are cheap ranged weapons
    if i32::from(item.sval) == st.item_val.sv_sling && tr(BI_CLEVEL) == 1 && tr(BI_STR) >= 9 {
        value = addi(value, 8000);
    }

    let sling_end = value;

    // Reward "bonus to hit"
    value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 100);

    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 25);
    }

    let accuracy_end = value;

    // Prefer bows
    if tr(BI_FAST_SHOTS) != 0 && tr(BI_AMMO_TVAL) == TV_ARROW as i32 {
        value = add(value, 30000);
    }

    // It is hard to hold a heavy weapon
    if hold < i32::from(item.weight) / 10 {
        value = sub(value, 500000);
    }

    LauncherScore {
        damage: damage_score,
        sling: sling_end.wrapping_sub(damage_score),
        accuracy: accuracy_end.wrapping_sub(sling_end),
        handling: value.wrapping_sub(accuracy_end),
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

fn native_mobility_power(st: &BorgState) -> MobilityScore {
    let tr = |i| st.borg.tr(i);
    let cfg = |i| st.cfg(i) != 0;
    let mut value = 0;

    // *** Reward various things ***

    // Reward light radius
    // necromancers like the dark
    if tr(BI_CLASS) == CLASS_NECROMANCER {
        value = sub(value, i64::from(tr(BI_LIGHT) - 1) * 10000);
    } else if tr(BI_LIGHT) <= 3 {
        value = add(value, i64::from(tr(BI_LIGHT)) * 10000);
    } else if tr(BI_LIGHT) > 3 {
        value = add(value, 30000 + i64::from(tr(BI_LIGHT).wrapping_mul(1000)));
    }

    let light = value;
    value = add(value, i64::from(tr(BI_MOD_MOVES)) * 3000);
    let movement_end = value;
    value = add(value, i64::from(tr(BI_DAM_RED)) * 10000);

    let reduction_end = value;

    // Reward speed
    // see if speed can be a bonus if good speed; not +3.
    // reward higher for +10 than +50 speed (decreased return).
    let speed = tr(BI_SPEED);
    // `((speed - base) * per) + extra`, all `long`
    let tier = |base: i32, per: i64, extra: i64| i64::from(speed - base) * per + extra;
    if cfg(BORG_WORSHIPS_SPEED) {
        if speed >= 150 {
            value = add(value, tier(120, 1500, 185000));
        }
        if (145..=149).contains(&speed) {
            value = add(value, tier(120, 1500, 180000));
        }
        if (140..=144).contains(&speed) {
            value = add(value, tier(120, 1500, 175000));
        }
        if (135..=139).contains(&speed) {
            value = add(value, tier(120, 1500, 175000));
        }
        if (130..=134).contains(&speed) {
            value = add(value, tier(120, 1500, 160000));
        }
        if (125..=129).contains(&speed) {
            value = add(value, tier(110, 1500, 135000));
        }
        if (120..=124).contains(&speed) {
            value = add(value, tier(110, 1500, 110000));
        }
        if (115..=119).contains(&speed) {
            value = add(value, tier(110, 1500, 85000));
        }
        if (110..=114).contains(&speed) {
            value = add(value, tier(110, 1500, 65000));
        }
        if speed < 110 {
            value = add(value, tier(110, 2500, 0));
        }
    } else {
        if speed >= 140 {
            value = add(value, tier(120, 1000, 175000));
        }
        if (135..=139).contains(&speed) {
            value = add(value, tier(120, 1000, 165000));
        }
        if (130..=134).contains(&speed) {
            value = add(value, tier(120, 1000, 150000));
        }
        if (125..=129).contains(&speed) {
            value = add(value, tier(110, 1000, 125000));
        }
        if (120..=124).contains(&speed) {
            value = add(value, tier(110, 1000, 100000));
        }
        if (115..=119).contains(&speed) {
            value = add(value, tier(110, 1000, 75000));
        }
        if (110..=114).contains(&speed) {
            value = add(value, tier(110, 1000, 55000));
        }
        if speed < 110 {
            value = add(value, tier(110, 2500, 0));
        }
    }

    MobilityScore {
        light,
        movement: movement_end.wrapping_sub(light),
        damage_reduction: reduction_end.wrapping_sub(movement_end),
        speed: value.wrapping_sub(reduction_end),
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

fn native_attribute_power(input: AttributePower) -> AttributeScore {
    let mut score = AttributeScore {
        strength: add(0, i64::from(input.strength_index) * 100),
        ..AttributeScore::default()
    };

    // Reward spell stat bonus
    if let Some(casting) = input.casting {
        score.casting_stat = add(0, i64::from(casting.stat_index) * 500);

        // Bonus for sp.
        if casting.worships_mana {
            score.mana = add(0, i64::from(casting.mana_adjustment / 2) * 255);
        } else {
            score.mana = add(0, i64::from(casting.mana_adjustment / 2) * 155);
        }

        // bonus for low fail rate
        score.spell_failure = (100 - i32::from(casting.first_spell_chance)).wrapping_mul(100);

        // should try to get min fail to 0
        if let Some(chance) = casting.zero_fail_chance {
            if i32::from(chance) < 1 {
                score.spell_failure = add(score.spell_failure, 30000);
            }
        }
    }

    // Dexterity Bonus --good for attacking and ac
    if input.dexterity_index <= 37 {
        // Reward bonus
        score.dexterity = add(0, i64::from(input.dexterity_index) * 120);
    }

    // Constitution Bonus
    if input.constitution_index <= 37 {
        if input.worships_hp {
            score.constitution = add(0, i64::from(input.constitution_index) * 250);
            // Reward hp bonus
            // This is a bit weird because we are not really giving
            // a bonus for what hp you have, but the 'bonus'
            // hp you get getting over 800hp is very important.
            if input.hp_adjustment < 800 {
                score.hp = add(0, i64::from(input.hp_adjustment) * 450);
            } else {
                score.hp = add(0, i64::from(input.hp_adjustment - 800) * 100 + 350 * 500);
            }
        } else {
            // does not worship hp
            score.constitution = add(0, i64::from(input.constitution_index) * 150);
            // Reward hp bonus
            // This is a bit weird because we are not really giving
            // a bonus for what hp you have, but the 'bonus'
            // hp you get getting over 500hp is very important.
            if input.hp_adjustment < 500 {
                score.hp = add(0, i64::from(input.hp_adjustment) * 350);
            } else {
                score.hp = add(0, i64::from(input.hp_adjustment - 500) * 100 + 350 * 500);
            }
        }
    }

    // HACK - a small bonus for adding to stats even above max.
    //        This will allow us to swap a ring of int +6 for
    //        our ring of int +2 even though we are at max int because
    //        we are wielding a weapon that has +4 int
    //        later it might be nice to swap to a weapon that does not
    //        have an int bonus
    for modifier in input.stat_modifiers {
        score.stat_modifiers = addi(score.stat_modifiers, modifier);
    }

    // Tiny rewards
    score.skills = add(score.skills, i64::from(input.skills.physical_disarm) * 2);
    score.skills = add(score.skills, i64::from(input.skills.magical_disarm) * 2);
    score.skills = add(score.skills, i64::from(input.skills.device) * 25);
    score.skills = add(score.skills, i64::from(input.skills.saving_throw) * 25);
    // perfect saves are very nice
    if input.skills.saving_throw > 99 {
        score.skills = addi(score.skills, 10000);
    }
    score.skills = add(score.skills, i64::from(input.skills.stealth) * 2);
    score.skills = add(score.skills, i64::from(input.skills.search));
    score.skills = add(score.skills, i64::from(input.skills.melee) * 5);
    score.skills = add(score.skills, i64::from(input.skills.shooting) * 35);
    score.skills = add(score.skills, i64::from(input.skills.throwing) * 2);
    score.skills = add(score.skills, i64::from(input.skills.digging) * 2);

    score
}

fn native_equipment_flags(st: &BorgState) -> EquipmentFlagScore {
    let tr = |i| st.borg.tr(i);
    let mut value = 0;

    // *** Reward current flags ***

    // Various flags
    if tr(BI_SDIG) != 0 {
        value = add(value, 750);
    }
    if tr(BI_SDIG) != 0 && tr(BI_ISHUNGRY) != 0 {
        value = add(value, 7500);
    }
    if tr(BI_SDIG) != 0 && tr(BI_ISWEAK) != 0 {
        value = add(value, 7500);
    }

    // Feather Fall if low level is nice
    if tr(BI_MAXDEPTH) < 20 {
        if tr(BI_FEATH) != 0 {
            value = add(value, 500);
        }
    } else if tr(BI_FEATH) != 0 {
        value = addi(value, 50);
    }

    if tr(BI_LIGHT) != 0 {
        value = add(value, 2000);
    }

    if tr(BI_ESP) != 0 && tr(BI_SINV) != 0 {
        value = add(value, 500);
    }

    if tr(BI_DINV) == 0 && tr(BI_SINV) != 0 {
        value = add(value, 5000);
    }

    if tr(BI_FRACT) != 0 {
        value = add(value, 10000);
    }

    // after you max out you are pretty safe from drainers.
    if tr(BI_MAXCLEVEL) < 50 {
        if tr(BI_HLIFE) != 0 {
            value = add(value, 2000);
        }
    } else if tr(BI_HLIFE) != 0 {
        value = add(value, 200);
    }
    if tr(BI_REG) != 0 {
        value = add(value, 2000);
    }
    if tr(BI_ESP) != 0 {
        value = add(value, 80000);
    }

    let utility = value;

    // Immunity flags
    if tr(BI_ICOLD) != 0 {
        value = add(value, 65000);
    }
    if tr(BI_IELEC) != 0 {
        value = add(value, 40000);
    }
    if tr(BI_IFIRE) != 0 {
        value = add(value, 80000);
    }
    if tr(BI_IACID) != 0 {
        value = add(value, 50000);
    }

    let immunity_end = value;

    // Resistance flags
    if tr(BI_RCOLD) != 0 {
        value = add(value, 3000);
    }
    if tr(BI_RELEC) != 0 {
        value = add(value, 4000);
    }
    if tr(BI_RACID) != 0 {
        value = add(value, 6000);
    }
    if tr(BI_RFIRE) != 0 {
        value = add(value, 8000);
    }
    // extra bonus for getting all basic resist
    if tr(BI_RFIRE) != 0 && tr(BI_RACID) != 0 && tr(BI_RELEC) != 0 && tr(BI_RCOLD) != 0 {
        value = add(value, 10000);
    }
    if tr(BI_RPOIS) != 0 {
        value = add(value, 20000);
    }
    if tr(BI_RSND) != 0 {
        value = add(value, 3500);
    }
    if tr(BI_RLITE) != 0 {
        value = add(value, 800);
    }
    if tr(BI_RDARK) != 0 {
        value = add(value, 800);
    }
    if tr(BI_RKAOS) != 0 {
        value = add(value, 5000);
    }

    // this is way boosted to avoid carrying stuff you don't need
    if tr(BI_RCONF) != 0 {
        value = add(value, 80000);
    }

    // mages need a slight boost for this
    if tr(BI_CLASS) == CLASS_MAGE && tr(BI_RCONF) != 0 {
        value = add(value, 2000);
    }
    if tr(BI_RDIS) != 0 {
        value = add(value, 5000);
    }
    if tr(BI_RSHRD) != 0 {
        value = add(value, 100);
    }
    if tr(BI_RNXUS) != 0 {
        value = add(value, 100);
    }
    if tr(BI_RBLIND) != 0 {
        value = add(value, 5000);
    }
    if tr(BI_RNTHR) != 0 {
        value = add(value, 5500);
    }
    if tr(BI_RFEAR) != 0 {
        value = add(value, 2000);
    }

    let resistance_end = value;

    // Sustain flags
    if tr(BI_SSTR) != 0 {
        value = add(value, 50);
    }
    if tr(BI_SINT) != 0 {
        value = add(value, 50);
    }
    if tr(BI_SWIS) != 0 {
        value = add(value, 50);
    }
    if tr(BI_SCON) != 0 {
        value = add(value, 50);
    }
    if tr(BI_SDEX) != 0 {
        value = add(value, 50);
    }
    // boost for getting them all
    if tr(BI_SSTR) != 0
        && tr(BI_SINT) != 0
        && tr(BI_SWIS) != 0
        && tr(BI_SDEX) != 0
        && tr(BI_SCON) != 0
    {
        value = add(value, 1000);
    }

    let sustain_end = value;

    // *** XXX XXX XXX Reward "necessary" flags ***

    // `borg.trait[BI_MAXDEPTH] + 1 >= d`
    let deep = |d: i32| tr(BI_MAXDEPTH) + 1 >= d;

    // Mega-Hack -- See invisible (level 10)
    if (tr(BI_SINV) != 0 || tr(BI_ESP) != 0) && deep(10) {
        value = add(value, 100000);
    }

    // Mega-Hack -- Free action (level 20)
    if tr(BI_FRACT) != 0 && deep(20) {
        value = add(value, 100000);
    }

    //  Mega-Hack -- resists (level 25)
    if tr(BI_RFIRE) != 0 && deep(25) {
        value = add(value, 100000);
    }

    //  Mega-Hack -- resists (level 40)
    if tr(BI_RPOIS) != 0 && deep(40) {
        value = add(value, 100000);
    }
    if tr(BI_RELEC) != 0 && deep(40) {
        value = add(value, 100000);
    }
    if tr(BI_RACID) != 0 && deep(40) {
        value = add(value, 100000);
    }
    if tr(BI_RCOLD) != 0 && deep(40) {
        value = add(value, 100000);
    }

    //  Mega-Hack -- Speed / Hold Life (level 46) and maxed out
    if tr(BI_HLIFE) != 0 && deep(46) && tr(BI_MAXCLEVEL) < 50 {
        value = add(value, 100000);
    }
    if tr(BI_SPEED) >= 115 && deep(46) {
        value = add(value, 100000);
    }
    if tr(BI_RCONF) != 0 && deep(46) {
        value = add(value, 100000);
    }

    //  Mega-Hack -- resist Nether is -very- nice to have at level 50
    if tr(BI_RNTHR) != 0 && deep(50) {
        value = add(value, 55000);
    }

    //  Mega-Hack -- resist Sound to avoid being KO'd
    if tr(BI_RSND) != 0 && deep(50) {
        value = add(value, 100000);
    }

    //  Mega-Hack -- resists & Telepathy (level 55)
    if tr(BI_RBLIND) != 0 && deep(55) {
        value = add(value, 100000);
    }
    if tr(BI_ESP) != 0 && deep(55) {
        value = add(value, 100000);
    }
    if tr(BI_RNTHR) != 0 && deep(60) {
        value = add(value, 55000);
    }

    //  Mega-Hack -- resists & +10 speed (level 60)
    if tr(BI_RKAOS) != 0 && deep(60) {
        value = add(value, 104000);
    }
    if tr(BI_RDIS) != 0 && deep(60) {
        value = add(value, 90000);
    }
    if tr(BI_SPEED) >= 120 && deep(60) {
        value = add(value, 100000);
    }

    //  Must have +20 speed (level 80)
    if tr(BI_SPEED) >= 130 && deep(80) {
        value = add(value, 100000);
    }

    // Not Req, but a good idea:
    // Extra boost to Nether deeper down
    // RDark for deeper uniques
    // Good to have +30 speed
    if tr(BI_RNTHR) != 0 && deep(80) {
        value = add(value, 15000);
    }
    if tr(BI_RDARK) != 0 && deep(80) {
        value = add(value, 25000);
    }
    if tr(BI_SPEED) >= 140 && deep(80) && tr(BI_CLASS) == CLASS_WARRIOR {
        value = add(value, 100000);
    }

    EquipmentFlagScore {
        utility,
        immunity: immunity_end - utility,
        resistance: resistance_end - immunity_end,
        sustain: sustain_end - resistance_end,
        depth: value - sustain_end,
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

/// The bonus of one activation, the `else if` chain of
/// `borg_power_equipment()` in C order (the first matching index wins; an
/// index no entry names gets 0).
fn activation_bonus(a: &ActivationIds, class: i32, clevel: i32, act: i32) -> i32 {
    let tele_other = if class == CLASS_MAGE { 500 } else { 500 + 500 };
    let rem_fear_pois = if class == CLASS_MAGE || class == CLASS_PRIEST || class == CLASS_DRUID {
        500
    } else {
        500 + 200
    };
    let resist_all = (500 + 150) + if class != CLASS_MAGE { 25000 } else { 0 };
    let sleepii = 500
        + if class != CLASS_DRUID && class != CLASS_NECROMANCER {
            200
        } else {
            0
        };
    let recharge = 500
        + if class != CLASS_MAGE && class != CLASS_ROGUE {
            100
        } else {
            0
        };
    let rage_bless_resist = (500 + 150) + if class != CLASS_MAGE { 25000 } else { 0 };
    let dispel_evil = 500 + (10 + clevel.wrapping_mul(5) / 2);

    let chain: [(i32, i32); 160] = [
        (a.illumination, 500),
        (a.mapping, 550),
        (a.clairvoyance, 600),
        (a.fire_bolt, 500 + (9 * (8 + 1) / 2)),
        (a.cold_bolt, 500 + (6 * (8 + 1) / 2)),
        (a.elec_bolt, 500 + (4 * (8 + 1) / 2)),
        (a.acid_bolt, 500 + (5 * (8 + 1) / 2)),
        (a.mana_bolt, 500 + (12 * (8 + 1) / 2)),
        (a.stinking_cloud, 500 + 24),
        (a.cold_ball50, 500 + 96),
        (a.cold_ball100, 500 + 200),
        (a.fire_ball72, 500 + 72),
        (a.cold_bolt2, 500 + (12 * (8 + 1) / 2)),
        (a.fire_ball, 500 + 144),
        (a.dispel_evil, dispel_evil),
        (a.confuse2, 0),
        (a.haste, 0),
        (a.haste1, 0),
        (a.haste2, 0),
        (a.detect_objects, 10),
        (a.probing, 0),
        (a.stone_to_mud, 0),
        (a.tele_other, tele_other),
        (a.drain_life1, 500 + 90),
        (a.drain_life2, 500 + 120),
        (a.berserker, 500),
        (a.cure_light, 0),
        (a.cure_serious, 0),
        (a.cure_critical, 0),
        (a.cure_full2, 0),
        (a.loskill, 500 + 200),
        (a.recall, 0),
        (a.arrow, 500 + 150),
        (a.rem_fear_pois, rem_fear_pois),
        (a.tele_phase, 500),
        (a.detect_all, 0),
        (a.cure_full, 0),
        (a.heal1, 0),
        (a.heal2, 0),
        (a.heal3, 0),
        (a.cure_nonorlybig, 0),
        (a.protevil, 0),
        (a.destroy_doors, 50),
        (a.banishment, 1000),
        (a.resist_all, resist_all),
        (a.sleepii, sleepii),
        (a.recharge, recharge),
        (a.tele_long, 300),
        (a.missile, 500 + (2 * (6 + 1) / 2)),
        (a.cure_temp, 500),
        (a.starlight2, 100 + (10 * (8 + 1)) / 2),
        (a.bizarre, 999999),
        (a.star_ball, 500 + 300),
        (a.rage_bless_resist, rage_bless_resist),
        (a.polymorph, 0),
        (a.starlight, 100 + (6 * (8 + 1)) / 2),
        (a.light, 0),
        (a.firebrand, 500),
        (a.restore_life, 0),
        (a.restore_exp, 0),
        (a.restore_st_lev, 0),
        (a.enlightenment, 500),
        (a.hero, 500),
        (a.shero, 500),
        (a.cure_paranoia, 100),
        (a.cure_mind, 1000),
        (a.cure_body, 1000),
        (a.mon_slow, 500),
        (a.mon_confuse, 500),
        (a.sleep_all, 500),
        (a.mon_scare, 500),
        (a.light_line, 50),
        (a.disable_traps, 50),
        (a.drain_life3, 500 + 150),
        (a.drain_life4, 500 + 250),
        (a.elec_ball, 500 + 64),
        (a.elec_ball2, 500 + 250),
        (a.acid_bolt2, 500 + (10 * (8 + 1) / 2)),
        (a.acid_bolt3, 500 + (12 * (8 + 1) / 2)),
        (a.acid_ball, 500 + 120),
        (a.cold_ball160, 500 + 160),
        (a.cold_ball2, 500 + 200),
        (a.fire_ball2, 500 + 120),
        (a.fire_ball200, 500 + 200),
        (a.fire_bolt2, 500 + (12 * (8 + 1) / 2)),
        (a.fire_bolt3, 500 + (16 * (8 + 1) / 2)),
        (a.dispel_evil60, 500 + 60),
        (a.dispel_undead, 500 + 60),
        (a.dispel_all, 500 + 60 * 2),
        (a.deep_descent, 0),
        (a.earthquakes, 500),
        (a.destruction2, 500),
        (a.losslow, 50),
        (a.lossleep, 100),
        (a.losconf, 100),
        (a.satisfy, 50),
        (a.blessing, 50),
        (a.blessing2, 50),
        (a.blessing3, 50),
        (a.glyph, 0),
        (a.tele_level, 5000),
        (a.confusing, 0),
        (a.enchant_tohit, 0),
        (a.enchant_todam, 0),
        (a.enchant_weapon, 0),
        (a.enchant_armor, 0),
        (a.enchant_armor2, 0),
        (a.remove_curse, 9000),
        (a.remove_curse2, 10000),
        (a.detect_treasure, 0),
        (a.detect_invis, 50),
        (a.detect_evil, 50),
        (a.restore_mana, 5000),
        (a.brawn, 0),
        (a.intellect, 0),
        (a.contemplation, 0),
        (a.toughness, 0),
        (a.nimbleness, 0),
        (a.restore_str, 50),
        (a.restore_int, 50),
        (a.restore_wis, 50),
        (a.restore_dex, 50),
        (a.restore_con, 50),
        (a.restore_all, 150),
        (a.tmd_free_act, 0),
        (a.tmd_infra, 0),
        (a.tmd_sinvis, 50),
        (a.tmd_esp, 50),
        (a.resist_acid, 100),
        (a.resist_elec, 100),
        (a.resist_fire, 100),
        (a.resist_cold, 100),
        (a.resist_pois, 150),
        (a.cure_confusion, 50),
        (a.wonder, 300),
        (a.wand_breath, 0),
        (a.staff_magi, 0),
        (a.staff_holy, 1000),
        (a.drink_breath, 0),
        (a.food_waybread, 50),
        (a.shroom_emergency, 0),
        (a.shroom_terror, 0),
        (a.shroom_stone, 50),
        (a.shroom_debility, 0),
        (a.shroom_sprinting, 0),
        (a.shroom_purging, 50),
        (a.ring_acid, 10000),
        (a.ring_flames, 25000),
        (a.ring_ice, 15000),
        (a.ring_lightning, 10000),
        (a.dragon_blue, 1100),
        (a.dragon_green, 2750),
        (a.dragon_red, 1100),
        (a.dragon_multihued, 3250),
        (a.dragon_gold, 5150),
        (a.dragon_chaos, 5150),
        (a.dragon_law, 5150),
        (a.dragon_balance, 5150),
        (a.dragon_shining, 5150),
        (a.dragon_power, 5150),
    ];

    chain
        .iter()
        .find(|&&(id, _)| id == act)
        .map_or(0, |&(_, bonus)| bonus)
}

fn native_activation_power(ids: &ActivationIds, class: i32, level: i32, counts: &[i32]) -> i32 {
    let mut value = 0;
    for act in 1..counts.len() {
        let n = counts[act];
        if n == 0 {
            continue;
        }
        let bonus = activation_bonus(ids, class, level, act as i32);
        value = addi(value, bonus.wrapping_mul(n));
    }
    value
}

fn native_equipment_protection(input: EquipmentProtection) -> EquipmentProtectionScore {
    let mut value = 0;
    // *** Reward powerful armor ***

    // Reward armor
    let armor = input.armor;
    if input.worships_armor {
        if armor < 15 {
            value = add(value, i64::from(armor) * 2500);
        }
        if (15..75).contains(&armor) {
            value = add(value, i64::from(armor) * 2000 + 28250);
        }
        if armor >= 75 {
            value = add(value, i64::from(armor) * 1500 + 73750);
        }
    } else {
        if armor < 15 {
            value = add(value, i64::from(armor) * 2000);
        }
        if (15..75).contains(&armor) {
            value = add(value, i64::from(armor) * 500 + 28350);
        }
        if armor >= 75 {
            value = add(value, i64::from(armor) * 100 + 73750);
        }
    }

    let armor_score = value;

    // *** Penalize various things ***

    // Penalize various flags
    if input.curses.aggravation {
        value = sub(value, 800000);
    }
    if input.curses.impaired_hp {
        value = subi(value, 35000);
    }
    if input.class != ScoringClass::Warrior && input.curses.impaired_mana {
        value = subi(value, 15000);
    }
    if (input.class == ScoringClass::Mage
        || input.class == ScoringClass::Priest
        || input.class == ScoringClass::Druid
        || input.class == ScoringClass::Necromancer)
        && input.curses.impaired_mana
    {
        value = subi(value, 15000);
    }
    if input.curses.fear {
        value = sub(value, 400000);
    }
    if input.curses.fear && input.class != ScoringClass::Mage {
        value = sub(value, 200000);
    }
    if input.curses.drain_experience {
        value = sub(value, 400000);
    }
    if input.curses.vulnerabilities.fire {
        value = subi(value, 30000);
    }
    if input.curses.vulnerabilities.electricity {
        value = subi(value, 30000);
    }
    if input.curses.vulnerabilities.cold {
        value = subi(value, 30000);
    }
    if input.curses.vulnerabilities.acid {
        value = subi(value, 30000);
    }

    if input.curses.teleport {
        value = sub(value, 100000);
    }
    if input.curses.enveloping {
        value = sub(value, 50000);
    }
    if input.curses.irritation {
        value = sub(value, 20000);
    }
    if input.curses.poison {
        value = sub(value, 10000);
    }
    if input.curses.siren {
        value = sub(value, 800000);
    }
    if input.curses.hallucination {
        value = sub(value, 100000);
    }
    if input.curses.paralysis {
        value = sub(value, 800000);
    }
    if input.curses.summon_demons {
        value = sub(value, 100000);
    }
    if input.curses.summon_dragons {
        value = sub(value, 100000);
    }
    if input.curses.summon_undead {
        value = sub(value, 100000);
    }
    if input.curses.stone && input.speed < 140 {
        value = sub(value, 10000);
    }
    if input.curses.steel_skin && input.speed < 140 {
        value = sub(value, 10000);
    }
    if input.curses.prevent_teleport {
        value = sub(value, 700000);
    }
    if input.curses.treacherous_weapon {
        value = sub(value, 100000);
    }
    if input.curses.air_swing {
        value = sub(value, 10000);
    }
    if input.curses.unknown {
        value = sub(value, 9999999);
    }

    let curse_score = value.wrapping_sub(armor_score);
    let bonuses = add(0, 3000 * i64::from(input.multiple_bonuses));
    let mut identification = add(0, 10000 * i64::from(input.worn_needing_id));
    if input.unidentified_random_cloak {
        identification = add(identification, 999999);
    }

    EquipmentProtectionScore {
        armor: armor_score,
        curses: curse_score,
        bonuses,
        identification,
        weight: native_armor_weight(input.armor_weight),
    }
}

pub(crate) fn native_armor_weight(input: ArmorWeight) -> i32 {
    let mut value = 0;
    // *** Penalize armor weight ***
    if let Some(weights) = input.low_strength {
        if weights.body > 200 {
            value = subi(value, (weights.body - 200).wrapping_mul(15));
        }
        if weights.head > 30 {
            value = subi(value, 250);
        }
        if weights.shield > 10 {
            value = subi(value, 250);
        }
        if weights.feet > 50 {
            value = subi(value, 250);
        }
    }

    // Heavy armor hurts magic
    if input.casts_spells && (input.total - input.class_allowance) / 10 > 0 {
        let over = (input.total - input.class_allowance) / 10;
        // max sp must be calculated in case it changed with the armor
        let mut max_sp = input.mana_adjustment / 100 + 1;
        max_sp -= over;
        // Mega-Hack -- Penalize heavy armor which hurts mana
        if (300..=350).contains(&max_sp) {
            value = sub(value, i64::from(over) * 400);
        }
        if (200..=299).contains(&max_sp) {
            value = sub(value, i64::from(over) * 800);
        }
        if (100..=199).contains(&max_sp) {
            value = sub(value, i64::from(over) * 1600);
        }
        if max_sp <= 99 {
            value = sub(value, i64::from(over) * 3200);
        }
    }

    value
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
        || native_weapon_power(st, weapon),
    );
    let launcher = &items[inven(BOW)];
    let launcher_power = track_r::launcher_power(
        || launcher_inputs(st, launcher, hold),
        || native_launcher_power(st, launcher, hold),
    );
    let mut value = weapon_power.wrapping_add(launcher_power);

    value = value.wrapping_add(track_r::mobility_power(
        || mobility_inputs(st),
        || native_mobility_power(st),
    ));

    value = value.wrapping_add(track_r::attribute_power(
        attribute_inputs(st),
        native_attribute_power,
    ));

    value = value.wrapping_add(track_r::equipment_flags(
        || equipment_flags(st),
        || native_equipment_flags(st),
    ));

    let class = scoring_class(tr(BI_CLASS));
    let act_max = usize::from(engine::z_info().act_max);
    let activation_counts = &st.borg.activation[..act_max];
    let level = tr(BI_CLEVEL);
    let activation = track_r::activation_power(
        &st.act, class, level, activation_counts,
        || native_activation_power(&st.act, tr(BI_CLASS), level, activation_counts),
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
        .wrapping_add(track_r::equipment_protection(input, native_equipment_protection))
}

fn native_inventory_supplies(st: &BorgState) -> SupplyScore {
    let tr = |i| st.borg.tr(i);
    let has = |kv: i32| st.borg.has[kv as usize];
    let iv = &st.item_val;
    let mut value = 0;
    let v = &mut value;

    // *** Basic abilities ***

    // Reward fuel
    let mut k = 0;
    count_up(v, &mut k, 6, tr(BI_AFUEL), 60000);
    if tr(BI_STR) >= 15 {
        while k < 10 && k < tr(BI_AFUEL) {
            *v = add(*v, 6000 - i64::from(k * 100));
            k += 1;
        }
    }

    // Reward Food
    // if hungry, food is THE top priority
    if (tr(BI_ISHUNGRY) != 0 || tr(BI_ISWEAK) != 0) && tr(BI_FOOD) != 0 {
        *v = addi(*v, 100000);
    }
    k = 0;
    count_up(v, &mut k, 7, tr(BI_FOOD), 50000);
    if tr(BI_STR) >= 15 {
        count_up(v, &mut k, 10, tr(BI_FOOD), 200);
    }
    if tr(BI_REG) != 0 && tr(BI_CLEVEL) <= 15 {
        k = 0;
        count_up(v, &mut k, 15, tr(BI_FOOD), 700);
    }

    // Prefer to buy HiCalorie foods over LowCalorie
    k = 0;
    count_up(v, &mut k, 7, tr(BI_FOOD_HI), 52);
    k = 0;
    count_down(v, &mut k, 15, tr(BI_FOOD_LO), 2);

    // Reward Cure Poison and Cuts
    let hurt = tr(BI_ISCUT) != 0 || tr(BI_ISPOISONED) != 0;
    if hurt && tr(BI_ACCW) != 0 {
        *v = addi(*v, 100000);
    }
    if hurt && tr(BI_AHEAL) != 0 {
        *v = addi(*v, 50000);
    }
    if hurt && tr(BI_ACSW) != 0 {
        // usually takes more than one
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACSW), 25000);
    }
    if tr(BI_ISPOISONED) != 0 && tr(BI_ACUREPOIS) != 0 {
        *v = addi(*v, 15000);
    }

    // collect Resistance pots if not immune -- All Classes
    if tr(BI_IPOIS) == 0 && tr(BI_ACUREPOIS) <= 20 {
        k = 0;
        count_up(v, &mut k, 4, tr(BI_ARESPOIS), 300);
    }

    // Reward Resistance Potions for Warriors
    if tr(BI_CLASS) == CLASS_WARRIOR && tr(BI_MAXDEPTH) > 20 {
        k = 0;
        // collect pots if not immune
        if tr(BI_IFIRE) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESHEAT), 500);
        }
        k = 0;
        // collect pots if not immune
        if tr(BI_ICOLD) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESCOLD), 500);
        }
        k = 0;
        // collect pots if not immune
        if tr(BI_IPOIS) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESPOIS), 500);
        }
    }

    // Reward ident
    k = 0;
    if tr(BI_CLEVEL) >= 10 {
        count_up(v, &mut k, 5, tr(BI_AID), 6000);
        if tr(BI_STR) >= 15 {
            count_up(v, &mut k, 15, tr(BI_AID), 600);
        }
    }
    // Reward ID if I am carrying a {magical} or {excellent} item
    if tr(BI_ALL_NEED_ID) != 0 {
        k = 0;
        while k < tr(BI_ALL_NEED_ID) && k < tr(BI_AID) {
            *v = add(*v, 6000);
            k += 1;
        }
    }

    //  Reward PFE carry lots of these
    k = 0;
    count_up(v, &mut k, 10, tr(BI_APFE), 10000);
    count_up(v, &mut k, 25, tr(BI_APFE), 2000);
    //  Reward Glyph- Rune of Protection-  carry lots of these
    k = 0;
    count_up(v, &mut k, 10, tr(BI_AGLYPH), 10000);
    count_up(v, &mut k, 25, tr(BI_AGLYPH), 2000);
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_AGLYPH), 2500);
        count_up(v, &mut k, 75, tr(BI_AGLYPH), 2500);
    }

    // Reward Scroll of Mass Genocide, only when fighting Morgoth
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 99, tr(BI_AMASSBAN), 2500);
    }

    let basics_end = *v;

    // Reward recall
    k = 0;
    if tr(BI_CLEVEL) > 7 {
        count_up(v, &mut k, 3, tr(BI_RECALL), 50000);
        if tr(BI_STR) >= 15 {
            count_up(v, &mut k, 7, tr(BI_RECALL), 5000);
        }
        // Deep borgs need the rod to avoid low mana traps
        if tr(BI_MAXDEPTH) >= 50 && has(iv.kv_rod_recall) != 0 {
            *v = addi(*v, 12000);
        }
    }

    // Reward phase
    k = 1;
    // first phase door is very important
    if tr(BI_APHASE) != 0 {
        *v = addi(*v, 50000);
    }
    count_up(v, &mut k, 8, tr(BI_APHASE), 500);
    if tr(BI_STR) >= 15 {
        count_up(v, &mut k, 15, tr(BI_APHASE), 500);
    }

    // Reward escape (staff of teleport or artifact)
    k = 0;
    count_up(v, &mut k, 2, tr(BI_AESCAPE), 10000);
    if tr(BI_MAXDEPTH) > 70 {
        k = 0;
        count_up(v, &mut k, 3, tr(BI_AESCAPE), 10000);
    }

    // Reward teleport scroll
    k = 0;
    if tr(BI_CLEVEL) >= 3 && tr(BI_ATELEPORT) != 0 {
        *v = add(*v, 10000);
    }
    if tr(BI_CLEVEL) >= 7 {
        count_up(v, &mut k, 3, tr(BI_ATELEPORT), 10000);
    }
    if tr(BI_CLEVEL) >= 30 {
        count_up(v, &mut k, 10, tr(BI_ATELEPORT), 10000);
    }

    // Reward Teleport Level scrolls
    k = 0;
    if tr(BI_CLEVEL) >= 15 {
        count_up(v, &mut k, 5, tr(BI_ATELEPORTLVL), 5000);
    }

    let escape_end = *v;

    // carry a couple of *Healing* for emergency, store the rest
    let ezheal = |v: &mut i32| {
        let mut k = 0;
        if tr(BI_MAXDEPTH) >= 46 {
            if tr(BI_PREP_BIG_FIGHT) != 0 {
                count_up(v, &mut k, 1, tr(BI_AEZHEAL), 10000);
            } else {
                count_up(v, &mut k, 2, tr(BI_AEZHEAL), 10000);
            }
        }
    };

    // *** Healing ***
    // !TODO !FIX make sure these numbers make sense for the new classes
    let class = tr(BI_CLASS);
    if class == CLASS_WARRIOR || class == CLASS_ROGUE || class == CLASS_BLACKGUARD {
        k = 0;
        count_up(v, &mut k, 15, tr(BI_AHEAL), 8000);

        ezheal(v);

        // These guys need to carry the rods more, town runs low on supply.
        k = 0;
        count_up(v, &mut k, 6, has(iv.kv_rod_healing), 20000);
    } else if class == CLASS_RANGER
        || class == CLASS_PALADIN
        || class == CLASS_NECROMANCER
        || class == CLASS_MAGE
    {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_AHEAL), 4000);

        ezheal(v);

        if tr(BI_CLASS) == CLASS_PALADIN {
            // Reward heal potions
            k = 0;
            count_up(v, &mut k, 3, has(iv.kv_potion_healing), 5000);
        }

        // These guys need to carry the rods more, town runs low on supply.
        k = 0;
        count_up(v, &mut k, 4, has(iv.kv_rod_healing), 20000);
    } else if class == CLASS_PRIEST || class == CLASS_DRUID {
        // Level 1 priests are given a Potion of Healing.  It is better
        // for them to sell that potion and buy equipment or several
        // Cure Crits with it.
        if tr(BI_CLEVEL) == 1 {
            k = 0;
            count_down(v, &mut k, 10, has(iv.kv_potion_healing), 2000);
        }
        // Reward heal potions
        k = 0;
        count_up(v, &mut k, 5, has(iv.kv_potion_healing), 2000);

        ezheal(v);
    }

    // Collecting Potions, prepping for Morgoth/Sauron fight
    // only carry them if we aren't prepping, otherwise they store at
    // home
    if tr(BI_MAXDEPTH) >= 99 && tr(BI_PREP_BIG_FIGHT) == 0 {
        k = 0;
        count_up(v, &mut k, 99, has(iv.kv_potion_healing), 8000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_AEZHEAL), 10000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_ASPEED), 8000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_ALIFE), 10000);
        k = 0;
        if tr(BI_CLASS) != CLASS_WARRIOR {
            count_up(v, &mut k, 99, has(iv.kv_potion_restore_mana), 5000);
        }
        k = 0;
        count_up(v, &mut k, 40, has(iv.kv_mush_stoneskin), 5000);

        // Sauron is dead -- store them unless I have enough
        if tr(BI_SAURON_DEAD) != 0 {
            // Reward Scroll of Mass Genocide, only when fighting Morgoth
            k = 0;
            count_up(v, &mut k, 99, tr(BI_AMASSBAN), 2500);
        }
    }

    // Restore Mana
    if tr(BI_MAXSP) > 100 {
        k = 0;
        count_up(v, &mut k, 10, has(iv.kv_potion_restore_mana), 4000);
        k = 0;
        count_up(v, &mut k, 100, tr(BI_ASTFMAGI), 4000);
    }

    // Reward Cure Critical.  Heavy reward on first 5
    if tr(BI_CLEVEL) < 35 && tr(BI_CLEVEL) > 10 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_ACCW), 5000);
    } else if tr(BI_CLEVEL) >= 35 {
        // Reward cure critical.  Later on in game.
        k = 0;
        count_up(v, &mut k, 10, tr(BI_ACCW), 5000);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 15, tr(BI_ACCW), 500);
        }
    }

    // Reward cure serious -- only reward serious if low on crits
    if tr(BI_ACCW) < 5 && tr(BI_MAXCLEVEL) > 10 && (tr(BI_CLEVEL) < 35 || tr(BI_RCONF) == 0) {
        k = 0;
        count_up(v, &mut k, 7, tr(BI_ACSW), 50);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 10, tr(BI_ACSW), 5);
        }
    }

    // Reward cure light -- Low Level Characters
    if tr(BI_ACCW) + tr(BI_ACSW) < 5 && tr(BI_CLEVEL) < 8 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACLW), 550);
    }

    // Reward Cures
    if tr(BI_RCONF) == 0 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_FOOD_CURE_CONF), 400);
    }
    if tr(BI_RBLIND) == 0 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_FOOD_CURE_BLIND), 300);
    }
    if tr(BI_RPOIS) == 0 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACUREPOIS), 250);
    }

    let healing_end = *v;

    // *** Detection ***

    // Reward detect trap
    k = 0;
    count_up(v, &mut k, 1, tr(BI_ADETTRAP), 4000);

    // Reward detect door
    k = 0;
    count_up(v, &mut k, 1, tr(BI_ADETDOOR), 2000);

    // Reward detect evil
    if tr(BI_ESP) == 0 {
        k = 0;
        count_up(v, &mut k, 1, tr(BI_ADETEVIL), 1000);
    }

    // Reward magic mapping
    k = 0;
    count_up(v, &mut k, 1, tr(BI_AMAGICMAP), 4000);

    // Reward call lite
    if tr(BI_CLASS) != CLASS_NECROMANCER {
        k = 0;
        count_up(v, &mut k, 1, tr(BI_ALITE), 1000);
    }

    // Genocide scrolls. Just scrolls, mainly used for Morgoth
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 10, has(iv.kv_scroll_mass_banishment), 10000);
        count_up(v, &mut k, 25, has(iv.kv_scroll_mass_banishment), 2000);
    }

    // Reward speed potions/rods/staves (but no staves deeper than depth 95)
    k = 0;
    count_up(v, &mut k, 20, tr(BI_ASPEED), 5000);

    // Reward Recharge ability
    if tr(BI_ARECHARGE) != 0 && tr(BI_MAXDEPTH) < 99 {
        *v = add(*v, 5000);
    }

    let detection_end = *v;

    // *** Missiles ***

    // Reward missiles
    if tr(BI_CLASS) == CLASS_RANGER || tr(BI_CLASS) == CLASS_WARRIOR {
        k = 0;
        count_up(v, &mut k, 40, tr(BI_AMISSILES), 100);
        if tr(BI_STR) > 15 && tr(BI_STR) <= 18 {
            count_up(v, &mut k, 80, tr(BI_AMISSILES), 10);
        }
        if tr(BI_STR) > 18 {
            count_up(v, &mut k, 180, tr(BI_AMISSILES), 8);
        }

        // penalize use of too many quiver slots
        k = 4;
        while k < tr(BI_QUIVER_SLOTS) {
            *v = sub(*v, 10000);
            k += 1;
        }
    } else {
        k = 0;
        count_up(v, &mut k, 20, tr(BI_AMISSILES), 100);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 50, tr(BI_AMISSILES), 10);
        }
        // Don't carry too many
        if tr(BI_STR) <= 15 && tr(BI_AMISSILES) > 20 {
            *v = sub(*v, 1000);
        }
        // penalize use of too many quiver slots
        k = 2;
        while k < tr(BI_QUIVER_SLOTS) {
            *v = sub(*v, 10000);
            k += 1;
        }
    }

    // cursed arrows are "bad"
    *v = sub(*v, 1000 * i64::from(tr(BI_AMISSILES_CURSED)));

    // ego arrows are worth a bonus
    *v = add(*v, 100 * i64::from(tr(BI_AMISSILES_SPECIAL)));

    let missiles_end = *v;

    // *** Various ***

    //  -- Reward carrying a staff of destruction.
    if tr(BI_ASTFDEST) != 0 {
        *v = add(*v, 5000);
    }
    k = 0;
    count_up(v, &mut k, 9, tr(BI_ASTFDEST), 200);

    //  -- Reward carrying a wand of Teleport Other.
    if tr(BI_ATPORTOTHER) != 0 {
        *v = add(*v, 5000);
    }
    // Much greater reward for Warrior
    if tr(BI_CLASS) == CLASS_WARRIOR && tr(BI_ATPORTOTHER) != 0 {
        *v = add(*v, 50000);
    }
    // reward per charge
    k = 0;
    count_up(v, &mut k, 15, tr(BI_ATPORTOTHER), 5000);

    //  -- Reward carrying an attack wand.
    if (has(iv.kv_wand_magic_missile) != 0 || has(iv.kv_wand_stinking_cloud) != 0)
        && tr(BI_MAXDEPTH) < 30
    {
        *v = add(*v, 5000);
    }
    if has(iv.kv_wand_annihilation) != 0 && tr(BI_CDEPTH) < 30 {
        *v = add(*v, 5000);
    }
    // Much greater reward for Warrior or lower level
    if (tr(BI_CLASS) == CLASS_WARRIOR || tr(BI_CLEVEL) <= 20)
        && (has(iv.kv_wand_magic_missile) != 0
            || has(iv.kv_wand_annihilation) != 0
            || has(iv.kv_wand_stinking_cloud) != 0)
    {
        *v = add(*v, 10000);
    }
    // reward per charge
    *v = add(*v, i64::from(tr(BI_GOOD_W_CHG)) * 50);

    // These staves are great but do not clutter inven with them
    //  -- Reward carrying a staff of holiness/power
    if tr(BI_GOOD_S_CHG) != 0 {
        *v = add(*v, 2500);
    }
    k = 0;
    count_up(v, &mut k, 3, tr(BI_GOOD_S_CHG), 500);

    // Rods of attacking are good too
    k = 0;
    count_up(v, &mut k, 6, tr(BI_AROD1), 8000);
    k = 0;
    count_up(v, &mut k, 6, tr(BI_AROD2), 12000);

    SupplyScore {
        basics: basics_end,
        escape: escape_end.wrapping_sub(basics_end),
        healing: healing_end.wrapping_sub(escape_end),
        detection: detection_end.wrapping_sub(healing_end),
        missiles: missiles_end.wrapping_sub(detection_end),
        devices: value.wrapping_sub(missiles_end),
    }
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

fn native_stat_power(input: StatPower) -> i32 {
    let mut value = 0;
    // Reward being at max stat
    let need = input.needed;
    if !need[STAT_STR as usize] {
        value = addi(value, 50000);
    }
    if !need[STAT_INT as usize] {
        value = addi(value, 20000);
    }
    if !need[STAT_WIS as usize] {
        value = addi(value, 20000);
    }
    if !need[STAT_DEX as usize] {
        value = addi(value, 50000);
    }
    if !need[STAT_CON as usize] {
        value = addi(value, 50000);
    }

    if input.casting_stat.is_some_and(|stat| !need[stat]) {
        value = addi(value, 50000);
    }

    // Reward stat potions
    let amt = input.potions;
    if amt[STAT_STR as usize] != 0 && input.current[STAT_STR as usize] < 18 + 100 {
        value = addi(value, 550000);
    }
    if amt[STAT_INT as usize] != 0 && input.current[STAT_INT as usize] < 18 + 100 {
        value = addi(value, 520000);
    }
    if input.casting_stat.is_some_and(|stat| amt[stat] != 0 && input.current[stat] < 118) {
        value = addi(value, 575000);
    }
    if amt[STAT_WIS as usize] != 0 && input.current[STAT_WIS as usize] < 18 + 100 {
        value = addi(value, 520000);
    }
    if amt[STAT_DEX as usize] != 0 && input.current[STAT_DEX as usize] < 18 + 100 {
        value = addi(value, 550000);
    }
    if amt[STAT_CON as usize] != 0 && input.current[STAT_CON as usize] < 18 + 100 {
        value = addi(value, 550000);
    }

    value
}

fn native_pack_utility(input: PackUtility) -> i32 {
    let mut value = 0;
    // Reward Remove Curse
    if input.cursed_item {
        if input.strong_remove_curse {
            value = addi(value, 90000);
        }
        if input.remove_curse {
            value = addi(value, 90000);
        }
    }

    // Restore experience
    if input.restore_experience {
        value = addi(value, 50000);
    }

    // *** Enchantment ***

    // Reward enchant armor
    if input.enchant_armor.available < 1000 && input.enchant_armor.needed {
        value = add(value, 540);
    }

    // Reward enchant weapon to hit
    if input.enchant_to_hit.available < 1000 && input.enchant_to_hit.needed {
        value = add(value, 540);
    }

    // Reward enchant weapon to damage
    if input.enchant_damage.available < 1000 && input.enchant_damage.needed {
        value = add(value, 500);
    }

    // Reward *enchant weapon* to damage
    if input.strong_enchant_weapon {
        value = add(value, 5000);
    }

    // Reward *enchant armour*
    if input.strong_enchant_armor {
        value = add(value, 5000);
    }

    // Reward empty slots (up to 6)
    let mut k = 1;
    count_up(&mut value, &mut k, 6, input.empty_slots, 40);

    // first empty slot is highly rewarded
    if input.empty_slots != 0 {
        value = add(value, 4000);
    }

    value
}

fn native_digger_power(input: DiggerPower) -> i32 {
    if input.max_depth <= 40 && input.max_depth >= 25 && input.gold < 100000
        && !input.wielding_digger && input.diggers == 1
    {
        5000
    } else {
        0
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
    track_r::digger_power(input, native_digger_power)
}

fn native_book_power(input: BookPower<'_>) -> i32 {
    let mut value = 0;
    if input.dungeon {
        for spell in input.spells {
            if i32::from(spell.level) > input.max_level {
                continue;
            }
            if i32::from(spell.mana) > input.max_mana {
                continue;
            }
            value = add(value, 15000);
        }
    } else {
        let mut when = 99;
        for spell in input.spells {
            let level = i32::from(spell.level);
            if level < when {
                when = level;
            }
        }
        if when > 5 && when >= input.max_level + 2 {
            return 0;
        }
        let mut k = 0;
        count_up(&mut value, &mut k, 1, input.copies, 500000);
        if input.strength > 5 {
            count_up(&mut value, &mut k, 2, input.copies, 10000);
        }
    }
    value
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
        score = score.wrapping_add(track_r::book_power(input, native_book_power));
    }
    score
}

fn native_encumbrance(input: Encumbrance) -> i32 {
    if input.weight > input.capacity / 2 {
        let immediate = input.last_item.is_some_and(|item| {
            let usable = |option: Option<Enchantment>| {
                option.is_some_and(|stock| stock.available < 1000 && stock.needed)
            };
            item.aware && (usable(item.enchant_armor)
                || usable(item.enchant_to_hit)
                || usable(item.enchant_damage)
                || item.strong_enchantment
                || item.stat_potion)
        });
        if !immediate {
            let over = (input.weight - input.capacity / 2) / (input.capacity / 10);
            return sub(0, i64::from(over) * 1000);
        }
    }
    0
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
    track_r::pack_encumbrance(input, native_encumbrance)
}

/// Helper function -- calculate power of inventory
fn borg_power_inventory(st: &BorgState) -> i32 {
    let tr = |i| st.borg.tr(i);
    let has = |kv: i32| st.borg.has[kv as usize] != 0;
    let iv = &st.item_val;

    let supplies = track_r::inventory_supplies(
        || inventory_supplies(st),
        || native_inventory_supplies(st),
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
        .wrapping_add(track_r::inventory_stats(stats, native_stat_power))
        .wrapping_add(track_r::inventory_utility(utility, native_pack_utility))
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
