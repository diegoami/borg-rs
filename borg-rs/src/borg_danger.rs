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
    BlowArmor, BlowDamage, BlowElement, BlowHit, BlowLoss, BlowStatus, BreathThreat,
    ConfusionExposure, DamageThreat, ElementalBlow,
    ElementalDefense, ElementalDelivery, ElementalSpell, ExperienceLoss, HitRule, ImpactBlow,
    ImpactKind, LightEffectDefense, LossBlow, NetherDelivery, Projectile, SpecialBreath,
    SpecialSpell, SpecialSpellThreat, SpellEffectThreat, SpellElement, SpellMean, SpellPeak,
    SpellScore, StatLoss, StatusBlow, StunExposure, SummonKind, SummonThreat, UtilitySpell,
    WaterExposure,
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
                let element = match effect {
                    MONBLOW_ACID => BlowElement::Acid,
                    MONBLOW_ELEC => BlowElement::Electricity,
                    MONBLOW_FIRE => BlowElement::Fire,
                    _ => BlowElement::Cold,
                };
                if let Some(defense) = elemental_defense(st, element) {
                    let damage = d_dice * d_side;
                    if element != BlowElement::Acid {
                        power = 10;
                    }
                    let input = ElementalBlow { element, damage, defense, protected_from_evil: half };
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

fn native_impact_blow(input: ImpactBlow) -> DamageThreat {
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
        ImpactKind::LoseAllStats => return DamageThreat { damage, extra_fear },
    }
    if input.protected_from_evil {
        damage /= 2;
    }
    DamageThreat { damage, extra_fear }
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

fn elemental_defense(st: &BorgState, element: BlowElement) -> Option<ElementalDefense> {
    let (immunity, resistance, vulnerability) = match element {
        BlowElement::Acid => (BI_IACID, BI_RACID, BI_VACID),
        BlowElement::Electricity => (BI_IELEC, BI_RELEC, BI_VELEC),
        BlowElement::Fire => (BI_IFIRE, BI_RFIRE, BI_VFIRE),
        BlowElement::Cold => (BI_ICOLD, BI_RCOLD, BI_VCOLD),
    };
    if st.borg.tr(immunity) != 0 {
        return None;
    }
    let resistant = st.borg.tr(resistance) != 0;
    let temporary_resistance = match element {
        BlowElement::Acid => st.borg.temp.res_acid,
        BlowElement::Electricity => st.borg.temp.res_elec,
        BlowElement::Fire => st.borg.temp.res_fire,
        BlowElement::Cold => st.borg.temp.res_cold,
    };
    Some(ElementalDefense { resistant, temporary_resistance, vulnerable: st.borg.tr(vulnerability) != 0 })
}

fn native_elemental_blow(input: ElementalBlow) -> i32 {
    let mut score = input.damage;
    if input.defense.resistant {
        score = (score + 2) / 3;
    }
    if input.defense.temporary_resistance && (input.element == BlowElement::Cold || !input.defense.vulnerable) {
        score = (score + 2) / 3;
    }
    if input.defense.vulnerable && !input.defense.temporary_resistance {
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

fn native_elemental_spell(input: ElementalSpell) -> DamageThreat {
    use BlowElement::{Acid, Cold, Electricity, Fire};
    use ElementalDelivery::{Ball, Bolt, Breath};
    use SpellElement::{Element, Poison};

    let Some(defense) = input.defense else {
        return DamageThreat { damage: 0, extra_fear: 0 };
    };
    let mut damage = match (input.delivery, input.element) {
        (Breath(hp), Poison) => (hp / 3).min(800),
        (Breath(hp), Element(_)) => (hp / 3).min(1600),
        (Ball(power), Element(Acid)) => (power * 3) + 15,
        (Ball(power), Element(Electricity)) => (power * 3) / 2 + 8,
        (Ball(power), Element(Fire)) => (power * 7) / 2 + 10,
        (Ball(power), Element(Cold)) => (power * 3 / 2) + 10,
        (Ball(power), Poison) => (power / 2 + 3) * 4,
        (Bolt(power), Element(Acid)) => (7 * 8) + (power / 3),
        (Bolt(power), Element(Electricity)) => (4 * 8) + (power / 3),
        (Bolt(power), Element(Fire) | Poison) => (9 * 8) + (power / 3),
        (Bolt(power), Element(Cold)) => (6 * 8) + (power / 3),
    };
    if defense.resistant {
        damage = (damage + 2) / 3;
    }
    if defense.temporary_resistance && !defense.vulnerable {
        damage = (damage + 2) / 3;
    }
    if defense.vulnerable && !defense.temporary_resistance {
        damage = damage * 4 / 3;
    }
    let extra_fear = match input.element {
        Element(Acid | Fire) => 40,
        Element(Electricity | Cold) => 20,
        Poison => {
            if matches!(input.delivery, Bolt(_)) || defense.temporary_resistance || defense.resistant {
                0
            } else {
                20
            }
        }
    };
    DamageThreat { damage, extra_fear }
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
        let spell = u32::from(kill.spell[q]);
        match spell {
            RSF_SHRIEK | RSF_WHIP | RSF_SPIT | RSF_SHOT | RSF_ARROW | RSF_BOLT | RSF_MISSILE => {
                let utility = match spell {
                    RSF_SHRIEK => UtilitySpell::Shriek,
                    RSF_WHIP => UtilitySpell::Whip(d),
                    RSF_SPIT => UtilitySpell::Spit(d),
                    RSF_SHOT => UtilitySpell::Projectile { kind: Projectile::Shot, power: spell_power },
                    RSF_ARROW => UtilitySpell::Projectile { kind: Projectile::Arrow, power: spell_power },
                    RSF_BOLT => UtilitySpell::Projectile { kind: Projectile::Bolt, power: spell_power },
                    _ => {
                        bolt = true;
                        UtilitySpell::MagicMissile(spell_power)
                    }
                };
                let score = crate::track_r::utility_spell(utility, native_utility_spell);
                z = score.damage;
                p += score.extra_fear;
            }

            RSF_BR_ACID | RSF_BR_ELEC | RSF_BR_FIRE | RSF_BR_COLD | RSF_BR_POIS
            | RSF_BA_ACID | RSF_BA_ELEC | RSF_BA_FIRE | RSF_BA_COLD | RSF_BA_POIS
            | RSF_BO_ACID | RSF_BO_ELEC | RSF_BO_FIRE | RSF_BO_COLD | RSF_BO_POIS => {
                let (element, delivery) = match spell {
                    RSF_BR_ACID => (SpellElement::Element(BlowElement::Acid), ElementalDelivery::Breath(hp)),
                    RSF_BR_ELEC => (SpellElement::Element(BlowElement::Electricity), ElementalDelivery::Breath(hp)),
                    RSF_BR_FIRE => (SpellElement::Element(BlowElement::Fire), ElementalDelivery::Breath(hp)),
                    RSF_BR_COLD => (SpellElement::Element(BlowElement::Cold), ElementalDelivery::Breath(hp)),
                    RSF_BR_POIS => (SpellElement::Poison, ElementalDelivery::Breath(hp)),
                    RSF_BA_ACID => (SpellElement::Element(BlowElement::Acid), ElementalDelivery::Ball(spell_power)),
                    RSF_BA_ELEC => (SpellElement::Element(BlowElement::Electricity), ElementalDelivery::Ball(spell_power)),
                    RSF_BA_FIRE => (SpellElement::Element(BlowElement::Fire), ElementalDelivery::Ball(spell_power)),
                    RSF_BA_COLD => (SpellElement::Element(BlowElement::Cold), ElementalDelivery::Ball(spell_power)),
                    RSF_BA_POIS => (SpellElement::Poison, ElementalDelivery::Ball(spell_power)),
                    RSF_BO_ACID => (SpellElement::Element(BlowElement::Acid), ElementalDelivery::Bolt(spell_power)),
                    RSF_BO_ELEC => (SpellElement::Element(BlowElement::Electricity), ElementalDelivery::Bolt(spell_power)),
                    RSF_BO_FIRE => (SpellElement::Element(BlowElement::Fire), ElementalDelivery::Bolt(spell_power)),
                    RSF_BO_COLD => (SpellElement::Element(BlowElement::Cold), ElementalDelivery::Bolt(spell_power)),
                    _ => (SpellElement::Poison, ElementalDelivery::Bolt(spell_power)),
                };
                let defense = match element {
                    SpellElement::Element(element) => elemental_defense(st, element),
                    SpellElement::Poison if spell == RSF_BO_POIS && st.borg.tr(BI_IPOIS) != 0 => None,
                    SpellElement::Poison => Some(ElementalDefense {
                        resistant: st.borg.tr(BI_RPOIS) != 0,
                        temporary_resistance: st.borg.temp.res_pois,
                        vulnerable: false,
                    }),
                };
                // The donor classifies acid as a bolt even when the player is immune.
                bolt = matches!(delivery, ElementalDelivery::Bolt(_))
                    && (spell == RSF_BO_ACID || defense.is_some());
                let input = ElementalSpell { element, delivery, defense };
                let score = crate::track_r::elemental_spell(input, native_elemental_spell);
                z = score.damage;
                p += score.extra_fear;
            }

            RSF_BR_NETH | RSF_BR_LIGHT | RSF_BR_DARK | RSF_BR_SOUN | RSF_BR_CHAO
            | RSF_BR_DISE | RSF_BR_NEXU | RSF_BR_TIME | RSF_BR_INER | RSF_BR_GRAV
            | RSF_BR_SHAR | RSF_BR_PLAS | RSF_BR_WALL | RSF_BR_MANA => {
                let kind = match spell {
                    RSF_BR_NETH => SpecialBreath::Nether { resistant: st.borg.tr(BI_RNTHR) != 0 },
                    RSF_BR_LIGHT | RSF_BR_DARK => {
                        let resistance = if spell == RSF_BR_LIGHT { BI_RLITE } else { BI_RDARK };
                        let defense = light_effect_defense(st, resistance);
                        SpecialBreath::LightOrDark(defense)
                    }
                    RSF_BR_SOUN => {
                        let resistant = st.borg.tr(BI_RSND) != 0;
                        let stun = if resistant { None } else { stun_exposure(st) };
                        SpecialBreath::Sound { resistant, stun }
                    }
                    RSF_BR_CHAO => SpecialBreath::Chaos { resistant: st.borg.tr(BI_RKAOS) != 0 },
                    RSF_BR_DISE => SpecialBreath::Disenchantment { resistant: st.borg.tr(BI_RDIS) != 0 },
                    RSF_BR_NEXU => SpecialBreath::Nexus { resistant: st.borg.tr(BI_RNXUS) != 0 },
                    RSF_BR_TIME => SpecialBreath::Time,
                    RSF_BR_INER => SpecialBreath::Inertia,
                    RSF_BR_GRAV => SpecialBreath::Gravity(stun_exposure(st)),
                    RSF_BR_SHAR => SpecialBreath::Shards { resistant: st.borg.tr(BI_RSHRD) != 0 },
                    RSF_BR_PLAS => SpecialBreath::Plasma(stun_exposure(st)),
                    RSF_BR_WALL => SpecialBreath::Force(stun_exposure(st)),
                    _ => SpecialBreath::Mana,
                };
                let input = BreathThreat { kind, hp };
                let score = crate::track_r::breath_threat(input, native_breath_threat);
                z = score.damage;
                p += score.extra_fear;
            }

            RSF_BOULDER | RSF_BA_SHAR | RSF_BA_NETH | RSF_BA_WATE | RSF_BA_MANA
            | RSF_BA_HOLY | RSF_BA_DARK | RSF_BA_LIGHT | RSF_STORM | RSF_DRAIN_MANA
            | RSF_MIND_BLAST | RSF_BRAIN_SMASH | RSF_WOUND | RSF_BO_NETH | RSF_BO_WATE
            | RSF_BO_MANA | RSF_BO_PLAS | RSF_BO_ICE | RSF_BE_ELEC | RSF_BE_NETH => {
                let kind = match spell {
                    RSF_BOULDER => SpecialSpell::Boulder,
                    RSF_BA_SHAR => SpecialSpell::ShardBall { resistant: st.borg.tr(BI_RSHRD) != 0 },
                    RSF_BA_NETH | RSF_BO_NETH | RSF_BE_NETH => {
                        let delivery = match spell {
                            RSF_BA_NETH => NetherDelivery::Ball,
                            RSF_BO_NETH => NetherDelivery::Bolt,
                            _ => NetherDelivery::Beam,
                        };
                        SpecialSpell::Nether { delivery, resistant: st.borg.tr(BI_RNTHR) != 0 }
                    }
                    RSF_BA_WATE | RSF_BO_WATE => {
                        let exposure = stun_exposure(st).map(|stun| {
                            let confusion = if st.borg.tr(BI_RCONF) != 0 {
                                ConfusionExposure::Resistant
                            } else if st.borg.tr(BI_CLASS) == CLASS_MAGE {
                                ConfusionExposure::Mage
                            } else {
                                ConfusionExposure::Ordinary
                            };
                            WaterExposure { stun, confusion }
                        });
                        SpecialSpell::Water { bolt: spell == RSF_BO_WATE, exposure }
                    }
                    RSF_BA_MANA | RSF_BO_MANA => SpecialSpell::Mana { bolt: spell == RSF_BO_MANA },
                    RSF_BA_HOLY => SpecialSpell::HolyBall,
                    RSF_BA_DARK | RSF_BA_LIGHT => {
                        let dark = spell == RSF_BA_DARK;
                        let defense = light_effect_defense(st, if dark { BI_RDARK } else { BI_RLITE });
                        SpecialSpell::LightOrDarkBall { dark, defense }
                    }
                    RSF_STORM => SpecialSpell::Storm(stun_exposure(st)),
                    RSF_DRAIN_MANA => SpecialSpell::DrainMana { has_mana: st.borg.tr(BI_MAXSP) != 0 },
                    RSF_MIND_BLAST => {
                        let unresisted_confusion = (st.borg.tr(BI_SAV) < 100).then(|| st.borg.tr(BI_RCONF) == 0);
                        SpecialSpell::MindBlast { unresisted_confusion }
                    }
                    RSF_BRAIN_SMASH => SpecialSpell::BrainSmash { saving_throw: st.borg.tr(BI_SAV) },
                    RSF_WOUND => {
                        let saving_throw = (st.borg.tr(BI_SAV) < 100).then(|| st.borg.tr(BI_SAV));
                        SpecialSpell::Wound { saving_throw }
                    }
                    RSF_BO_PLAS => SpecialSpell::PlasmaBolt(stun_exposure(st)),
                    RSF_BO_ICE => SpecialSpell::IceBolt(stun_exposure(st)),
                    _ => SpecialSpell::ElectricBeam(elemental_defense(st, BlowElement::Electricity)),
                };
                bolt = matches!(spell, RSF_BOULDER | RSF_BO_NETH | RSF_BO_WATE | RSF_BO_MANA
                    | RSF_BO_PLAS | RSF_BO_ICE | RSF_BE_NETH)
                    || matches!(kind, SpecialSpell::ElectricBeam(Some(_)));
                let input = SpecialSpellThreat { spell: kind, power: spell_power };
                let score = crate::track_r::special_spell_threat(input, native_special_spell_threat);
                z = score.damage;
                p += score.extra_fear;
            }

            RSF_WEAVE => {}

            RSF_SCARE | RSF_BLIND | RSF_CONF | RSF_SLOW | RSF_HOLD | RSF_TELE_LEVEL | RSF_FORGET => {
                let blocked = match spell {
                    RSF_BLIND => st.borg.tr(BI_RBLIND) != 0,
                    RSF_CONF => st.borg.tr(BI_RCONF) != 0,
                    RSF_SLOW | RSF_HOLD => st.borg.tr(BI_FRACT) != 0,
                    _ => false,
                };
                let utility = if blocked || st.borg.tr(BI_SAV) >= 100 {
                    UtilitySpell::Prevented
                } else {
                    match spell {
                        RSF_SCARE => UtilitySpell::Scare,
                        RSF_BLIND => UtilitySpell::Blind,
                        RSF_CONF => UtilitySpell::Confuse,
                        RSF_SLOW => UtilitySpell::Slow,
                        RSF_HOLD => UtilitySpell::Hold,
                        RSF_TELE_LEVEL => UtilitySpell::TeleportLevel,
                        _ => UtilitySpell::Forget { mana: st.borg.tr(BI_CURSP) },
                    }
                };
                p += crate::track_r::utility_spell(utility, native_utility_spell).extra_fear;
            }

            RSF_HASTE | RSF_HEAL | RSF_TPORT | RSF_TELE_TO | RSF_TELE_SELF_TO
            | RSF_TELE_AWAY | RSF_DARKNESS | RSF_TRAPS | RSF_SHAPECHANGE => {
                let utility = match spell {
                    RSF_HASTE => UtilitySpell::Haste,
                    RSF_HEAL => UtilitySpell::Heal,
                    RSF_TPORT => UtilitySpell::Teleport,
                    RSF_TELE_TO | RSF_TELE_SELF_TO => UtilitySpell::TeleportTo,
                    RSF_TELE_AWAY => UtilitySpell::TeleportAway,
                    RSF_DARKNESS => UtilitySpell::Darkness,
                    RSF_TRAPS => UtilitySpell::Traps,
                    _ => UtilitySpell::Shapechange,
                };
                p += crate::track_r::utility_spell(utility, native_utility_spell).extra_fear;
            }

            RSF_HEAL_KIN | RSF_BLINK => {}

            // Summoning is only as dangerous as the monster that is
            // actually summoned but the monsters that summon are a priority
            // to kill.  PFE reduces danger from some evil summoned monsters
            // One Problem with GOI and Create Door is that the GOI reduces
            // the fear so much that the borg won't cast the Create Door,
            // even though it would be a good idea.
            RSF_S_KIN | RSF_S_HI_DEMON | RSF_S_MONSTER | RSF_S_MONSTERS
            | RSF_S_ANIMAL | RSF_S_SPIDER | RSF_S_HOUND | RSF_S_HYDRA | RSF_S_AINU
            | RSF_S_DEMON | RSF_S_UNDEAD | RSF_S_DRAGON | RSF_S_HI_UNDEAD | RSF_S_WRAITH
            | RSF_S_HI_DRAGON | RSF_S_UNIQUE => {
                let kind = match spell {
                    RSF_S_KIN => SummonKind::Kin,
                    RSF_S_HI_DEMON => SummonKind::GreaterDemon,
                    RSF_S_MONSTER => SummonKind::Monster,
                    RSF_S_MONSTERS => SummonKind::Monsters,
                    RSF_S_ANIMAL | RSF_S_SPIDER | RSF_S_HOUND => SummonKind::Beast,
                    RSF_S_HYDRA => SummonKind::Hydra,
                    RSF_S_AINU => SummonKind::Ainu,
                    RSF_S_DEMON | RSF_S_UNDEAD | RSF_S_DRAGON => SummonKind::DemonUndeadDragon,
                    RSF_S_HI_UNDEAD | RSF_S_WRAITH => SummonKind::GreaterUndead,
                    RSF_S_HI_DRAGON => SummonKind::GreaterDragon,
                    _ => SummonKind::Unique,
                };
                count_safe_spots(st, kill, &mut spot_safe);
                let input = SummonThreat {
                    kind,
                    power: spell_power,
                    safe_spots: spot_safe,
                    protected_from_evil: pfe,
                    warded: glyph || create_door,
                    near_unique,
                    unique_summoner: unique,
                };
                p += crate::track_r::summon_threat(input, native_summon_threat);
            }

            _ => {}
        }

        // A bolt spell cannot jump monsters to hit the borg.
        if bolt && !borg_projectable_pure(st, kill.pos.y, kill.pos.x, st.borg.c.y, st.borg.c.x)
        {
            z = 0;
        }

        let effect = SpellEffectThreat { damage: z, fear: p, max_depth: st.borg.tr(BI_MAXDEPTH) };
        let p = crate::track_r::spell_effect_threat(effect, native_spell_effect_threat);

        // Track the most dangerous spell
        if p > n {
            n = p;
        }

        // Track the damage of all the spells, used in averaging
        total_dam += p;
    }

    let mean = SpellMean {
        total: total_dam,
        damage_reduction: st.borg.tr(BI_DAM_RED),
        sheltered: st.borg.morgoth_position || st.borg.status.anti_summon,
        count: i32::from(kill.ranged_attack),
    };
    let av = crate::track_r::spell_mean(mean, native_spell_mean);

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
    let peak = average.then(|| SpellPeak {
        damage: n,
        current_hp: (n < av * 15 / 10).then(|| st.borg.tr(BI_CURHP)),
    });
    let score = SpellScore { mean: av, peak };
    crate::track_r::spell_score(score, native_spell_score)
}

fn light_effect_defense(st: &BorgState, resistance: u32) -> LightEffectDefense {
    if st.borg.tr(resistance) != 0 {
        LightEffectDefense::Resistant
    } else if st.borg.tr(BI_RBLIND) != 0 {
        LightEffectDefense::BlindnessResisted
    } else if st.borg.tr(BI_CLASS) == CLASS_MAGE {
        LightEffectDefense::Mage
    } else {
        LightEffectDefense::Ordinary
    }
}

fn native_special_spell_threat(input: SpecialSpellThreat) -> DamageThreat {
    use SpecialSpell::*;
    let power = input.power;
    let (damage, extra_fear) = match input.spell {
        Boulder => ((1 + power / 7) * 12, 0),
        ShardBall { resistant } => {
            let base = ((power * 3) / 2) + 10;
            if resistant { ((base * 6) / 9, 0) } else { (base, 20) }
        }
        Nether { delivery, resistant } => {
            let (base, fear) = match delivery {
                NetherDelivery::Ball => ((power * 4) + (10 * 10), 250),
                NetherDelivery::Bolt => ((5 * 5) + (power * 3 / 2) + 50, 200),
                NetherDelivery::Beam => ((5 * 5) + (power * 2) + 30, 0),
            };
            if resistant { ((base * 6) / 8, 0) } else { (base, fear) }
        }
        Water { bolt, exposure } => {
            let damage = if bolt { (10 * 10) + power } else { (power * 5) / 2 + 50 };
            let mut fear = 0;
            if let Some(exposure) = exposure {
                if exposure.stun.stunned {
                    fear += 500;
                }
                if exposure.stun.heavily_stunned {
                    fear += 1000;
                }
                match exposure.confusion {
                    ConfusionExposure::Resistant => {}
                    ConfusionExposure::Mage => fear += if bolt { 40 } else { 70 },
                    ConfusionExposure::Ordinary => fear += if bolt { 20 } else { 50 },
                }
            }
            (damage, fear)
        }
        Mana { bolt } => (if bolt { (power * 5) / 2 + 50 } else { (power * 5) + (10 * 10) }, 50),
        HolyBall => (10 + ((power * 3) / 2 + 1) / 2, 50),
        LightOrDarkBall { dark, defense } => {
            let base = if dark { (power * 4) + (10 * 10) } else { 10 + (power * 3 / 2) };
            match defense {
                LightEffectDefense::Resistant => ((base * 6) / 9, 0),
                LightEffectDefense::BlindnessResisted => (base, 0),
                LightEffectDefense::Mage => (base, 20 + 20),
                LightEffectDefense::Ordinary => (base, 20),
            }
        }
        Storm(stun) => (70 + (power * 5), native_special_stun_bonus(stun, 500, 1000)),
        DrainMana { has_mana } => (0, if has_mana { 100 } else { 0 }),
        MindBlast { unresisted_confusion } => match unresisted_confusion {
            Some(true) => (8 * 8, 10),
            Some(false) => (8 * 8, 0),
            None => (0, 0),
        },
        BrainSmash { saving_throw } => ((12 * (15 + 1)) / 2, (200 - 2 * saving_throw).max(0)),
        Wound { saving_throw } => {
            let mut damage = 0;
            if let Some(save) = saving_throw {
                damage = (power / 3 * 2) * 5;
                damage = damage * (120 - save) / 100;
            }
            (damage, 0)
        }
        PlasmaBolt(stun) => (10 + (8 * 7) + power + native_special_stun_bonus(stun, 500, 1000), 0),
        IceBolt(stun) => ((6 * 6) + power + native_special_stun_bonus(stun, 50, 1000), 20),
        ElectricBeam(None) => (0, 0),
        ElectricBeam(Some(defense)) => {
            let mut damage = (5 * 5) + (power * 2) + 30;
            if defense.resistant {
                damage = (damage + 2) / 3;
            }
            if defense.temporary_resistance && !defense.vulnerable {
                damage = (damage + 2) / 3;
            }
            if defense.vulnerable && !defense.temporary_resistance {
                damage = damage * 4 / 3;
            }
            (damage, 0)
        }
    };
    DamageThreat { damage, extra_fear }
}

fn native_special_stun_bonus(stun: Option<StunExposure>, stunned_bonus: i32, heavy_bonus: i32) -> i32 {
    let mut bonus = 0;
    if let Some(stun) = stun {
        if stun.stunned {
            bonus += stunned_bonus;
        }
        if stun.heavily_stunned {
            bonus += heavy_bonus;
        }
    }
    bonus
}

fn stun_exposure(st: &BorgState) -> Option<StunExposure> {
    (st.borg.tr(BI_PSTUN) == 0).then(|| StunExposure {
        stunned: st.borg.tr(BI_ISSTUN) != 0,
        heavily_stunned: st.borg.tr(BI_ISHEAVYSTUN) != 0,
    })
}

fn native_breath_threat(input: BreathThreat) -> DamageThreat {
    use LightEffectDefense::*;
    use SpecialBreath::*;

    let hp = input.hp;
    let (mut damage, extra_fear, stun, stunned_bonus, heavy_bonus) = match input.kind {
        Nether { resistant } => {
            let damage = (hp / 6).min(600);
            if resistant { (damage * 6 / 9, 0, None, 0, 0) } else { (damage, 125, None, 0, 0) }
        }
        LightOrDark(defense) => {
            let damage = (hp / 6).min(500);
            match defense {
                Resistant => (damage * 2 / 3, 0, None, 0, 0),
                BlindnessResisted => (damage, 0, None, 0, 0),
                Mage => (damage, 40, None, 0, 0),
                Ordinary => (damage, 20, None, 0, 0),
            }
        }
        Sound { resistant, stun } => {
            let damage = (hp / 6).min(500);
            if resistant {
                (damage * 5 / 9, 0, None, 0, 0)
            } else {
                (damage, if stun.is_some() { 50 } else { 0 }, stun, 500, 1000)
            }
        }
        Chaos { resistant } => {
            let damage = (hp / 6).min(600);
            if resistant { (damage * 6 / 9, 100, None, 0, 0) } else { (damage, 300, None, 0, 0) }
        }
        Disenchantment { resistant } => {
            let damage = (hp / 6).min(500);
            if resistant { (damage * 6 / 10, 0, None, 0, 0) } else { (damage, 500, None, 0, 0) }
        }
        Nexus { resistant } => {
            let damage = (hp / 6).min(400);
            if resistant { (damage * 6 / 10, 0, None, 0, 0) } else { (damage, 100, None, 0, 0) }
        }
        Time => ((hp / 3).min(150), 250, None, 0, 0),
        Inertia => ((hp / 6).min(200), 100, None, 0, 0),
        Gravity(stun) => ((hp / 3).min(200), 100, stun, 500, 1000),
        Shards { resistant } => {
            let damage = (hp / 6).min(500);
            if resistant { (damage * 6 / 9, 0, None, 0, 0) } else { (damage, 50, None, 0, 0) }
        }
        Plasma(stun) => ((hp / 6).min(150), if stun.is_some() { 100 } else { 0 }, stun, 500, 1000),
        Force(stun) => ((hp / 6).min(200), if stun.is_some() { 50 } else { 0 }, stun, 100, 500),
        Mana => ((hp / 3).min(1600), 0, None, 0, 0),
    };
    if let Some(stun) = stun {
        if stun.stunned {
            damage += stunned_bonus;
        }
        if stun.heavily_stunned {
            damage += heavy_bonus;
        }
    }
    DamageThreat { damage, extra_fear }
}

fn native_utility_spell(input: UtilitySpell) -> DamageThreat {
    let mut damage = 0;
    let mut extra_fear = 0;
    match input {
        UtilitySpell::Prevented => {}
        UtilitySpell::Shriek => extra_fear += 5,
        UtilitySpell::Whip(distance) => {
            if distance < 3 {
                damage = 100;
            }
        }
        UtilitySpell::Spit(distance) => {
            if distance < 4 {
                damage = 100;
            }
        }
        UtilitySpell::Projectile { kind, power } => {
            damage = match kind {
                Projectile::Shot => ((power / 8) + 1) * 5,
                Projectile::Arrow => ((power / 8) + 1) * 6,
                Projectile::Bolt => ((power / 8) + 1) * 7,
            };
        }
        UtilitySpell::MagicMissile(power) => damage = (2 * 6) + (power / 3),
        UtilitySpell::Scare | UtilitySpell::Blind | UtilitySpell::Confuse => extra_fear += 10,
        UtilitySpell::Slow => extra_fear += 5,
        UtilitySpell::Hold => extra_fear += 150,
        UtilitySpell::Haste | UtilitySpell::Heal => extra_fear += 10,
        UtilitySpell::Teleport | UtilitySpell::TeleportAway => extra_fear += 10,
        UtilitySpell::TeleportTo => extra_fear += 20,
        UtilitySpell::TeleportLevel => extra_fear += 50,
        UtilitySpell::Darkness => extra_fear += 5,
        UtilitySpell::Traps => extra_fear += 50,
        UtilitySpell::Forget { mana } => {
            if mana < 15 {
                extra_fear += 500;
            } else {
                extra_fear += 30;
            }
        }
        UtilitySpell::Shapechange => extra_fear += 200,
    }
    DamageThreat { damage, extra_fear }
}

fn native_spell_effect_threat(input: SpellEffectThreat) -> i32 {
    let mut fear = input.fear;
    if input.max_depth >= 75 {
        fear = 0;
    }
    fear + input.damage
}

fn native_spell_mean(input: SpellMean) -> i32 {
    let mut total = input.total - input.damage_reduction;
    if total < 0 {
        total = 0;
    }
    if input.sheltered {
        total = total * 7 / 10;
    }
    total / input.count
}

fn native_spell_score(input: SpellScore) -> i32 {
    if let Some(peak) = input.peak {
        if peak.damage >= input.mean * 15 / 10
            || peak.current_hp.is_some_and(|hp| peak.damage > hp * 8 / 10)
        {
            return peak.damage;
        }
    }
    input.mean
}

fn native_summon_threat(input: SummonThreat) -> i32 {
    use SummonKind::*;

    let sheltered = input.warded || input.near_unique;
    let protected = input.protected_from_evil;
    let power = input.power;
    let fear = match input.kind {
        Monster | Monsters | Beast => {
            if protected || sheltered {
                return 0;
            }
            if input.kind == Monsters { power * 7 } else { power * 5 }
        }
        Ainu if protected || input.near_unique => power,
        GreaterDragon if protected => 0,
        _ if protected => power,
        Kin | Ainu | DemonUndeadDragon if sheltered => power * 3,
        Kin | Ainu | DemonUndeadDragon => power * 7,
        GreaterDemon | GreaterUndead | GreaterDragon if sheltered => power * 6,
        GreaterDemon | GreaterUndead | GreaterDragon => power * 12,
        Hydra if sheltered => power * 2,
        Hydra => power * 5,
        Unique if input.warded => power * 3,
        Unique => power * 6,
    } / input.safe_spots;

    if input.unique_summoner && input.kind != Monster { (fear * 75) / 100 } else { fear }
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
    use crate::track_r::threat_reach::{Adjustment, Control, Reach};
    use crate::track_r::{threat_reach, threat_reach_adjustment};

    let x9 = kill.pos.x;
    let y9 = kill.pos.y;

    let mut v1: i32;
    let mut v2: i32;

    let player_speed = st.borg.tr(BI_SPEED);
    let monster_speed = i32::from(kill.speed);

    // Paranoia
    if kill.r_idx == 0 {
        return 0;
    }

    // "player ghosts"
    if i32::from(kill.r_idx) >= i32::from(engine::z_info().r_max) - 1 {
        return threat_reach_adjustment(Adjustment::GhostDanger, || 100);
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
    if !threat_reach(Reach::Nearby(d), || d <= 20) {
        return 0;
    }

    use crate::track_r::assessment::{MeleePack, MonsterMoves, PlayerCadence, ThreatPressure, ThreatSpeed};

    let speed = ThreatSpeed {
        player: player_speed,
        monster: monster_speed,
        fast_near_unique: (st.borg.tr(BI_SPEED) >= 135).then(|| st.borg.near.unique != 0),
        hasted: st.borg.temp.fast,
        slow_monster: flags.slow_spell,
        low_max_hp_in_dungeon: st.borg.tr(BI_MAXHP) < 20 && st.borg.tr(BI_CDEPTH) != 0,
    };
    let speed = crate::track_r::threat_speed(speed, native_threat_speed);

    // Keep the player lookup and cadence before the monster lookup.
    let player_energy = PlayerCadence(engine::extract_energy(speed.player as usize));
    let player_turns = crate::track_r::player_cadence(player_energy, native_player_cadence);
    let moves = MonsterMoves {
        horizon: c,
        player_turns,
        monster_energy: engine::extract_energy(speed.monster as usize),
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

    let stalled = st.borg.antibounce_count > 1200 || st.borg.time.now - st.borg.time.level > 25000;
    let cannot_blow = rf(kill, RF_NEVER_BLOW);
    let immobile_outside_melee = rf(kill, RF_NEVER_MOVE) && d > 1;
    let multiplies = rf(kill, RF_MULTIPLY) && st.borg.tr(BI_CLEVEL) < 20;
    let has_friends = !r_ptr.friends.is_null() || !r_ptr.friends_base.is_null();
    let pack = if has_friends && st.borg.tr(BI_CLEVEL) < 20 {
        Some(if st.borg.tr(BI_CLEVEL) < 15 {
            MeleePack::PlayerBelowFifteen
        } else {
            MeleePack::PlayerBelowTwenty
        })
    } else {
        None
    };
    v1 = crate::track_r::threat_pressure(
        ThreatPressure::Physical { score: v1, stalled, cannot_blow, immobile_outside_melee, multiplies, pack },
        native_threat_pressure,
    );

    v1 = adjust_sleeping(st, kill, r_ptr.sleep, v1);
    // Reduce danger from sleeping monsters with the sleep 2 spell
    if physical_sleep_danger(st, kill, flags.sleep_spell_ii && d == 1 && kill.awake) {
        let critical_health = st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2;
        v1 = threat_reach_adjustment(
            Adjustment::Control { score: v1, effect: Control::AdjacentSleep, critical_health },
            || if critical_health { 0 } else { v1 / 3 },
        );
    }
    // Reduce danger from sleeping monsters with the sleep 1,3 spell
    if physical_sleep_danger(st, kill, flags.sleep_spell && kill.awake) {
        let critical_health = st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2;
        v1 = threat_reach_adjustment(
            Adjustment::Control { score: v1, effect: Control::DistanceSleep(d), critical_health },
            || if critical_health { 0 } else { v1 / (d + 2) },
        );
    }
    if crush_danger(st, kill, flags.crush_spell) {
        v1 = 0;
    }

    v1 = adjust_confused_and_stunned(kill, v1);
    if physical_sleep_danger(st, kill, flags.confuse_spell && kill.awake && !kill.confused) {
        let critical_health = st.borg.tr(BI_CLEVEL) < 20 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2;
        v1 = threat_reach_adjustment(
            Adjustment::Control { score: v1, effect: Control::DistanceSleep(d), critical_health },
            || if critical_health { 0 } else { v1 / (d + 2) },
        );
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
    let fast_melee = q > 10 && d != 1;
    let immobile = fast_melee && rf(kill, RF_NEVER_MOVE);
    if threat_reach(Reach::MeleeMove { energy: q, distance: d, immobile }, || fast_melee && !immobile) {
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

            let occupied = g.kill != 0;
            let door = feat == FEAT_CLOSED;
            let permanent = feat == FEAT_PERM;
            if !threat_reach(
                Reach::CandidateGrid { occupied, door, permanent },
                || !occupied && !door && !permanent,
            ) {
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
                b_v1 = threat_reach_adjustment(
                    Adjustment::MeleeMove { score: v1, energy: q, distance: d },
                    || v1 * (q / (d * 10)),
                );
            }
        }

        // Monster is not able to move and threaten me in the same round
        v1 = b_v1;
    }

    v1 = threat_reach_adjustment(
        Adjustment::MeleeStationary { score: v1, energy: q, distance: d },
        || if q > 10 && d == 1 { v1 * q / 10 } else if q == 10 && d > 1 { 0 } else { v1 },
    );

    // Ranged Attacks
    v2 = borg_danger_spell(st, kill, flags, y, x, d, average);

    // Never cast spells
    let innate = i32::from(r_ptr.freq_innate);
    let spell = i32::from(r_ptr.freq_spell);
    if !threat_reach(Reach::RangedAbility { innate, spell }, || innate != 0 || spell != 0) {
        v2 = 0;
    }

    // Verify distance.
    let distance = borg_distance(y9, x9, y, x);
    let maximum = i32::from(engine::z_info().max_range);
    if !threat_reach(Reach::WithinSpellRange { distance, maximum }, || distance <= maximum) {
        v2 = 0;
    }

    // Verify line of sight (both ways) for monsters who can only move 1
    // grid.
    if threat_reach(Reach::RangedDirect(q), || q <= 10)
        && !borg_projectable(st, y9, x9, y, x)
        && !borg_projectable(st, y, x, y9, x9)
    {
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
    if threat_reach(Reach::RangedMove(q), || q >= 20) {
        let b_q = q;
        let mut b_v2 = 0;

        q = threat_reach_adjustment(Adjustment::RangedEnergy(q), || if q > 20 { 20 } else { q });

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

            let occupied = g.kill != 0;
            let door = feat == FEAT_CLOSED;
            let permanent = feat == FEAT_PERM;
            if !threat_reach(
                Reach::CandidateGrid { occupied, door, permanent },
                || !occupied && !door && !permanent,
            ) {
                continue;
            }

            // Cannot occupy a wall/seam grid (unless pass_wall or kill_wall)
            if crate::track_r::wall_like(g.feat, wall_like)
                || (cfg!(feature = "vanilla-angband") && feat >= FEAT_GRANITE)
            {
                // legally on a wall of some sort, check for LOS
                if rf(kill, RF_PASS_WALL) && borg_projectable(st, y_temp, x_temp, y, x) {
                    b_v2 = threat_reach_adjustment(
                        Adjustment::RangedMove { score: v2, energy: b_q },
                        || v2 * b_q / 10,
                    );
                }
                if rf(kill, RF_KILL_WALL) && borg_projectable(st, y_temp, x_temp, y, x) {
                    b_v2 = threat_reach_adjustment(
                        Adjustment::RangedMove { score: v2, energy: b_q },
                        || v2 * b_q / 10,
                    );
                }
            }
            // Monster on a legal floor grid.  Can he see me?
            else if borg_projectable(st, y_temp, x_temp, y, x) {
                b_v2 = threat_reach_adjustment(
                    Adjustment::RangedMove { score: v2, energy: b_q },
                    || v2 * b_q / 10,
                );
            }
        }

        // Monster is not able to move and threaten me in the same round
        v2 = b_v2;
    }

    let ranged_pressure = ThreatPressure::Ranged {
        score: v2,
        stalled: st.borg.antibounce_count > 1200 || st.borg.time.now - st.borg.time.level > 25000,
        multiplies: rf(kill, RF_MULTIPLY) && st.borg.tr(BI_CLEVEL) < 20,
        pack: has_friends && st.borg.tr(BI_CLEVEL) < 20,
    };
    v2 = crate::track_r::threat_pressure(ranged_pressure, native_threat_pressure);

    v2 = adjust_sleeping(st, kill, r_ptr.sleep, v2);

    // Reduce danger from sleeping monsters with the sleep 2 spell
    if ranged_sleep_danger(st, kill, flags.sleep_spell_ii, d) {
        v2 = threat_reach_adjustment(
            Adjustment::Control { score: v2, effect: Control::AdjacentSleep, critical_health: false },
            || v2 / 3,
        );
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
        v2 = threat_reach_adjustment(
            Adjustment::Control { score: v2, effect: Control::DistanceSleep(d), critical_health: false },
            || v2 / (d + 2),
        );
    }
    v2 = adjust_confused_and_stunned(kill, v2);
    if flags.confuse_spell {
        v2 = threat_reach_adjustment(
            Adjustment::Control { score: v2, effect: Control::Confused, critical_health: false },
            || v2 / 6,
        );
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

fn native_threat_pressure(input: crate::track_r::assessment::ThreatPressure) -> i32 {
    use crate::track_r::assessment::{MeleePack, ThreatPressure};

    match input {
        ThreatPressure::Physical { mut score, stalled, cannot_blow, immobile_outside_melee, multiplies, pack } => {
            if stalled {
                score /= 5;
            }
            if cannot_blow || immobile_outside_melee {
                score = 0;
            }
            if multiplies {
                score += score * 15 / 10;
            }
            if let Some(pack) = pack {
                match pack {
                    MeleePack::PlayerBelowFifteen => score += score * 18 / 10,
                    MeleePack::PlayerBelowTwenty => score += score * 13 / 10,
                }
            }
            score
        }
        ThreatPressure::Ranged { mut score, stalled, multiplies, pack } => {
            if stalled {
                score /= 5;
            }
            if multiplies {
                score += score * 12 / 10;
            }
            if pack {
                score += score * 12 / 10;
            }
            score
        }
    }
}

fn native_threat_speed(input: crate::track_r::assessment::ThreatSpeed) -> crate::track_r::assessment::EffectiveSpeed {
    let mut player = input.player;
    let mut monster = input.monster;
    if let Some(near_unique) = input.fast_near_unique {
        player = if near_unique { 120 } else { 125 };
    }
    if input.hasted {
        player += 10;
    }
    if input.slow_monster {
        monster -= 10;
    }
    if input.low_max_hp_in_dungeon {
        monster += 3;
    }
    crate::track_r::assessment::EffectiveSpeed { player, monster }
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
    use crate::track_r::threat_reach::Reach;
    use crate::track_r::threat_reach;

    let mut p: i32 = 0;

    if !engine::square_in_bounds(x, y) {
        return 2000;
    }

    // Base danger (from regional fear) but not within a vault.  Cheating the
    // floor grid
    if !engine::square_isvault(x, y) && {
        let depth = st.borg.tr(BI_CDEPTH);
        threat_reach(Reach::RegionalFearDepth(depth), || depth <= 80)
    } {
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
    let bounces = i32::from(st.borg.antibounce_count);
    if threat_reach(Reach::LocalFearBounce(bounces), || bounces <= 200) && !engine::square_isvault(x, y) {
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
    fn track_r_threat_pressure_keeps_signed_rounding_and_compound_order() {
        use crate::track_r::assessment::{MeleePack, ThreatPressure};

        for (pack, expected) in [(MeleePack::PlayerBelowFifteen, 140), (MeleePack::PlayerBelowTwenty, 115)] {
            let physical = ThreatPressure::Physical {
                score: 100, stalled: true, cannot_blow: false, immobile_outside_melee: false,
                multiplies: true, pack: Some(pack),
            };
            assert_eq!(native_threat_pressure(physical), expected);
            assert_eq!(physical.adjusted(), expected);
        }
        let immobile = ThreatPressure::Physical {
            score: 100, stalled: true, cannot_blow: false, immobile_outside_melee: true,
            multiplies: true, pack: Some(MeleePack::PlayerBelowFifteen),
        };
        assert_eq!(native_threat_pressure(immobile), 0);
        assert_eq!(immobile.adjusted(), 0);
        let ranged = ThreatPressure::Ranged { score: -5, stalled: true, multiplies: true, pack: true };
        assert_eq!(native_threat_pressure(ranged), -4);
        assert_eq!(ranged.adjusted(), -4);
    }

    #[test]
    fn track_r_threat_speed_keeps_unique_haste_slow_and_low_hp_adjustments() {
        use crate::track_r::assessment::{EffectiveSpeed, ThreatSpeed};

        for (player, fast_near_unique, hasted, slow_monster, low_max_hp_in_dungeon, p, m) in [
            (134, None, false, false, false, 134, 110),
            (135, Some(true), false, false, true, 120, 113),
            (135, Some(false), true, true, false, 135, 100),
            (150, Some(true), true, true, true, 130, 103),
        ] {
            let input = ThreatSpeed {
                player, monster: 110, fast_near_unique, hasted, slow_monster, low_max_hp_in_dungeon,
            };
            let expected = EffectiveSpeed { player: p, monster: m };
            assert_eq!(native_threat_speed(input), expected);
            assert_eq!(input.effective(), expected);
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
                defense: ElementalDefense { resistant, temporary_resistance, vulnerable },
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
            let expected = DamageThreat { damage, extra_fear };
            assert_eq!(native_impact_blow(input), expected);
            assert_eq!(input.score(), expected);
        }

        for (armor, shielded, expected) in [(0, true, 50), (23, false, 23), (32760, true, -32726)] {
            let input = BlowArmor { armor, shielded };
            assert_eq!(native_blow_armor(input), expected);
            assert_eq!(input.effective(), expected);
        }
    }


    #[test]
    fn track_r_elemental_spells_keep_damage_caps_resistance_and_fear_separate() {
        use BlowElement::{Acid, Cold, Electricity, Fire};
        use ElementalDelivery::{Ball, Bolt, Breath};
        use SpellElement::{Element, Poison};

        let unresisted = Some(ElementalDefense {
            resistant: false, temporary_resistance: false, vulnerable: false,
        });
        let twice_resisted = Some(ElementalDefense {
            resistant: true, temporary_resistance: true, vulnerable: false,
        });
        let cold_vulnerability = Some(ElementalDefense {
            resistant: false, temporary_resistance: true, vulnerable: true,
        });
        for (element, delivery, defense, damage, extra_fear) in [
            (Element(Acid), Breath(9000), unresisted, 1600, 40),
            (Element(Fire), Ball(5), unresisted, 27, 40),
            (Element(Electricity), Bolt(7), unresisted, 34, 20),
            (Element(Cold), Breath(30), cold_vulnerability, 10, 20),
            (Poison, Breath(9000), unresisted, 800, 20),
            (Poison, Ball(5), twice_resisted, 3, 0),
            (Poison, Bolt(7), twice_resisted, 9, 0),
            (Element(Acid), Bolt(7), None, 0, 0),
        ] {
            let input = ElementalSpell { element, delivery, defense };
            let expected = DamageThreat { damage, extra_fear };
            assert_eq!(native_elemental_spell(input), expected);
            assert_eq!(input.score(), expected);
        }
    }


    #[test]
    fn track_r_summons_keep_wards_near_uniques_and_rounding_distinct() {
        use SummonKind::*;
        for (kind, protected_from_evil, warded, near_unique, unique_summoner, expected) in [
            (Kin, false, false, false, true, 12),
            (GreaterDemon, false, true, false, false, 14),
            (GreaterUndead, false, false, false, false, 28),
            (GreaterDragon, true, false, false, false, 0),
            (Monster, false, false, false, true, 11),
            (Monsters, false, false, false, true, 12),
            (Beast, false, false, true, false, 0),
            (Hydra, false, true, false, false, 4),
            (Ainu, false, false, true, false, 2),
            (DemonUndeadDragon, false, false, true, true, 5),
            (Unique, false, false, true, true, 10),
            (Unique, false, true, true, true, 5),
        ] {
            let input = SummonThreat {
                kind, power: 7, safe_spots: 3, protected_from_evil, warded, near_unique,
                unique_summoner,
            };
            assert_eq!(native_summon_threat(input), expected);
            assert_eq!(input.fear(), expected);
        }
    }


    #[test]
    fn track_r_spell_aggregation_keeps_depth_rounding_and_peak_thresholds() {
        for (depth, expected) in [(74, 54), (75, 4), (76, 4)] {
            let input = SpellEffectThreat { damage: 4, fear: 50, max_depth: depth };
            assert_eq!(native_spell_effect_threat(input), expected);
            assert_eq!(input.score(), expected);
        }
        for (total, damage_reduction, sheltered, count, expected) in [
            (21, 22, false, 3, 0), (25, 4, false, 3, 7), (25, 4, true, 3, 4),
            (8, -2, true, 1, 7),
        ] {
            let input = SpellMean { total, damage_reduction, sheltered, count };
            assert_eq!(native_spell_mean(input), expected);
            assert_eq!(input.score(), expected);
        }
        for (peak, expected) in [
            (None, 20),
            (Some(SpellPeak { damage: 30, current_hp: None }), 30),
            (Some(SpellPeak { damage: 28, current_hp: Some(35) }), 20),
            (Some(SpellPeak { damage: 29, current_hp: Some(35) }), 29),
        ] {
            let input = SpellScore { mean: 20, peak };
            assert_eq!(native_spell_score(input), expected);
            assert_eq!(input.score(), expected);
        }
    }


    #[test]
    fn track_r_utility_spells_keep_distance_and_low_mana_cutoffs() {
        for (spell, damage, extra_fear) in [
            (UtilitySpell::Prevented, 0, 0),
            (UtilitySpell::Whip(2), 100, 0),
            (UtilitySpell::Whip(3), 0, 0),
            (UtilitySpell::Spit(3), 100, 0),
            (UtilitySpell::Spit(4), 0, 0),
            (UtilitySpell::Projectile { kind: Projectile::Shot, power: 7 }, 5, 0),
            (UtilitySpell::Projectile { kind: Projectile::Arrow, power: 8 }, 12, 0),
            (UtilitySpell::Projectile { kind: Projectile::Bolt, power: 8 }, 14, 0),
            (UtilitySpell::MagicMissile(8), 14, 0),
            (UtilitySpell::Hold, 0, 150),
            (UtilitySpell::TeleportLevel, 0, 50),
            (UtilitySpell::Forget { mana: 14 }, 0, 500),
            (UtilitySpell::Forget { mana: 15 }, 0, 30),
        ] {
            let expected = DamageThreat { damage, extra_fear };
            assert_eq!(native_utility_spell(spell), expected);
            assert_eq!(spell.score(), expected);
        }
    }


    #[test]
    fn track_r_special_breaths_keep_distinct_caps_resistances_and_stun_fear() {
        let stun = Some(StunExposure { stunned: true, heavily_stunned: true });
        for (kind, damage, extra_fear) in [
            (SpecialBreath::Nether { resistant: true }, 333, 0),
            (SpecialBreath::LightOrDark(LightEffectDefense::Mage), 500, 40),
            (SpecialBreath::LightOrDark(LightEffectDefense::Resistant), 333, 0),
            (SpecialBreath::Sound { resistant: true, stun: None }, 277, 0),
            (SpecialBreath::Sound { resistant: false, stun }, 2000, 50),
            (SpecialBreath::Chaos { resistant: true }, 333, 100),
            (SpecialBreath::Disenchantment { resistant: false }, 500, 500),
            (SpecialBreath::Nexus { resistant: true }, 240, 0),
            (SpecialBreath::Time, 150, 250),
            (SpecialBreath::Inertia, 200, 100),
            (SpecialBreath::Gravity(None), 200, 100),
            (SpecialBreath::Shards { resistant: true }, 333, 0),
            (SpecialBreath::Plasma(None), 150, 0),
            (SpecialBreath::Force(stun), 800, 50),
            (SpecialBreath::Mana, 1000, 0),
        ] {
            let input = BreathThreat { kind, hp: 3000 };
            let expected = DamageThreat { damage, extra_fear };
            assert_eq!(native_breath_threat(input), expected);
            assert_eq!(input.score(), expected);
        }
    }


    #[test]
    fn track_r_special_spells_keep_damage_fear_and_status_penalties_separate() {
        let stun = StunExposure { stunned: true, heavily_stunned: true };
        let water = Some(WaterExposure { stun, confusion: ConfusionExposure::Mage });
        for (spell, damage, extra_fear) in [
            (SpecialSpell::Boulder, 24, 0),
            (SpecialSpell::ShardBall { resistant: true }, 15, 0),
            (SpecialSpell::Nether { delivery: NetherDelivery::Ball, resistant: true }, 102, 0),
            (SpecialSpell::Nether { delivery: NetherDelivery::Bolt, resistant: false }, 88, 200),
            (SpecialSpell::Nether { delivery: NetherDelivery::Beam, resistant: false }, 73, 0),
            (SpecialSpell::Water { bolt: false, exposure: water }, 72, 1570),
            (SpecialSpell::Water { bolt: true, exposure: None }, 109, 0),
            (SpecialSpell::Mana { bolt: true }, 72, 50),
            (SpecialSpell::HolyBall, 17, 50),
            (SpecialSpell::LightOrDarkBall { dark: false, defense: LightEffectDefense::Mage }, 23, 40),
            (SpecialSpell::Storm(Some(stun)), 115, 1500),
            (SpecialSpell::DrainMana { has_mana: true }, 0, 100),
            (SpecialSpell::MindBlast { unresisted_confusion: Some(false) }, 64, 0),
            (SpecialSpell::BrainSmash { saving_throw: 110 }, 96, 0),
            (SpecialSpell::Wound { saving_throw: Some(90) }, 9, 0),
            (SpecialSpell::PlasmaBolt(Some(stun)), 1575, 0),
            (SpecialSpell::IceBolt(Some(stun)), 1095, 20),
            (SpecialSpell::ElectricBeam(None), 0, 0),
        ] {
            let input = SpecialSpellThreat { spell, power: 9 };
            let expected = DamageThreat { damage, extra_fear };
            assert_eq!(native_special_spell_threat(input), expected);
            assert_eq!(input.score(), expected);
        }
    }

}
