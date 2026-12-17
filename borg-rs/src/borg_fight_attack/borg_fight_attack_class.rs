//! Class attacks: whirlwind, leap into battle, maim foe, vampire strike, crush, trance; score and act.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// trying the Whirlwind Attack spell (`borg_attack_aux_whirlwind_attack`)
pub(super) fn borg_attack_aux_whirlwind_attack(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_whirlwind_attack_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (total_d, ))) = scored else {
        return 0;
    };

    /* try the spell */
    if borg_spell(st, WHIRLWIND_ATTACK) {
        return total_d;
    }
    0
}

/// The score of `borg_attack_aux_whirlwind_attack` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_whirlwind_attack_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    let mut total_d = 0;

    /* Can I do it */
    if !borg_spell_okay_fail(&Means::of(st), WHIRLWIND_ATTACK, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    let blows = (tr(&st.borg, BI_CLEVEL) + 10) / 15;

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        if dist_to(&st.borg, loc { x: x, y: y }) > 1 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, loc { x: x, y: y }).kill);

        /* Calculate "average" damage */
        let d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k);

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* get to do "blows" attacks */
        let d = d * blows;

        let Some(d) = melee_score(st, k, loc { x: x, y: y }, d) else {
            continue;
        };

        total_d += d;
    }

    /* Nothing to attack */
    if total_d < 0 {
        return None;
    }

    Some((total_d, (total_d, )))
}

/// trying the Leap into Battle spell (`borg_attack_aux_leap_into_battle`)
pub(super) fn borg_attack_aux_leap_into_battle(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_leap_into_battle_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_i, b_d, ))) = scored else {
        return 0;
    };

    /* Save the location */
    let (ty, tx) = st.work.get().temp_at(b_i as usize);
    borg_record(&st.cmds, Record::Goal(GoalChange::AimX(tx)));
    borg_record(&st.cmds, Record::Goal(GoalChange::AimY(ty)));

    /* The grid the goal now aims at (a record, O20) */
    let g = loc { x: tx, y: ty };
    let kill = st.kills.kills[usize::from(grid(&st.cave, g).kill)];

    /* Note */
    let mut m = b"# Leaping at ".to_vec();
    m.extend_from_slice(borg_race_name(kill.r_idx).to_bytes());
    m.extend_from_slice(
        format!(
            " at ({},{} dist {}) who has {} Hit Points.",
            g.y,
            g.x,
            crate::knowledge::distance(st.borg.c, g),
            kill.power
        )
        .as_bytes(),
    );
    borg_note_bytes(&st.log, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Attack the grid */
    let _ = borg_target(st, g, true);
    let _ = borg_spell(st, LEAP_INTO_BATTLE);

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-1));

    /* Success */
    b_d
}

/// The score of `borg_attack_aux_leap_into_battle` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_leap_into_battle_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Can I do it */
    if !borg_spell_okay_fail(&Means::of(st), LEAP_INTO_BATTLE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
    }

    if sc.target_closest < 10 {
        return None;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);
        i += 1;

        /* Require up to distance 4 */
        let m_dist = dist_to(&st.borg, loc { x: x, y: y });
        if m_dist > 4 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, loc { x: x, y: y }).kill);

        if k == 0 {
            continue;
        }

        /* Calculate "average" damage */
        let mut d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k);
        let mut blows = (tr(&st.borg, BI_CLEVEL) + 5) / 15;
        blows = ((blows * m_dist + 2) / 4) + 1;
        d *= blows;

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(st.kills.kills[k as usize].r_idx) {
            continue;
        }

        let Some(d) = melee_score(st, k, loc { x: x, y: y }, d) else {
            continue;
        };

        /* Ignore lower damage */
        if b_i >= 0 && d < b_d {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return None;
    }

    Some((b_d, (b_i, b_d, )))
}

/// trying the Maim Foe spell (`borg_attack_aux_maim_foe`): this is a
/// thrust but you get 1 blow/15 levels; it also has a chance to stun but
/// ignoring that for now.
///
/// A real call returns `d`, the score of the *last* target looked at (or
/// -1, or the damage of a skipped one), not the best one's `b_d`, as C.
pub(super) fn borg_attack_aux_maim_foe(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_maim_foe_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_i, b_d, ))) = scored else {
        return 0;
    };

    /* Save the location */
    let (ty, tx) = st.work.get().temp_at(b_i as usize);
    borg_record(&st.cmds, Record::Goal(GoalChange::AimX(tx)));
    borg_record(&st.cmds, Record::Goal(GoalChange::AimY(ty)));

    /* Get a direction for attacking */
    /* The grid the goal now aims at (a record, O20) */
    let g = loc { x: tx, y: ty };
    let dir = borg_extract_dir(st.borg.c, g);

    /* (the donor checked the simulation again here; only the second pass
     * gets this far) */
    let _ = borg_spell(st, MAIM_FOE);
    borg_execute(&st.cmds, Command::Direction(dir));

    b_d
}

