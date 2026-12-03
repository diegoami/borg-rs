//! Supply from observed effects and device or equipment measurements.

use crate::headers::list_effects_h::*;
use crate::headers::list_player_timed_h::*;
use crate::track_r::town_capability::RECHARGE;
use crate::track_r::town_utility::UNIT;
use std::collections::BTreeMap;

pub(crate) const LIGHT: usize = 0;
pub(crate) const FOOD: usize = 1;
pub(crate) const HEAL: usize = 2;
pub(crate) const POISON: usize = 3;
pub(crate) const PHASE: usize = 4;
pub(crate) const RECALL: usize = 5;
pub(crate) const ATTACK: usize = 6;
pub(crate) const TELEPORT: usize = 7;
pub(crate) const LEVEL: usize = 8;
pub(crate) const OTHER: usize = 9;
pub(crate) const DIG: usize = 10;
pub(crate) const TRAPS: usize = 11;
pub(crate) const MONSTERS: usize = 12;
pub(crate) const INVISIBLE: usize = 13;
pub(crate) const MAP: usize = 14;
pub(crate) const ILLUMINATE: usize = 15;
pub(crate) const SPEED: usize = 16;
pub(crate) const FIRE: usize = 17;
pub(crate) const COLD: usize = 18;
pub(crate) const RESPOIS: usize = 19;
pub(crate) const ACID: usize = 20;
pub(crate) const ELEC: usize = 21;
pub(crate) const BUFF: usize = 22;
pub(crate) const MANA: usize = 23;
pub(crate) const EXPERIENCE: usize = 24;
pub(crate) const CURSE: usize = 25;
pub(crate) const ENCHANT: usize = 26;
pub(crate) const CONFUSION: usize = 28;
pub(crate) const BLIND: usize = 29;
pub(crate) const FEAR: usize = 30;
pub(crate) const GLYPH: usize = 31;
pub(crate) const STATS: usize = 32;
pub(crate) const BOOKS: usize = 38;
pub(crate) const BANISH: usize = 47;
pub(crate) const DESTROY: usize = 48;
pub(crate) const WOUNDS: usize = 49;
pub(crate) const IDENTIFY: usize = 50;
pub(crate) const GAIN_EXPERIENCE: usize = 51;
pub(crate) const ACQUIRE: usize = 53;
pub(crate) const CUT: usize = 54;
pub(crate) const STUN: usize = 55;
pub(crate) const CONTROL: usize = 56;
pub(crate) const RANGER_MISSILES: usize = 57;
pub(crate) const CLASS_RANGER: i32 = 7;
fn timed_cap(timed: u32) -> Option<usize> {
    match timed {
        TMD_FAST | TMD_SPRINT => Some(SPEED),
        TMD_OPP_FIRE => Some(FIRE),
        TMD_OPP_COLD => Some(COLD),
        TMD_OPP_POIS => Some(RESPOIS),
        TMD_OPP_ACID => Some(ACID),
        TMD_OPP_ELEC => Some(ELEC),
        TMD_HERO | TMD_SHERO | TMD_BOLD | TMD_BLESSED | TMD_SHIELD | TMD_STONESKIN
        | TMD_PROTEVIL | TMD_INVULN | TMD_ATT_ACID | TMD_ATT_ELEC | TMD_ATT_FIRE | TMD_ATT_COLD
        | TMD_ATT_POIS | TMD_ATT_EVIL | TMD_ATT_DEMON | TMD_ATT_VAMP | TMD_POWERSHOT => Some(BUFF),
        TMD_SINVIS => Some(INVISIBLE),
        TMD_TELEPATHY => Some(MONSTERS),
        _ => None,
    }
}

/// RANDOM/SELECT alternatives are mutually exclusive. Use the guaranteed
/// component-wise service rather than adding incompatible branches.
pub(crate) fn effect_supply(
    effects: &[(u16, i32, i64)],
    hp: i64,
    service_turns: i64,
) -> Vec<(usize, i64)> {
    effect_supply_for_consumer(effects, hp, service_turns, false)
}

