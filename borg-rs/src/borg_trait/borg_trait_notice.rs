//! The entries of a notice: the live notice, the player's traits, a notice into a loadout.
//!
//! Moved from `borg_trait.rs` (Track O2, O14), no body changed.

use super::*;

/// Recompute the live traits from the live equipment and pack
/// (`borg_notice`): the live records are moved into a kit, computed and
/// moved back.
pub fn borg_notice(st: &mut BorgState, notice_swap: bool) {
    let mut kit = Kit::take(st);
    borg_notice_into(st, &mut kit, notice_swap);
    kit.put(st);
}

/// `borg_notice_player` on the live records (see [`borg_notice`]).
pub fn borg_notice_player(st: &mut BorgState) {
    let mut kit = Kit::take(st);
    borg_notice_player_into(&st.game, &st.kills, &mut kit);
    kit.put(st);
}

/// Analyze the equipment and inventory (`borg_notice`).
pub fn borg_notice_into(st: &mut BorgState, kit: &mut Kit, notice_swap: bool) {
    /* Clear out trait arrays (each is allocated with its full C size) */
    kit.borg.has.fill(0);
    kit.borg.trait_[..BI_MAX as usize].fill(0);
    kit.borg.activation.fill(0);

    {
        let mut t = Traits(&mut kit.borg.trait_);

        /* Start with a single blow per turn */
        t[BI_BLOWS] = 1;

        /* speed starts at 110 */
        t[BI_SPEED] = 110;

        /* Reset the "ammo" attributes */
        t[BI_AMMO_TVAL] = -1;
        t[BI_AMMO_SIDES] = 4;
    }

    /* Many of our variables are tied to borg.trait[], which is erased at the
     * the start of borg_notice().  So we must update the frame the cheat in
     * all the non inventory skills.
     */
    borg_notice_player_into(&st.game, &st.kills, kit);

    /*** Process books/spells ***/
    if st.think.do_spell {
        borg_cheat_spells_into(st, kit);
        st.think.do_spell = false;
    }

    /* Notice the equipment */
    borg_notice_equipment(st, kit);

    /* Notice the inventory */
    borg_notice_inventory(st, kit);

    /* Notice and locate my swap weapon */
    if notice_swap {
        borg_notice_weapon_swap(st, kit);
        borg_notice_armour_swap(st, kit);
    }

    let resistance = |st: &BorgState, kit: &Kit| borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), RESISTANCE, 15); /* Res FECAP */
    let (w, a) = (kit.trait_swap.weapon, kit.trait_swap.armour);
    let v = kit.borg.tr(BI_RACID) != 0 || a.resist_acid || w.resist_acid || resistance(st, kit);
    Traits(&mut kit.borg.trait_)[BI_SRACID] = i32::from(v);
    let v = kit.borg.tr(BI_RELEC) != 0 || a.resist_elec || w.resist_elec || resistance(st, kit);
    Traits(&mut kit.borg.trait_)[BI_SRELEC] = i32::from(v);
    let v = kit.borg.tr(BI_RFIRE) != 0 || a.resist_fire || w.resist_fire || resistance(st, kit);
    Traits(&mut kit.borg.trait_)[BI_SRFIRE] = i32::from(v);
    let v = kit.borg.tr(BI_RCOLD) != 0 || a.resist_cold || w.resist_cold || resistance(st, kit);
    Traits(&mut kit.borg.trait_)[BI_SRCOLD] = i32::from(v);
    let v = kit.borg.tr(BI_RPOIS) != 0
        || a.resist_pois
        || w.resist_pois
        || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), RESIST_POISON, 15); /* Res P */
    Traits(&mut kit.borg.trait_)[BI_SRPOIS] = i32::from(v);

    {
        let mut t = Traits(&mut kit.borg.trait_);
        let mut swap = |bi: u32, base: u32, a: bool, w: bool| {
            t[bi] = i32::from(t[base] != 0 || a || w);
        };
        swap(BI_SRFEAR, BI_RFEAR, a.resist_fear, w.resist_fear);
        swap(BI_SRLITE, BI_RLITE, a.resist_light, w.resist_light);
        swap(BI_SRDARK, BI_RDARK, a.resist_dark, w.resist_dark);
        swap(BI_SRBLIND, BI_RBLIND, a.resist_blind, w.resist_blind);
        swap(BI_SRCONF, BI_RCONF, a.resist_conf, w.resist_conf);
        swap(BI_SRSND, BI_RSND, a.resist_sound, w.resist_sound);
        swap(BI_SRSHRD, BI_RSHRD, a.resist_shard, w.resist_shard);
        swap(BI_SRNXUS, BI_RNXUS, a.resist_nexus, w.resist_nexus);
        swap(BI_SRNTHR, BI_RNTHR, a.resist_neth, w.resist_neth);
        swap(BI_SRKAOS, BI_RKAOS, a.resist_chaos, w.resist_chaos);
        swap(BI_SRDIS, BI_RDIS, a.resist_disen, w.resist_disen);
        swap(BI_SHLIFE, BI_HLIFE, a.hold_life, w.hold_life);
        swap(BI_SFRACT, BI_FRACT, a.free_act, w.free_act);

        /* Apply "encumbrance" from weight */
        /* Extract the "weight limit" (in tenth pounds) */
        t[BI_CARRY] = BORG_ADJ_STR_WGT[t[BI_STR_INDEX] as usize] * 100;

        /* Apply "encumbrance" from weight */
        if t[BI_WEIGHT] > t[BI_CARRY] / 2 {
            t[BI_SPEED] -= (t[BI_WEIGHT] - (t[BI_CARRY] / 2)) / (t[BI_CARRY] / 10);
        }

        /* top speed */
        if t[BI_SPEED] > 199 {
            t[BI_SPEED] = 199;
        }
    }

    /* Check my ratio for decrementing variables */
    let speed = kit.borg.tr(BI_SPEED);
    kit.traits.game_ratio = if speed > 110 {
        (100000 / (((speed - 110) * 10) + 100)) as i16
    } else {
        1000
    };

    /* set if we are preparing for fighting morgoth or sauron */
    Traits(&mut kit.borg.trait_)[BI_PREP_BIG_FIGHT] = 0;
    if kit.borg.tr(BI_MAXDEPTH) >= 99 {
        /* Examine the home */
        {
            let (me, home) = kit.split();
            borg_notice_home_as(st, &me, home, None, false);
        }

        /* pot of healing + *healing* + life */
        let mut total_big_heal = kit.borg.has[st.item_val.kv_potion_healing as usize];
        total_big_heal += kit.borg.tr(BI_AEZHEAL);
        total_big_heal += kit.borg.tr(BI_ALIFE);

        /* plus the same at home */
        total_big_heal += i32::from(kit.home.num_heal_true);
        total_big_heal += i32::from(kit.home.num_ezheal_true);
        total_big_heal += i32::from(kit.home.num_life_true);

        /* want bunches of heal and speed to feel prepped for the fight */
        if total_big_heal < 30 || (i32::from(kit.home.num_speed) + kit.borg.tr(BI_ASPEED)) < 15 {
            Traits(&mut kit.borg.trait_)[BI_PREP_BIG_FIGHT] = 1;
        }
    }
}

