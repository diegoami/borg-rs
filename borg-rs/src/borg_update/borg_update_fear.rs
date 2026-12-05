//! Fear of grids and regions: where monsters were seen, what their spells did.
//!
//! Moved from `borg_update.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// `v += d` on a `uint16_t` fear counter (computed in `int`, truncated).
pub(super) fn add_fear(v: &mut u16, d: i32) {
    *v = (i32::from(*v) + d) as u16;
}

/// Increase the "grid danger" from lots of monsters (`borg_fear_grid`).
/// Each monster gives some danger to the grids it can see within 6
/// grids, more the closer they are.
pub(super) fn borg_fear_grid(st: &mut BorgState, at: loc, mut k: i32) {
    let (y, x) = (at.y, at.x);
    // Not in town
    if st.borg.tr(BI_CDEPTH) == 0 {
        return;
    }

    // In a Sea of Runes, no worry
    if st.borg.morgoth_position || st.borg.status.anti_summon {
        return;
    }

    // Do not add fear in a vault -- Cheating the cave info
    if engine::square_isvault(x, y) {
        return;
    }

    // Access the grid info
    let kill = st.kills.kills[usize::from(st.cave.grid(loc { x: x, y: y }).kill)].pos;

    // Level 50 borgs have greatly reduced Monster Fear
    if st.borg.tr(BI_CLEVEL) == 50 {
        k = k * 5 / 10;
    }

    // Collect "fear", spread around
    for x1 in -6..=6 {
        for y1 in -6..=6 {
            // careful
            if x + x1 <= 0 || x1 + x >= AUTO_MAX_X {
                continue;
            }
            if y + y1 <= 0 || y1 + y >= AUTO_MAX_Y {
                continue;
            }
            let (fy, fx) = (idx(y + y1), idx(x + x1));

            // Very Weak Fear at this range
            if borg_los(&st.cave, &st.game, kill, loc { y: y + y1, x: x + x1 }) {
                add_fear(&mut st.danger.fear_monsters[fy][fx], k / 8);
            }

            // Next range set
            if x1 <= -5 || x1 >= 5 || y1 <= -5 || y1 >= 5 {
                continue;
            }

            // Weak Fear at this range
            if borg_los(&st.cave, &st.game, kill, loc { y: y + y1, x: x + x1 }) {
                add_fear(&mut st.danger.fear_monsters[fy][fx], k / 5);
            }

            // Next range set
            if x1 <= -3 || x1 >= 3 || y1 <= -3 || y1 >= 3 {
                continue;
            }

            // Fear at this range
            if borg_los(&st.cave, &st.game, kill, loc { y: y + y1, x: x + x1 }) {
                add_fear(&mut st.danger.fear_monsters[fy][fx], k / 3);
            }

            // Next range set
            if x1 <= -2 || x1 >= 2 || y1 <= -2 || y1 >= 2 {
                continue;
            }

            // Mild Fear at this range
            if borg_los(&st.cave, &st.game, kill, loc { y: y + y1, x: x + x1 }) {
                add_fear(&mut st.danger.fear_monsters[fy][fx], k / 2);
            }

            // Next range set
            if x1 <= -1 || x1 >= 1 || y1 <= -1 || y1 >= 1 {
                continue;
            }

            // Full fear close to this monster
            if borg_los(&st.cave, &st.game, kill, loc { y: y + y1, x: x + x1 }) {
                add_fear(&mut st.danger.fear_monsters[fy][fx], k);
            }
        }
    }
}

