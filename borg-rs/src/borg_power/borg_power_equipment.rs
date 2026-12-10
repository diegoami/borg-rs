//! The power of the worn equipment and its activations (`borg_power_equipment_as`).
//!
//! Moved from `borg_power.rs` (Track O2, O14), no body changed.

use super::*;
use crate::borg_types::ActIdx;

/// The bonus of one activation, the `else if` chain of
/// `borg_power_equipment()` in C order (the first matching index wins; an
/// index no entry names gets 0).
pub(super) fn activation_bonus(a: &ActivationIds, class: i32, clevel: i32, act: ActIdx) -> i32 {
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

    let chain: [(ActIdx, i32); 160] = [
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

/// Helper function -- calculate "power" of equipment
pub(crate) fn borg_power_equipment(st: &BorgState) -> i32 {
    borg_power_equipment_as(st, &Me::of(st))
}

/// `borg_power_equipment` reading the Borg's own records from `me` (Track O, O4).
pub(crate) fn borg_power_equipment_as(st: &BorgState, me: &Me) -> i32 {
    let tr = |i: u32| me.borg.tr(i);
    let cfg = |i: u32| st.cfg(i) != 0;
    let items = &me.items;

    let mut value: i32 = 0;

    // Obtain the "hold" value (weight limit for weapons)
    let hold = crate::knowledge::adj_str_hold(tr(BI_STR_INDEX) as usize);

    // *** Analyze weapon ***

    // Examine current weapon
    let item = &items[inven(WIELD)];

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
    // Elemental brands (patched carry 0153): x2 for the vulnerable, then x3.
    // The stock Borg (the vanilla build) has one trait of each of acid,
    // lightning, fire and cold, valued 4, 5, 3 and 3, and none for poison.
    let stock = cfg!(feature = "vanilla-angband");
    if tr(BI_WB_ACID2) != 0 {
        value = addi(value, part(4));
    }
    if tr(BI_WB_ELEC2) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WB_FIRE2) != 0 {
        value = addi(value, part(if stock { 3 } else { 4 }));
    }
    if tr(BI_WB_COLD2) != 0 {
        value = addi(value, part(if stock { 3 } else { 4 }));
    }
    if !stock && tr(BI_WB_POIS2) != 0 {
        value = addi(value, part(6));
    }
    if tr(BI_WB_ACID3) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WB_ELEC3) != 0 {
        value = addi(value, part(6));
    }
    if tr(BI_WB_FIRE3) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WB_COLD3) != 0 {
        value = addi(value, part(5));
    }
    if tr(BI_WB_POIS3) != 0 {
        value = addi(value, part(7));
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

    // *** Analyze bow ***

    // Examine current bow
    let item = &items[inven(BOW)];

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

    // slings force you to carry heavy ammo.  Penalty for that unless you
    // have lots of str
    if i32::from(item.sval) == st.item_val.sv_sling && item.art_idx == crate::borg_types::ArtIdx::NONE && tr(BI_STR) < 9 {
        value = sub(value, 5000);
    }

    // Bonus if level 1 to buy a sling, they are cheap ranged weapons
    if i32::from(item.sval) == st.item_val.sv_sling && tr(BI_CLEVEL) == 1 && tr(BI_STR) >= 9 {
        value = addi(value, 8000);
    }

    // Reward "bonus to hit"
    value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 100);

    // extra damage for some
    if cfg(BORG_WORSHIPS_DAMAGE) {
        value = add(value, i64::from(tr(BI_TOHIT) + i32::from(item.to_h)) * 25);
    }

    // Prefer bows
    if tr(BI_FAST_SHOTS) != 0 && tr(BI_AMMO_TVAL) == TV_ARROW as i32 {
        value = add(value, 30000);
    }

    // It is hard to hold a heavy weapon
    if hold < i32::from(item.weight) / 10 {
        value = sub(value, 500000);
    }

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

    value = add(value, i64::from(tr(BI_MOD_MOVES)) * 3000);
    value = add(value, i64::from(tr(BI_DAM_RED)) * 10000);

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

    // Reward strength bonus
    value = add(value, i64::from(tr(BI_STR_INDEX)) * 100);

    // Reward spell stat bonus
    let spell_stat = borg_spell_stat(&st.game);
    if spell_stat >= 0 {
        value = add(value, i64::from(tr(BI_STR_INDEX + spell_stat as u32)) * 500);

        // Bonus for sp.
        if cfg(BORG_WORSHIPS_MANA) {
            value = add(value, i64::from(tr(BI_SP_ADJ) / 2) * 255);
        } else {
            value = add(value, i64::from(tr(BI_SP_ADJ) / 2) * 155);
        }

        // bonus for low fail rate
        value = addi(
            value,
            (100 - i32::from(st.game.spell_chance(crate::borg_types::SpellIdx(0)))).wrapping_mul(100),
        );

        // should try to get min fail to 0
        if st.game.has(PF_ZERO_FAIL) {
            // other fail rates
            if i32::from(st.game.spell_chance(crate::borg_types::SpellIdx(0))) < 1 {
                value = add(value, 30000);
            }
        }
    }

    // Dexterity Bonus --good for attacking and ac
    if tr(BI_DEX_INDEX) <= 37 {
        // Reward bonus
        value = add(value, i64::from(tr(BI_DEX_INDEX)) * 120);
    }

    // Constitution Bonus
    if tr(BI_CON_INDEX) <= 37 {
        if cfg(BORG_WORSHIPS_HP) {
            value = add(value, i64::from(tr(BI_CON_INDEX)) * 250);
            // Reward hp bonus
            // This is a bit weird because we are not really giving
            // a bonus for what hp you have, but the 'bonus'
            // hp you get getting over 800hp is very important.
            if tr(BI_HP_ADJ) < 800 {
                value = add(value, i64::from(tr(BI_HP_ADJ)) * 450);
            } else {
                value = add(value, i64::from(tr(BI_HP_ADJ) - 800) * 100 + 350 * 500);
            }
        } else {
            // does not worship hp
            value = add(value, i64::from(tr(BI_CON_INDEX)) * 150);
            // Reward hp bonus
            // This is a bit weird because we are not really giving
            // a bonus for what hp you have, but the 'bonus'
            // hp you get getting over 500hp is very important.
            if tr(BI_HP_ADJ) < 500 {
                value = add(value, i64::from(tr(BI_HP_ADJ)) * 350);
            } else {
                value = add(value, i64::from(tr(BI_HP_ADJ) - 500) * 100 + 350 * 500);
            }
        }
    }

    // HACK - a small bonus for adding to stats even above max.
    //        This will allow us to swap a ring of int +6 for
    //        our ring of int +2 even though we are at max int because
    //        we are wielding a weapon that has +4 int
    //        later it might be nice to swap to a weapon that does not
    //        have an int bonus
    for i in 0..STAT_MAX {
        value = addi(value, tr(BI_ASTR + i));
    }

    // Tiny rewards
    value = add(value, i64::from(tr(BI_DISP)) * 2);
    value = add(value, i64::from(tr(BI_DISM)) * 2);
    value = add(value, i64::from(tr(BI_DEV)) * 25);
    value = add(value, i64::from(tr(BI_SAV)) * 25);
    // perfect saves are very nice
    if tr(BI_SAV) > 99 {
        value = addi(value, 10000);
    }
    value = add(value, i64::from(tr(BI_STL)) * 2);
    value = add(value, i64::from(tr(BI_SRCH)));
    value = add(value, i64::from(tr(BI_THN)) * 5);
    value = add(value, i64::from(tr(BI_THB)) * 35);
    value = add(value, i64::from(tr(BI_THT)) * 2);
    value = add(value, i64::from(tr(BI_DIG)) * 2);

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

    // *** Reward powerful armor ***

    // Reward armor
    let armor = tr(BI_ARMOR);
    if cfg(BORG_WORSHIPS_AC) {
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

    // *** Penalize various things ***

    // Penalize various flags
    if tr(BI_CRSAGRV) != 0 {
        value = sub(value, 800000);
    }
    if tr(BI_CRSHPIMP) != 0 {
        value = subi(value, 35000);
    }
    if tr(BI_CLASS) != CLASS_WARRIOR && tr(BI_CRSMPIMP) != 0 {
        value = subi(value, 15000);
    }
    if (tr(BI_CLASS) == CLASS_MAGE
        || tr(BI_CLASS) == CLASS_PRIEST
        || tr(BI_CLASS) == CLASS_DRUID
        || tr(BI_CLASS) == CLASS_NECROMANCER)
        && tr(BI_CRSMPIMP) != 0
    {
        value = subi(value, 15000);
    }
    if tr(BI_CRSFEAR) != 0 {
        value = sub(value, 400000);
    }
    if tr(BI_CRSFEAR) != 0 && tr(BI_CLASS) != CLASS_MAGE {
        value = sub(value, 200000);
    }
    if tr(BI_CRSDRAIN_XP) != 0 {
        value = sub(value, 400000);
    }
    if tr(BI_CRSFVULN) != 0 {
        value = subi(value, 30000);
    }
    if tr(BI_CRSEVULN) != 0 {
        value = subi(value, 30000);
    }
    if tr(BI_CRSCVULN) != 0 {
        value = subi(value, 30000);
    }
    if tr(BI_CRSAVULN) != 0 {
        value = subi(value, 30000);
    }

    if tr(BI_CRSTELE) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSENVELOPING) != 0 {
        value = sub(value, 50000);
    }
    if tr(BI_CRSIRRITATION) != 0 {
        value = sub(value, 20000);
    }
    if tr(BI_CRSPOIS) != 0 {
        value = sub(value, 10000);
    }
    if tr(BI_CRSSIREN) != 0 {
        value = sub(value, 800000);
    }
    if tr(BI_CRSHALU) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSPARA) != 0 {
        value = sub(value, 800000);
    }
    if tr(BI_CRSSDEM) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSSDRA) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSSUND) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSSTONE) != 0 && tr(BI_SPEED) < 140 {
        value = sub(value, 10000);
    }
    if tr(BI_CRSSTEELSKIN) != 0 && tr(BI_SPEED) < 140 {
        value = sub(value, 10000);
    }
    if tr(BI_CRSNOTEL) != 0 {
        value = sub(value, 700000);
    }
    if tr(BI_CRSTWEP) != 0 {
        value = sub(value, 100000);
    }
    if tr(BI_CRSAIRSWING) != 0 {
        value = sub(value, 10000);
    }
    if tr(BI_CRSUNKNO) != 0 {
        value = sub(value, 9999999);
    }

    // (C has a disabled `#if 0` Morgoth block here.)

    // bonus for something with multiple useful bonuses
    value = add(value, 3000 * i64::from(tr(BI_MULTIPLE_BONUSES)));

    // bonus for wearing something that needs an ID
    value = add(value, 10000 * i64::from(tr(BI_WORN_NEED_ID)));

    let act_max = i32::from(crate::knowledge::z_info().act_max);
    for act in 1..act_max {
        let n = me.borg.activation[act as usize];
        if n == 0 {
            continue;
        }
        // an extra bonus for activations; the bonus is per item that has
        // this activation
        let bonus = activation_bonus(&st.act, tr(BI_CLASS), tr(BI_CLEVEL), ActIdx(act));
        value = addi(value, bonus.wrapping_mul(n));
    }

    // Hack-- Reward the borg for carrying a NON-ID items that have random
    // powers
    if items[inven(OUTER)].iqty != 0 {
        let item = &items[inven(OUTER)];
        if borg_ego_has_random_power(item.ego_idx) && !item.ident {
            value = add(value, 999999);
        }
    }

    // `borg_item_weight(&borg_items[slot])`
    let weight = |off: usize| i32::from(borg_item_weight(&items[inven(off)]));

    // *** Penalize armor weight ***
    if tr(BI_STR_INDEX) < 15 {
        if weight(BODY) > 200 {
            value = subi(value, (weight(BODY) - 200).wrapping_mul(15));
        }
        if weight(HEAD) > 30 {
            value = subi(value, 250);
        }
        if weight(ARM) > 10 {
            value = subi(value, 250);
        }
        if weight(FEET) > 50 {
            value = subi(value, 250);
        }
    }

    // Compute the total armor weight
    let mut cur_wgt: i32 = 0;
    cur_wgt += weight(BODY);
    cur_wgt += weight(HEAD);
    cur_wgt += weight(ARM);
    cur_wgt += weight(OUTER);
    cur_wgt += weight(HANDS);
    cur_wgt += weight(FEET);

    // Determine the weight allowance
    let max_wgt = st.game.class().spell_weight;

    // Heavy armor hurts magic
    if st.game.class().total_spells != 0 && (cur_wgt - max_wgt) / 10 > 0 {
        let over = (cur_wgt - max_wgt) / 10;
        // max sp must be calculated in case it changed with the armor
        let mut max_sp = tr(BI_SP_ADJ) / 100 + 1;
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

    // Result
    value
}
