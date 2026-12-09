//! Monsters near the Borg by type, and shooting and scooting.
//!
//! Moved from `borg_flow_kill.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Scan the monster lists for certain types of monster that we should be
/// concerned over (`borg_near_monster_type`). This only works for monsters
/// we know about. Special consideration is given to Morgoth.
pub fn borg_near_monster_type(st: &mut BorgState, dist: i32) {
    let breeder_count = i32::from(st.borg.mon.breeders);

    // reset the borg flags
    st.borg.near.summoner = false;
    st.borg.near.unique = 0;
    st.borg.near.evil_unique = false;
    st.borg.near.summoner_idx = None;

    // Scan the monsters
    for i in 1..i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        // Skip dead monsters
        if kill.r_idx == crate::borg_types::RaceIdx(0) {
            continue;
        }

        // "player ghosts"
        if i32::from(kill.r_idx.0) >= i32::from(crate::knowledge::z_info().r_max) - 1 {
            continue;
        }

        let r_idx = kill.r_idx;
        let ridx = crate::knowledge::race(r_idx).ridx;
        let id = st.borg.id;
        let b = &st.borg;
        let clevel = b.tr(BI_CLEVEL);
        let mut scary = false;

        // *** Scan for Scary Guys ***
        // Done before the distance checks: we are looking for scary guys on
        // the level, not scary guys near me.

        // run from certain scaries
        if clevel <= 5 && ridx == crate::borg_types::RaceIdx(id.squint_eyed_rogue as u16) {
            scary = true;
        }

        // Mage and priest are extra fearful
        if clevel <= 6
            && (b.tr(BI_CLASS) == CLASS_MAGE || b.tr(BI_CLASS) == CLASS_PRIEST)
            && ridx == crate::borg_types::RaceIdx(id.squint_eyed_rogue as u16)
        {
            scary = true;
        }

        // run from certain dungeon scaries
        if clevel <= 5 && (ridx == crate::borg_types::RaceIdx(id.grip as u16) || ridx == crate::borg_types::RaceIdx(id.fang as u16) || ridx == crate::borg_types::RaceIdx(id.small_kobold as u16)) {
            scary = true;
        }

        // run from certain scaries
        if clevel <= 8
            && (ridx == crate::borg_types::RaceIdx(id.soldier as u16)
                || ridx == crate::borg_types::RaceIdx(id.cutpurse as u16)
                || ridx == crate::borg_types::RaceIdx(id.acolyte as u16)
                || ridx == crate::borg_types::RaceIdx(id.apprentice as u16)
                || ridx == crate::borg_types::RaceIdx(id.kobold as u16)
                || ridx == crate::borg_types::RaceIdx(id.shrieker_mushroom_patch as u16)
                || ridx == crate::borg_types::RaceIdx(id.maggot as u16)
                || ridx == crate::borg_types::RaceIdx(id.filthy_street_urchin as u16)
                || ridx == crate::borg_types::RaceIdx(id.battle_scarred_veteran as u16)
                || ridx == crate::borg_types::RaceIdx(id.mean_looking_mercenary as u16))
        {
            scary = true;
        }

        if clevel <= 15
            && (ridx == crate::borg_types::RaceIdx(id.bullroarer as u16)
                || ((ridx == crate::borg_types::RaceIdx(id.giant_white_mouse as u16)
                    || ridx == crate::borg_types::RaceIdx(id.white_worm_mass as u16)
                    || ridx == crate::borg_types::RaceIdx(id.green_worm_mass as u16))
                    && breeder_count >= clevel))
        {
            scary = true;
        }

        if clevel <= 20
            && (ridx == crate::borg_types::RaceIdx(id.cave_spider as u16)
                || ridx == crate::borg_types::RaceIdx(id.red_naga as u16)
                || ridx == crate::borg_types::RaceIdx(id.giant_red_frog as u16)
                || ridx == crate::borg_types::RaceIdx(id.radiation_eye as u16)
                || (ridx == crate::borg_types::RaceIdx(id.yellow_worm_mass as u16) && breeder_count >= clevel))
        {
            scary = true;
        }

        if clevel < 45
            && (ridx == crate::borg_types::RaceIdx(id.gravity_hound as u16)
                || ridx == crate::borg_types::RaceIdx(id.inertia_hound as u16)
                || prefix_i(crate::knowledge::race_base_name(r_idx), b"ancient dragon")
                || ridx == crate::borg_types::RaceIdx(id.beorn as u16)
                || ridx == crate::borg_types::RaceIdx(id.dread as u16))
        {
            scary = true;
        }

        // Nether breath is bad
        if b.tr(BI_SRNTHR) == 0
            && (ridx == crate::borg_types::RaceIdx(id.osse as u16) // Ossë, Herald of Ulmo
                || ridx == crate::borg_types::RaceIdx(id.dracolich as u16)
                || ridx == crate::borg_types::RaceIdx(id.dracolisk as u16))
        {
            scary = true;
        }

        // Blindness is really bad
        if b.tr(BI_SRBLIND) == 0
            && ((ridx == crate::borg_types::RaceIdx(id.light_hound as u16) && b.tr(BI_SRLITE) == 0)
                || (ridx == crate::borg_types::RaceIdx(id.dark_hound as u16) && b.tr(BI_SRDARK) == 0))
        {
            scary = true;
        }

        // Chaos and Confusion are really bad
        if (b.tr(BI_SRKAOS) == 0 && b.tr(BI_SRCONF) == 0) && rsf_has(r_idx, RSF_BR_CHAO) {
            scary = true;
        }

        if b.tr(BI_SRCONF) == 0 && (ridx == crate::borg_types::RaceIdx(id.pukelman as u16) || ridx == crate::borg_types::RaceIdx(id.night_mare as u16)) {
            scary = true;
        }

        // Poison is really Bad (note the RPois not SRPois)
        if b.tr(BI_RPOIS) == 0 && ridx == crate::borg_types::RaceIdx(id.drolem as u16) {
            scary = true;
        }

        if scary {
            st.borg.mon.scary = true;
        }

        // Now do distance considerations
        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        // Distance components
        let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
        let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

        // Distance
        let d = ax.max(ay);

        // if the guy is too far then skip it unless in town.
        if d > dist && st.borg.tr(BI_CDEPTH) != 0 {
            continue;
        }

        // *** Scan for Uniques ***

        // this is a unique.
        if rf_has(r_idx, RF_UNIQUE) {
            // Set a flag for use with certain types of spells
            st.borg.mon.unique = u32::from(r_idx.0);

            // return 1 if not Morgy, +10 if it is Morgy or Sauron
            if rf_has(r_idx, RF_QUESTOR) {
                st.borg.near.unique = st.borg.near.unique.wrapping_add(10);
            }

            // regular unique
            st.borg.near.unique = st.borg.near.unique.wrapping_add(1);

            // Note that fighting a Questor would result in a 11 value
            if rf_has(r_idx, RF_EVIL) {
                st.borg.near.evil_unique = true;
            }
        }

        // *** Scan for Summoners ***
        let summons = [
            RSF_S_KIN,
            RSF_S_HI_DEMON,
            RSF_S_MONSTER,
            RSF_S_MONSTERS,
            RSF_S_ANIMAL,
            RSF_S_SPIDER,
            RSF_S_HOUND,
            RSF_S_HYDRA,
            RSF_S_AINU,
            RSF_S_DEMON,
            RSF_S_UNDEAD,
            RSF_S_DRAGON,
            RSF_S_HI_DRAGON,
            RSF_S_HI_UNDEAD,
            RSF_S_WRAITH,
            RSF_S_UNIQUE,
        ];
        if summons.iter().any(|&s| rsf_has(r_idx, s)) {
            // mark the flag
            st.borg.near.summoner = true;

            // recheck the distance to see if close
            // and mark the index for as-corridor
            if d < 8 {
                st.borg.near.summoner_idx = Some(crate::borg_types::KillIdx(i as u16));
            }
        }
    }
}