pub(crate) fn effect_supply_for_consumer(
    effects: &[(u16, i32, i64)],
    hp: i64,
    service_turns: i64,
    confusion: bool,
) -> Vec<(usize, i64)> {
    let mut sum = BTreeMap::<usize, i64>::new();
    let mut i = 0;
    while i < effects.len() {
        let e = effects[i];
        if matches!(u32::from(e.0), EF_RANDOM | EF_SELECT) {
            let n = (e.2.max(0) as usize).min(effects.len() - i - 1);
            let branches: Vec<BTreeMap<usize, i64>> = effects[i + 1..i + 1 + n]
                .iter()
                .map(|&b| {
                    effect_supply_linear(&[b], hp, service_turns, confusion)
                        .into_iter()
                        .collect()
                })
                .collect();
            if let Some(first) = branches.first() {
                for &id in first.keys() {
                    let amount = branches
                        .iter()
                        .map(|b| *b.get(&id).unwrap_or(&0))
                        .min()
                        .unwrap_or(0);
                    *sum.entry(id).or_default() += amount;
                }
            }
            i += n + 1;
        } else {
            for (id, n) in effect_supply_linear(&[e], hp, service_turns, confusion) {
                *sum.entry(id).or_default() += n;
            }
            i += 1;
        }
    }
    sum.into_iter().filter(|&(_, n)| n > 0).collect()
}

pub(crate) fn reduction_cap(subtype: u32) -> Option<usize> {
    match subtype {
        TMD_POISONED => Some(POISON),
        TMD_CONFUSED => Some(CONFUSION),
        TMD_BLIND => Some(BLIND),
        TMD_AFRAID => Some(FEAR),
        TMD_CUT => Some(CUT),
        TMD_STUN => Some(STUN),
        _ => None,
    }
}

/// A conservative independent-rod schedule. Initial ready rods come from
/// native ceil(timeout/cooldown); do not average away a ready rod. Each use
/// costs an action. Charge is allocated to at most that many charging rods.
pub(crate) fn rod_uses(quantity: i64, timeout: i64, cooldown: i64, horizon: i64) -> i64 {
    let q = quantity.clamp(1, 255);
    let cool = cooldown.max(1);
    let mut timeout = timeout.max(0);
    let mut uses = 0;
    // Match number_charging/recharge_timeout, using the native average
    // cooldown as an explicit forecast (actual recharge rolls may differ).
    for _ in 0..horizon.max(0) {
        let charging = (timeout as u64).div_ceil(cool as u64).min(q as u64) as i64;
        if charging < q {
            uses += 1;
            timeout += cool;
        }
        let charging = (timeout as u64).div_ceil(cool as u64).min(q as u64) as i64;
        timeout -= charging.min(timeout);
    }
    uses
}

