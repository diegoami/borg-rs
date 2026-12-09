//! The danger of one monster at a grid (`danger_one_kill`) and of all of them (`borg_danger_as`).
//!
//! Moved from `borg_danger.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// Is the grid a wall/seam grid for the move simulation of
/// `borg_danger_one_kill`? Both loops test `feat == FEAT_GRANITE`: features
/// above granite (permanent wall, lava, passable rubble) are not walls here.
pub(super) fn wall_like(feat: u32) -> bool {
    feat == FEAT_GRANITE
        || feat == FEAT_MAGMA
        || feat == FEAT_QUARTZ
        || feat == FEAT_MAGMA_K
        || feat == FEAT_QUARTZ_K
        || feat == FEAT_RUBBLE
}

/// The monster's sleep 2 spell condition on its level (v1 part).
pub(super) fn sleepable(me: &Me, kill: &BorgKill) -> bool {
    !rf(kill, RF_NO_SLEEP)
        && !rf(kill, RF_UNIQUE)
        && i32::from(kill.level) <= me.borg.tr(BI_CLEVEL) - 15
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
pub fn borg_danger_one_kill_as(
    st: &BorgState,
    me: &Me,
    at: loc,
    c: i32,
    i: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    let kill = st.kills.kills[i as usize];
    danger_one_kill(st, me, &kill, loc { y: y, x: x }, c, i, average, full_damage)
}

/// `borg_danger_one_kill()` on a copy of `borg_kills[i]`.
#[allow(clippy::too_many_arguments)]
pub(super) fn danger_one_kill(
    st: &BorgState,
    me: &Me,
    kill: &BorgKill,
    at: loc,
    c: i32,
    i: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    let x9 = kill.pos.x;
    let y9 = kill.pos.y;

    let mut q: i32;
    let mut v1: i32;
    let mut v2: i32;

    let mut fake_speed: i32 = me.borg.tr(BI_SPEED);
    let mut monster_speed: i32 = i32::from(kill.speed);

    // Paranoia
    if kill.r_idx == crate::borg_types::RaceIdx(0) {
        return 0;
    }

    // "player ghosts"
    if i32::from(kill.r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1 {
        return 100;
    }

    let r_ptr = crate::knowledge::race(kill.r_idx);
    let flags = SpellFlags::read(me);

    // Skip certain monster indexes.
    // These have been listed mainly in Teleport Other
    // checks in borg6.c in the defense maneuvers.
    let tp_other_n = me.tp_other.n;
    if tp_other_n != 0 {
        // The stock Borg also reads the slot after the list (0012); the
        // array has 255 slots
        let end = if cfg!(feature = "vanilla-angband") { (i32::from(tp_other_n) + 1).min(255) } else { i32::from(tp_other_n) };
        for ii in 0..end {
            // Is the current danger check same as a saved monster index?
            if i == me.tp_other.index[ii as usize] {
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
    if me.borg.tr(BI_SPEED) >= 135 {
        fake_speed = if me.borg.near.unique != 0 { 120 } else { 125 };
    }

    // Consider the character haste and slow monster spells
    if if cfg!(feature = "vanilla-angband") { me.borg.temp.fast } else { me.borg.fake.fast } {
        fake_speed += 10;
    }
    if flags.slow_spell {
        monster_speed -= 10;
    }

    // Assume monsters are a little fast when you are low level
    if me.borg.tr(BI_MAXHP) < 20 && me.borg.tr(BI_CDEPTH) != 0 {
        monster_speed += 3;
    }

    // Player energy per game turn
    let mut e = i32::from(crate::knowledge::extract_energy(fake_speed as usize));

    // Game turns per player move
    let t = (100 + (e - 1)) / e;

    // Monster energy per game turn
    e = i32::from(crate::knowledge::extract_energy(monster_speed as usize));

    // Monster moves
    q = c * ((t * e) / 10);

    // allow partial hits when not calculating full possible damage
    if full_damage {
        q = ((q + 9) / 10) * 10;
    }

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
    if q < 10 {
        q = 10;
    }

    // Danger from physical attacks

    // Physical attacks
    v1 = borg_danger_physical(&st.game, &st.magic, me, kill, flags, full_damage);

    // If the Borg has been bouncing for a long time, or if the time this
    // level is very high, reduce the danger value. This helps prevent the
    // borg from getting stuck due to overestimating danger and refusing to
    // move in both this area of the dungeon and over the course of the game.
    if me.borg.antibounce_count > 1200 || me.borg.time.now - me.borg.time.level > 25000 {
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
    if rf(kill, RF_MULTIPLY) && me.borg.tr(BI_CLEVEL) < 20 {
        // extra 50%
        v1 += v1 * 15 / 10;
    }

    let has_friends = r_ptr.has_friends;

    // Friends yield some trouble when I am weak
    if has_friends && me.borg.tr(BI_CLEVEL) < 20 {
        if me.borg.tr(BI_CLEVEL) < 15 {
            // extra 80%
            v1 += v1 * 18 / 10;
        } else {
            // extra 30%
            v1 += v1 * 13 / 10;
        }
    }

    // Reduce danger from sleeping monsters
    if !kill.awake {
        let inc = r_ptr.sleep + 5;
        // Reduce the fear if Borg is higher level
        if me.borg.tr(BI_CLEVEL) >= 25 {
            v1 /= 2;
        }

        // Tweak danger based on the "alertness" of the monster
        // increase the danger for light sleepers
        v1 += v1 * inc / 100;
    }
    // Reduce danger from sleeping monsters with the sleep 2 spell
    if flags.sleep_spell_ii && d == 1 && kill.awake && sleepable(me, kill) {
        // Under special circumstances force the damage to 0
        if me.borg.tr(BI_CLEVEL) < 20 && me.borg.tr(BI_CURHP) < me.borg.tr(BI_MAXHP) / 2 {
            v1 = 0;
        } else {
            v1 /= 3;
        }
    }
    // Reduce danger from sleeping monsters with the sleep 1,3 spell
    if flags.sleep_spell && kill.awake && sleepable(me, kill) {
        // Under special circumstances force the damage to 0
        if me.borg.tr(BI_CLEVEL) < 20 && me.borg.tr(BI_CURHP) < me.borg.tr(BI_MAXHP) / 2 {
            v1 = 0;
        } else {
            v1 /= d + 2;
        }
    }
    if flags.crush_spell && crushable(&st.cave, me, kill) {
        v1 = 0;
    }

    // Reduce danger from confused monsters
    if kill.confused {
        v1 /= 2;
    }
    if kill.stunned {
        v1 = v1 * 10 / 13;
    }
    if flags.confuse_spell && kill.awake && !kill.confused && sleepable(me, kill) {
        // Under special circumstances force the damage to 0
        if me.borg.tr(BI_CLEVEL) < 20 && me.borg.tr(BI_CURHP) < me.borg.tr(BI_MAXHP) / 2 {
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
            let y_temp = y9 + i32::from(crate::knowledge::ddy_ddd(ii));
            let x_temp = x9 + i32::from(crate::knowledge::ddx_ddd(ii));

            // Check for legality
            if !st.game.in_bounds_fully(loc { x: x_temp, y: y_temp }) {
                continue;
            }

            let g = *st.cave.grid(loc { x: x_temp, y: y_temp });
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
            if wall_like(feat) {
                // legally on a wall of some sort, check for closeness
                if rf(kill, RF_PASS_WALL) && borg_distance(loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) == 1 {
                    b_v1 = v1;
                }
                if rf(kill, RF_KILL_WALL) && borg_distance(loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) == 1 {
                    b_v1 = v1;
                }
            }

            // Is this grid being considered adjacent to the grid for which
            // the borg_danger() was called?
            if borg_distance(loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) > 1 {
                continue;
            }

            // A legal floor grid
            if borg_cave_floor_bold(&st.cave, &st.game, loc { y: y_temp, x: x_temp }) {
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
    v2 = borg_danger_spell(&st.cave, &st.glyph, me, kill, flags, loc { y: y, x: x }, d, average);

    // Never cast spells
    if r_ptr.freq_innate == 0 && r_ptr.freq_spell == 0 {
        v2 = 0;
    }

    // Verify distance
    if borg_distance(loc { y: y9, x: x9 }, loc { y: y, x: x }) > i32::from(crate::knowledge::z_info().max_range) {
        v2 = 0;
    }

    // Verify line of sight (both ways) for monsters who can only move 1
    // grid.
    if q <= 10 && !borg_projectable_as(&st.borg, &st.cave, &st.danger, me, loc { y: y9, x: x9 }, loc { y: y, x: x }) && !borg_projectable_as(&st.borg, &st.cave, &st.danger, me, loc { y: y, x: x }, loc { y: y9, x: x9 }) {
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
            let y_temp = y9 + i32::from(crate::knowledge::ddy_ddd(ii));
            let x_temp = x9 + i32::from(crate::knowledge::ddx_ddd(ii));

            // Check for legality
            if !st.game.in_bounds_fully(loc { x: x_temp, y: y_temp }) {
                continue;
            }

            let g = *st.cave.grid(loc { x: x_temp, y: y_temp });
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
            if wall_like(feat) || (cfg!(feature = "vanilla-angband") && feat >= FEAT_GRANITE) {
                // legally on a wall of some sort, check for LOS
                if rf(kill, RF_PASS_WALL) && borg_projectable_as(&st.borg, &st.cave, &st.danger, me, loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) {
                    b_v2 = v2 * b_q / 10;
                }
                if rf(kill, RF_KILL_WALL) && borg_projectable_as(&st.borg, &st.cave, &st.danger, me, loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) {
                    b_v2 = v2 * b_q / 10;
                }
            }
            // Monster on a legal floor grid.  Can he see me?
            else if borg_projectable_as(&st.borg, &st.cave, &st.danger, me, loc { y: y_temp, x: x_temp }, loc { y: y, x: x }) {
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
    if me.borg.antibounce_count > 1200 || me.borg.time.now - me.borg.time.level > 25000 {
        v2 /= 5;
    }

    // multipliers yield some trouble when I am weak
    if rf(kill, RF_MULTIPLY) && me.borg.tr(BI_CLEVEL) < 20 {
        v2 += v2 * 12 / 10;
    }

    // Friends yield some trouble when I am weak
    if has_friends && me.borg.tr(BI_CLEVEL) < 20 {
        v2 += v2 * 12 / 10;
    }

    // Reduce danger from sleeping monsters
    if !kill.awake {
        let inc = r_ptr.sleep + 5;
        // weaklings and should still fear
        if me.borg.tr(BI_CLEVEL) >= 25 {
            v2 /= 2;
        }

        // Tweak danger based on the "alertness" of the monster
        // increase the danger for light sleepers
        v2 += v2 * inc / 100;
    }

    // Reduce danger from sleeping monsters with the sleep 2 spell
    if flags.sleep_spell_ii {
        let clevel = me.borg.tr(BI_CLEVEL);
        let max_level = if clevel < 15 { clevel } else { ((clevel - 10) / 4) * 3 + 10 };
        if d == 1
            && kill.awake
            && !rf(kill, RF_NO_SLEEP)
            && !rf(kill, RF_UNIQUE)
            && i32::from(kill.level) <= max_level
        {
            v2 /= 3;
        }
    }

    // Clear the ranged danger when Crush would kill the monster.
    if flags.crush_spell && crushable(&st.cave, me, kill) {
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
    // Reduce danger from confused monsters
    if kill.confused {
        v2 /= 2;
    }
    // Reduce danger from stunned monsters
    if kill.stunned {
        v2 = v2 * 10 / 13;
    }
    if flags.confuse_spell {
        v2 /= 6;
    }

    // (C: `#if 0` -- scared monsters still cast spells, they are still
    // dangerous)
    if !full_damage {
        // reduce for frequency.
        let chance = (r_ptr.freq_innate + r_ptr.freq_spell) / 2;
        if chance < 11 {
            v2 = (v2 * 4) / 10;
        } else if chance < 26 {
            v2 = (v2 * 6) / 10;
        } else if chance < 51 {
            v2 = (v2 * 8) / 10;
        }
    }

    // Danger
    if v2 != 0 {
        // Full power
        let r = q;

        // Total danger
        v2 = v2 * r / 10;
    }

    // Maximal danger
    let p = v1.max(v2);
    if p > 2000 {
        2000
    } else {
        p
    }
}

/// The crush spell condition: the monster dies (less than 4x the borg's
/// level in hit points) and is in view on a floor grid.
pub(super) fn crushable(cave: &crate::borg_cave::CaveState, me: &Me, kill: &BorgKill) -> bool {
    // Either it dies or it doesn't.  For it to die it must have less
    // than 4x the borgs leve in hp and be in view.
    // So power(total hp) times (100-injury(percent injured)) divided by 100
    if (i32::from(kill.power) * (100 - i32::from(kill.injury))) / 100 < me.borg.tr(BI_CLEVEL) * 4 {
        let ag = cave.grid(kill.pos);
        if ag.info & BORG_VIEW != 0 && borg_cave_floor_grid(ag) {
            return true;
        }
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
pub fn borg_danger_as(
    st: &BorgState,
    me: &Me,
    at: loc,
    c: i32,
    average: bool,
    full_damage: bool,
) -> i32 {
    let (y, x) = (at.y, at.x);
    let mut p: i32 = 0;

    if !st.game.in_bounds(loc { x: x, y: y }) {
        return 2000;
    }

    // Base danger (from regional fear) but not within a vault.  Cheating the
    // floor grid
    if !st.game.square(loc { x: x, y: y }).vault && me.borg.tr(BI_CDEPTH) <= 80 {
        p += i32::from(st.danger.fear_region[(y / 11) as usize][(x / 11) as usize]) * c;
    }

    // Reduce regional fear on Depth 100
    if me.borg.tr(BI_CDEPTH) == 100 && p >= 300 {
        p = 300;
    }

    // Added danger (from a lot of monsters).
    // But do not add it if we have been bouncing for too long, or monster's
    // in a vault.  The fear_monsters[][] can induce some bouncy behavior.
    if me.borg.antibounce_count <= 200 && !st.game.square(loc { x: x, y: y }).vault {
        p += i32::from(st.danger.fear_monsters[y as usize][x as usize]) * c;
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
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // Collect danger from monster
        p += danger_one_kill(st, me, &kill, loc { y: y, x: x }, c, i, average, full_damage);
    }

    // Return the danger
    if p > 2000 {
        2000
    } else {
        p
    }
}