/// The score of `borg_attack_aux_maim_foe` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_maim_foe_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;
    let mut d: i32 = -1;

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
    }

    /* Can I do it */
    if !borg_spell_okay_fail(&Means::of(st), MAIM_FOE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    let blows = tr(&st.borg, BI_CLEVEL) / 15;

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);
        i += 1;

        /* Require "adjacent" */
        if dist_to(&st.borg, loc { x: x, y: y }) > 1 {
            continue;
        }

        /* Acquire grid */
        let k = i32::from(grid(&st.cave, loc { x: x, y: y }).kill);

        /* Calculate "average" damage */
        d = borg_thrust_damage_one(&st.borg, &st.items, &st.kills, k) * blows;

        /* No damage */
        if d <= 0 {
            continue;
        }

        /* "player ghosts" */
        if is_ghost(st.kills.kills[k as usize].r_idx) {
            continue;
        }

        let Some(dd) = melee_score(st, k, loc { x: x, y: y }, d) else {
            continue;
        };
        d = dd;

        /* Ignore lower damage */
        if b_i >= 0 && d < b_d {
            continue;
        }

        /* Save the info */
        b_i = i - 1;
        b_d = d;
    }

    /* Nothing to attack */
    if b_i < 0 {
        return None;
    }

    Some((b_d, (b_i, b_d, )))
}

/// trying the Vampire Strike spell (`borg_attack_aux_vampire_strike`)
pub(super) fn borg_attack_aux_vampire_strike(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_vampire_strike_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* cast the spell */
    let _ = borg_spell(st, VAMPIRE_STRIKE);

    /* Success */
    d
}

/// The score of `borg_attack_aux_vampire_strike` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_vampire_strike_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    let mut b_i: i32 = -1;
    let mut best_dist = max_range();
    /* the distance of the last destination examined (`dist`) */
    let mut last_dist = 0;

    /* Can I do it */
    if !borg_spell_okay_fail(&Means::of(st), VAMPIRE_STRIKE, if st.borg.near.unique != 0 { 40 } else { 25 }) {
        return None;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);

        /* closest distance */
        let dist = dist_to(&st.borg, loc { x: x, y: y });
        last_dist = dist;
        if dist <= best_dist {
            best_dist = dist;
            b_i = i;
        }
        i += 1;
    }

    /* if we didn't find anyone, done */
    if b_i == -1 {
        return None;
    }

    /* Nothing to attack, require relatively close */
    /* the stock Borg tests the last destination examined, not the
     * closest (#502) */
    if (if cfg!(feature = "vanilla-angband") { last_dist } else { best_dist }) >= 20 {
        return None;
    }

    let (y, x) = st.work.get().temp_at(b_i as usize);

    /* Consider each adjacent spot to the monster */
    /* there must be an empty spot */
    let mut found = false;
    let mut o_x = -1;
    while o_x <= 1 && !found {
        let mut o_y = -1;
        while o_y <= 1 && !found {
            /* but not the monsters location */
            if o_x != 0 || o_y != 0 {
                /* Acquire location */
                let x2 = x + o_x;
                let y2 = y + o_y;

                let ag = grid(&st.cave, loc { x: x2, y: y2 });
                if ag.kill == 0
                    && u32::from(ag.feat) == FEAT_FLOOR
                    && !ag.web
                    && !ag.glyph
                    && (y2 != st.borg.c.y || x2 != st.borg.c.x)
                {
                    found = true;
                }
            }
            o_y += 1;
        }
        o_x += 1;
    }
    /* must have an empty square next to the monster */
    if !found {
        return None;
    }

    /* Check the projectable, assume unknown grids are walls */
    if !borg_offset_projectable(&st.cave, st.borg.c, loc { y: y, x: x }) {
        return None;
    }

    /* Acquire grid */
    let k = i32::from(grid(&st.cave, loc { x: x, y: y }).kill);

    /* Calculate "average" damage */
    let mut d = tr(&st.borg, BI_CLEVEL) * 2;

    /* Obtain the monster */
    let kill = st.kills.kills[k as usize];

    /* "player ghosts" */
    if is_ghost(kill.r_idx) {
        return None;
    }

    if rf(kill.r_idx, RF_NONLIVING) || rf(kill.r_idx, RF_UNDEAD) {
        return None;
    }

    /* Avoid waking most "hard" sleeping monsters */
    if !kill.awake && d <= i32::from(kill.power) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, loc { y: y, x: x }, 1, k, true, true);

        if p > avoid(&st.borg) * 2 {
            return None;
        }
    }

    /* Calculate "danger" to player */
    let mut p = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    if d <= i32::from(kill.power) && tr(&st.borg, BI_MAXCLEVEL) > 15 {
        p /= 10;
    }

    /* Add the danger-bonus to the damage */
    d += p;

    /* never vampire strike if we previously missed a vampire strike (or other shot) */
    if sc.target_closest < 0 && d > 0 {
        sc.target_closest = 0;
        return None;
    }

    Some((d, (d, )))
}