/// Update the Borg based on the current player values
/// (`borg_notice_player`).
pub fn borg_notice_player_into(game: &crate::game_view::LiveGame, kills: &crate::borg_flow_kill::KillState, kit: &mut Kit) {
    let p = game.notice();
    let timed = |i: u32| i32::from(game.timed(crate::borg_types::TmdIdx(i)));
    let (food_weak, food_hungry, food_full, food_max) = crate::knowledge::py_food_levels();

    {
        let mut t = Traits(&mut kit.borg.trait_);

        /*** Extract class Cheat ***/
        t[BI_CLASS] = game.class().cidx.0 as i32;

        /* Assume level is fine */
        t[BI_ISFIXLEV] = 0;

        /* Note "Lev" vs "LEV" */
        if p.lev < p.max_lev {
            t[BI_ISFIXLEV] = 1;
        }

        /* Extract "LEVEL xxxxxx" */
        t[BI_CLEVEL] = i32::from(p.lev);

        /* cheat the max clevel */
        t[BI_MAXCLEVEL] = i32::from(p.max_lev);

        /* Note "Winner" */
        t[BI_KING] = i32::from(p.total_winner);

        /* Assume experience is fine */
        t[BI_ISFIXEXP] = 0;

        /* Access depth Cheat */
        t[BI_CDEPTH] = i32::from(p.depth);

        /* Access max depth Cheat */
        t[BI_MAXDEPTH] = i32::from(p.max_depth);

        /* Note "Exp" vs "EXP" and am I lower than level 50*/
        if p.exp < p.max_exp {
            /* fix it if in town */
            if t[BI_CLEVEL] == 50 && t[BI_CDEPTH] == 0 {
                t[BI_ISFIXEXP] = 1;
            }

            /* don't worry about fixing it in the dungeon */
            if t[BI_CLEVEL] == 50 && t[BI_CDEPTH] >= 1 {
                t[BI_ISFIXEXP] = 0;
            }

            /* Not at Max Level */
            if t[BI_CLEVEL] != 50 {
                t[BI_ISFIXEXP] = 1;
            }
        }

        /* Extract "AU xxxxxxxxx" */
        t[BI_GOLD] = p.au;
    }

    /* A quick cheat to see if I missed a message about my status on some */
    /* timed spells */
    let b = &mut kit.borg;
    if b.goal.recalling == 0 && p.word_recall != 0 {
        b.goal.recall_in(i32::from(p.word_recall) * 1000);
    }
    if b.goal.recalling != 0 && p.word_recall == 0 {
        b.goal.recall_in(0);
    }
    if !b.temp.prot_from_evil && timed(TMD_PROTEVIL) != 0 {
        b.temp.prot_from_evil = timed(TMD_PROTEVIL) != 0;
    }
    if cfg!(feature = "vanilla-angband") {
        let fast = || timed(TMD_FAST) != 0 || timed(TMD_SPRINT) != 0 || timed(TMD_TERROR) != 0;
        if !b.temp.fast && fast() {
            b.temp.fast = fast();
        }
    } else {
        /* each speed effect has its own flag (patched-borg-c 0154) */
        if !b.temp.fast && timed(TMD_FAST) != 0 {
            b.temp.fast = true;
        }
        if !b.temp.sprint && timed(TMD_SPRINT) != 0 {
            b.temp.sprint = true;
        }
        if !b.temp.terror && timed(TMD_TERROR) != 0 {
            b.temp.terror = true;
        }
        if !b.temp.stone_skin && timed(TMD_STONESKIN) != 0 {
            b.temp.stone_skin = true;
        }
        if !b.temp.slow && timed(TMD_SLOW) != 0 {
            b.temp.slow = true;
        }
    }
    b.temp.res_acid = timed(TMD_OPP_ACID) != 0;
    b.temp.res_elec = timed(TMD_OPP_ELEC) != 0;
    b.temp.res_fire = timed(TMD_OPP_FIRE) != 0;
    b.temp.res_cold = timed(TMD_OPP_COLD) != 0;
    b.temp.res_pois = timed(TMD_OPP_POIS) != 0;
    b.temp.bless = timed(TMD_BLESSED) != 0;
    b.temp.shield = timed(TMD_SHIELD) != 0 || timed(TMD_STONESKIN) != 0;
    b.temp.fastcast = timed(TMD_FASTCAST) != 0;
    b.temp.hero = timed(TMD_HERO) != 0;
    b.temp.berserk = timed(TMD_SHERO) != 0;
    b.temp.regen = timed(TMD_HEAL) != 0;
    b.temp.venom = timed(TMD_ATT_POIS) != 0;
    b.temp.smite_evil = timed(TMD_ATT_EVIL) != 0;
    if b.see_inv == 0 && timed(TMD_SINVIS) != 0 {
        b.see_inv = 1000;
    }

    let sauron_dead = i32::from(kills.race_death[kit.borg.id.sauron as usize]);
    let mut t = Traits(&mut kit.borg.trait_);

    /* Extract "Cur HP xxxxx" */
    t[BI_CURHP] = i32::from(p.chp);

    /* Extract "Max HP xxxxx" */
    t[BI_MAXHP] = i32::from(p.mhp);

    /* Extract "Cur SP xxxxx" (or zero) */
    t[BI_CURSP] = i32::from(p.csp);

    /* Extract "Max SP xxxxx" (or zero) */
    t[BI_MAXSP] = i32::from(p.msp);

    /* Clear all the "state flags" */
    for bi in [
        BI_ISWEAK,
        BI_ISHUNGRY,
        BI_ISFULL,
        BI_ISGORGED,
        BI_ISBLIND,
        BI_ISCONFUSED,
        BI_ISAFRAID,
        BI_ISPOISONED,
        BI_ISCUT,
        BI_ISSTUN,
        BI_ISHEAVYSTUN,
        BI_ISIMAGE,
        BI_ISSTUDY,
        BI_ISPARALYZED,
        BI_ISFORGET,
    ] {
        t[bi] = 0;
    }

    let food = timed(TMD_FOOD);
    if food < food_weak {
        /* Check for "Weak" */
        t[BI_ISWEAK] = 1;
        t[BI_ISHUNGRY] = 1;
    } else if food < food_hungry {
        /* Check for "Hungry" */
        t[BI_ISHUNGRY] = 1;
    } else if food < food_full {
        /* Check for "Normal" */
        /* Nothing */
    } else if food < food_max {
        /* Check for "Full" */
        t[BI_ISFULL] = 1;
    } else {
        /* Check for "Gorged" */
        t[BI_ISGORGED] = 1;
        t[BI_ISFULL] = 1;
    }

    /* Check for "Blind" */
    if timed(TMD_BLIND) != 0 {
        t[BI_ISBLIND] = 1;
    }

    /* Check for "Confused" */
    if timed(TMD_CONFUSED) != 0 {
        t[BI_ISCONFUSED] = 1;
    }

    /* Check for "Afraid" */
    if timed(TMD_AFRAID) != 0 {
        t[BI_ISAFRAID] = 1;
    }

    /* Check for "Poisoned" */
    if timed(TMD_POISONED) != 0 {
        t[BI_ISPOISONED] = 1;
    }

    /* Check for any text */
    if timed(TMD_CUT) != 0 {
        t[BI_ISCUT] = 1;
    }

    /* Check for Stun */
    if timed(TMD_STUN) != 0 && timed(TMD_STUN) <= 50 {
        t[BI_ISSTUN] = 1;
    }

    /* Check for Heavy Stun */
    if timed(TMD_STUN) > 50 {
        t[BI_ISHEAVYSTUN] = 1;
    }

    /* Check for Paralyze */
    if timed(TMD_PARALYZED) > 50 {
        t[BI_ISPARALYZED] = 1;
    }

    /* Check for "Hallucinating" */
    if timed(TMD_IMAGE) != 0 {
        t[BI_ISIMAGE] = 1;
    }

    /* Check for "Amnesia" */
    if timed(TMD_AMNESIA) != 0 {
        t[BI_ISFORGET] = 1;
    }

    /* Check for "Study" */
    if p.new_spells != 0 {
        t[BI_ISSTUDY] = 1;
    }

    /* Parse stats */
    for i in 0..5u32 {
        let s = (STAT_STR + i) as usize;
        t[BI_ISFIXSTR + i] = i32::from(p.stat_cur[s] < p.stat_max[s]);
        t[BI_CSTR + i] = i32::from(p.stat_cur[s]);
    }

    /* Track if Sauron is dead Cheat */
    t[BI_SAURON_DEAD] = sauron_dead;
}
