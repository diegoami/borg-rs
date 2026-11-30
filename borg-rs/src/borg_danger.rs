//! Port of `borg-danger.c`: determine how dangerous a square is.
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
//! Integer semantics: all of the danger arithmetic is C `int` (i32), with
//! C's truncating division; `ac` is an `int16_t`. The monster comes from
//! `borg_kills` (`st.kills`, borg-flow-kill.c), copied once per monster,
//! and its race from the engine's `r_info`.

use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_feature_protected};
use crate::borg_cave_view::BORG_VIEW;
use crate::borg_magic::{borg_spell_legal, borg_spell_stat};
use crate::borg_projection::{borg_distance, borg_projectable, borg_projectable_pure};
// the MONBLOW_* blow effects (borg-danger.h)
use crate::borg_headers::borg_danger_h::*;
use crate::borg_flow_kill::BorgKill;
use crate::borg_headers::borg_magic_h::{REMEMBRANCE, RESTORATION, REVITALIZE, UNHOLY_REPRIEVE};
use crate::borg_headers::borg_trait_h::{
    BI_AFUEL, BI_ARMOR, BI_CCON, BI_CDEPTH, BI_CDEX, BI_CINT, BI_CLASS, BI_CLEVEL, BI_CSTR,
    BI_CURHP, BI_CURSP, BI_CWIS, BI_DAM_RED, BI_DEX_INDEX, BI_FOOD, BI_FRACT, BI_GOLD, BI_HLIFE,
    BI_IACID, BI_ICOLD, BI_IELEC, BI_IFIRE, BI_IPOIS, BI_ISHEAVYSTUN, BI_ISSTUN, BI_MAXDEPTH,
    BI_MAXHP, BI_MAXSP, BI_PSTUN, BI_RACID, BI_RBLIND, BI_RCOLD, BI_RCONF, BI_RDARK, BI_RDIS,
    BI_RELEC, BI_RFEAR, BI_RFIRE, BI_RKAOS, BI_RLITE, BI_RNTHR, BI_RNXUS, BI_RPOIS, BI_RSHRD,
    BI_RSND, BI_SAV, BI_SCON, BI_SDEX, BI_SINT, BI_SPEED, BI_SSTR, BI_SWIS, BI_VACID, BI_VCOLD,
    BI_VELEC, BI_VFIRE,
};
use crate::headers::list_mon_race_flags_h::{
    RF_EVIL, RF_KILL_WALL, RF_MULTIPLY, RF_NEVER_BLOW, RF_NEVER_MOVE, RF_NO_SLEEP, RF_PASS_WALL,
    RF_UNIQUE,
};
// the RSF_* monster spells (list-mon-spells.h)
use crate::headers::list_mon_spells_h::*;
use crate::headers::list_object_flags_h::OF_NO_FUEL;
use crate::headers::list_stats_h::{STAT_INT, STAT_WIS};
use crate::headers::list_terrain_h::{
    FEAT_CLOSED, FEAT_GRANITE, FEAT_MAGMA, FEAT_MAGMA_K, FEAT_PERM, FEAT_QUARTZ, FEAT_QUARTZ_K,
    FEAT_RUBBLE,
};
use crate::state::BorgState;
use crate::track_r::assessment::{
    BlowArmor, BlowDamage, BlowElement, BlowHit, BlowImpact, BlowLoss, BlowStatus, ElementalBlow,
    ExperienceLoss, HitRule, ImpactBlow, ImpactKind, LossBlow, StatLoss, StatusBlow,
};
use crate::engine;

/// `CLASS_MAGE`
const CLASS_MAGE: i32 = 1;

/// Rows of `borg_fear_region` (`AUTO_MAX_Y / 11 + 1`).
pub const FEAR_REGION_HGT: usize = (AUTO_MAX_Y / 11 + 1) as usize;
/// Columns of `borg_fear_region` (`AUTO_MAX_X / 11 + 1`).
pub const FEAR_REGION_WID: usize = (AUTO_MAX_X / 11 + 1) as usize;
/// Rows of `borg_fear_monsters` (`AUTO_MAX_Y + 1`).
pub const FEAR_MONSTERS_HGT: usize = (AUTO_MAX_Y + 1) as usize;
/// Columns of `borg_fear_monsters` (`AUTO_MAX_X + 1`).
pub const FEAR_MONSTERS_WID: usize = (AUTO_MAX_X + 1) as usize;

/// borg-danger.c globals.
pub struct DangerState {
    /// `borg_fear_region`: extra fear per "region" (11x11 grids)
    pub fear_region: [[u16; FEAR_REGION_WID]; FEAR_REGION_HGT],
    /// `borg_fear_monsters`: extra fear per grid induced from extra
    /// monsters
    pub fear_monsters: [[u16; FEAR_MONSTERS_WID]; FEAR_MONSTERS_HGT],
    /// `borg_danger_wipe`: recalculate danger
    pub wipe: bool,
}

impl Default for DangerState {
    fn default() -> Self {
        DangerState {
            fear_region: [[0; FEAR_REGION_WID]; FEAR_REGION_HGT],
            fear_monsters: [[0; FEAR_MONSTERS_WID]; FEAR_MONSTERS_HGT],
            wipe: false,
        }
    }
}

/// The borg-trait.c globals the danger code reads (they do
/// not change during a danger calculation).
#[derive(Clone, Copy)]
struct SpellFlags {
    /// `borg_attacking`
    attacking: bool,
    /// `borg_on_glyph`
    on_glyph: bool,
    /// `borg_create_door`
    create_door: bool,
    /// `borg_sleep_spell`
    sleep_spell: bool,
    /// `borg_sleep_spell_ii`
    sleep_spell_ii: bool,
    /// `borg_crush_spell`
    crush_spell: bool,
    /// `borg_slow_spell`
    slow_spell: bool,
    /// `borg_confuse_spell`
    confuse_spell: bool,
    /// `borg_fear_mon_spell`
    fear_mon_spell: bool,
}

impl SpellFlags {
    fn read(st: &mut BorgState) -> Self {
        SpellFlags {
            attacking: st.traits.attacking,
            on_glyph: st.traits.on_glyph,
            create_door: st.traits.create_door,
            sleep_spell: st.traits.sleep_spell,
            sleep_spell_ii: st.traits.sleep_spell_ii,
            crush_spell: st.traits.crush_spell,
            slow_spell: st.traits.slow_spell,
            confuse_spell: st.traits.confuse_spell,
            fear_mon_spell: st.traits.fear_mon_spell,
        }
    }
}

