//! Melee: the damage of a blow at a monster and the thrust attack (score and act).
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Guess how much damage a physical attack will do to a monster
/// (`borg_thrust_damage_one`).
///
/// The C consumer made this non-static for its improvement unit I-001
/// (better-borg-c `4.2.6-impact-v10`): `borg_caution()`'s
/// `borg_adjacent_kill_in_one_blow()` needs the melee damage of a full
/// round against a tracked kill.
pub fn borg_thrust_damage_one(borg: &crate::borg::Borg, items: &crate::borg_item::ItemState, kills: &crate::borg_flow_kill::KillState, i: i32) -> i32 {
    /* Examine current weapon */
    let item = &items.items[inven_wield() as usize];

    /* Monster record */
    let kill = &kills.kills[i as usize];

    /* Monster race */
    let r = kill.r_idx;

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }
    let r_ptr = crate::knowledge::race(r);

    /* Damage */
    let mut dam = i32::from(item.dd) * (i32::from(item.ds) + 1) / 2;

    /* here is the place for slays and such */
    let mut mult = 1;

    // The weak (x2) brands multiply by two and the strong (x3) by three
    // (patched carry 0153, official `d6649b9`); the stock Borg has the one
    // brand trait of each element and multiplies by three.
    let stock = cfg!(feature = "vanilla-angband");
    let weak = |t: u32, im: u32| tr(&borg, t) != 0 && !rf(r, im);
    if (tr(&borg, BI_WS_ANIMAL) != 0 && rf(r, RF_ANIMAL))
        || (tr(&borg, BI_WS_EVIL) != 0 && rf(r, RF_EVIL))
        || (!stock
            && (weak(BI_WB_ACID2, RF_IM_ACID)
                || weak(BI_WB_FIRE2, RF_IM_FIRE)
                || weak(BI_WB_COLD2, RF_IM_COLD)
                || weak(BI_WB_POIS2, RF_IM_POIS)
                || weak(BI_WB_ELEC2, RF_IM_ELEC)))
    {
        mult = 2;
    }
    if (tr(&borg, BI_WS_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(&borg, BI_WS_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(&borg, BI_WS_ORC) != 0 && rf(r, RF_ORC))
        || (tr(&borg, BI_WS_TROLL) != 0 && rf(r, RF_TROLL))
        || (tr(&borg, BI_WS_GIANT) != 0 && rf(r, RF_GIANT))
        || (tr(&borg, BI_WS_DRAGON) != 0 && rf(r, RF_DRAGON))
        || (stock
            && (weak(BI_WB_ACID2, RF_IM_ACID)
                || weak(BI_WB_FIRE2, RF_IM_FIRE)
                || weak(BI_WB_COLD2, RF_IM_COLD)
                || weak(BI_WB_POIS2, RF_IM_POIS)
                || weak(BI_WB_ELEC2, RF_IM_ELEC)))
        || weak(BI_WB_ACID3, RF_IM_ACID)
        || weak(BI_WB_FIRE3, RF_IM_FIRE)
        || weak(BI_WB_COLD3, RF_IM_COLD)
        || weak(BI_WB_POIS3, RF_IM_POIS)
        || weak(BI_WB_ELEC3, RF_IM_ELEC)
    {
        mult = 3;
    }
    if (tr(&borg, BI_WK_UNDEAD) != 0 && rf(r, RF_UNDEAD))
        || (tr(&borg, BI_WK_DEMON) != 0 && rf(r, RF_DEMON))
        || (tr(&borg, BI_WK_DRAGON) != 0 && rf(r, RF_DRAGON))
    {
        mult = 5;
    }

    /* add the multiplier */
    dam *= mult;

    /* add weapon bonuses */
    dam += i32::from(item.to_d);

    /* add player bonuses */
    dam += tr(&borg, BI_TODAM);

    /* multiply the damage for the whole round of attacks */
    dam *= tr(&borg, BI_BLOWS);

    /* Bonuses for combat */
    let mut chance = tr(&borg, BI_THN) + ((tr(&borg, BI_TOHIT) + i32::from(item.to_h)) * 3);

    /* Chance of hitting the monsters AC */
    if chance < (r_ptr.ac * 3 / 4) * 8 / 10 {
        dam = 0;
    }

    /* 5% automatic success/fail */
    chance = chance.clamp(5, 95);

    /* add 10% to chance to give a bit more weight to weapons */
    if tr(&borg, BI_CLEVEL) > 15 {
        chance += 10;
    }

    /* Mages with Mana do not get that bonus, they should cast */
    if (tr(&borg, BI_CLASS) == CLASS_MAGE || tr(&borg, BI_CLASS) == CLASS_NECROMANCER)
        && tr(&borg, BI_CURSP) > 1
    {
        chance -= 10;
    }

    /* reduce damage by the % chance to hit */
    dam = (dam * chance) / 100;

    /* Try to place a minimal amount of damage */
    if dam <= 0 {
        dam = 1;
    }

    /* Limit damage to twice maximal hitpoints */
    if !rf(r, RF_UNIQUE) {
        // A monster can still be alive at zero HP.
        dam = dam.min(monster_damage_cap(kill.power));
    }

    /*
     * Reduce the damage if a mage, they should not melee if they can avoid it
     */
    if (tr(&borg, BI_CLASS) == CLASS_MAGE || tr(&borg, BI_CLASS) == CLASS_NECROMANCER)
        && tr(&borg, BI_MAXCLEVEL) < 40
        && tr(&borg, BI_CURSP) > 1
    {
        dam = (dam * 8 / 10) + 1;
    }

    /*
     * Enhance the perceived damage on Uniques.  This way we target them
     * Keep in mind that he should hit the uniques but if he has a
     * x5 great bane of dragons, he will tend attack the dragon since the
     * perceived (and actual) damage is higher.  But don't select
     * the town uniques (maggot does no damage)
     */
    if rf(r, RF_UNIQUE) && tr(&borg, BI_CDEPTH) >= 1 {
        dam += dam * 5;
    }

    /* Ignore Maggot until later.  Player will chase Maggot
     * down all across the screen waking up all the monsters.  Then
     * he is stuck in a compromised situation.
     */
    if rf(r, RF_UNIQUE) && tr(&borg, BI_CDEPTH) == 0 {
        dam = dam * 2 / 3;

        /* Dont hunt maggot until later */
        if tr(&borg, BI_CLEVEL) < 5 {
            dam = 0;
        }
    }

    /* give a small bonus for whacking a breeder */
    if rf(r, RF_MULTIPLY) {
        dam = dam * 3 / 2;
    }

    /* Enhance the perceived damage to summoner in order to influence the
     * choice of targets.
     */
    if is_summoner(r, false) {
        dam += (dam * 3) / 2;
    }

    /*
     * Apply massive damage bonus to Questor monsters to
     * encourage borg to strike them.
     */
    if rf(r, RF_QUESTOR) {
        dam += dam * 5;
    }

    /* Damage */
    dam
}

/// The usual melee target scoring of thrust-like attacks: for an adjacent
/// (or reachable) monster with damage `d` at `(x, y)`, `None` to skip it
/// ("hard" sleeping monsters, sleeping town monsters), else the damage
/// plus the danger bonus.
pub(super) fn melee_score(st: &BorgState, k: i32, at: loc, mut d: i32) -> Option<i32> {
    let (x, y) = (at.x, at.y);
    /* Avoid waking most "hard" sleeping monsters */
    if !st.kills.kills[k as usize].awake && d <= power(&st.kills, k as usize) {
        /* Calculate danger */
        let p = borg_danger_one_kill(st, loc { y: y, x: x }, 1, k, true, true);

        if p > avoid(&st.borg) * 2 {
            return None;
        }
    }

    /* Ignore sleeping town monsters */
    if tr(&st.borg, BI_CDEPTH) == 0 && !st.kills.kills[k as usize].awake {
        return None;
    }

    /* Calculate "danger" to player */
    let mut p = danger_one_here(st, 2, k, true);

    /* Reduce "bonus" of partial kills when higher level */
    if d <= power(&st.kills, k as usize) && tr(&st.borg, BI_MAXCLEVEL) > 15 {
        p /= 10;
    }

    /* Add the danger-bonus to the damage */
    d += p;
    Some(d)
}

/// Simulate/Apply the optimal result of making a physical attack
/// (`borg_attack_aux_thrust`).
pub(super) fn borg_attack_aux_thrust(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_thrust_score(st, &mut sc);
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
    let mut m = b"# Facing ".to_vec();
    m.extend_from_slice(borg_race_name(kill.r_idx).to_bytes());
    m.extend_from_slice(format!(" at ({},{}) who has {} Hit Points.", g.y, g.x, kill.power).as_bytes());
    borg_note_bytes(&st.log, &m);
    let mut m = b"# Attacking with weapon '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[inven_wield() as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Get a direction for attacking */
    let dir = borg_extract_dir(st.borg.c, g);

    /* Attack the grid */
    borg_execute(&st.cmds, Command::Alter(dir));

    /* Success */
    b_d
}

/// The score of `borg_attack_aux_thrust` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_thrust_score(st: &BorgState, _sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_i: i32 = -1;
    let mut b_d: i32 = -1;

    /* Too afraid to attack */
    if tr(&st.borg, BI_ISAFRAID) != 0 || tr(&st.borg, BI_CRSFEAR) != 0 {
        return None;
    }

    /* Examine possible destinations */
    let mut i = 0;
    while i < i32::from(st.work.get().temp_n) {
        let (y, x) = st.work.get().temp_at(i as usize);
        i += 1;

        // FORK: reject stale targets on the player's square, matching C.
        // Queuing +5 there aborts play (docs/c-bugs.md section 54).
        if borg_distance(st.borg.c, loc { y: y, x: x }) != 1 {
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

/// The best brand/slay multiplier of an object (or of the player's
/// temporary brands and slays for an empty slot) against a race
/// (`borg_best_mult`, adapted from player_attack.c make_ranged_shot()).
pub(super) fn borg_best_mult(game: &crate::game_view::GameView, obj: &borg_item, r_idx: crate::borg_types::RaceIdx) -> i32 {
    let flags = &crate::knowledge::race(r_idx).flags;
    let mut max_mult = 1;

    /* Brands */
    for i in 1..i32::from(crate::knowledge::z_info().brand_max) {
        let (resist_flag, vuln_flag, multiplier) = crate::knowledge::brand_resist_vuln_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Brand is on an object: the game's brand `i` is the Borg's
             * brand `i` (`borg_init_item` checks it; the vanilla build
             * stores the game's index) */
            if !obj.brand(crate::borg_types::BrandIdx(i as usize)) {
                continue;
            }
        } else {
            /* Temporary brand */
            if !game.has_temporary_brand(crate::borg_types::BrandIdx(i as usize)) {
                continue;
            }
        }

        /* Is the monster vulnerable? */
        if !crate::knowledge::flag_has(flags, resist_flag) {
            let mut mult = multiplier;
            if vuln_flag != 0 && crate::knowledge::flag_has(flags, vuln_flag) {
                mult *= 2;
            }
            max_mult = mult.max(max_mult);
        }
    }

    /* Slays */
    for i in 1..i32::from(crate::knowledge::z_info().slay_max) {
        let (race_flag, multiplier) = crate::knowledge::slay_race_flag_multiplier(i as usize);
        if obj.iqty != 0 {
            /* Slay is on an object */
            if obj.slays[i as usize] == 0 {
                continue;
            }
        } else {
            /* Temporary slay */
            if !game.has_temporary_slay(crate::borg_types::SlayIdx(i as usize)) {
                continue;
            }
        }

        if crate::knowledge::flag_has(flags, race_flag) {
            max_mult = multiplier.max(max_mult);
        }
    }
    max_mult
}

/// `strchr("Egv", c)` with C's `char` conversion of the wide `d_char`
/// (the terminating NUL matches too).
pub(super) fn strchr_egv(d_char: i32) -> bool {
    let c = d_char as u8;
    c == 0 || b"Egv".contains(&c)
}

/// The "out of commission" spells (confuse, scare, slow, sleep): the level
/// test shared by all of them.
pub(super) fn too_high_level(borg: &crate::borg::Borg, level: i16) -> bool {
    let cl = tr(&borg, BI_CLEVEL);
    i32::from(level) > if cl < 13 { 10 } else { (((cl - 10) / 4) * 3) + 10 }
}
