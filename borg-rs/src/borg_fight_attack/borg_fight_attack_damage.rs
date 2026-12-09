//! The damage a missile, spell, device or breath does to a monster (`borg_launch_damage_one`) and what it reads.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// `borg_<flag>_spell = v` (borg-trait.c globals).
pub(super) fn set_flag(traits: &mut TraitState, f: SpellFlag, v: bool) {
    match f {
        SpellFlag::Confuse => traits.confuse_spell = v,
        SpellFlag::FearMon => traits.fear_mon_spell = v,
        SpellFlag::Slow => traits.slow_spell = v,
        SpellFlag::Sleep => traits.sleep_spell = v,
        SpellFlag::SleepII => traits.sleep_spell_ii = v,
        SpellFlag::Crush => traits.crush_spell = v,
    }
}

/// The trait flags with spell flag `f` set to `v` (Track O, O3). The donor
/// set the flag on the live state and cleared it afterwards; the six spell
/// flags are set nowhere else, so they are clear outside these scores.
pub(super) fn traits_with(known: &crate::borg_trait::TraitState, f: SpellFlag, v: bool) -> TraitState {
    let mut traits = known.clone();
    set_flag(&mut traits, f, v);
    traits
}

/// The danger of monster `i` without and with the spell flag `f`, as C:
/// `flag = false; p1 = ...; [afraid bonus]; flag = true; p2 = ...;
/// flag = false; dam = p1 - p2`.
pub(super) fn commission_value(st: &BorgState, sc: &FightScratch, i: i32, f: SpellFlag, afraid_bonus: bool) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let without = traits_with(&st.traits, f, false);
    let me = Me::of(st).with_traits(&without).with_tp_other(&sc.tp_other);
    let mut p1 = borg_danger_one_kill_as(st, &me, loc { y: y, x: x }, 1, i, true, true);
    /* Make certain monsters appear to have more danger so the borg is more
     * likely to use this attack */
    if afraid_bonus && st.kills.kills[i as usize].afraid && tr(&st.borg, BI_CLEVEL) <= 10 {
        p1 += 20;
    }
    let with = traits_with(&st.traits, f, true);
    let me = Me::of(st).with_traits(&with).with_tp_other(&sc.tp_other);
    let p2 = borg_danger_one_kill_as(st, &me, loc { y: y, x: x }, 1, i, true, true);
    p1 - p2
}