/// Effects with contextual relevance, in physical units. Metadata/control
/// effects do not earn utility by themselves. Harmful effects never do.
fn effect_supply_linear(
    effects: &[(u16, i32, i64)],
    hp: i64,
    service_turns: i64,
    confusion: bool,
) -> Vec<(usize, i64)> {
    use crate::headers::list_projections_h::*;
    let mut out = BTreeMap::<usize, i64>::new();
    for &(effect, subtype, amount) in effects {
        let n = amount.max(1) * UNIT;
        let service = service_turns.max(1) * UNIT;
        let role = match u32::from(effect) {
            EF_NOURISH if subtype != 1 && amount > 0 => Some((FOOD, n)), // A decreasing food effect is not nourishment.
            EF_HEAL_HP => Some((HEAL, amount.max(1).min(hp) * UNIT)),
            EF_CURE => reduction_cap(subtype as u32).map(|cap| (cap, n)),
            EF_TIMED_DEC if amount > 0 => reduction_cap(subtype as u32).map(|cap| (cap, n)),
            EF_TIMED_INC | EF_TIMED_INC_NO_RES | EF_TIMED_SET => {
                timed_cap(subtype as u32).map(|cap| (cap, n))
            }
            EF_TELEPORT => Some((TELEPORT, UNIT)),
            EF_TELEPORT_LEVEL => Some((LEVEL, UNIT)),
            EF_TELEPORT_TO => Some((OTHER, UNIT)),
            EF_RECALL => Some((RECALL, UNIT)),
            EF_RESTORE_MANA => Some((MANA, n)),
            EF_RESTORE_EXP => Some((EXPERIENCE, UNIT)),
            EF_GAIN_EXP => Some((GAIN_EXPERIENCE, UNIT)),
            EF_IDENTIFY => Some((IDENTIFY, UNIT)),
            EF_ACQUIRE => Some((ACQUIRE, n)),
            EF_RESTORE_STAT | EF_GAIN_STAT if (0..5).contains(&subtype) => {
                Some((STATS + subtype as usize, UNIT))
            }
            EF_REMOVE_CURSE => Some((CURSE, n)),
            EF_ENCHANT | EF_BRAND_WEAPON | EF_BRAND_AMMO | EF_BRAND_BOLTS => Some((ENCHANT, UNIT)),
            EF_RECHARGE => Some((RECHARGE, UNIT)),
            EF_MAP_AREA | EF_LIGHT_LEVEL => Some((MAP, service)),
            EF_LIGHT_AREA => Some((ILLUMINATE, service)),
            EF_DETECT_TRAPS | EF_DETECT_DOORS | EF_DETECT_STAIRS => Some((TRAPS, service)),
            EF_DETECT_EVIL
            | EF_DETECT_VISIBLE_MONSTERS
            | EF_DETECT_LIVING_MONSTERS
            | EF_DETECT_SOUL
            | EF_READ_MINDS => Some((MONSTERS, service)),
            EF_DETECT_INVISIBLE_MONSTERS => Some((INVISIBLE, service)),
            EF_DETECT_OBJECTS | EF_SENSE_OBJECTS | EF_DETECT_GOLD | EF_SENSE_GOLD
            | EF_DETECT_ORE | EF_PROBE => Some((MAP, service)),
            EF_GLYPH => Some((GLYPH, UNIT)),
            EF_BANISH | EF_MASS_BANISH => Some((BANISH, UNIT)),
            EF_DESTRUCTION | EF_EARTHQUAKE => Some((DESTROY, UNIT)),
            EF_BOLT | EF_BEAM | EF_BOLT_OR_BEAM | EF_BOLT_AWARE | EF_BOLT_STATUS
            | EF_BOLT_STATUS_DAM | EF_LINE | EF_BALL | EF_TOUCH | EF_TOUCH_AWARE
            | EF_PROJECT_LOS | EF_PROJECT_LOS_AWARE | EF_SPOT | EF_SPHERE | EF_BREATH | EF_ARC
            | EF_SHORT_BEAM | EF_SWARM | EF_STRIKE | EF_STAR | EF_STAR_BALL | EF_MON_TIMED_INC => {
                match subtype as u32 {
                    PROJ_AWAY_ALL | PROJ_AWAY_EVIL | PROJ_AWAY_UNDEAD | PROJ_AWAY_SPIRIT => {
                        Some((OTHER, UNIT))
                    }
                    PROJ_KILL_WALL => Some((DIG, UNIT)),
                    // M13 repairs the Confuse Monster wand lookup. Enable
                    // its control only for the matching wand consumer; the
                    // Confuse Monsters staff and Stun Monster wand stay out.
                    PROJ_MON_CONF if confusion => Some((CONTROL, UNIT)),
                    PROJ_MON_SLOW | PROJ_MON_HOLD | PROJ_SLEEP_ALL | PROJ_SLEEP_EVIL
                    | PROJ_TURN_ALL => Some((CONTROL, UNIT)),
                    // Native elemental damage occupies 0..=24. DARK_WEAK,
                    // terrain creation/destruction and monster-aiding types
                    // are deliberately not generic damage or buff fallbacks.
                    0..=24
                    | PROJ_LIGHT_WEAK
                    | PROJ_MON_DRAIN
                    | PROJ_MON_CRUSH
                    | PROJ_DISP_ALL
                    | PROJ_DISP_EVIL
                    | PROJ_DISP_UNDEAD
                        if amount > 0 =>
                    {
                        Some((ATTACK, amount * UNIT))
                    }
                    _ => None,
                }
            }
            EF_WONDER => None, // no guaranteed damage for a random special handler
            _ => None,
        };
        if let Some((cap, units)) = role {
            *out.entry(cap).or_default() += units;
        }
    }
    out.into_iter().collect()
}

pub(crate) fn oil_supply(
    quantity: i64,
    fuel_bottles: i64,
    damage: i64,
    fuel: i64,
) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    let n = quantity.max(1);
    if fuel_bottles > 0 && fuel > 0 {
        out.push((LIGHT, fuel * UNIT * fuel_bottles / n));
    }
    if n > fuel_bottles {
        out.push((ATTACK, damage * (n - fuel_bottles) / n));
    }
    out
}

// Called only after native launcher compatibility and curse checks. Each
// arrow contributes both damage and one reliable shot, separate objectives.
pub(crate) fn missile_supply(class: i32, damage: i64) -> Vec<(usize, i64)> {
    let mut out = vec![(ATTACK, damage)];
    if class == CLASS_RANGER {
        out.push((RANGER_MISSILES, UNIT));
    }
    out
}