/// Increase the "region danger" (`borg_fear_regional`). Applied when the
/// borg cannot find the source of a message: he assumes it is an
/// invisible monster, which keeps him from resting while unseen guys
/// attack him.
pub(super) fn borg_fear_regional(
    st: &mut BorgState,
    who: Option<&[u8]>,
    at: loc,
    k: i32,
    seen_guy: bool,
) {
    let (y, x) = (at.y, at.x);
    // Do not add fear in a vault -- Cheating the cave info
    if engine::square_isvault(x, y) {
        return;
    }

    // Messages
    if seen_guy {
        borg_note(&st.log, &format!("# Fearing region value {k}."));
    } else {
        let mut note =
            format!("# Fearing region ({y},{x}) value {k} because of a non-LOS ").into_bytes();
        note.extend_from_slice(pct_s(args(who)));
        borg_note_bytes(&st.log, &note);
        st.borg.need_shift_panel = true;
    }

    // Current region
    let y0 = y / 11;
    let x0 = x / 11;

    // Nearby regions
    let y1 = if y0 > 0 { y0 - 1 } else { 0 };
    let x1 = if x0 > 0 { x0 - 1 } else { 0 };
    let y2 = if y0 < 5 { y0 + 1 } else { 5 };
    let x2 = if x0 < 17 { x0 + 1 } else { 17 };

    // Collect "fear", spread around
    let r = &mut st.danger.fear_region;
    add_fear(&mut r[idx(y0)][idx(x0)], k);
    add_fear(&mut r[idx(y0)][idx(x1)], k);
    add_fear(&mut r[idx(y0)][idx(x2)], k);
    add_fear(&mut r[idx(y1)][idx(x0)], k / 2);
    add_fear(&mut r[idx(y2)][idx(x0)], k / 2);
    add_fear(&mut r[idx(y1)][idx(x1)], k / 2);
    add_fear(&mut r[idx(y1)][idx(x2)], k / 3);
    add_fear(&mut r[idx(y2)][idx(x1)], k / 3);
    add_fear(&mut r[idx(y2)][idx(x2)], k / 3);
}