/// Guess how much damage a spell attack will do to a monster
/// (`borg_launch_damage_one`).
///
/// We only handle the "standard" damage types.
///
/// We are paranoid about monster resistances
///
/// He tends to waste all of his arrows on a monsters immediately adjacent
/// to him.  Then he has no arrows for the rest of the level.  We will
/// decrease the damage if the monster is adjacent and we are getting low
/// on missiles.
///
/// We will also decrease the value of the missile attack on breeders or
/// high clevel borgs town scumming.
pub(super) fn borg_launch_damage_one(st: &BorgState, sc: &mut FightScratch, i: i32, mut dam: i32, typ: i32, ammo_location: i32) -> i32 {
    let mut borg_use_missile = false;
    let mut vault_grids = 0;
    let mut gold_eater = false;

    /* Monster record */
    let kill = st.kills.kills[i as usize];
    let r = kill.r_idx;

    /* "player ghosts" */
    if is_ghost(r) {
        return 0;
    }

    /* Monster race */
    let r_ptr = crate::knowledge::race(r);

    /* How far away is the target? */
    let cur_dis = crate::knowledge::distance(st.borg.c, kill.pos);

    /* Calculation our chance of hitting.  Player bonuses, Bow bonuses, Ammo
     * Bonuses */
    let bow = st.items.items[(inven_wield() + 1) as usize];
    let ammo = st.items.items[ammo_location as usize];
    let bonus = tr(&st.borg, BI_TOHIT) + i32::from(bow.to_h) + i32::from(ammo.to_h);
    let chance = tr(&st.borg, BI_THB) + (bonus * BTH_PLUS_ADJ);
    let armor = r_ptr.ac + cur_dis;

    /* Very quickly look for gold eating monsters */
    for k in 0..4 {
        /* gold eater */
        if let Some(blow) = blow_effect_name(r, k) {
            if borg_mon_blow_effect(blow) == MONBLOW_EAT_GOLD as i32 {
                gold_eater = true;
            }
        }
    }

    /* Analyze the damage type */
    match typ as u32 {
        /* Magic Missile */
        BORG_ATTACK_MISSILE => {}

        BORG_ATTACK_ARROW => {
            let mut mult = borg_best_mult(&st.game, &bow, r);
            mult = mult.max(borg_best_mult(&st.game, &ammo, r));
            dam *= mult;
            /* don't point blank non-uniques */
            if cur_dis == 1 && !rf(r, RF_UNIQUE) {
                dam /= 5;
            }
            /* Do I hit regularly? (80%)*/
            if chance < armor * 8 / 10 {
                dam = 0;
            }
        }

        /* Pure damage */
        BORG_ATTACK_MANA => {
            if st.borg.near.unique != 0
                && st.borg.has[st.item_val.kv_potion_restore_mana as usize] > 3
            {
                dam *= 2;
            }
        }

        /* Meteor -- powerful magic missile */
        BORG_ATTACK_METEOR => {}

        /* Acid */
        BORG_ATTACK_ACID => {
            if rf(r, RF_IM_ACID) {
                dam = 0;
            }
        }

        /* Electricity */
        BORG_ATTACK_ELEC => {
            if rf(r, RF_IM_ELEC) {
                dam = 0;
            }
        }

        /* Fire damage */
        BORG_ATTACK_FIRE => {
            if rf(r, RF_IM_FIRE) {
                dam = 0;
            }
            if rf(r, RF_HURT_FIRE) {
                dam *= 2;
            }
        }

        /* Cold */
        BORG_ATTACK_COLD => {
            if rf(r, RF_IM_COLD) {
                dam = 0;
            }
            if rf(r, RF_HURT_COLD) {
                dam *= 2;
            }
        }

        /* Poison */
        BORG_ATTACK_POIS => {
            if rf(r, RF_IM_POIS) {
                dam = 0;
            }
        }

        /* Ice */
        BORG_ATTACK_ICE => {
            if rf(r, RF_IM_COLD) {
                dam = 0;
            }
        }

        /* Holy Orb */
        BORG_ATTACK_HOLY_ORB => {
            if rf(r, RF_EVIL) {
                dam *= 2;
            }
        }

        /* dispel undead */
        BORG_ATTACK_DISP_UNDEAD => {
            if !rf(r, RF_UNDEAD) {
                dam = 0;
            }
        }

        /* dispel spirits */
        BORG_ATTACK_DISP_SPIRITS => {
            if !rf(r, RF_SPIRIT) {
                dam = 0;
            }
        }

        /*  Dispel Evil */
        BORG_ATTACK_DISP_EVIL => {
            if !rf(r, RF_EVIL) {
                dam = 0;
            }
        }

        /*  Dispel life: the game's drain only hurts living monsters
         * (nonliving is undead or nonliving). */
        BORG_ATTACK_DRAIN_LIFE => {
            if cfg!(feature = "vanilla-angband") {
                // the stock Borg hurts only what is both nonliving and undead
                if !rf(r, RF_NONLIVING) || !rf(r, RF_UNDEAD) {
                    dam = 0;
                }
            } else if rf(r, RF_NONLIVING) || rf(r, RF_UNDEAD) {
                dam = 0;
            }
        }

        /*  Holy Word */
        BORG_ATTACK_HOLY_WORD => {
            if !rf(r, RF_EVIL) {
                dam = 0;
            }
        }

        /* Weak Lite */
        BORG_ATTACK_LIGHT_WEAK => {
            if !rf(r, RF_HURT_LIGHT) {
                dam = 0;
            }
        }

        /* Drain Life */
        BORG_ATTACK_OLD_DRAIN => {
            if crate::knowledge::distance(st.borg.c, kill.pos) == 1 {
                dam /= 5;
            }
            if rf(r, RF_UNDEAD) || rf(r, RF_DEMON) || strchr_egv(r_ptr.d_char) {
                dam = 0;
            }
        }

        /* Stone to Mud */
        BORG_ATTACK_KILL_WALL => {
            if !rf(r, RF_HURT_ROCK) {
                dam = 0;
            }
        }

        /* New mage spell */
        BORG_ATTACK_NETHER => {
            if rf(r, RF_UNDEAD) {
                dam = 0;
            } else if rsf(r, RSF_BR_NETH) {
                dam *= 3;
                dam /= 9;
            } else if rf(r, RF_EVIL) {
                dam /= 2;
            }
        }

        /* New mage spell */
        BORG_ATTACK_CHAOS => {
            if rsf(r, RSF_BR_CHAO) {
                dam *= 3;
                dam /= 9;
            }
            /* If the monster is Unique full damage ok.
             * Otherwise, polymorphing will reset HP
             */
            if !rf(r, RF_UNIQUE) {
                dam = -999;
            }
        }

        /* New mage spell */
        BORG_ATTACK_GRAVITY => breath_third(&mut dam, r.0, RSF_BR_GRAV),
        /* New mage spell */
        BORG_ATTACK_SHARD => breath_third(&mut dam, r.0, RSF_BR_SHAR),
        /* New mage spell */
        BORG_ATTACK_SOUND => breath_third(&mut dam, r.0, RSF_BR_SOUN),
        /* Weird attacks */
        BORG_ATTACK_PLASMA => breath_third(&mut dam, r.0, RSF_BR_PLAS),

        BORG_ATTACK_CONFU => {
            if rf(r, RF_NO_CONF) {
                dam = 0;
            }
        }

        BORG_ATTACK_DISEN => breath_third(&mut dam, r.0, RSF_BR_DISE),
        BORG_ATTACK_NEXUS => breath_third(&mut dam, r.0, RSF_BR_NEXU),
        BORG_ATTACK_FORCE => breath_third(&mut dam, r.0, RSF_BR_WALL),
        BORG_ATTACK_INERTIA => breath_third(&mut dam, r.0, RSF_BR_INER),
        BORG_ATTACK_TIME => breath_third(&mut dam, r.0, RSF_BR_TIME),
        BORG_ATTACK_LIGHT => breath_third(&mut dam, r.0, RSF_BR_LIGHT),
        BORG_ATTACK_DARK => breath_third(&mut dam, r.0, RSF_BR_DARK),

        BORG_ATTACK_WATER => {
            breath_third(&mut dam, r.0, RSF_BA_WATE);
            dam /= 2;
        }

        /* Various */
        BORG_ATTACK_OLD_HEAL
        | BORG_ATTACK_OLD_CLONE
        | BORG_ATTACK_OLD_SPEED
        | BORG_ATTACK_DARK_WEAK
        | BORG_ATTACK_KILL_DOOR
        | BORG_ATTACK_KILL_TRAP
        | BORG_ATTACK_MAKE_WALL
        | BORG_ATTACK_MAKE_DOOR
        | BORG_ATTACK_MAKE_TRAP
        | BORG_ATTACK_AWAY_UNDEAD
        | BORG_ATTACK_TURN_EVIL => {
            dam = 0;
        }

        /* These spells which put the monster out of commission, we
         * look at the danger of the monster prior to and after being
         * put out of commission.  The difference is the damage.
         * The following factors are considered when we
         * consider the spell:
         *
         * 1. Is it already comprised by that spell?
         * 2. Is it compromised by another spell?
         * 3. Does it resist the modality?
         * 4. Will it make it's savings throw better than half the time?
         * 5. We generally ignore these spells for breeders.
         *
         * The spell sleep II and sanctuary have a special consideration
         * since the monsters must be adjacent to the player.
         */
        BORG_ATTACK_AWAY_ALL => {
            /* Teleport Other works differently.  Basically the borg
             * will keep a list of all the monsters in the line of
             * fire.  Then when he checks the danger, he will not
             * include those monsters.
             */

            /* try not to teleport away uniques. These are the guys you are
             * trying to kill! */
            if rf(r, RF_UNIQUE) {
                if kill.injury >= 60 {
                    /* This unique is low on HP, finish it off */
                    dam = -9999;
                } else if st.borg.status.anti_summon {
                    /* I am sitting pretty in an AS-Corridor */
                    dam = -9999;
                } else if dam > avoid(&st.borg) * 13 / 10 && tr(&st.borg, BI_CDEPTH) <= 98 {
                    /* If this unique is causing the danger, get rid of it */
                    tp_other_add(&st.kills, sc, i);
                } else if st.borg.near.unique >= 2 && st.borg.near.unique <= 8 {
                    /* If fighting multiple uniques, get rid of one */
                    tp_other_add(&st.kills, sc, i);
                } else if tr(&st.borg, BI_CLASS) == CLASS_MAGE && crate::knowledge::distance(st.borg.c, kill.pos) <= 2 {
                    /* Unique is adjacent to Borg */
                    tp_other_add(&st.kills, sc, i);
                } else if st.borg.status.vault {
                    /* Unique in a vault, get rid of it, clean vault */
                    /* Scan grids adjacent to monster */
                    for ii in 0..8 {
                        let x = kill.pos.x + i32::from(crate::knowledge::ddx_ddd(ii));
                        let y = kill.pos.y + i32::from(crate::knowledge::ddy_ddd(ii));

                        /* Access the grid */
                        let ag = grid(&st.cave, loc { x: x, y: y });

                        /* Skip unknown grids (important) */
                        if u32::from(ag.feat) == FEAT_NONE {
                            continue;
                        }

                        /* Count adjacent Permas */
                        if u32::from(ag.feat) == FEAT_PERM {
                            vault_grids += 1;
                        }
                    }

                    /* Near enough perma grids? */
                    if vault_grids >= 2 {
                        /* get rid of unique next to perma grids */
                        tp_other_add(&st.kills, sc, i);
                    }
                } else {
                    dam = -999;
                }
            } else {
                /* not a unique: get rid of this non-unique by storing his
                 * info */
                tp_other_add(&st.kills, sc, i);
            }
        }

        /* This teleport away is used to teleport away all monsters
         * as the borg goes through his special attacks.
         */
        BORG_ATTACK_AWAY_ALL_MORGOTH => {
            /* Mostly no damage */
            dam = 0;

            /* If its touching a glyph grid, nail it. */
            for j in 0..8 {
                let y2 = kill.pos.y + i32::from(crate::knowledge::ddy_ddd(j));
                let x2 = kill.pos.x + i32::from(crate::knowledge::ddx_ddd(j));

                /* If its touching a glyph grid, nail it. */
                if grid(&st.cave, loc { x: x2, y: y2 }).glyph {
                    /* get rid of this one by storing his info */
                    tp_other_add(&st.kills, sc, i);
                    dam = 300;
                }
            }

            /* If the borg is not in a good position, do it */
            if st.borg.near.morgoth && !st.borg.morgoth_position {
                /* get rid of this one by storing his info */
                tp_other_add(&st.kills, sc, i);
                dam = 100;
            }

            /* If the borg does not have enough Mana to attack this
             * round and cast Teleport Away next round, then do it now.
             */
            if tr(&st.borg, BI_CURSP) <= 35 {
                /* get rid of this unique by storing his info */
                tp_other_add(&st.kills, sc, i);
                dam = 150;
            }
        }

        /* This BORG_ATTACK_ is hacked to work for Mass Genocide.  Since
         * we cannot mass gen uniques.
         */
        BORG_ATTACK_DISP_ALL => {
            if rf(r, RF_UNIQUE) {
                dam = 0;
            } else {
                dam = danger_one_here(st, 1, i, true);
            }
        }

        BORG_ATTACK_OLD_CONF => {
            dam = 0;
            if !(rf(r, RF_NO_CONF)
                || rf(r, RF_MULTIPLY)
                || i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Confuse, true);
                }
            }
        }

        BORG_ATTACK_TURN_ALL => {
            dam = 0;
            if !(i32::from(kill.speed) < r_ptr.speed - 5
                || rf(r, RF_NO_FEAR)
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::FearMon, true);
                }
            }
        }

        BORG_ATTACK_OLD_SLOW => {
            dam = 0;
            if !(i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Slow, true);
                }
            }
        }

        BORG_ATTACK_OLD_SLEEP | BORG_ATTACK_SLEEP_EVIL => {
            dam = 0;
            if !(rf(r, RF_NO_SLEEP)
                || (!rf(r, RF_EVIL) && typ as u32 == BORG_ATTACK_SLEEP_EVIL)
                || i32::from(kill.speed) < r_ptr.speed - 5
                || kill.confused
                || !kill.awake
                || too_high_level(&st.borg, kill.level))
            {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = commission_value(st, sc, i, SpellFlag::Sleep, true);
                }
            }
        }

        BORG_ATTACK_OLD_POLY => {
            dam = 0;
            if !too_high_level(&st.borg, kill.level) {
                dam = -999;
                if !rf(r, RF_UNIQUE) {
                    dam = danger_one_here(st, 2, i, true);
                    /* don't bother unless he is a scary monster */
                    if dam < avoid(&st.borg) * 2 && !kill.afraid {
                        dam = 0;
                    }
                }
            }
        }

        BORG_ATTACK_TURN_UNDEAD => {
            if rf(r, RF_UNDEAD) {
                dam = 0;
                if !(kill.confused
                    || i32::from(kill.speed) < r_ptr.speed - 5
                    || !kill.awake
                    || i32::from(kill.level) > tr(&st.borg, BI_CLEVEL) - 5)
                {
                    dam = commission_value(st, sc, i, SpellFlag::FearMon, false);
                }
            } else {
                dam = 0;
            }
        }

        /* Banishment-- cast when in extreme danger (checked in borg_defense). */
        BORG_ATTACK_AWAY_EVIL => {
            if rf(r, RF_EVIL) {
                /* try not teleport away uniques. */
                if rf(r, RF_UNIQUE) {
                    /* Banish ones with escorts */
                    if has_friends(r) {
                        dam = 0;
                    } else {
                        /* try not Banish non escorted uniques */
                        dam = -500;
                    }
                } else {
                    /* damage is the danger of the baddie */
                    dam = danger_one_here(st, 1, i, true);
                }
            } else {
                dam = 0;
            }
        }

        BORG_ATTACK_TAP_UNLIFE => {
            /* for now ignore the gain in sp */
            if !rf(r, RF_UNDEAD) {
                dam = 0;
            } else {
                /* (C subtracts the current SP from itself: always 0) */
                let sp_drain = tr(&st.borg, BI_CURSP) - tr(&st.borg, BI_CURSP);
                if sp_drain < i32::from(kill.power) {
                    dam = i32::from(kill.power) - sp_drain;
                }
            }
        }

        BORG_ATTACK_CURSE => {
            dam = ((tr(&st.borg, BI_CLEVEL) / 12) * ((50 + i32::from(kill.injury)) + 1)) / 2;
        }

        BORG_ATTACK_ELEC_STRIKE => {
            if rf(r, RF_IM_ELEC) {
                dam = 0;
            } else if !borg_projectable_pure(&st.cave, st.borg.c, kill.pos) {
                /* don't let lightning strike pass through unknown squares */
                dam = 0;
            }
        }

        _ => {}
    }

    /* use Missiles on certain types of monsters */
    if tr(&st.borg, BI_CDEPTH) >= 1
        && (borg_danger_one_kill(st, kill.pos, 1, i, true, true) > avoid(&st.borg) * 2 / 10
            || (has_friends(r) /* monster has friends*/
                && i32::from(kill.level) >= tr(&st.borg, BI_CLEVEL) - 5/* close levels */)
            || kill.ranged_attack != 0 /* monster has a ranged attack */
            || rf(r, RF_UNIQUE)
            || rf(r, RF_MULTIPLY)
            || gold_eater /* Monster can steal gold */
            || rf(r, RF_NEVER_MOVE) /* monster never moves */
            || tr(&st.borg, BI_CLEVEL) <= 20/* stil very weak */)
    {
        borg_use_missile = true;
    }

    /* Return Damage as pure danger of the monster */
    if typ as u32 == BORG_ATTACK_AWAY_ALL
        || typ as u32 == BORG_ATTACK_AWAY_EVIL
        || typ as u32 == BORG_ATTACK_AWAY_ALL_MORGOTH
    {
        return dam;
    }

    /* Limit damage to twice maximal hitpoints */
    if !rf(r, RF_UNIQUE) {
        // A monster can still be alive at zero HP.
        dam = dam.min(monster_damage_cap(kill.power));
    }

    /* give a small bonus for whacking a unique */
    /* this should be just enough to give preference to whacking uniques */
    if rf(r, RF_UNIQUE) && tr(&st.borg, BI_CDEPTH) >= 1 {
        dam *= 3;
    }

    /* Ignore Maggot until later.  Player will chase Maggot
     * down all across the screen waking up all the monsters.  Then
     * he is stuck in a compromised situation.
     */
    if rf(r, RF_UNIQUE) && tr(&st.borg, BI_CDEPTH) == 0 {
        dam = dam * 2 / 3;

        /* Don't hunt maggot until later */
        if tr(&st.borg, BI_CLEVEL) < 5 {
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
    if is_summoner(r, true) {
        dam += (dam * 3) / 2;
    }

    /*
     * Apply massive damage bonus to Questor monsters to
     * encourage borg to strike them.
     */
    if rf(r, RF_QUESTOR) {
        dam += dam * 9;
    }

    /*  Try to conserve missiles.
     */
    if typ as u32 == BORG_ATTACK_ARROW && !borg_use_missile {
        /* set damage to zero, force borg to melee attack */
        dam = 0;
    }

    /* Damage */
    dam
}

/// `if (rsf_has(r_ptr->spell_flags, flag)) { dam *= 3; dam /= 9; }`
pub(super) fn breath_third(dam: &mut i32, r: u16, flag: u32) {
    if rsf(crate::borg_types::RaceIdx(r), flag) {
        *dam *= 3;
        *dam /= 9;
    }
}

/// `r_ptr->blow[k].effect ? r_ptr->blow[k].effect->name : NULL` for the
/// gold-eater scan (blows past the race's last one have no effect).
pub(super) fn blow_effect_name(r_idx: crate::borg_types::RaceIdx, k: usize) -> Option<&'static [u8]> {
    crate::knowledge::race_blow_effect_name(r_idx, k)
}

/// Upstream caps estimates at twice the tracked HP, including at zero HP.
pub(super) fn monster_damage_cap(power: i16) -> i32 {
    let hp = if cfg!(feature = "vanilla-angband") { power } else { power.max(1) };
    i32::from(hp) * 2
}