/// Help determine if PHASE_DOOR with Shoot N Scoot seems like a good idea
/// (`borg_shoot_scoot_safe`).
///
/// The emergency is the number of dangerous grids out of 100 that we
/// tolerate. The pattern of ShootN'Scoot: shoot a far monster as it walks
/// closer; when it gets within 1 grid of the borg, phase away; repeat.
///
pub fn borg_shoot_scoot_safe(st: &BorgState, emergency: i32, turns: i32, b_p: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let dis = 10;
    let min = dis / 2;

    let mut adjacent_monster = false;

    // no need if high level in town
    if st.borg.tr(BI_CLEVEL) >= 8 && st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }

    // must have the ability
    if st.borg.tr(BI_APHASE) == 0 {
        return false;
    }

    // Not if No Light
    if st.borg.tr(BI_LIGHT) == 0 {
        return false;
    }

    // Cheat the floor grid. Not if in a vault since it throws us out of
    // the vault
    if st.game.square(st.borg.c).vault {
        return false;
    }

    // *** Need Missiles or cheap spells ***

    // classes that are mainly spellcaster
    if borg_primarily_caster(&st.game) {
        // Low mana
        if st.borg.tr(BI_CLEVEL) >= 45 && st.borg.tr(BI_CURSP) < 15 {
            return false;
        }

        // Low mana, low level, generally OK
        if st.borg.tr(BI_CLEVEL) < 45 && st.borg.tr(BI_CURSP) < 5 {
            return false;
        }
    } else {
        // Other classes need some missiles
        if st.borg.tr(BI_AMISSILES) < 5 || st.borg.tr(BI_CLEVEL) >= 45 {
            return false;
        }
    }

    // Not if I am in a safe spot for killing special monsters
    if st.borg.morgoth_position || st.borg.status.anti_summon {
        return false;
    }

    // scan the adjacent grids for an awake monster
    for i in 0..8 {
        // Grid in that direction
        let x = st.borg.c.x + i32::from(crate::knowledge::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(crate::knowledge::ddy_ddd(i));

        // Access the grid, obtain the monster
        let ag_kill = st.cave.grid(loc { x: x, y: y }).kill;
        let kill = st.kills.kills[usize::from(ag_kill)];
        let r = kill.r_idx;

        // If a qualifying monster is adjacent to me.
        if (ag_kill != 0 && kill.awake)
            && !rf_has(kill.r_idx, RF_NEVER_MOVE)
            && !rf_has(kill.r_idx, RF_PASS_WALL)
            && !rf_has(kill.r_idx, RF_KILL_WALL)
            && i32::from(kill.power) >= st.borg.tr(BI_CLEVEL)
        {
            // Spell casters shoot at everything.
            // All other borgs need to make sure he would shoot. The
            // criteria are exactly the same as the list in
            // borg_launch_damage_one().
            if borg_spell_okay(&Means::of(st), MAGIC_MISSILE)
                || borg_spell_okay(&Means::of(st), ORB_OF_DRAINING)
                || borg_spell_okay(&Means::of(st), NETHER_BOLT)
                || borg_danger_one_kill(
                    st,
                    kill.pos,
                    1,
                    /* (the stock Borg passes the direction, not the kill, #502) */
                    if cfg!(feature = "vanilla-angband") { i as i32 } else { i32::from(ag_kill) },
                    true,
                    false,
                ) > i32::from(st.borg.avoidance) * 3 / 10
                || (crate::knowledge::race(r).has_friends // monster has friends
                    && i32::from(kill.level) >= st.borg.tr(BI_CLEVEL) - 5) // close levels
                || kill.ranged_attack != 0 // monster has a ranged attack
                || rf_has(kill.r_idx, RF_UNIQUE)
                || rf_has(kill.r_idx, RF_MULTIPLY)
                || st.borg.tr(BI_CLEVEL) <= 5
            // still very weak
            {
                adjacent_monster = true;
            }
        }
    }

    // if No Adjacent_monster no need for it
    if !adjacent_monster {
        return false;
    }

    // Simulate 100 attempts
    let mut n = 0;
    for _k in 0..100 {
        let mut x = 0;
        let mut y = 0;

        // Pick a location
        let mut i = 0;
        while i < 100 {
            // Pick a (possibly illegal) location
            loop {
                y = st.borg.c.y + rng.randint0((1 + dis + dis) as u32) - dis;
                x = st.borg.c.x + rng.randint0((1 + dis + dis) as u32) - dis;
                let d = crate::knowledge::distance(st.borg.c, loc { x, y });
                if d >= min && d <= dis {
                    break;
                }
            }

            // Ignore illegal locations
            if y <= 0 || y >= AUTO_MAX_Y - 2 {
                i += 1;
                continue;
            }
            if x <= 0 || x >= AUTO_MAX_X - 2 {
                i += 1;
                continue;
            }

            // Access
            let ag = st.cave.grid(loc { x: x, y: y });

            // Skip unknown grids
            if u32::from(ag.feat) == FEAT_NONE {
                i += 1;
                continue;
            }

            // Skip walls
            if !borg_cave_floor_bold(&st.cave, &st.game, loc { y: y, x: x }) {
                i += 1;
                continue;
            }

            // Skip monsters
            if st.cave.grid(loc { x: x, y: y }).kill != 0 {
                i += 1;
                continue;
            }

            // Stop looking.
            break;
        }

        // No location: assume that there are unknown spots that you would
        // be able to go but we define it as dangerous.
        if i >= 100 {
            n += 1;
            continue;
        }

        // Examine danger of that grid
        let p = borg_danger(st, loc { y: y, x: x }, turns, true, false);

        // if more scary than my current one, do not allow jumps at all
        if p > b_p {
            n += 1;
            continue;
        }

        // Should not land next to a monster either.
        for u in 0..8 {
            // Access the grid, obtain the monster
            let ag_kill = st
                .cave
                .grid(loc { x: x + i32::from(crate::knowledge::ddx_ddd(u)), y: y + i32::from(crate::knowledge::ddy_ddd(u)) })
                .kill;
            let kill = &st.kills.kills[usize::from(ag_kill)];

            // If monster adjacent to that grid...
            if ag_kill != 0 && kill.awake {
                n += 1;
            }
        }
    }

    // Too much danger: in an emergency try with extra danger allowed
    if n > emergency {
        note(&st.log, &[format!("# No Shoot'N'Scoot. scary squares: {}/100", n).as_bytes()]);
        return false;
    } else {
        note(&st.log, &[format!("# Safe to Shoot'N'Scoot. scary squares: {}/100", n).as_bytes()]);
    }

    // Okay
    true
}
