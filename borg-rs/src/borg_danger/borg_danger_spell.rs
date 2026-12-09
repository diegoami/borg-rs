//! The danger of a monster's spells and breaths (`borg_danger_spell`).
//!
//! Moved from `borg_danger.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// The trait that protects from a spell's stun: the stock Borg reads sound
/// resistance, the patched one stun protection (0135, #502).
const STUN_PROTECTION: crate::borg_headers::borg_trait_h::C2RustUnnamedH_8 = if cfg!(feature = "vanilla-angband") { BI_RSND } else { BI_PSTUN };

/// Calculate base danger from a monster's spell attacks
/// (`borg_danger_spell`).
///
/// We attempt to take account of various resistances, both in
/// terms of actual damage, and special effects, as appropriate.
///
/// We reduce the danger from distant "sleeping" monsters.
///
/// We reduce the danger if the monster is immobile or not LOS
pub(super) fn borg_danger_spell(
    cave: &crate::borg_cave::CaveState,
    glyphs: &crate::borg_flow_glyph::GlyphState,
    me: &Me,
    kill: &BorgKill,
    flags: SpellFlags,
    at: loc,
    d: i32,
    average: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    let mut n: i32 = 0;
    let mut glyph = false;
    let mut spot_safe: i32 = 1;
    let mut total_dam: i32 = 0;

    // PFE gives a protection.
    // Apply PROTECTION_FROM_EVIL
    let pfe = pfe_applies(me, kill);

    // glyph of warding rune of protection provides some small
    // protection with some ranged atacks; mainly summon attacks.
    // We should reduce the danger commensurate to the probability of the
    // monster breaking the glyph as defined by melee2.c
    if flags.on_glyph {
        glyph = true;
    } else {
        let num = glyphs.track.num;
        if num != 0 {
            // Check all existing glyphs
            for glyph_check in 0..i32::from(num) {
                let (gy, gx) = glyphs.track.at(glyph_check as usize);
                if gy == y && gx == x {
                    // Reduce the danger
                    glyph = true;
                }
            }
        }
    }

    // Mega-Hack -- unknown monsters (or "player ghosts")
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return 1000;
    }
    if i32::from(kill.r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1 {
        return 1000;
    }

    // Paranoia -- Nothing to cast
    if kill.ranged_attack == 0 {
        return 0;
    }

    let spell_power = crate::knowledge::race(kill.r_idx).spell_power;
    let unique = rf(kill, RF_UNIQUE);
    let near_unique = me.borg.near.unique != 0;
    let create_door = flags.create_door;

    // Extract hit-points
    let hp = i32::from(kill.power);

    // The stock Borg declares `bolt` once for all the spells: once a bolt
    // spell sets it, it stays set for the later spells (0009, #502)
    let mut bolt_stays = false;

    // Analyze the spells
    for q in 0..usize::from(kill.ranged_attack) {
        let mut bolt = cfg!(feature = "vanilla-angband") && bolt_stays;
        let mut p: i32 = 0;
        let mut z: i32 = 0;

        // Cast the spell.
        match u32::from(kill.spell[q]) {
            RSF_SHRIEK => {
                // Add fear for the effect
                p += 5;
            }

            RSF_WHIP => {
                if d < 3 {
                    z = 100;
                }
            }

            RSF_SPIT => {
                if d < 4 {
                    z = 100;
                }
            }

            RSF_SHOT => {
                z = ((spell_power / 8) + 1) * 5;
            }

            RSF_ARROW => {
                z = ((spell_power / 8) + 1) * 6;
            }

            RSF_BOLT => {
                z = ((spell_power / 8) + 1) * 7;
            }

            RSF_BR_ACID => 'b: {
                if me.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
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
                p += 40;
            }

            RSF_BR_ELEC => 'b: {
                if me.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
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
                p += 20;
            }

            RSF_BR_FIRE => 'b: {
                if me.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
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
                p += 40;
            }

            RSF_BR_COLD => 'b: {
                if me.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
                if me.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_cold && me.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VCOLD) != 0 && !me.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BR_POIS => 'b: {
                z = hp / 3;
                // max damage
                if z > 800 {
                    z = 800;
                }
                if me.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_pois {
                    break 'b;
                }
                if me.borg.tr(BI_RPOIS) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BR_NETH => 'b: {
                z = hp / 6;
                // max damage
                if z > 600 {
                    z = 600;
                }
                if me.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 9;
                    break 'b;
                }
                // Add fear for the effect
                p += 125;
            }

            RSF_BR_LIGHT => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if me.borg.tr(BI_RLITE) != 0 {
                    z = (z * 2) / 3;
                    break 'b;
                }
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                p += 20;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BR_DARK => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if me.borg.tr(BI_RDARK) != 0 {
                    z = (z * 2) / 3;
                }
                if me.borg.tr(BI_RDARK) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                p += 20;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BR_SOUN => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if me.borg.tr(BI_RSND) != 0 {
                    z = (z * 5) / 9;
                }
                if me.borg.tr(BI_RSND) != 0 || me.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
                // Add fear for the effect
                p += 50;
            }

            RSF_BR_CHAO => 'b: {
                z = hp / 6;
                // max damage
                if z > 600 {
                    z = 600;
                }
                if me.borg.tr(BI_RKAOS) != 0 {
                    z = (z * 6) / 9;
                }
                // Add fear for the effect
                p += 100;
                if me.borg.tr(BI_RKAOS) != 0 {
                    break 'b;
                }
                p += 200;
            }

            RSF_BR_DISE => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if me.borg.tr(BI_RDIS) != 0 {
                    z = (z * 6) / 10;
                }
                if me.borg.tr(BI_RDIS) != 0 {
                    break 'b;
                }
                p += 500;
            }

            RSF_BR_NEXU => 'b: {
                z = hp / 6;
                // max damage
                if z > 400 {
                    z = 400;
                }
                if me.borg.tr(BI_RNXUS) != 0 {
                    z = (z * 6) / 10;
                }
                if me.borg.tr(BI_RNXUS) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 100;
            }

            RSF_BR_TIME => {
                z = hp / 3;
                // max damage
                if z > 150 {
                    z = 150;
                }
                // Add fear for the effect
                p += 250;
            }

            RSF_BR_INER => {
                z = hp / 6;
                // max damage
                if z > 200 {
                    z = 200;
                }
                // Add fear for the effect
                p += 100;
            }

            RSF_BR_GRAV => 'b: {
                z = hp / 3;
                // max damage
                if z > 200 {
                    z = 200;
                }
                // Add fear for the effect
                p += 100;
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BR_SHAR => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if me.borg.tr(BI_RSHRD) != 0 {
                    z = (z * 6) / 9;
                }
                if me.borg.tr(BI_RSHRD) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 50;
            }

            RSF_BR_PLAS => 'b: {
                z = hp / 6;
                // max damage
                if z > 150 {
                    z = 150;
                }
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // Pump this up if you have goi so that the borg is sure
                // to be made nervous
                p += 100;
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BR_WALL => 'b: {
                z = hp / 6;
                // max damage
                if z > 200 {
                    z = 200;
                }
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 100;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 500;
                }
                // Add fear for the effect
                p += 50;
            }

            RSF_BR_MANA => {
                // Nothing currently breaths mana but best to have a check
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
            }

            RSF_BOULDER => {
                z = (1 + spell_power / 7) * 12;
                bolt = true;
            }

            RSF_WEAVE => {
                // annoying creation of traps
            }

            RSF_BA_ACID => 'b: {
                if me.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = (spell_power * 3) + 15;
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
                p += 40;
            }

            RSF_BA_ELEC => 'b: {
                if me.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = (spell_power * 3) / 2 + 8;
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
                p += 20;
            }

            RSF_BA_FIRE => 'b: {
                if me.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                z = (spell_power * 7) / 2 + 10;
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
                p += 40;
            }

            RSF_BA_COLD => 'b: {
                if me.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                z = (spell_power * 3 / 2) + 10;
                if me.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_cold && me.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VCOLD) != 0 && !me.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_POIS => 'b: {
                z = (spell_power / 2 + 3) * 4;
                if me.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_pois {
                    break 'b;
                }
                if me.borg.tr(BI_RPOIS) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_SHAR => 'b: {
                z = ((spell_power * 3) / 2) + 10;
                if me.borg.tr(BI_RSHRD) != 0 {
                    z = (z * 6) / 9;
                }
                if me.borg.tr(BI_RSHRD) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_NETH => 'b: {
                z = (spell_power * 4) + (10 * 10);
                if me.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
                if me.borg.tr(BI_RNTHR) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 250;
            }

            RSF_BA_WATE => 'b: {
                z = (spell_power * 5) / 2 + 50;
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                if me.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 50;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BA_MANA => {
                z = (spell_power * 5) + (10 * 10);
                // Add fear for the effect
                p += 50;
            }

            RSF_BA_HOLY => {
                z = 10 + ((spell_power * 3) / 2 + 1) / 2;
                // Add fear for the effect
                p += 50;
            }

            RSF_BA_DARK => 'b: {
                z = (spell_power * 4) + (10 * 10);
                if me.borg.tr(BI_RDARK) != 0 {
                    z = (z * 6) / 9;
                }
                if me.borg.tr(BI_RDARK) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BA_LIGHT => 'b: {
                z = 10 + (spell_power * 3 / 2);
                if me.borg.tr(BI_RLITE) != 0 {
                    z = (z * 6) / 9;
                }
                if me.borg.tr(BI_RLITE) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_STORM => 'b: {
                z = 70 + (spell_power * 5);
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                // (C: `if (borg.trait[BI_RCONF]) break;` here, the last
                // statement of the case)
            }

            RSF_DRAIN_MANA => {
                if me.borg.tr(BI_MAXSP) != 0 {
                    p += 100;
                }
            }

            RSF_MIND_BLAST => {
                if me.borg.tr(BI_SAV) < 100 {
                    if cfg!(feature = "vanilla-angband") {
                        // the stock Borg's estimate (0140)
                        z = spell_power / 2 + 1;
                    } else {
                        // 8d8 damage followed by 3+1d4 turns of confusion.
                        z = 8 * 8;
                        if me.borg.tr(BI_RCONF) == 0 {
                            p += 10;
                        }
                    }
                }
            }

            RSF_BRAIN_SMASH => {
                z = (12 * (15 + 1)) / 2;
                p += 200 - 2 * me.borg.tr(BI_SAV);
                if p < 0 {
                    p = 0;
                }
            }

            RSF_WOUND => 'b: {
                if me.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                z = (spell_power / 3 * 2) * 5;
                // reduce by % chance of save  (add 20% for fudge)
                z = z * (120 - me.borg.tr(BI_SAV)) / 100;
            }

            RSF_BO_ACID => 'b: {
                bolt = true;
                if me.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = (7 * 8) + (spell_power / 3);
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
                p += 40;
            }

            RSF_BO_ELEC => 'b: {
                if me.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (4 * 8) + (spell_power / 3);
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
                p += 20;
            }

            RSF_BO_FIRE => 'b: {
                if me.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (9 * 8) + (spell_power / 3);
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
                p += 40;
            }

            RSF_BO_COLD => 'b: {
                if me.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (6 * 8) + (spell_power / 3);
                if me.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_cold && me.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VCOLD) != 0 && !me.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BO_POIS => 'b: {
                if me.borg.tr(BI_IPOIS) != 0 {
                    break 'b;
                }
                z = (9 * 8) + (spell_power / 3);
                if me.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                bolt = true;
            }

            RSF_BO_NETH => 'b: {
                bolt = true;
                z = (5 * 5) + (spell_power * 3 / 2) + 50;
                if me.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
                if me.borg.tr(BI_RNTHR) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 200;
            }

            RSF_BO_WATE => 'b: {
                z = (10 * 10) + spell_power;
                bolt = true;
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                if me.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if me.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BO_MANA => {
                z = (spell_power * 5) / 2 + 50;
                bolt = true;
                // Add fear for the effect
                p += 50;
            }

            RSF_BO_PLAS => 'b: {
                z = 10 + (8 * 7) + spell_power;
                bolt = true;
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BO_ICE => 'b: {
                z = (6 * 6) + spell_power;
                bolt = true;
                // Add fear for the effect
                p += 20;
                if me.borg.tr(STUN_PROTECTION) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if me.borg.tr(BI_ISSTUN) != 0 {
                    z += 50;
                }
                if me.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_MISSILE => {
                z = (2 * 6) + (spell_power / 3);
                bolt = true;
            }

            RSF_BE_ELEC => 'b: {
                if me.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = (5 * 5) + (spell_power * 2) + 30;
                if me.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.temp.res_elec && me.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if me.borg.tr(BI_VELEC) != 0 && !me.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                bolt = true;
            }

            RSF_BE_NETH => {
                bolt = true;
                z = (5 * 5) + (spell_power * 2) + 30;
                if me.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
            }

            RSF_SCARE => {
                if me.borg.tr(BI_SAV) < 100 {
                    // Add fear for the effect
                    p += 10;
                }
            }

            RSF_BLIND => 'b: {
                if me.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 10;
            }

            RSF_CONF => 'b: {
                if me.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 10;
            }

            RSF_SLOW => 'b: {
                if me.borg.tr(BI_FRACT) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 5;
            }

            RSF_HOLD => 'b: {
                if me.borg.tr(BI_FRACT) != 0 {
                    break 'b;
                }
                if me.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                p += 150;
            }

            RSF_HASTE => {
                // Add fear for the effect
                p += 10;
            }

            RSF_HEAL => {
                // Add fear for the effect
                p += 10;
            }

            RSF_HEAL_KIN => {}

            RSF_BLINK => {}

            RSF_TPORT => {
                // Add fear for the effect
                p += 10;
            }

            RSF_TELE_TO => {
                // Add fear for the effect
                p += 20;
            }

            RSF_TELE_SELF_TO => {
                // Add fear for the effect
                p += 20;
            }

            RSF_TELE_AWAY => {
                // Add fear for the effect
                p += 10;
            }

            RSF_TELE_LEVEL => {
                if me.borg.tr(BI_SAV) < 100 {
                    // Add fear for the effect
                    p += 50;
                }
            }

            RSF_DARKNESS => {
                // Add fear for the effect
                p += 5;
            }

            RSF_TRAPS => {
                // Add fear for the effect
                p += 50;
            }

            RSF_FORGET => {
                if me.borg.tr(BI_SAV) < 100 {
                    // if you are a spell caster, this is a big issue
                    if me.borg.tr(BI_CURSP) < 15 {
                        p += 500;
                    } else {
                        p += 30;
                    }
                }
            }

            RSF_SHAPECHANGE => {
                // Add fear for the effect
                p += 200;
            }

            // Summoning is only as dangerous as the monster that is
            // actually summoned but the monsters that summon are a priority
            // to kill.  PFE reduces danger from some evil summoned monsters
            // One Problem with GOI and Create Door is that the GOI reduces
            // the fear so much that the borg won't cast the Create Door,
            // even though it would be a good idea.
            RSF_S_KIN => {
                // This is used to calculate the free squares next to us.
                // This is important when dealing with summoners.
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 3;
                    p /= spot_safe;
                } else {
                    p += spell_power * 7;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_HI_DEMON => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 6;
                    p /= spot_safe;
                } else {
                    p += spell_power * 12;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_MONSTER => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe || glyph || create_door || near_unique {
                    p += 0;
                } else {
                    p += spell_power * 5;
                    p /= spot_safe;
                }
            }

            RSF_S_MONSTERS => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe || glyph || create_door || near_unique {
                    p += 0;
                } else {
                    p += spell_power * 7;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_ANIMAL | RSF_S_SPIDER | RSF_S_HOUND => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe || glyph || create_door || near_unique {
                    p += 0;
                } else {
                    p += spell_power * 5;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_HYDRA => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 2;
                    p /= spot_safe;
                } else {
                    p += spell_power * 5;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_AINU => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe || near_unique {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 3;
                    p /= spot_safe;
                } else {
                    p += spell_power * 7;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_DEMON | RSF_S_UNDEAD | RSF_S_DRAGON => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 3;
                    p /= spot_safe;
                } else {
                    p += spell_power * 7;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = (p * 75) / 100;
                }
            }

            RSF_S_HI_UNDEAD | RSF_S_WRAITH => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 6;
                    p /= spot_safe;
                } else {
                    p += spell_power * 12;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_HI_DRAGON => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    // (C: no `p += spell_power` here, unlike the others)
                    p /= spot_safe;
                } else if glyph || create_door || near_unique {
                    p += spell_power * 6;
                    p /= spot_safe;
                } else {
                    p += spell_power * 12;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            RSF_S_UNIQUE => {
                count_safe_spots(&cave, me, kill, &mut spot_safe);
                if pfe {
                    p += spell_power;
                    p /= spot_safe;
                } else if glyph || create_door {
                    p += spell_power * 3; // slightly reduced danger for unique
                    p /= spot_safe;
                } else {
                    p += spell_power * 6;
                    p /= spot_safe;
                }
                // reduce the fear if it is a unique
                if unique {
                    p = p * 75 / 100;
                }
            }

            _ => {}
        }

        bolt_stays = bolt;

        // A bolt spell cannot jump monsters to hit the borg.
        if bolt && !borg_projectable_pure(&cave, kill.pos, me.borg.c)
        {
            z = 0;
        }

        // Some borgs are concerned with the 'effects' of an attack.  ie, cold
        // attacks shatter potions, fire attacks burn scrolls, electric attacks
        // zap rings.
        if me.borg.tr(BI_MAXDEPTH) >= 75 {
            p = 0;
        }

        // Notice damage
        p += z;

        // Track the most dangerous spell
        if p > n {
            n = p;
        }

        // Track the damage of all the spells, used in averaging
        total_dam += p;
    }

    // reduce by damage reduction
    total_dam -= me.borg.tr(BI_DAM_RED);
    if total_dam < 0 {
        total_dam = 0;
    }

    // Slightly decrease the danger if the borg is sitting in
    // a sea of runes.
    if me.borg.morgoth_position || me.borg.status.anti_summon {
        total_dam = total_dam * 7 / 10;
    }

    // Average damage of all the spells & compare to most dangerous spell
    let av = total_dam / i32::from(kill.ranged_attack);

    // If the most dangerous spell is a lot bigger than the average,
    // then return the dangerous one.
    //
    // There is a problem when dealing with defense maneuvers.
    // If the borg is considering casting a spell like
    // Resistance and the monster also has a non
    // resistible attack (like Disenchant) then the damage
    // returned will be for that spell, since the danger of the
    // others (like fire, cold) will be greatly reduced by the
    // proposed defense spell.  The result will be the borg will
    // not cast the resistance spell even though it may be a very
    // good idea.
    //
    // Example: a monster has three breath attacks (Fire, Ice,
    // Disenchant) and each hits for 800 pts of damage.  The
    // borg currently resists all three, so the danger would be
    // 500. If the borg were to use a Res Heat Potion that would
    // decrease the danger to:
    // Fire:  333
    // Ice:   500
    // Disen: 500
    // Now the Average is 444.  Not really worth it, nominal change.
    // But if the resistance spell was both Fire and Ice, then
    // it would be:
    // Fire:  333
    // Ice:   333
    // Disen: 500
    // With an average of 388. Probably worth it, but the borg
    // would see that the Disen attack is a quite dangerous and
    // would return the result of 500.
    //
    // To fix this, the flag 'average' is added to the
    // borg_danger() to skip this check and return the average
    // damage.  If the flag is false then the formula below is
    // SKIPPED and the value returned with be the average.
    // If the flag is true, then the formula below will be used
    // to determine the returned value.  Currently the elemental
    // resistance spells and PFE have the flag set as false.
    if !average {
        return av;
    }
    if n >= av * 15 / 10 || n > me.borg.tr(BI_CURHP) * 8 / 10 {
        n
    } else {
        // Average Danger
        av
    }
}