/// Base danger from a spell attack by an invisible monster
/// (`borg_fear_spell`), taking account of resistances.
pub(super) fn borg_fear_spell(st: &mut BorgState, i: i32) -> i32 {
    let mut z = 0;
    let mut p = 0;

    let mut ouch = 0;

    let t = |st: &BorgState, bi: u32| st.borg.tr(bi) != 0;

    // Damage taken
    if i32::from(st.borg.oldchp) > st.borg.tr(BI_CURHP) {
        ouch = (i32::from(st.borg.oldchp) - st.borg.tr(BI_CURHP)) * 2;
    }

    // Check the spell (a C `break` out of a case is a `'case` break here)
    'case: {
        match i as u32 {
            RSF_SHRIEK => {
                p += 10;

                // If low level borg.  Get off the level now.
                if st.borg.tr(BI_CLEVEL) <= 5 {
                    st.borg.goal.set_leaving(true);
                    st.borg.goal.set_fleeing(st.borg.goal.leaving);
                }
            }
            RSF_WHIP => p = 100,
            RSF_SPIT => {}
            RSF_SHOT | RSF_ARROW | RSF_BOLT => z = ouch,
            RSF_BR_ACID | RSF_BA_ACID | RSF_BO_ACID => {
                if t(st, BI_IACID) {
                    break 'case;
                }
                z = ouch;
                p += 40;
            }
            RSF_BR_ELEC | RSF_BA_ELEC | RSF_BO_ELEC => {
                if t(st, BI_IELEC) {
                    break 'case;
                }
                z = ouch;
                p += 20;
            }
            RSF_BR_FIRE | RSF_BA_FIRE | RSF_BO_FIRE => {
                if t(st, BI_IFIRE) {
                    break 'case;
                }
                z = ouch;
                p += 40;
            }
            RSF_BR_COLD | RSF_BA_COLD | RSF_BO_COLD => {
                if t(st, BI_ICOLD) {
                    break 'case;
                }
                z = ouch;
                p += 20;
            }
            RSF_BR_POIS => {
                z = ouch;
                if t(st, BI_RPOIS) {
                    break 'case;
                }
                if st.borg.temp.res_pois {
                    break 'case;
                }
                p += 20;
            }
            RSF_BR_NETH => {
                z = ouch + 100;
                if t(st, BI_RNTHR) {
                    break 'case;
                }
                p += 50;
                if t(st, BI_HLIFE) {
                    break 'case;
                }
                // do not worry about drain exp after level 50
                if st.borg.tr(BI_CLEVEL) >= 50 {
                    break 'case;
                }
                p += 150;
            }
            RSF_BR_LIGHT | RSF_BA_LIGHT => {
                z = ouch;
                if t(st, BI_RLITE) {
                    break 'case;
                }
                if t(st, BI_RBLIND) {
                    break 'case;
                }
                p += 20;
            }
            RSF_BR_DARK | RSF_BA_DARK => {
                z = ouch;
                if t(st, BI_RDARK) {
                    break 'case;
                }
                if t(st, BI_RBLIND) {
                    break 'case;
                }
                p += 20;
            }
            RSF_BR_SOUN => {
                z = ouch;
                if t(st, BI_RSND) {
                    break 'case;
                }
                p += 50;
            }
            RSF_BR_CHAO => {
                z = ouch;
                if t(st, BI_RKAOS) {
                    break 'case;
                }
                p += 200;
                if !t(st, BI_RNTHR) {
                    p += 50;
                }
                if !t(st, BI_HLIFE) {
                    p += 50;
                }
                if !t(st, BI_RCONF) {
                    p += 50;
                }
                if st.borg.tr(BI_CLEVEL) == 50 {
                    break 'case;
                }
                p += 100;
            }
            RSF_BR_DISE => {
                z = ouch;
                if t(st, BI_RDIS) {
                    break 'case;
                }
                p += 500;
            }
            RSF_BR_NEXU => {
                z = ouch;
                if t(st, BI_RNXUS) {
                    break 'case;
                }
                p += 100;
            }
            RSF_BR_TIME => {
                z = ouch;
                p += 200;
            }
            RSF_BR_INER => {
                z = ouch;
                p += 50;
            }
            RSF_BR_GRAV => {
                z = ouch;
                p += 50;
                if t(st, BI_RSND) {
                    break 'case;
                }
                p += 50;
            }
            RSF_BR_SHAR => {
                z = ouch;
                if t(st, BI_RSHRD) {
                    break 'case;
                }
                p += 50;
            }
            RSF_BR_PLAS | RSF_BR_WALL => {
                z = ouch;
                if t(st, BI_RSND) {
                    break 'case;
                }
                p += 50;
            }
            // Nothing currently breathes mana but best to have a check
            RSF_BR_MANA => p += 50,
            RSF_BOULDER => {
                z = ouch;
                p += 40;
            }
            // annoying
            RSF_WEAVE => {}
            RSF_BA_POIS => {
                z = ouch;
                if t(st, BI_RPOIS) {
                    break 'case;
                }
                p += 20;
            }
            RSF_BA_SHAR => {
                z = ouch;
                if t(st, BI_RSHRD) {
                    break 'case;
                }
                p += 20;
            }
            RSF_BA_NETH => {
                z = ouch + 100;
                if t(st, BI_RNTHR) {
                    break 'case;
                }
                p += 300;
            }
            RSF_BA_WATE => {
                z = ouch;
                p += 50;
            }
            RSF_BA_MANA | RSF_BO_MANA | RSF_MISSILE => z = ouch,
            RSF_BA_HOLY => {
                z = ouch;
                p += 50;
            }
            RSF_STORM => {
                z = ouch;
                if t(st, BI_RSND) {
                    break 'case;
                }
                if t(st, BI_ISSTUN) {
                    p += 50;
                }
                if t(st, BI_ISHEAVYSTUN) {
                    p += 100;
                }
                if t(st, BI_RCONF) {
                    break 'case;
                }
                p += 100;
            }
            RSF_DRAIN_MANA => {
                if t(st, BI_MAXSP) {
                    p += 10;
                }
            }
            RSF_MIND_BLAST => z = 20,
            RSF_BRAIN_SMASH | RSF_WOUND => {
                z = 12 * 15;
                p += 100;
            }
            RSF_BO_POIS => {
                if t(st, BI_IPOIS) {
                    break 'case;
                }
                z = ouch;
                p += 20;
            }
            RSF_BO_NETH => {
                z = ouch + 100;
                if t(st, BI_RNTHR) {
                    break 'case;
                }
                p += 200;
            }
            RSF_BO_WATE | RSF_BO_PLAS | RSF_BO_ICE | RSF_BE_ELEC => {
                z = ouch;
                p += 20;
            }
            RSF_BE_NETH => {
                z = ouch;
                p += 50;
            }
            RSF_SCARE | RSF_BLIND | RSF_CONF | RSF_HEAL | RSF_TPORT | RSF_TELE_AWAY => p += 10,
            RSF_SLOW => p += 5,
            RSF_HOLD | RSF_TELE_TO | RSF_TELE_SELF_TO => p += 20,
            RSF_HASTE => p += 10 + st.borg.tr(BI_CDEPTH),
            RSF_HEAL_KIN | RSF_BLINK | RSF_DARKNESS => {}
            RSF_TELE_LEVEL => p += 25,
            RSF_TRAPS => p += 50,
            RSF_FORGET => {
                // if you are a spell caster, this is very scary.
                if st.borg.tr(BI_CURSP) > 10 {
                    p += 500;
                } else {
                    p += 30;
                }
            }
            RSF_SHAPECHANGE => p += 200,

            // Summoning is only as dangerous as the monster that is
            // actually summoned. This helps borgs kill summoners
            RSF_S_KIN | RSF_S_MONSTER => p += 55,
            RSF_S_HI_DEMON | RSF_S_HI_UNDEAD | RSF_S_HI_DRAGON | RSF_S_WRAITH => p += 95,
            RSF_S_MONSTERS => p += 30,
            RSF_S_ANIMAL => p += 15,
            RSF_S_SPIDER => p += 25,
            RSF_S_HOUND => p += 45,
            RSF_S_HYDRA => p += 70,
            RSF_S_AINU | RSF_S_DEMON | RSF_S_UNDEAD | RSF_S_DRAGON => p += 80,
            RSF_S_UNIQUE => p += 50,
            _ => {
                p += 1000;
                borg_note(&st.log, "# Mystery attack.  BUG.");
            }
        }
    }

    // C then doubles `ouch` when it is at least half the hit points, but
    // never reads it again (no effect).

    // Notice damage
    p + z + st.borg.tr(BI_CDEPTH) * 2
}