/// The danger at the Borg's grid (radius 4, average) without and with a
/// borg-trait.c spell flag: `(p1, p2)`, the flag cleared afterwards.
pub(super) fn danger_with_flag(st: &BorgState, f: SpellFlag) -> (i32, i32) {
    let (y, x) = (st.borg.c.y, st.borg.c.x);

    /* Obtain initial danger */
    let without = traits_with(&st.traits, f, false);
    let me = Me::of(st).with_traits(&without);
    let p1 = borg_danger_as(st, &me, loc { y: y, x: x }, 4, true, false);

    /* What effect is there? */
    let with = traits_with(&st.traits, f, true);
    let me = Me::of(st).with_traits(&with);
    let p2 = borg_danger_as(st, &me, loc { y: y, x: x }, 4, true, false);
    (p1, p2)
}

/// trying the Crush spell (`borg_attack_aux_crush`): right now it is coded
/// so that if a monster is partially crushed, it is still fully a danger
pub(super) fn borg_attack_aux_crush(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_crush_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    if borg_spell(st, CRUSH) {
        d
    } else {
        0
    }
}

/// The score of `borg_attack_aux_crush` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_crush_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* Can I do it */
    if !borg_spell_okay(&Means::of(st), CRUSH) {
        return None;
    }

    /* don't kill yourself or leave less than 10hp */
    if (tr(&st.borg, BI_CURHP) + 10) < (tr(&st.borg, BI_CLEVEL) * 4) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::Crush);

    /* damage is reduction in danger */
    let mut d = p1 - p2;

    /* if there is still danger afterward, make sure the reductioning in HP */
    /* doesn't make this put us in danger */
    let new_hp = tr(&st.borg, BI_CURHP) - (tr(&st.borg, BI_CLEVEL) * 2);
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if p2 >= (new_hp * 2) || new_hp <= 50 {
        return None;
    }

    let spell_power = borg_get_spell_power(&st.game, &st.magic, CRUSH);

    /* Penalize mana usage */
    d -= spell_power;

    /* Penalize use of reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
        d -= spell_power * 10;
    }

    Some((d, (d, )))
}

/// Try to sleep an adjacent bad guy (`borg_attack_aux_trance`).
/// This had been a defense maneuver, which explains the format.
/// This is used for the sleep ii spell and the sanctuary prayer,
/// also the holcolleth activation.
///
/// There is a slight concern with the level of the artifact and the
/// savings throw.  Currently the borg uses his own level to determine
/// the save.  The artifact level may be lower and the borg will have
/// the false impression that spell will work when in fact the monster
/// may easily save against the attack.
pub(super) fn borg_attack_aux_trance(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_trance_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (d, ))) = scored else {
        return 0;
    };

    /* Cast the spell */
    if borg_spell(st, TRANCE) {
        return d;
    }

    0
}

/// The score of `borg_attack_aux_trance` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_trance_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* Can I do it */
    if !borg_spell_okay(&Means::of(st), TRANCE) {
        return None;
    }

    let (p1, p2) = danger_with_flag(st, SpellFlag::SleepII);

    /* value is d, enhance the value for rogues and rangers so that
     * they can use their critical hits.
     */
    let mut d = p1 - p2;

    let spell_power = borg_get_spell_power(&st.game, &st.magic, TRANCE);

    /* Penalize mana usage */
    d -= spell_power;

    /* Penalize use of reserve mana */
    if tr(&st.borg, BI_CURSP) - spell_power < tr(&st.borg, BI_MAXSP) / 2 {
        d -= spell_power * 10;
    }

    Some((d, (d, )))
}