/// `rf_has(r_info[kill->r_idx].flags, flag)`
fn rf(kill: &BorgKill, flag: u32) -> bool {
    engine::race_flag_has(usize::from(kill.r_idx), flag)
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`)
fn inven_light() -> usize {
    usize::from(engine::z_info().pack_size) + 5
}

/// Does protection from evil work against this monster?
fn pfe_applies(st: &BorgState, kill: &BorgKill) -> bool {
    // Read the race first even when the buff is off, just as the donor does.
    let r_ptr = engine::race(usize::from(kill.r_idx));
    let input = evil_protection_input(
        st.borg.temp.prot_from_evil,
        r_ptr.level,
        || rf(kill, RF_EVIL),
        || st.borg.tr(BI_CLEVEL),
    );
    crate::track_r::protection_from_evil(input, native_evil_protection)
}

fn evil_protection_input(
    active: bool,
    monster_level: i32,
    is_evil: impl FnOnce() -> bool,
    player_level: impl FnOnce() -> i32,
) -> crate::track_r::assessment::EvilProtection {
    use crate::track_r::assessment::EvilProtection;

    if !active {
        EvilProtection::Inactive
    } else if !is_evil() {
        EvilProtection::NonEvil
    } else {
        EvilProtection::AgainstEvil {
            player_level: player_level(),
            monster_level,
        }
    }
}

fn native_evil_protection(input: crate::track_r::assessment::EvilProtection) -> bool {
    use crate::track_r::assessment::EvilProtection;

    if let EvilProtection::AgainstEvil {
        player_level,
        monster_level,
    } = input
    {
        player_level >= monster_level
    } else {
        false
    }
}

/// Calculate base danger from a monster's physical attacks
/// (`borg_danger_physical`).
///
/// We attempt to take account of various resistances, both in
/// terms of actual damage, and special effects, as appropriate.
///
/// We reduce the danger from distant "sleeping" monsters.
/// PFE reduces my fear of an area.
fn borg_danger_physical(
    st: &mut BorgState,
    kill: &BorgKill,
    flags: SpellFlags,
    full_damage: bool,
) -> i32 {
    let mut n: i32 = 0;
    let mut pfe = false;

    let armor = BlowArmor { armor: st.borg.tr(BI_ARMOR) as i16, shielded: st.borg.temp.shield };
    let ac = crate::track_r::blow_armor(armor, native_blow_armor);

    // PFE gives a protection.
    // Apply PROTECTION_FROM_EVIL
    if pfe_applies(st, kill) {
        pfe = true;
    }

    // Mega-Hack -- unknown monsters (or "player ghosts"
    if kill.r_idx == 0 {
        return 1000;
    }
    if i32::from(kill.r_idx) >= i32::from(engine::z_info().r_max) - 1 {
        return 1000;
    }

    let r_idx = usize::from(kill.r_idx);
    let level = engine::race(r_idx).level;
    let half = !flags.attacking && pfe;

    // Analyze each physical attack
    for k in 0..usize::from(engine::z_info().mon_blows_max) {
        let mut z: i32 = 0;

        // Extract the attack infomation
        let Some(blow) = engine::race_blow(r_idx, k) else {
            // Done
            break;
        };
        let d_dice = blow.dice;
        let d_side = blow.sides;

        let mut power: i32 = 0;

        // Analyze the attack
        let effect = crate::borg_fight_attack::borg_mon_blow_effect(blow.effect_name.to_bytes()) as u32;
        match effect {
            MONBLOW_HURT | MONBLOW_SHATTER | MONBLOW_LOSE_ALL => {
                let (kind, hit_power) = match effect {
                    MONBLOW_HURT => (ImpactKind::Hurt, 60),
                    MONBLOW_SHATTER => (ImpactKind::Shatter { armor: ac }, 60),
                    _ => (ImpactKind::LoseAllStats, 2),
                };
                let input = ImpactBlow {
                    kind, dice: d_dice, sides: d_side, protected_from_evil: half,
                };
                let impact = crate::track_r::impact_blow(input, native_impact_blow);
                z = impact.damage;
                n += impact.extra_fear;
                power = hit_power;
            }

            MONBLOW_POISON | MONBLOW_DISENCHANT | MONBLOW_DRAIN_CHARGES => {
                let damage = d_dice * d_side;
                let status = match effect {
                    MONBLOW_POISON => {
                        power = 5;
                        if st.borg.tr(BI_RPOIS) != 0 || st.borg.temp.res_pois {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Poison
                        }
                    }
                    MONBLOW_DISENCHANT => {
                        power = 20;
                        if st.borg.tr(BI_RDIS) != 0 {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Disenchantment
                        }
                    }
                    _ => {
                        power = 15;
                        BlowStatus::DrainCharges
                    }
                };
                z = score_status_blow(status, damage, half);
            }

            MONBLOW_EAT_GOLD | MONBLOW_EAT_ITEM | MONBLOW_EAT_FOOD | MONBLOW_EAT_LIGHT => {
                let damage = d_dice * d_side;
                power = 5;
                let loss = match effect {
                    MONBLOW_EAT_GOLD => {
                        let low_level = st.borg.tr(BI_CLEVEL) < 5;
                        let exposed = engine::adj_dex_safe(st.borg.tr(BI_DEX_INDEX) as usize)
                            + st.borg.tr(BI_CLEVEL) < 100
                            && st.borg.tr(BI_GOLD) >= 100
                            && st.borg.tr(BI_GOLD) <= 100000;
                        BlowLoss::Gold { low_level, exposed }
                    }
                    MONBLOW_EAT_ITEM => BlowLoss::Item {
                        exposed: engine::adj_dex_safe(st.borg.tr(BI_DEX_INDEX) as usize)
                            + st.borg.tr(BI_CLEVEL) < 100,
                    },
                    MONBLOW_EAT_FOOD => BlowLoss::Food { exposed: st.borg.tr(BI_FOOD) <= 5 },
                    _ => {
                        let light = &st.items.items[inven_light()];
                        let exposed = light.timeout != 0
                            && !engine::flag_has(&light.flags, OF_NO_FUEL as i32)
                            && st.borg.tr(BI_AFUEL) <= 5;
                        BlowLoss::Light { exposed }
                    }
                };
                z = score_loss_blow(loss, damage, half);
            }

            MONBLOW_ACID | MONBLOW_ELEC | MONBLOW_FIRE | MONBLOW_COLD => {
                let (element, immunity, resistance, vulnerability) = match effect {
                    MONBLOW_ACID => (BlowElement::Acid, BI_IACID, BI_RACID, BI_VACID),
                    MONBLOW_ELEC => (BlowElement::Electricity, BI_IELEC, BI_RELEC, BI_VELEC),
                    MONBLOW_FIRE => (BlowElement::Fire, BI_IFIRE, BI_RFIRE, BI_VFIRE),
                    _ => (BlowElement::Cold, BI_ICOLD, BI_RCOLD, BI_VCOLD),
                };
                if st.borg.tr(immunity) == 0 {
                    let damage = d_dice * d_side;
                    if element != BlowElement::Acid {
                        power = 10;
                    }
                    let resistant = st.borg.tr(resistance) != 0;
                    let temporary_resistance = match element {
                        BlowElement::Acid => st.borg.temp.res_acid,
                        BlowElement::Electricity => st.borg.temp.res_elec,
                        BlowElement::Fire => st.borg.temp.res_fire,
                        BlowElement::Cold => st.borg.temp.res_cold,
                    };
                    let input = ElementalBlow {
                        element,
                        damage,
                        resistant,
                        temporary_resistance,
                        vulnerable: st.borg.tr(vulnerability) != 0,
                        protected_from_evil: half,
                    };
                    z = crate::track_r::elemental_blow(input, native_elemental_blow);
                }
            }

            MONBLOW_BLIND | MONBLOW_CONFUSE | MONBLOW_TERRIFY | MONBLOW_PARALYZE => {
                let damage = d_dice * d_side;
                let status = match effect {
                    MONBLOW_BLIND => {
                        power = 2;
                        if st.borg.tr(BI_RBLIND) != 0 {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Blind { mage: st.borg.tr(BI_CLASS) == CLASS_MAGE }
                        }
                    }
                    MONBLOW_CONFUSE => {
                        power = 10;
                        if st.borg.tr(BI_RCONF) != 0 {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Confuse { mage: st.borg.tr(BI_CLASS) == CLASS_MAGE }
                        }
                    }
                    MONBLOW_TERRIFY => {
                        power = 10;
                        if st.borg.tr(BI_RFEAR) != 0 {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Terrify
                        }
                    }
                    _ => {
                        power = 2;
                        if st.borg.tr(BI_FRACT) != 0 {
                            BlowStatus::Resisted
                        } else {
                            BlowStatus::Paralyze
                        }
                    }
                };
                z = score_status_blow(status, damage, half);
            }

            MONBLOW_LOSE_STR | MONBLOW_LOSE_DEX | MONBLOW_LOSE_CON | MONBLOW_LOSE_INT | MONBLOW_LOSE_WIS => {
                let damage = d_dice * d_side;
                let (sustain, stat, reprieve) = match effect {
                    MONBLOW_LOSE_STR => (BI_SSTR, BI_CSTR, true),
                    MONBLOW_LOSE_DEX => (BI_SDEX, BI_CDEX, false),
                    MONBLOW_LOSE_CON => (BI_SCON, BI_CCON, true),
                    MONBLOW_LOSE_INT => (BI_SINT, BI_CINT, true),
                    _ => (BI_SWIS, BI_CWIS, false),
                };
                let loss = if st.borg.tr(sustain) != 0
                    || st.borg.tr(stat) <= 3
                    || borg_spell_legal(st, RESTORATION)
                    || borg_spell_legal(st, REVITALIZE)
                    || (reprieve && borg_spell_legal(st, UNHOLY_REPRIEVE))
                {
                    StatLoss::Prevented
                } else {
                    match effect {
                        MONBLOW_LOSE_STR | MONBLOW_LOSE_DEX if st.borg.tr(stat) < 10 => StatLoss::LowPhysicalStat,
                        MONBLOW_LOSE_CON if st.borg.tr(stat) < 8 => StatLoss::LowPhysicalStat,
                        MONBLOW_LOSE_INT if borg_spell_stat() == STAT_INT as i32 => StatLoss::CastingStat,
                        MONBLOW_LOSE_WIS if borg_spell_stat() == STAT_WIS as i32 => StatLoss::CastingStat,
                        _ => StatLoss::Ordinary,
                    }
                };
                z = score_loss_blow(BlowLoss::Stat(loss), damage, half);
            }

            MONBLOW_EXP_10 | MONBLOW_EXP_20 | MONBLOW_EXP_40 | MONBLOW_EXP_80 => {
                let level = st.borg.tr(BI_CLEVEL);
                let (severity, at_50) = match effect {
                    MONBLOW_EXP_10 => (ExperienceLoss::Exp10, level == 50),
                    MONBLOW_EXP_20 => (ExperienceLoss::Exp20, level >= 50),
                    MONBLOW_EXP_40 => (ExperienceLoss::Exp40, level >= 50),
                    _ => (ExperienceLoss::Exp80, level >= 50),
                };
                let damage = d_dice * d_side;
                let exposed = st.borg.tr(BI_HLIFE) == 0
                    && !at_50
                    && !borg_spell_legal(st, REMEMBRANCE)
                    && !borg_spell_legal(st, UNHOLY_REPRIEVE)
                    && !borg_spell_legal(st, REVITALIZE);
                z = score_loss_blow(BlowLoss::Experience { severity, exposed }, damage, half);
            }

            MONBLOW_HALLU => {
                z = score_status_blow(BlowStatus::Hallucinate, d_dice * d_side, half);
            }

            _ => {}
        }

        let damage = BlowDamage { score: z, damage_reduction: st.borg.tr(BI_DAM_RED) };
        z = crate::track_r::reduced_blow(damage, native_reduced_blow);

        if !full_damage {
            let rule = if cfg!(feature = "vanilla-angband") {
                HitRule::Vanilla { unique_nearby: st.borg.near.unique != 0 }
            } else {
                HitRule::Patched
            };
            let hit = BlowHit { armor: ac, level, power, rule };
            z = z * crate::track_r::blow_hit_chance(hit, native_blow_hit_chance) / 100;
        }

        // Add in damage
        n += z;
    }

    // Danger
    n
}

fn native_blow_armor(input: BlowArmor) -> i16 {
    if input.shielded { (i32::from(input.armor) + 50) as i16 } else { input.armor }
}

fn native_impact_blow(input: ImpactBlow) -> BlowImpact {
    let mut damage = input.dice * input.sides;
    let mut extra_fear = 0;
    match input.kind {
        ImpactKind::Hurt => {
            if input.sides < 3 && input.dice > 5 {
                extra_fear = 400;
            }
        }
        ImpactKind::Shatter { armor } => {
            let cap = if armor < 150 { armor } else { 150 };
            damage -= damage * i32::from(cap) / 250;
            damage += 150;
        }
        ImpactKind::LoseAllStats => return BlowImpact { damage, extra_fear },
    }
    if input.protected_from_evil {
        damage /= 2;
    }
    BlowImpact { damage, extra_fear }
}

fn score_loss_blow(loss: BlowLoss, damage: i32, protected_from_evil: bool) -> i32 {
    let input = LossBlow { loss, damage, protected_from_evil };
    crate::track_r::loss_blow(input, native_loss_blow)
}

fn native_loss_blow(input: LossBlow) -> i32 {
    let mut score = input.damage;
    match input.loss {
        BlowLoss::Gold { low_level, exposed } => {
            if low_level {
                score += 50;
            }
            if !exposed {
                return score;
            }
            score += 5;
        }
        BlowLoss::Item { exposed } | BlowLoss::Food { exposed } | BlowLoss::Light { exposed } => {
            if !exposed {
                return score;
            }
            score += 5;
        }
        BlowLoss::Stat(status) => {
            if matches!(status, StatLoss::Prevented) {
                return score;
            }
            score += 150;
            match status {
                StatLoss::LowPhysicalStat => score += 100,
                StatLoss::CastingStat => score += 50,
                _ => {}
            }
        }
        BlowLoss::Experience { severity, exposed } => {
            if !exposed {
                return score;
            }
            score += match severity {
                ExperienceLoss::Exp10 => 100,
                ExperienceLoss::Exp20 => 150,
                ExperienceLoss::Exp40 => 200,
                ExperienceLoss::Exp80 => 250,
            };
        }
    }
    if input.protected_from_evil {
        score /= 2;
    }
    score
}

fn score_status_blow(status: BlowStatus, damage: i32, protected_from_evil: bool) -> i32 {
    let input = StatusBlow { status, damage, protected_from_evil };
    crate::track_r::status_blow(input, native_status_blow)
}

fn native_status_blow(input: StatusBlow) -> i32 {
    let mut score = input.damage;
    match input.status {
        BlowStatus::Resisted => return score,
        BlowStatus::Poison => score += 10,
        BlowStatus::Disenchantment => score += 500,
        BlowStatus::DrainCharges => score += 20,
        BlowStatus::Blind { mage } => {
            score += 10;
            if mage {
                score += 75;
            }
        }
        BlowStatus::Confuse { mage } => {
            score += 200;
            if mage {
                score += 200;
            }
        }
        BlowStatus::Terrify => score *= 2,
        BlowStatus::Paralyze => score += 200,
        BlowStatus::Hallucinate => score += 250,
    }
    if input.protected_from_evil {
        score /= 2;
    }
    score
}

fn native_elemental_blow(input: ElementalBlow) -> i32 {
    let mut score = input.damage;
    if input.resistant {
        score = (score + 2) / 3;
    }
    if input.temporary_resistance && (input.element == BlowElement::Cold || !input.vulnerable) {
        score = (score + 2) / 3;
    }
    if input.vulnerable && !input.temporary_resistance {
        score = score * 4 / 3;
    }
    if input.element == BlowElement::Acid {
        score += 200;
    } else {
        score *= 2;
    }
    if input.protected_from_evil {
        score /= 2;
    }
    score
}

fn native_reduced_blow(damage: BlowDamage) -> i32 {
    let score = damage.score - damage.damage_reduction;
    if score < 0 { 0 } else { score }
}

fn native_blow_hit_chance(hit: BlowHit) -> i32 {
    let chance = match hit.rule {
        HitRule::Vanilla { unique_nearby } => {
            if unique_nearby || hit.level + hit.power > 0 {
                150 - ((i32::from(hit.armor) * 300) / 4 + (hit.level + hit.power) * 3)
            } else {
                -1
            }
        }
        HitRule::Patched => {
            if hit.level + hit.power > 0 {
                150 - (((i32::from(hit.armor) * 300) / 4) / ((hit.level + hit.power) * 3))
            } else {
                -1
            }
        }
    };
    let chance = chance.max(5);
    match hit.rule {
        HitRule::Vanilla { .. } => chance,
        HitRule::Patched => chance.min(100),
    }
}

/// The summon cases' count of the protected grids around the monster
/// (C repeats this loop in every summon case). `spot_safe` is shared by
/// all the spells of one monster, as in C. (C also leaves the function's
/// `x`/`y` parameters at the last grid scanned; they are not read again.)
fn count_safe_spots(st: &BorgState, kill: &BorgKill, spot_safe: &mut i32) {
    for spot_x in -1..=1 {
        for spot_y in -1..=1 {
            // Acquire location
            let x = spot_x + kill.pos.x;
            let y = spot_y + kill.pos.y;

            let ag: &BorgGrid = st.cave.grid(x, y);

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
                if st.borg.morgoth_position || st.borg.status.anti_summon {
                    *spot_safe = 1000;
                }
            }
        }
    }
}

/// Calculate base danger from a monster's spell attacks
/// (`borg_danger_spell`).
///
/// We attempt to take account of various resistances, both in
/// terms of actual damage, and special effects, as appropriate.
///
/// We reduce the danger from distant "sleeping" monsters.
///
/// We reduce the danger if the monster is immobile or not LOS
fn borg_danger_spell(
    st: &mut BorgState,
    kill: &BorgKill,
    flags: SpellFlags,
    y: i32,
    x: i32,
    d: i32,
    average: bool,
) -> i32 {
    let mut n: i32 = 0;
    let mut glyph = false;
    let mut spot_safe: i32 = 1;
    let mut total_dam: i32 = 0;

    // PFE gives a protection.
    // Apply PROTECTION_FROM_EVIL
    let pfe = pfe_applies(st, kill);

    // glyph of warding rune of protection provides some small
    // protection with some ranged atacks; mainly summon attacks.
    // We should reduce the danger commensurate to the probability of the
    // monster breaking the glyph as defined by melee2.c
    if flags.on_glyph {
        glyph = true;
    } else {
        let num = st.glyph.track.num;
        if num != 0 {
            // Check all existing glyphs
            for glyph_check in 0..i32::from(num) {
                let (gy, gx) = st.glyph.track.at(glyph_check as usize);
                if gy == y && gx == x {
                    // Reduce the danger
                    glyph = true;
                }
            }
        }
    }

    // Mega-Hack -- unknown monsters (or "player ghosts")
    if kill.r_idx == 0 {
        return 1000;
    }
    if i32::from(kill.r_idx) >= i32::from(engine::z_info().r_max) - 1 {
        return 1000;
    }

    // Paranoia -- Nothing to cast
    if kill.ranged_attack == 0 {
        return 0;
    }

    let spell_power = engine::race(usize::from(kill.r_idx)).spell_power;
    let unique = rf(kill, RF_UNIQUE);
    let near_unique = st.borg.near.unique != 0;
    let create_door = flags.create_door;

    // Extract hit-points
    let hp = i32::from(kill.power);

    // Analyze the spells
    for q in 0..usize::from(kill.ranged_attack) {
        let mut bolt = false;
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
                if st.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
                if st.borg.tr(BI_RACID) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_acid && st.borg.tr(BI_VACID) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VACID) != 0 && !st.borg.temp.res_acid {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BR_ELEC => 'b: {
                if st.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
                if st.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_elec && st.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VELEC) != 0 && !st.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BR_FIRE => 'b: {
                if st.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
                if st.borg.tr(BI_RFIRE) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_fire && st.borg.tr(BI_VFIRE) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VFIRE) != 0 && !st.borg.temp.res_fire {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BR_COLD => 'b: {
                if st.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                z = hp / 3;
                // max damage
                if z > 1600 {
                    z = 1600;
                }
                if st.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_cold && st.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VCOLD) != 0 && !st.borg.temp.res_cold {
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
                if st.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_pois {
                    break 'b;
                }
                if st.borg.tr(BI_RPOIS) != 0 {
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
                if st.borg.tr(BI_RNTHR) != 0 {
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
                if st.borg.tr(BI_RLITE) != 0 {
                    z = (z * 2) / 3;
                    break 'b;
                }
                if st.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                p += 20;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BR_DARK => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if st.borg.tr(BI_RDARK) != 0 {
                    z = (z * 2) / 3;
                }
                if st.borg.tr(BI_RDARK) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                p += 20;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BR_SOUN => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if st.borg.tr(BI_RSND) != 0 {
                    z = (z * 5) / 9;
                }
                if st.borg.tr(BI_RSND) != 0 || st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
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
                if st.borg.tr(BI_RKAOS) != 0 {
                    z = (z * 6) / 9;
                }
                // Add fear for the effect
                p += 100;
                if st.borg.tr(BI_RKAOS) != 0 {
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
                if st.borg.tr(BI_RDIS) != 0 {
                    z = (z * 6) / 10;
                }
                if st.borg.tr(BI_RDIS) != 0 {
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
                if st.borg.tr(BI_RNXUS) != 0 {
                    z = (z * 6) / 10;
                }
                if st.borg.tr(BI_RNXUS) != 0 {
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
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BR_SHAR => 'b: {
                z = hp / 6;
                // max damage
                if z > 500 {
                    z = 500;
                }
                if st.borg.tr(BI_RSHRD) != 0 {
                    z = (z * 6) / 9;
                }
                if st.borg.tr(BI_RSHRD) != 0 {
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
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // Pump this up if you have goi so that the borg is sure
                // to be made nervous
                p += 100;
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BR_WALL => 'b: {
                z = hp / 6;
                // max damage
                if z > 200 {
                    z = 200;
                }
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 100;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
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
                if st.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = (spell_power * 3) + 15;
                if st.borg.tr(BI_RACID) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_acid && st.borg.tr(BI_VACID) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VACID) != 0 && !st.borg.temp.res_acid {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BA_ELEC => 'b: {
                if st.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = (spell_power * 3) / 2 + 8;
                if st.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_elec && st.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VELEC) != 0 && !st.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_FIRE => 'b: {
                if st.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                z = (spell_power * 7) / 2 + 10;
                if st.borg.tr(BI_RFIRE) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_fire && st.borg.tr(BI_VFIRE) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VFIRE) != 0 && !st.borg.temp.res_fire {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BA_COLD => 'b: {
                if st.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                z = (spell_power * 3 / 2) + 10;
                if st.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_cold && st.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VCOLD) != 0 && !st.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_POIS => 'b: {
                z = (spell_power / 2 + 3) * 4;
                if st.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_pois {
                    break 'b;
                }
                if st.borg.tr(BI_RPOIS) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_SHAR => 'b: {
                z = ((spell_power * 3) / 2) + 10;
                if st.borg.tr(BI_RSHRD) != 0 {
                    z = (z * 6) / 9;
                }
                if st.borg.tr(BI_RSHRD) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BA_NETH => 'b: {
                z = (spell_power * 4) + (10 * 10);
                if st.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
                if st.borg.tr(BI_RNTHR) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 250;
            }

            RSF_BA_WATE => 'b: {
                z = (spell_power * 5) / 2 + 50;
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                if st.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 50;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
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
                if st.borg.tr(BI_RDARK) != 0 {
                    z = (z * 6) / 9;
                }
                if st.borg.tr(BI_RDARK) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_BA_LIGHT => 'b: {
                z = 10 + (spell_power * 3 / 2);
                if st.borg.tr(BI_RLITE) != 0 {
                    z = (z * 6) / 9;
                }
                if st.borg.tr(BI_RLITE) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
                    p += 20;
                }
            }

            RSF_STORM => 'b: {
                z = 70 + (spell_power * 5);
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                // (C: `if (borg.trait[BI_RCONF]) break;` here, the last
                // statement of the case)
            }

            RSF_DRAIN_MANA => {
                if st.borg.tr(BI_MAXSP) != 0 {
                    p += 100;
                }
            }

            RSF_MIND_BLAST => {
                if st.borg.tr(BI_SAV) < 100 {
                    // 8d8 damage followed by 3+1d4 turns of confusion.
                    z = 8 * 8;
                    if st.borg.tr(BI_RCONF) == 0 {
                        p += 10;
                    }
                }
            }

            RSF_BRAIN_SMASH => {
                z = (12 * (15 + 1)) / 2;
                p += 200 - 2 * st.borg.tr(BI_SAV);
                if p < 0 {
                    p = 0;
                }
            }

            RSF_WOUND => 'b: {
                if st.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                z = (spell_power / 3 * 2) * 5;
                // reduce by % chance of save  (add 20% for fudge)
                z = z * (120 - st.borg.tr(BI_SAV)) / 100;
            }

            RSF_BO_ACID => 'b: {
                bolt = true;
                if st.borg.tr(BI_IACID) != 0 {
                    break 'b;
                }
                z = (7 * 8) + (spell_power / 3);
                if st.borg.tr(BI_RACID) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_acid && st.borg.tr(BI_VACID) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VACID) != 0 && !st.borg.temp.res_acid {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BO_ELEC => 'b: {
                if st.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (4 * 8) + (spell_power / 3);
                if st.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_elec && st.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VELEC) != 0 && !st.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BO_FIRE => 'b: {
                if st.borg.tr(BI_IFIRE) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (9 * 8) + (spell_power / 3);
                if st.borg.tr(BI_RFIRE) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_fire && st.borg.tr(BI_VFIRE) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VFIRE) != 0 && !st.borg.temp.res_fire {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 40;
            }

            RSF_BO_COLD => 'b: {
                if st.borg.tr(BI_ICOLD) != 0 {
                    break 'b;
                }
                bolt = true;
                z = (6 * 8) + (spell_power / 3);
                if st.borg.tr(BI_RCOLD) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_cold && st.borg.tr(BI_VCOLD) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VCOLD) != 0 && !st.borg.temp.res_cold {
                    z = z * 4 / 3;
                }
                // Add fear for the effect
                p += 20;
            }

            RSF_BO_POIS => 'b: {
                if st.borg.tr(BI_IPOIS) != 0 {
                    break 'b;
                }
                z = (9 * 8) + (spell_power / 3);
                if st.borg.tr(BI_RPOIS) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_pois {
                    z = (z + 2) / 3;
                }
                bolt = true;
            }

            RSF_BO_NETH => 'b: {
                bolt = true;
                z = (5 * 5) + (spell_power * 3 / 2) + 50;
                if st.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
                if st.borg.tr(BI_RNTHR) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 200;
            }

            RSF_BO_WATE => 'b: {
                z = (10 * 10) + spell_power;
                bolt = true;
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    p += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    p += 1000;
                }
                if st.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                // Add fear for the effect
                p += 20;
                if st.borg.tr(BI_CLASS) == CLASS_MAGE {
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
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 500;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_BO_ICE => 'b: {
                z = (6 * 6) + spell_power;
                bolt = true;
                // Add fear for the effect
                p += 20;
                if st.borg.tr(BI_PSTUN) != 0 {
                    break 'b;
                }
                // if already stunned be REALLY nervous about this
                if st.borg.tr(BI_ISSTUN) != 0 {
                    z += 50;
                }
                if st.borg.tr(BI_ISHEAVYSTUN) != 0 {
                    z += 1000;
                }
            }

            RSF_MISSILE => {
                z = (2 * 6) + (spell_power / 3);
                bolt = true;
            }

            RSF_BE_ELEC => 'b: {
                if st.borg.tr(BI_IELEC) != 0 {
                    break 'b;
                }
                z = (5 * 5) + (spell_power * 2) + 30;
                if st.borg.tr(BI_RELEC) != 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.temp.res_elec && st.borg.tr(BI_VELEC) == 0 {
                    z = (z + 2) / 3;
                }
                if st.borg.tr(BI_VELEC) != 0 && !st.borg.temp.res_elec {
                    z = z * 4 / 3;
                }
                bolt = true;
            }

            RSF_BE_NETH => {
                bolt = true;
                z = (5 * 5) + (spell_power * 2) + 30;
                if st.borg.tr(BI_RNTHR) != 0 {
                    z = (z * 6) / 8;
                }
            }

            RSF_SCARE => {
                if st.borg.tr(BI_SAV) < 100 {
                    // Add fear for the effect
                    p += 10;
                }
            }

            RSF_BLIND => 'b: {
                if st.borg.tr(BI_RBLIND) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 10;
            }

            RSF_CONF => 'b: {
                if st.borg.tr(BI_RCONF) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 10;
            }

            RSF_SLOW => 'b: {
                if st.borg.tr(BI_FRACT) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_SAV) >= 100 {
                    break 'b;
                }
                // Add fear for the effect
                p += 5;
            }

            RSF_HOLD => 'b: {
                if st.borg.tr(BI_FRACT) != 0 {
                    break 'b;
                }
                if st.borg.tr(BI_SAV) >= 100 {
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
                if st.borg.tr(BI_SAV) < 100 {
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
                if st.borg.tr(BI_SAV) < 100 {
                    // if you are a spell caster, this is a big issue
                    if st.borg.tr(BI_CURSP) < 15 {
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
                if pfe || glyph || create_door || near_unique {
                    p += 0;
                } else {
                    p += spell_power * 5;
                    p /= spot_safe;
                }
            }

            RSF_S_MONSTERS => {
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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
                count_safe_spots(st, kill, &mut spot_safe);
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

        // A bolt spell cannot jump monsters to hit the borg.
        if bolt && !borg_projectable_pure(st, kill.pos.y, kill.pos.x, st.borg.c.y, st.borg.c.x)
        {
            z = 0;
        }

        // Some borgs are concerned with the 'effects' of an attack.  ie, cold
        // attacks shatter potions, fire attacks burn scrolls, electric attacks
        // zap rings.
        if st.borg.tr(BI_MAXDEPTH) >= 75 {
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
    total_dam -= st.borg.tr(BI_DAM_RED);
    if total_dam < 0 {
        total_dam = 0;
    }

    // Slightly decrease the danger if the borg is sitting in
    // a sea of runes.
    if st.borg.morgoth_position || st.borg.status.anti_summon {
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
    if n >= av * 15 / 10 || n > st.borg.tr(BI_CURHP) * 8 / 10 {
        n
    } else {
        // Average Danger
        av
    }
}

/// Is the grid a wall/seam grid for the move simulation of
/// `borg_danger_one_kill`? Both loops test `feat == FEAT_GRANITE`: features
/// above granite (permanent wall, lava, passable rubble) are not walls here.
fn wall_like(feat: u32) -> bool {
    feat == FEAT_GRANITE
        || feat == FEAT_MAGMA
        || feat == FEAT_QUARTZ
        || feat == FEAT_MAGMA_K
        || feat == FEAT_QUARTZ_K
        || feat == FEAT_RUBBLE
}

fn sleep_danger_input(
    enabled: bool,
    monster_level: i32,
    resistant: impl FnOnce() -> bool,
    unique: impl FnOnce() -> bool,
    limit: impl FnOnce() -> crate::track_r::assessment::SleepLimit,
) -> crate::track_r::assessment::SleepDanger {
    use crate::track_r::assessment::SleepDanger;

    if !enabled {
        SleepDanger::Inactive
    } else if resistant() {
        SleepDanger::Resistant
    } else if unique() {
        SleepDanger::Unique
    } else {
        SleepDanger::Eligible { monster_level, limit: limit() }
    }
}

fn native_sleep_danger(input: crate::track_r::assessment::SleepDanger) -> bool {
    use crate::track_r::assessment::{SleepDanger, SleepLimit};

    match input {
        SleepDanger::Eligible { monster_level, limit: SleepLimit::Physical(level) } => {
            monster_level <= level - 15
        }
        SleepDanger::Eligible { monster_level, limit: SleepLimit::Ranged(level) } => {
            let max_level = if level < 15 { level } else { ((level - 10) / 4) * 3 + 10 };
            monster_level <= max_level
        }
        _ => false,
    }
}

fn physical_sleep_danger(st: &BorgState, kill: &BorgKill, enabled: bool) -> bool {
    use crate::track_r::assessment::SleepLimit;

    let input = sleep_danger_input(
        enabled,
        i32::from(kill.level),
        || rf(kill, RF_NO_SLEEP),
        || rf(kill, RF_UNIQUE),
        || SleepLimit::Physical(st.borg.tr(BI_CLEVEL)),
    );
    crate::track_r::sleep_danger(input, native_sleep_danger)
}

fn ranged_sleep_danger(st: &BorgState, kill: &BorgKill, enabled: bool, distance: i32) -> bool {
    use crate::track_r::assessment::{SleepDanger, SleepLimit};

    let input = if enabled {
        // The ranged donor reads the level before the proximity and flag tests.
        let level = st.borg.tr(BI_CLEVEL);
        sleep_danger_input(
            distance == 1 && kill.awake,
            i32::from(kill.level),
            || rf(kill, RF_NO_SLEEP),
            || rf(kill, RF_UNIQUE),
            || SleepLimit::Ranged(level),
        )
    } else {
        SleepDanger::Inactive
    };
    crate::track_r::sleep_danger(input, native_sleep_danger)
}

fn sleeping_danger_input(
    score: i32,
    awake: bool,
    sleep: i32,
    player_level: impl FnOnce() -> i32,
) -> crate::track_r::assessment::SleepingDanger {
    use crate::track_r::assessment::{SleepingDanger, SleepingMonster};

    SleepingDanger {
        score,
        sleeping: (!awake).then(|| SleepingMonster {
            alertness_percent: sleep + 5,
            halve_danger: player_level() >= 25,
        }),
    }
}

fn native_sleeping_adjustment(input: crate::track_r::assessment::SleepingDanger) -> i32 {
    let mut score = input.score;
    if let Some(monster) = input.sleeping {
        if monster.halve_danger {
            score /= 2;
        }
        score += score * monster.alertness_percent / 100;
    }
    score
}

fn native_condition_adjustment(input: crate::track_r::assessment::ConditionDanger) -> i32 {
    let mut score = input.score;
    if input.confused {
        score /= 2;
    }
    if input.stunned {
        score = score * 10 / 13;
    }
    score
}

fn adjust_sleeping(st: &BorgState, kill: &BorgKill, sleep: i32, score: i32) -> i32 {
    let input = sleeping_danger_input(score, kill.awake, sleep, || st.borg.tr(BI_CLEVEL));
    crate::track_r::sleeping_adjustment(input, native_sleeping_adjustment)
}

fn adjust_confused_and_stunned(kill: &BorgKill, score: i32) -> i32 {
    let input = crate::track_r::assessment::ConditionDanger {
        score,
        confused: kill.confused,
        stunned: kill.stunned,
    };
    crate::track_r::condition_adjustment(input, native_condition_adjustment)
}

/// Calculate the danger to a grid from a monster (`borg_danger_one_kill`).
///
/// Note that we are paranoid, especially about "monster speed",
/// since even if a monster is slower than us, it will occasionally
/// get one full turn to attack us.
///
/// Note that we assume that monsters can walk through walls and
/// other monsters to get to the player.  XXX XXX XXX
///
/// This function attempts to consider possibilities such as movement plus
/// spell attacks, physical attacks and spell attacks together,
/// and other similar situations.
///
/// Currently we assume that "sleeping" monsters are less dangerous
/// unless you get near them, which may wake them up.
///
/// We attempt to take into account things like monsters which sometimes
/// "stumble", and monsters which only "sometimes" use powerful spells.
pub fn borg_danger_one_kill(
    st: &mut BorgState,
    y: i32,
    x: i32,
    c: i32,
    i: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let kill = st.kills.kills[i as usize];
    danger_one_kill(st, &kill, y, x, c, i, average, full_damage)
}

/// `borg_danger_one_kill()` on a copy of `borg_kills[i]`.
#[allow(clippy::too_many_arguments)]
fn danger_one_kill(
    st: &mut BorgState,
    kill: &BorgKill,
    y: i32,
    x: i32,
    c: i32,
    i: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let x9 = kill.pos.x;
    let y9 = kill.pos.y;

    let mut v1: i32;
    let mut v2: i32;

    let mut fake_speed: i32 = st.borg.tr(BI_SPEED);
    let mut monster_speed: i32 = i32::from(kill.speed);

    // Paranoia
    if kill.r_idx == 0 {
        return 0;
    }

    // "player ghosts"
    if i32::from(kill.r_idx) >= i32::from(engine::z_info().r_max) - 1 {
        return 100;
    }

    let r_ptr = engine::race(usize::from(kill.r_idx));
    let flags = SpellFlags::read(st);

    // Skip certain monster indexes.
    // These have been listed mainly in Teleport Other
    // checks in borg6.c in the defense maneuvers.
    let tp_other_n = st.fight_attack.tp_other_n;
    if tp_other_n != 0 {
        for ii in 0..i32::from(tp_other_n) {
            // Is the current danger check same as a saved monster index?
            if i == st.fight_attack.tp_other_index[ii as usize] {
                return 0;
            }
        }
    }

    // Distance components
    let ax = if x9 > x { x9 - x } else { x - x9 };
    let ay = if y9 > y { y9 - y } else { y - y9 };

    // Distance
    let mut d = ax.max(ay);

    // Minimal distance
    if d < 1 {
        d = 1;
    }

    // Minimal distance
    if d > 20 {
        return 0;
    }

    // A very speedy borg will miscalculate danger of some monsters
    if st.borg.tr(BI_SPEED) >= 135 {
        fake_speed = if st.borg.near.unique != 0 { 120 } else { 125 };
    }

    // Consider the character haste and slow monster spells
    if st.borg.temp.fast {
        fake_speed += 10;
    }
    if flags.slow_spell {
        monster_speed -= 10;
    }

    // Assume monsters are a little fast when you are low level
    if st.borg.tr(BI_MAXHP) < 20 && st.borg.tr(BI_CDEPTH) != 0 {
        monster_speed += 3;
    }

    use crate::track_r::assessment::{MonsterMoves, PlayerCadence};

    // Keep the player lookup and cadence before the monster lookup.
    let player_energy = PlayerCadence(engine::extract_energy(fake_speed as usize));
    let player_turns = crate::track_r::player_cadence(player_energy, native_player_cadence);
    let moves = MonsterMoves {
        horizon: c,
        player_turns,
        monster_energy: engine::extract_energy(monster_speed as usize),
        full_damage,
    };

    // Minimal energy.  Monsters get at least some energy.
    // If the borg is very fast relative to a monster, then the
    // monster danger is artificially low due to the way the borg
    // will calculate the danger and energy.  So the monsters must
    // be given some base energy to equate the borg's.
    // ie:  the borg with speed +40 (speed = 150) is attacking
    // a monster with normal speed (speed = 110).  One would
    // think that the borg gets 4 attacks per turn over the monster.
    // and this does happen.  What if the monster can deal out
    // 1000 damage pts per monster attack turn?  The borg will
    // reduce the danger to 250 because the borg is 4x faster
    // than the monster.  But eventually the borg will get hit
    // by that 1000 pt damage attack.  And when it does, its
    // going to hurt.
    // So we make sure the monster is at least as fast as us.
    // But the monster is allowed to be faster than us.
    let mut q = crate::track_r::monster_moves(moves, native_monster_moves);

    // Danger from physical attacks

    // Physical attacks
    v1 = borg_danger_physical(st, kill, flags, full_damage);

    // If the Borg has been bouncing for a long time, or if the time this
    // level is very high, reduce the danger value. This helps prevent the
    // borg from getting stuck due to overestimating danger and refusing to
    // move in both this area of the dungeon and over the course of the game.
    if st.borg.antibounce_count > 1200 || st.borg.time.now - st.borg.time.level > 25000 {
        v1 /= 5;
    }

    // No attacks for some monsters
    if rf(kill, RF_NEVER_BLOW) {
        v1 = 0;
    }

    // No movement for some monsters
    if rf(kill, RF_NEVER_MOVE) && d > 1 {
        v1 = 0;
    }

    // multipliers yield some trouble when I am weak
    if rf(kill, RF_MULTIPLY) && st.borg.tr(BI_CLEVEL) < 20 {
        // extra 50%
        v1 += v1 * 15 / 10;
    }

    let has_friends = !r_ptr.friends.is_null() || !r_ptr.friends_base.is_null();

    // Friends yield some trouble when I am weak
    if has_friends && st.borg.tr(BI_CLEVEL) < 20 {
        if st.borg.tr(BI_CLEVEL) < 15 {
            // extra 80%
            v1 += v1 * 18 / 10;
        } else {
            // extra 30%
            v1 += v1 * 13 / 10;
        }
    }

    v1 = adjust_sleeping(st, kill, r_ptr.sleep, v1);
    // Reduce danger from sleeping monsters with the sleep 2 spell
    if physical_sleep_danger(st, kill, flags.sleep_spell_ii && d == 1 && kill.awake) {
        // Under special circumstances force the damage to 0
        if st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
            v1 = 0;
        } else {
            v1 /= 3;
        }
    }
    // Reduce danger from sleeping monsters with the sleep 1,3 spell
    if physical_sleep_danger(st, kill, flags.sleep_spell && kill.awake) {
        // Under special circumstances force the damage to 0
        if st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
            v1 = 0;
        } else {
            v1 /= d + 2;
        }
    }
    if crush_danger(st, kill, flags.crush_spell) {
        v1 = 0;
    }

    v1 = adjust_confused_and_stunned(kill, v1);
    if physical_sleep_danger(st, kill, flags.confuse_spell && kill.awake && !kill.confused) {
        // Under special circumstances force the damage to 0
        if st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
            v1 = 0;
        } else {
            v1 /= d + 2;
        }
    }
    // Perceive a reduce danger from scared monsters
    if flags.fear_mon_spell {
        v1 = 0;
    }

    // Physical attacks require proximity
    //
    // Note that we do try to consider a fast monster moving and attacking
    // in the same round.  We should consider monsters that have a speed 2 or
    // 3 classes higher than ours, but most times, the borg will only
    // encounter monsters with a single category higher speed.
    if q > 10 && d != 1 && !rf(kill, RF_NEVER_MOVE) {
        let mut b_v1 = 0;

        // Check for a single grid movement, simulating the monster's move
        // action.
        for ii in 0..8 {
            // Obtain a grid to which the monster might move
            let y_temp = y9 + i32::from(engine::ddy_ddd(ii));
            let x_temp = x9 + i32::from(engine::ddx_ddd(ii));

            // Check for legality
            if !engine::square_in_bounds_fully(x_temp, y_temp) {
                continue;
            }

            let g = *st.cave.grid(x_temp, y_temp);
            let feat = u32::from(g.feat);

            // Cannot occupy another monster's grid
            if g.kill != 0 {
                continue;
            }

            // Cannot occupy a closed door
            if feat == FEAT_CLOSED {
                continue;
            }

            // Cannot occupy a perma-wall
            if feat == FEAT_PERM {
                continue;
            }

            // Cannot occupy a wall/seam grid (unless pass_wall or kill_wall)
            if crate::track_r::wall_like(g.feat, wall_like) {
                // legally on a wall of some sort, check for closeness
                if rf(kill, RF_PASS_WALL) && borg_distance(y_temp, x_temp, y, x) == 1 {
                    b_v1 = v1;
                }
                if rf(kill, RF_KILL_WALL) && borg_distance(y_temp, x_temp, y, x) == 1 {
                    b_v1 = v1;
                }
            }

            // Is this grid being considered adjacent to the grid for which
            // the borg_danger() was called?
            if borg_distance(y_temp, x_temp, y, x) > 1 {
                continue;
            }

            // A legal floor grid
            if borg_cave_floor_bold(st, y_temp, x_temp) {
                // Really fast monster can hit me more than once after it's
                // move
                b_v1 = v1 * (q / (d * 10));
            }
        }

        // Monster is not able to move and threaten me in the same round
        v1 = b_v1;
    }

    // Consider a monster that is fast and can strike more than once per round
    if q > 10 && d == 1 {
        v1 = v1 * q / 10;
    }

    // Need to be close if you are normal speed
    if q == 10 && d > 1 {
        v1 = 0;
    }

    // Ranged Attacks
    v2 = borg_danger_spell(st, kill, flags, y, x, d, average);

    // Never cast spells
    if r_ptr.freq_innate == 0 && r_ptr.freq_spell == 0 {
        v2 = 0;
    }

    // Verify distance
    if borg_distance(y9, x9, y, x) > i32::from(engine::z_info().max_range) {
        v2 = 0;
    }

    // Verify line of sight (both ways) for monsters who can only move 1
    // grid.
    if q <= 10 && !borg_projectable(st, y9, x9, y, x) && !borg_projectable(st, y, x, y9, x9) {
        v2 = 0;
    }

    // Verify line of sight (both ways) for monsters who can only move >
    // 1 grid. Some fast monsters can take a move action and range attack in
    // the same round. Basically, we see how many grids the monster can move
    // and check LOS from each of those grids to determine the relative
    // danger.  We need to make sure that the monster is not passing through
    // walls unless he has that ability. Consider a fast monster who can move
    // and cast a spell in the same round. This is important for a borg
    // looking for a safe grid from a ranged attacker. If the attacker is
    // fast then he might be able to move to a grid which does have LOS to
    // the grid the borg is considering.
    //
    // ##############
    // #.....#.#.1#D#   Grids marked 2 are threatened by the D currently.
    // #####.#..##@##   Grids marked 1 are safe currently, but the fast D
    // #####.#..1221#   will be able to move to the borg's grid after he
    // ##############   moves and the D will be able to use a ranged attack
    //                  to grids 1, all in the same round. The borg should
    //                  not consider grid 1 as safe.
    if q >= 20 {
        let b_q = q;
        let mut b_v2 = 0;

        // Maximal speed check
        if q > 20 {
            q = 20;
        }

        // Check for a single grid movement, simulating the monster's move
        // action.
        for ii in 0..8 {
            // Obtain a grid to which the monster might move
            let y_temp = y9 + i32::from(engine::ddy_ddd(ii));
            let x_temp = x9 + i32::from(engine::ddx_ddd(ii));

            // Check for legality
            if !engine::square_in_bounds_fully(x_temp, y_temp) {
                continue;
            }

            let g = *st.cave.grid(x_temp, y_temp);
            let feat = u32::from(g.feat);

            // Cannot occupy another monster's grid
            if g.kill != 0 {
                continue;
            }

            // Cannot occupy a closed door
            if feat == FEAT_CLOSED {
                continue;
            }

            // Cannot occupy a perma-wall
            if feat == FEAT_PERM {
                continue;
            }

            // Cannot occupy a wall/seam grid (unless pass_wall or kill_wall)
            if crate::track_r::wall_like(g.feat, wall_like)
                || (cfg!(feature = "vanilla-angband") && feat >= FEAT_GRANITE)
            {
                // legally on a wall of some sort, check for LOS
                if rf(kill, RF_PASS_WALL) && borg_projectable(st, y_temp, x_temp, y, x) {
                    b_v2 = v2 * b_q / 10;
                }
                if rf(kill, RF_KILL_WALL) && borg_projectable(st, y_temp, x_temp, y, x) {
                    b_v2 = v2 * b_q / 10;
                }
            }
            // Monster on a legal floor grid.  Can he see me?
            else if borg_projectable(st, y_temp, x_temp, y, x) {
                b_v2 = v2 * b_q / 10;
            }
        }

        // Monster is not able to move and threaten me in the same round
        v2 = b_v2;
    }

    // If the Borg has been bouncing for a long time, or if the time this
    // level is very high, reduce the danger value. This helps prevent the
    // borg from getting stuck due to overestimating danger and refusing to
    // move in both this area of the dungeon and over the course of the game.
    if st.borg.antibounce_count > 1200 || st.borg.time.now - st.borg.time.level > 25000 {
        v2 /= 5;
    }

    // multipliers yield some trouble when I am weak
    if rf(kill, RF_MULTIPLY) && st.borg.tr(BI_CLEVEL) < 20 {
        v2 += v2 * 12 / 10;
    }

    // Friends yield some trouble when I am weak
    if has_friends && st.borg.tr(BI_CLEVEL) < 20 {
        v2 += v2 * 12 / 10;
    }

    v2 = adjust_sleeping(st, kill, r_ptr.sleep, v2);

    // Reduce danger from sleeping monsters with the sleep 2 spell
    if ranged_sleep_danger(st, kill, flags.sleep_spell_ii, d) {
        v2 /= 3;
    }

    // Clear the ranged danger when Crush would kill the monster.
    if crush_danger(st, kill, flags.crush_spell) {
        if cfg!(feature = "vanilla-angband") {
            v1 = 0;
        } else {
            v2 = 0;
        }
    }

    // Reduce danger from sleeping monsters with the sleep 1,3 spell
    if flags.sleep_spell {
        v2 /= d + 2;
    }
    v2 = adjust_confused_and_stunned(kill, v2);
    if flags.confuse_spell {
        v2 /= 6;
    }

    // For full damage the frequency is deliberately not consulted.
    let input = crate::track_r::assessment::MonsterDanger {
        physical: v1,
        ranged: v2,
        energy: q,
        spell_frequency: (!full_damage).then(|| (r_ptr.freq_innate + r_ptr.freq_spell) / 2),
    };
    crate::track_r::monster_danger(input, native_monster_danger)
}

fn native_monster_danger(input: crate::track_r::assessment::MonsterDanger) -> i32 {
    let mut v2 = input.ranged;
    // Scared monsters can still cast. The reduction follows frequency.
    if let Some(chance) = input.spell_frequency {
        if chance < 11 {
            v2 = (v2 * 4) / 10;
        } else if chance < 26 {
            v2 = (v2 * 6) / 10;
        } else if chance < 51 {
            v2 = (v2 * 8) / 10;
        }
    }

    if v2 != 0 {
        v2 = v2 * input.energy / 10;
    }

    native_grid_danger(input.physical.max(v2))
}

/// The crush spell condition: the monster dies (less than 4x the borg's
/// level in hit points) and is in view on a floor grid.
fn crush_danger(st: &BorgState, kill: &BorgKill, enabled: bool) -> bool {
    use crate::track_r::assessment::CrushDanger;

    let input = if enabled {
        crush_danger_input(
            i32::from(kill.power),
            i32::from(kill.injury),
            || st.borg.tr(BI_CLEVEL),
            || {
                let ag = st.cave.grid(kill.pos.x, kill.pos.y);
                ag.info & BORG_VIEW != 0 && borg_cave_floor_grid(ag)
            },
        )
    } else {
        CrushDanger::Inactive
    };
    crate::track_r::crush_danger(input, native_crush_danger)
}

fn native_player_cadence(input: crate::track_r::assessment::PlayerCadence) -> i32 {
    let energy = i32::from(input.0);
    (100 + (energy - 1)) / energy
}

fn native_monster_moves(input: crate::track_r::assessment::MonsterMoves) -> i32 {
    let mut q = input.horizon * ((input.player_turns * i32::from(input.monster_energy)) / 10);
    if input.full_damage {
        q = ((q + 9) / 10) * 10;
    }
    if q <= 10 { 10 } else { q }
}

fn crush_danger_input(
    power: i32,
    injury: i32,
    level: impl FnOnce() -> i32,
    visible_floor: impl FnOnce() -> bool,
) -> crate::track_r::assessment::CrushDanger {
    let hp = (power * (100 - injury)) / 100;
    let player_level = level();
    crate::track_r::assessment::CrushDanger::Active {
        power,
        injury,
        player_level,
        visible_floor: (hp < player_level * 4).then(visible_floor),
    }
}

fn native_crush_danger(input: crate::track_r::assessment::CrushDanger) -> bool {
    use crate::track_r::assessment::CrushDanger;

    let CrushDanger::Active { power, injury, player_level, visible_floor } = input else {
        return false;
    };
    if (power * (100 - injury)) / 100 < player_level * 4 {
        return visible_floor == Some(true);
    }
    false
}

/// Calculate the "danger" of the given grid (`borg_danger`).
///
/// Currently based on the physical power of nearby monsters, as well
/// as the spell power of monsters which can target the given grid.
///
/// This function is extremely expensive, mostly due to the number of
/// times it is called, and also to the fact that it calls its helper
/// functions about thirty times each per call.
///
/// We need to do more intelligent processing with the "c" parameter,
/// since currently the Borg does not realize that backing into a
/// hallway is a good idea, since as far as he can tell, many of
/// the nearby monsters can "squeeze" into a single grid.
///
/// Note that we also take account of the danger of the "region" in
/// which the grid is located, which allows us to apply some "fear"
/// of invisible monsters and things of that nature.
///
/// Generally bool Average is true.
pub fn borg_danger(
    st: &mut BorgState,
    y: i32,
    x: i32,
    c: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    use crate::track_r::assessment::{FearWeight, RegionalFear};

    let mut p: i32 = 0;

    if !engine::square_in_bounds(x, y) {
        return 2000;
    }

    // Base danger (from regional fear) but not within a vault.  Cheating the
    // floor grid
    if !engine::square_isvault(x, y) && st.borg.tr(BI_CDEPTH) <= 80 {
        let input = FearWeight {
            fear: st.danger.fear_region[(y / 11) as usize][(x / 11) as usize],
            turns: c,
        };
        p += crate::track_r::fear_weight(input, native_fear_weight);
    }

    // Reduce regional fear on Depth 100
    let regional = RegionalFear { score: p, depth: st.borg.tr(BI_CDEPTH) };
    p = crate::track_r::regional_fear_limit(regional, native_regional_fear_limit);

    // Added danger (from a lot of monsters).
    // But do not add it if we have been bouncing for too long, or monster's
    // in a vault.  The fear_monsters[][] can induce some bouncy behavior.
    if st.borg.antibounce_count <= 200 && !engine::square_isvault(x, y) {
        let input = FearWeight {
            fear: st.danger.fear_monsters[y as usize][x as usize],
            turns: c,
        };
        p += crate::track_r::fear_weight(input, native_fear_weight);
    }

    // C overrides the argument.  Grid danger is always the full (worst case)
    // damage, so the full_damage argument is deliberately overridden (0124).
    // Reduced estimates come only from direct calls to
    // borg_danger_one_kill().
    let _ = full_damage;
    let full_damage = true;

    // Examine all the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip dead monsters
        if kill.r_idx == 0 {
            continue;
        }

        // Collect danger from monster
        p += danger_one_kill(st, &kill, y, x, c, i, average, full_damage);
    }

    crate::track_r::grid_danger(crate::track_r::assessment::GridDanger(p), native_grid_danger)
}

fn native_fear_weight(input: crate::track_r::assessment::FearWeight) -> i32 {
    i32::from(input.fear) * input.turns
}

fn native_regional_fear_limit(input: crate::track_r::assessment::RegionalFear) -> i32 {
    if input.depth == 100 && input.score >= 300 {
        300
    } else {
        input.score
    }
}

fn native_grid_danger(p: i32) -> i32 {
    if p > 2000 {
        2000
    } else {
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fear_map_sizes_match_c() {
        // C: [(AUTO_MAX_Y / 11) + 1][(AUTO_MAX_X / 11) + 1] and
        // [AUTO_MAX_Y + 1][AUTO_MAX_X + 1] with a 198x66 dungeon
        assert_eq!((FEAR_REGION_HGT, FEAR_REGION_WID), (7, 19));
        assert_eq!((FEAR_MONSTERS_HGT, FEAR_MONSTERS_WID), (67, 199));
    }

    #[test]
    fn wall_tests_match_v11() {
        assert!(wall_like(FEAT_GRANITE));
        assert!(wall_like(FEAT_RUBBLE));
        assert!(wall_like(FEAT_MAGMA_K));
        assert!(wall_like(FEAT_QUARTZ_K));
        // lava (23), permanent wall and closed doors are not wall/seam grids
        assert!(!wall_like(23));
        assert!(!wall_like(FEAT_CLOSED));
    }

    #[test]
    fn track_r_wall_matches_native_for_every_grid_feature() {
        for feat in u8::MIN..=u8::MAX {
            assert_eq!(
                crate::track_r::assessment::wall_like(feat.into()),
                wall_like(feat.into()),
                "feature {feat}",
            );
        }
    }

    #[test]
    fn track_r_danger_preserves_frequency_buckets_and_integer_arithmetic() {
        use crate::track_r::assessment::{GridDanger, MonsterDanger};

        for chance in [None, Some(-1), Some(10), Some(11), Some(25), Some(26), Some(50), Some(51)] {
            for physical in [-320, -1, 0, 720, 2000, 2001] {
                for ranged in [-217, -1, 0, 217, 2001, 10_000] {
                    for energy in [0, 1, 9, 10, 11, 24] {
                        let input = MonsterDanger {
                            physical,
                            ranged,
                            energy,
                            spell_frequency: chance,
                        };
                        assert_eq!(input.score(), native_monster_danger(input));
                    }
                }
            }
        }
        for total in [i32::MIN, -1, 0, 1999, 2000, 2001, i32::MAX] {
            assert_eq!(GridDanger(total).score(), native_grid_danger(total));
        }
    }

    #[test]
    fn track_r_protection_from_evil_matches_donor_and_preserves_short_circuit_reads() {
        for active in [false, true] {
            for evil in [false, true] {
                for level in [19, 20, 21] {
                    let reads = std::cell::Cell::new(0);
                    let input = evil_protection_input(
                        active,
                        20,
                        || {
                            assert_eq!(reads.replace(1), 0);
                            evil
                        },
                        || {
                            assert_eq!(reads.replace(2), 1);
                            level
                        },
                    );
                    assert_eq!(reads.get(), u8::from(active) + u8::from(active && evil));
                    assert_eq!(input.applies(), active && evil && level >= 20);
                    assert_eq!(native_evil_protection(input), input.applies());
                }
            }
        }
    }

    #[test]
    fn track_r_sleep_danger_keeps_both_level_rules_and_short_circuits() {
        use crate::track_r::assessment::SleepLimit;

        for (enabled, resistant, unique) in [
            (false, false, false),
            (true, true, false),
            (true, false, true),
            (true, false, false),
        ] {
            for (limit, threshold) in [
                (SleepLimit::Physical(20), 5),
                (SleepLimit::Ranged(14), 14),
                (SleepLimit::Ranged(15), 13),
                (SleepLimit::Ranged(18), 16),
            ] {
                for monster in [threshold - 1, threshold, threshold + 1] {
                    let reads = std::cell::Cell::new(0);
                    let input = sleep_danger_input(
                        enabled,
                        monster,
                        || {
                            assert_eq!(reads.replace(1), 0);
                            resistant
                        },
                        || {
                            assert_eq!(reads.replace(2), 1);
                            unique
                        },
                        || {
                            assert_eq!(reads.replace(3), 2);
                            limit
                        },
                    );
                    let eligible = enabled && !resistant && !unique;
                    let expected_reads =
                        i32::from(enabled) + i32::from(enabled && !resistant) + i32::from(eligible);
                    assert_eq!(reads.get(), expected_reads);
                    assert_eq!(input.applies(), eligible && monster <= threshold);
                    assert_eq!(input.applies(), native_sleep_danger(input));
                }
            }
        }
    }

    #[test]
    fn track_r_crush_danger_checks_floor_after_the_strict_hp_cutoff() {
        use crate::track_r::assessment::CrushDanger;

        assert!(!CrushDanger::Inactive.applies());
        assert!(!native_crush_danger(CrushDanger::Inactive));
        for (power, below_hp_cutoff) in [(79, true), (80, false), (83, false)] {
            for floor in [false, true] {
                let reads = std::cell::Cell::new(0);
                let input = crush_danger_input(
                    power,
                    50,
                    || {
                        assert_eq!(reads.replace(1), 0);
                        10
                    },
                    || {
                        assert_eq!(reads.replace(2), 1);
                        floor
                    },
                );
                assert_eq!(reads.get(), if below_hp_cutoff { 2 } else { 1 });
                assert_eq!(input.applies(), below_hp_cutoff && floor);
                assert_eq!(input.applies(), native_crush_danger(input));
            }
        }
    }

    #[test]
    fn track_r_sleeping_adjustment_preserves_level_read_and_rounding() {
        let awake = sleeping_danger_input(101, true, 14, || unreachable!());
        assert_eq!(awake.adjusted(), 101);
        for (score, level, expected) in [(101, 24, 120), (101, 25, 59), (-101, 25, -59)] {
            let input = sleeping_danger_input(score, false, 14, || level);
            assert_eq!(input.adjusted(), expected);
            assert_eq!(input.adjusted(), native_sleeping_adjustment(input));
        }
    }

    #[test]
    fn track_r_condition_adjustment_applies_confusion_before_stun() {
        use crate::track_r::assessment::ConditionDanger;

        for (score, confused, stunned, expected) in [
            (19, false, false, 19),
            (19, true, false, 9),
            (19, false, true, 14),
            (19, true, true, 6),
            (-19, true, true, -6),
        ] {
            let input = ConditionDanger { score, confused, stunned };
            assert_eq!(input.adjusted(), expected);
            assert_eq!(input.adjusted(), native_condition_adjustment(input));
        }
    }

    #[test]
    fn track_r_grid_fear_preserves_signed_weight_and_depth_cap() {
        use crate::track_r::assessment::{FearWeight, RegionalFear};

        for (fear, turns, expected) in [(0, 8, 0), (70, 0, 0), (255, 3, 765), (255, -2, -510)] {
            let input = FearWeight { fear, turns };
            assert_eq!(input.score(), expected);
            assert_eq!(input.score(), native_fear_weight(input));
        }
        for (score, depth, expected) in [
            (-10, 100, -10),
            (299, 100, 299),
            (300, 100, 300),
            (301, 100, 300),
            (301, 99, 301),
            (301, 101, 301),
        ] {
            let input = RegionalFear { score, depth };
            assert_eq!(input.limited(), expected);
            assert_eq!(input.limited(), native_regional_fear_limit(input));
        }
    }

    #[test]
    fn track_r_energy_preserves_partial_moves_rounding_and_floor() {
        use crate::track_r::assessment::{MonsterMoves, PlayerCadence};

        for (energy, expected) in [(1, 100), (3, 34), (10, 10), (11, 10), (255, 1)] {
            let input = PlayerCadence(energy);
            assert_eq!(input.turns(), expected);
            assert_eq!(input.turns(), native_player_cadence(input));
        }
        for (horizon, player_turns, monster_energy, full_damage, expected) in [
            (3, 5, 13, false, 18),
            (3, 5, 13, true, 20),
            (1, 2, 51, true, 10),
            (1, 1, 5, false, 10),
            (-2, 5, 30, false, 10),
        ] {
            let input = MonsterMoves { horizon, player_turns, monster_energy, full_damage };
            assert_eq!(input.energy(), expected);
            assert_eq!(input.energy(), native_monster_moves(input));
        }
    }

    #[test]
    fn track_r_blow_damage_preserves_reduction_floor_and_hit_rules() {
        for (score, damage_reduction, reduced) in [(12, 3, 9), (3, 12, 0), (12, -3, 15)] {
            let input = BlowDamage { score, damage_reduction };
            assert_eq!(native_reduced_blow(input), reduced);
            assert_eq!(input.reduced(), reduced);
        }

        let vanilla = HitRule::Vanilla { unique_nearby: false };
        let unique = HitRule::Vanilla { unique_nearby: true };
        for (armor, level, power, rule, chance) in [
            (0, 0, 0, vanilla, 5),
            (0, 0, 0, unique, 150),
            (0, 1, 0, vanilla, 147),
            (1, 1, 0, vanilla, 72),
            (20, 1, 0, vanilla, 5),
            (1, 1, 0, HitRule::Patched, 100),
            (5, 1, 0, HitRule::Patched, 25),
            (5, 0, 0, HitRule::Patched, 5),
        ] {
            let input = BlowHit { armor, level, power, rule };
            assert_eq!(native_blow_hit_chance(input), chance);
            assert_eq!(input.chance(), chance);
        }
    }


    #[test]
    fn track_r_elemental_blows_preserve_donor_rounding_and_cold_exception() {
        for (element, resistant, temporary_resistance, vulnerable, protected_from_evil, score) in [
            (BlowElement::Acid, false, false, true, true, 106),
            (BlowElement::Acid, true, true, false, true, 100),
            (BlowElement::Electricity, false, false, true, false, 24),
            (BlowElement::Fire, true, true, false, false, 2),
            (BlowElement::Fire, true, true, true, true, 3),
            (BlowElement::Cold, true, true, true, true, 1),
        ] {
            let input = ElementalBlow {
                element,
                damage: 9,
                resistant,
                temporary_resistance,
                vulnerable,
                protected_from_evil,
            };
            assert_eq!(native_elemental_blow(input), score);
            assert_eq!(input.score(), score);
        }
    }


    #[test]
    fn track_r_status_blows_keep_resisted_damage_and_mage_penalties() {
        for (status, protected_from_evil, score) in [
            (BlowStatus::Resisted, true, 9),
            (BlowStatus::Poison, true, 9),
            (BlowStatus::Disenchantment, false, 509),
            (BlowStatus::DrainCharges, true, 14),
            (BlowStatus::Blind { mage: false }, true, 9),
            (BlowStatus::Blind { mage: true }, true, 47),
            (BlowStatus::Confuse { mage: false }, false, 209),
            (BlowStatus::Confuse { mage: true }, false, 409),
            (BlowStatus::Terrify, true, 9),
            (BlowStatus::Paralyze, true, 104),
            (BlowStatus::Hallucinate, true, 129),
        ] {
            let input = StatusBlow { status, damage: 9, protected_from_evil };
            assert_eq!(native_status_blow(input), score);
            assert_eq!(input.score(), score);
        }
    }


    #[test]
    fn track_r_loss_blows_keep_prevented_scores_and_fear_order() {
        for (loss, protected_from_evil, score) in [
            (BlowLoss::Gold { low_level: true, exposed: false }, true, 59),
            (BlowLoss::Gold { low_level: true, exposed: true }, true, 32),
            (BlowLoss::Item { exposed: false }, true, 9),
            (BlowLoss::Food { exposed: true }, true, 7),
            (BlowLoss::Light { exposed: true }, false, 14),
            (BlowLoss::Stat(StatLoss::Prevented), true, 9),
            (BlowLoss::Stat(StatLoss::Ordinary), true, 79),
            (BlowLoss::Stat(StatLoss::LowPhysicalStat), true, 129),
            (BlowLoss::Stat(StatLoss::CastingStat), false, 209),
            (BlowLoss::Experience { severity: ExperienceLoss::Exp10, exposed: true }, true, 54),
            (BlowLoss::Experience { severity: ExperienceLoss::Exp20, exposed: true }, true, 79),
            (BlowLoss::Experience { severity: ExperienceLoss::Exp40, exposed: true }, true, 104),
            (BlowLoss::Experience { severity: ExperienceLoss::Exp80, exposed: true }, true, 129),
            (BlowLoss::Experience { severity: ExperienceLoss::Exp80, exposed: false }, true, 9),
        ] {
            let input = LossBlow { loss, damage: 9, protected_from_evil };
            assert_eq!(native_loss_blow(input), score);
            assert_eq!(input.score(), score);
        }
    }


    #[test]
    fn track_r_impact_blows_keep_kick_fear_separate_from_blow_damage() {
        for (kind, dice, sides, damage, extra_fear) in [
            (ImpactKind::Hurt, 6, 2, 6, 400),
            (ImpactKind::Hurt, 5, 2, 5, 0),
            (ImpactKind::Hurt, 6, 3, 9, 0),
            (ImpactKind::Shatter { armor: 200 }, 10, 2, 79, 0),
            (ImpactKind::Shatter { armor: -150 }, 10, 2, 91, 0),
            (ImpactKind::LoseAllStats, 6, 2, 12, 0),
        ] {
            let input = ImpactBlow { kind, dice, sides, protected_from_evil: true };
            let expected = BlowImpact { damage, extra_fear };
            assert_eq!(native_impact_blow(input), expected);
            assert_eq!(input.score(), expected);
        }

        for (armor, shielded, expected) in [(0, true, 50), (23, false, 23), (32760, true, -32726)] {
            let input = BlowArmor { armor, shielded };
            assert_eq!(native_blow_armor(input), expected);
            assert_eq!(input.effective(), expected);
        }
    }

}