/// Spread the monsters' danger as regional fear and count the breeders
/// (monsters probably in a vault are skipped).
pub(super) fn spread_monster_fear(st: &mut BorgState) {
    st.borg.mon.breeders = 0;
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[idx(i)];
        i += 1;

        // Reset the 'vault monsters
        let mut monster_in_vault = false;

        // Skip dead monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        let r_idx = kill.r_idx;
        if crate::knowledge::race_flag_has(r_idx, RF_MULTIPLY) {
            st.borg.mon.breeders = st.borg.mon.breeders.wrapping_add(1);
        }

        // Skip monsters that dont chase
        if crate::knowledge::race_flag_has(r_idx, RF_NEVER_MOVE) {
            continue;
        }

        // Skip monsters that are far away
        if crate::knowledge::distance(kill.pos, st.borg.c) >= 20 {
            continue;
        }

        // Skip monsters in vaults
        if st.borg.status.vault {
            // Check adjacent grids to monster
            for ii in 0..8 {
                // Grid in that direction
                let x = kill.pos.x + i32::from(crate::knowledge::ddx_ddd(ii));
                let y = kill.pos.y + i32::from(crate::knowledge::ddy_ddd(ii));

                // Legal grid
                if !st.game.in_bounds_fully(loc { x: x, y: y }) {
                    continue;
                }

                // Skip unknown grids (important); mark a Vault monster
                let feat = u32::from(st.cave.grid(loc { x: x, y: y }).feat);
                if feat == FEAT_NONE {
                    continue;
                }
                if feat == FEAT_PERM {
                    monster_in_vault = true;
                }
            }
        }

        // Monster is probably in a vault, ignore the regional fear
        if monster_in_vault {
            continue;
        }

        // Obtain some danger
        let p = borg_danger(st, kill.pos, 1, false, false) / 10;

        // Apply the Fear
        borg_fear_grid(st, kill.pos, p);
    }
}
