//! The danger of a monster's blows (`borg_danger_physical`) and the safe spots around the Borg.
//!
//! Moved from `borg_danger.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Calculate base danger from a monster's physical attacks
/// (`borg_danger_physical`).
///
/// We attempt to take account of various resistances, both in
/// terms of actual damage, and special effects, as appropriate.
///
/// We reduce the danger from distant "sleeping" monsters.
/// PFE reduces my fear of an area.
pub(super) fn borg_danger_physical(
    game: &crate::game_view::LiveGame, magic: &crate::borg_magic::MagicState,
    me: &Me,
    kill: &BorgKill,
    flags: SpellFlags,
    full_damage: bool,
) -> i32 {
    let mut n: i32 = 0;
    let mut pfe = false;

    let mut ac: i16 = me.borg.tr(BI_ARMOR) as i16;

    // shields gives +50 to ac and deflects some missiles and balls
    if me.borg.temp.shield {
        ac = (i32::from(ac) + 50) as i16;
    }

    // PFE gives a protection.
    // Apply PROTECTION_FROM_EVIL
    if pfe_applies(me, kill) {
        pfe = true;
    }

    // Mega-Hack -- unknown monsters (or "player ghosts"
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return 1000;
    }
    if i32::from(kill.r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1 {
        return 1000;
    }

    let r_idx = kill.r_idx;
    let level = crate::knowledge::race(r_idx).level;
    let half = !flags.attacking && pfe;

    // Analyze each physical attack
    for k in 0..usize::from(crate::knowledge::z_info().mon_blows_max) {
        let mut z: i32 = 0;

        // Extract the attack infomation
        let Some(blow) = crate::knowledge::race_blow(r_idx, k) else {
            // Done
            break;
        };
        let d_dice = blow.dice;
        let d_side = blow.sides;

        let mut power: i32 = 0;

        // Analyze the attack
        let effect = crate::borg_fight_attack::borg_mon_blow_effect(blow.effect_name.to_bytes()) as u32;
        match effect {
            MONBLOW_HURT => {
                z = d_dice * d_side;
                // fudge- some baddies kick and they tend to KO.  Avoid close
                // combat like the plague.  10d2 is common but take any very
                // low sides and high dice count as dangerous
                if d_side < 3 && d_dice > 5 {
                    n += 400;
                }
                power = 60;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_POISON => 'b: {
                z = d_dice * d_side;
                power = 5;
                if me.borg.tr(BI_RPOIS) != 0 {
                    break 'b;
                }
                if me.borg.temp.res_pois {
                    break 'b;
                }
                // Add fear for the effect
                z += 10;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_DISENCHANT => 'b: {
                z = d_dice * d_side;
                power = 20;
                if me.borg.tr(BI_RDIS) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                z += 500;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_DRAIN_CHARGES => {
                z = d_dice * d_side;
                // Add fear for the effect
                z += 20;
                power = 15;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_EAT_GOLD => 'b: {
                z = d_dice * d_side;
                // if in town and low level avoid them stupid urchins
                if me.borg.tr(BI_CLEVEL) < 5 {
                    z += 50;
                }
                power = 5;
                if 100 <= crate::knowledge::adj_dex_safe(me.borg.tr(BI_DEX_INDEX) as usize)
                    + me.borg.tr(BI_CLEVEL)
                {
                    break 'b;
                }
                if me.borg.tr(BI_GOLD) < 100 {
                    break 'b;
                }
                if me.borg.tr(BI_GOLD) > 100000 {
                    break 'b;
                }
                // Add fear for the effect
                z += 5;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_EAT_ITEM => 'b: {
                z = d_dice * d_side;
                power = 5;
                if 100 <= crate::knowledge::adj_dex_safe(me.borg.tr(BI_DEX_INDEX) as usize)
                    + me.borg.tr(BI_CLEVEL)
                {
                    break 'b;
                }
                // Add fear for the effect
                z += 5;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_EAT_FOOD => 'b: {
                z = d_dice * d_side;
                power = 5;
                if me.borg.tr(BI_FOOD) > 5 {
                    break 'b;
                }
                // Add fear for the effect
                z += 5;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_EAT_LIGHT => 'b: {
                z = d_dice * d_side;
                power = 5;
                let light = &me.items[inven_light()];
                if light.timeout == 0 || crate::knowledge::flag_has(&light.flags, OF_NO_FUEL as i32) {
                    break 'b;
                }
                if me.borg.tr(BI_AFUEL) > 5 {
                    break 'b;
                }
                // Add fear for the effect
                z += 5;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_ACID => 'b: {
                if me.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = d_dice * d_side;
                if me.borg.tr(BI_RACID) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_acid && me.borg.tr(BI_VACID) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VACID) != 0 && !me.borg.temp.res_acid {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                z += 200; // We don't want our armour corroded.
                if half {
                    z /= 2;
                }
            }

            MONBLOW_ELEC => 'b: {
                if me.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = d_dice * d_side;
                power = 10;
                if me.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_elec && me.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VELEC) != 0 && !me.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                z *= 2;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_FIRE => 'b: {
                if me.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                z = d_dice * d_side;
                power = 10;
                if me.borg.tr(BI_RFIRE) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_fire && me.borg.tr(BI_VFIRE) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VFIRE) != 0 && !me.borg.temp.res_fire {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                z *= 2;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_COLD => 'b: {
                if me.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                z = d_dice * d_side;
                power = 10;
                if me.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                /* the stock Borg tests the temporary acid resistance here (0004) */
                let temp_res = if cfg!(feature = "vanilla-angband") { me.borg.temp.res_acid } else { me.borg.temp.res_cold };
                if temp_res {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VCOLD) != 0 && !me.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                z *= 2;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_BLIND => 'b: {
                z = d_dice * d_side;
                power = 2;
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                z += 10;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    z += 75;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_CONFUSE => 'b: {
                z = d_dice * d_side;
                power = 10;
                if me.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                z += 200;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    z += 200;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_TERRIFY => 'b: {
                z = d_dice * d_side;
                power = 10;
                if me.borg.tr(BI_RFEAR) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                z *= 2;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_PARALYZE => 'b: {
                z = d_dice * d_side;
                power = 2;
                if me.borg.tr(BI_FRACT) != 0 {
                    break 'b;
                }
                z += 200;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_STR => 'b: {
                z = d_dice * d_side;
                if me.borg.tr(BI_SSTR) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_CSTR) <= 3 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, RESTORATION) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REVITALIZE) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, UNHOLY_REPRIEVE) {
                    break 'b;
                }
                z += 150;
                // extra scary to have str drain below 10
                if me.borg.tr(BI_CSTR) < 10 {
                    z += 100;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_DEX => 'b: {
                z = d_dice * d_side;
                if me.borg.tr(BI_SDEX) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_CDEX) <= 3 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, RESTORATION) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REVITALIZE) {
                    break 'b;
                }
                z += 150;
                // extra scary to have drain below 10
                if me.borg.tr(BI_CDEX) < 10 {
                    z += 100;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_CON => 'b: {
                z = d_dice * d_side;
                if me.borg.tr(BI_SCON) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_CCON) <= 3 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, RESTORATION) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REVITALIZE) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, UNHOLY_REPRIEVE) {
                    break 'b;
                }
                // Add fear for the effect
                z += 150;
                // extra scary to have con drain below 8
                /* the stock Borg tests strength here (0107) */
                if me.borg.tr(if cfg!(feature = "vanilla-angband") { BI_CSTR } else { BI_CCON }) < 8 {
                    z += 100;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_INT => 'b: {
                z = d_dice * d_side;
                if me.borg.tr(BI_SINT) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_CINT) <= 3 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, RESTORATION) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REVITALIZE) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, UNHOLY_REPRIEVE) {
                    break 'b;
                }
                z += 150;
                // extra scary for spell caster
                if borg_spell_stat(&game) == STAT_INT as i32 {
                    z += 50;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_WIS => 'b: {
                z = d_dice * d_side;
                if me.borg.tr(BI_SWIS) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_CWIS) <= 3 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, RESTORATION) {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REVITALIZE) {
                    break 'b;
                }
                z += 150;
                // extra scary for pray'er
                if borg_spell_stat(&game) == STAT_WIS as i32 {
                    z += 50;
                }
                if half {
                    z /= 2;
                }
            }

            MONBLOW_LOSE_ALL => {
                z = d_dice * d_side;
                power = 2;
                // only morgoth to make it easier to fight him
            }

            MONBLOW_SHATTER => {
                z = d_dice * d_side;
                z -= z * i32::from(if ac < 150 { ac } else { 150 }) / 250;
                power = 60;
                // Add fear for the effect
                z += 150;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_EXP_10 | MONBLOW_EXP_20 | MONBLOW_EXP_40 | MONBLOW_EXP_80 => 'b: {
                let (fear, at_50) = match effect {
                    // do not worry about drain exp after level 50 (EXP_10
                    // tests `== 50`, the others `>= 50`)
                    MONBLOW_EXP_10 => (100, me.borg.tr(BI_CLEVEL) == 50),
                    MONBLOW_EXP_20 => (150, me.borg.tr(BI_CLEVEL) >= 50),
                    MONBLOW_EXP_40 => (200, me.borg.tr(BI_CLEVEL) >= 50),
                    _ => (250, me.borg.tr(BI_CLEVEL) >= 50),
                };
                z = d_dice * d_side;
                if me.borg.tr(BI_HLIFE) != 0 {
                    break 'b;
                }
                if at_50 {
                    break 'b;
                }
                if borg_spell_legal_as(&game, &magic, me, REMEMBRANCE)
                    || borg_spell_legal_as(&game, &magic, me, UNHOLY_REPRIEVE)
                    || borg_spell_legal_as(&game, &magic, me, REVITALIZE)
                {
                    break 'b;
                }
                // Add fear for the effect
                z += fear;
                if half {
                    z /= 2;
                }
            }

            MONBLOW_HALLU => {
                z = d_dice * d_side;
                // Add fear for the effect
                z += 250;
                if half {
                    z /= 2;
                }
            }

            _ => {}
        }

        // reduce by damage reduction
        z -= me.borg.tr(BI_DAM_RED);
        if z < 0 {
            z = 0;
        }

        // if we are doing partial damage reduce for % chance that it will
        // hit you.
        if !full_damage {
            // figure out chance that monster will hit you.
            // add a 50% bonus in to account for bad luck.
            let chance = if cfg!(feature = "vanilla-angband") {
                if me.borg.near.unique != 0 || level + power > 0 {
                    150 - ((i32::from(ac) * 300) / 4 + (level + power) * 3)
                } else {
                    -1
                }
            } else if (level + power) > 0 {
                150 - (((i32::from(ac) * 300) / 4) / ((level + power) * 3))
            } else {
                -1
            };

            // always have a 5% chance of hitting.
            let chance = chance.max(5);
            // never estimate more than the full damage of the blow.
            let chance = if cfg!(feature = "vanilla-angband") { chance } else { chance.min(100) };

            // Modify the damage by the chance of getting hit
            z = (z * chance) / 100;
        }

        // Add in damage
        n += z;
    }

    // Danger
    n
}

/// The summon cases' count of the protected grids around the monster
/// (C repeats this loop in every summon case). `spot_safe` is shared by
/// all the spells of one monster, as in C. (C also leaves the function's
/// `x`/`y` parameters at the last grid scanned; they are not read again.)
pub(super) fn count_safe_spots(cave: &crate::borg_cave::CaveState, me: &Me, kill: &BorgKill, spot_safe: &mut i32) {
    for spot_x in -1..=1 {
        for spot_y in -1..=1 {
            // Acquire location
            let x = spot_x + kill.pos.x;
            let y = spot_y + kill.pos.y;

            let ag: &BorgGrid = cave.grid(loc { x: x, y: y });

            // skip our own spot
            if x == kill.pos.x && y == kill.pos.y {
                continue;
            }

            // track spaces already protected
            if borg_feature_protected(ag) {
                // track the safe areas for calculating danger
                *spot_safe += 1;

                // Just in case
                if *spot_safe == 0 {
                    *spot_safe = 1;
                }
                if *spot_safe == 8 {
                    *spot_safe = 100;
                }
                if me.borg.morgoth_position || me.borg.status.anti_summon {
                    *spot_safe = 1000;
                }
            }
        }
    }
}
