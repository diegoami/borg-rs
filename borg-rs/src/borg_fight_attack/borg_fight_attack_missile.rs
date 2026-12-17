//! Missiles, thrown objects and resting for a monster to come: score and act.
//!
//! Moved from `borg_fight_attack.rs` (Track O2, O14), no body changed.

use super::*;

/// Simulate/Apply the optimal result of launching a missile
/// (`borg_attack_aux_launch`).
///
/// When no missile is chosen (every `borg_launch_bolt` finds no target)
/// `b_k` stays -1 and nothing is used.
pub fn borg_attack_aux_launch(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_launch_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_n, b_k, ))) = scored else {
        return 0;
    };

    /* Do it */
    let mut m = b"# Firing missile '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Fire */
    /* Use the missile from the quiver */
    borg_execute(&st.cmds, Command::Fire(Slot(b_k)));

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-2));

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_launch` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(crate) fn borg_attack_aux_launch_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    let mut b_n = 0;
    let mut b_k: i32 = -1;
    let mut b_v: i32 = -1;

    let bow = st.items.items[(inven_wield() + 1) as usize];

    /* skip if we don't have a bow */
    if bow.iqty == 0 {
        return None;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Scan the quiver */
    for k in quiver_start()..quiver_end() {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            break;
        }

        /* Skip missiles that don't match the bow */
        if i32::from(item.tval) != tr(&st.borg, BI_AMMO_TVAL) {
            continue;
        }

        /* Skip worthless missiles */
        if item.value <= 0 {
            continue;
        }

        /* Determine average damage */
        let mut d = i32::from(item.dd) * (i32::from(item.ds) + 1) / 2;
        d = d + i32::from(item.to_d) + i32::from(bow.to_d);
        d = d * tr(&st.borg, BI_AMMO_POWER) * tr(&st.borg, BI_SHOTS);

        let v = item.value;

        /* Boost the perceived damage on unID'd ones so he can get a quick
         * pseudoID on it */
        if borg_item_note_needs_id(st, &item) {
            d *= 99;
        }

        /* Paranoia */
        if d <= 0 {
            continue;
        }

        /* Choose optimal target of bolt */
        let power = 6 + 2 * tr(&st.borg, BI_AMMO_POWER);
        let n = borg_launch_bolt_score(st, sc, 0, d, BORG_ATTACK_ARROW as i32, power, k);

        /* if two attacks are equal, pick the cheaper ammo */
        if n == b_n && v >= b_v {
            continue;
        }

        if n >= b_n {
            b_n = n;
            b_v = v;
            b_k = k;
        }
    }

    /* Nothing to use: no candidate missile was chosen, and b_n never goes
     * negative once initialized to zero (candidates only raise it). */
    if b_k < 0 {
        return None;
    }

    Some((b_n, (b_n, b_k, )))
}

/// Attempt to rest on the grid to allow the monster to approach me
/// (`borg_attack_aux_rest`). Make sure the monster does not have a ranged
/// attack and that I am inclined to attack him.
pub(super) fn borg_attack_aux_rest(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_rest_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (i, ))) = scored else {
        return 0;
    };

    /* Rest */
    borg_execute(&st.cmds, Command::Hold);
    let mut m = b"# Waiting for monster '".to_vec();
    m.extend_from_slice(crate::knowledge::race_name(st.kills.kills[i as usize].r_idx));
    m.extend_from_slice(b"' to approach.");
    borg_note_bytes(&st.log, &m);
    borg_record(&st.cmds, Record::Goal(GoalChange::Waiting(true)));

    /* All done */
    1
}

/// The score of `borg_attack_aux_rest` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_rest_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, ))> {
    /* don't wait twice in a row */
    /* this is only checked and reset here which means if something else is */
    /* done before trying an attack this won't get reset. While not perfect */
    /* that should be fine */
    /* (the donor tested this only while simulating; a performed choice
     * passed it) */
    if st.borg.goal.waiting {
        sc.events.push(FightEvent::ClearWaiting);
        return None;
    }

    let my_danger = danger_here(st, 1, false);

    /* Examine all the monsters */
    let mut i = 1;
    while i < i32::from(st.kills.nxt) {
        let kill = st.kills.kills[i as usize];

        let x9 = kill.pos.x;
        let y9 = kill.pos.y;

        let ok = 'check: {
            /* Skip dead monsters */
            if kill.r_idx == crate::borg_types::RaceIdx(0) {
                break 'check false;
            }

            /* "player ghosts" */
            if is_ghost(kill.r_idx) {
                break 'check false;
            }

            /* Distance components */
            let ax = if x9 > st.borg.c.x { x9 - st.borg.c.x } else { st.borg.c.x - x9 };
            let ay = if y9 > st.borg.c.y { y9 - st.borg.c.y } else { st.borg.c.y - y9 };

            /* Distance */
            let d = ax.max(ay);

            /* Minimal and maximal distance */
            if d != 2 {
                break 'check false;
            }

            /* Ranged Attacks, don't rest. */
            if kill.ranged_attack != 0 {
                break 'check false;
            }

            /* Skip the sleeping ones */
            if !kill.awake {
                break 'check false;
            }

            /* need to have seen it recently */
            if borg_timer(&st.borg, kill.when) > 10 {
                break 'check false;
            }

            /* Skip monsters that dont chase */
            if rf(kill.r_idx, RF_NEVER_MOVE) {
                break 'check false;
            }

            /* Monster better not be faster than me */
            if i32::from(kill.speed) - tr(&st.borg, BI_SPEED) >= 5 {
                break 'check false;
            }

            /* Monster can't have a status that prevents approach */
            if kill.afraid || kill.confused || kill.stunned {
                break 'check false;
            }

            /* Should be flowing towards the monster */
            if st.borg.goal.type_0 != GOAL_KILL || i32::from(st.work.get().queue_first.0) != kill.pos.y {
                break 'check false;
            }

            /* Cant have an obstacle between us */
            if !borg_los(&st.cave, &st.game, st.borg.c, kill.pos) {
                break 'check false;
            }

            /* Might be a little dangerous to just wait here */
            if my_danger > tr(&st.borg, BI_CURHP) {
                break 'check false;
            }

            true
        };
        if ok {
            break;
        }
        i += 1;
    }

    /* Not a good idea */
    if i >= i32::from(st.kills.nxt) {
        return None;
    }

    /* Return some value for this rest */
    Some((1, (i, )))
}

/// Simulate/Apply the optimal result of throwing an object
/// (`borg_attack_aux_object`).
///
/// First choose the "best" object to throw, then check targets.
///
/// C has no `return` at the end (after the keys): the value of a real
/// call is whatever is left in the return register, but no caller uses
/// it (`borg_attack` ignores the result of the real call; so did the
/// munchkin attacks, removed with the mode in borg-rs#60).
/// Rust returns `b_n`, as the c2rust translation did.
pub(super) fn borg_attack_aux_object(st: &BorgState) -> i32 {
    let mut sc = FightScratch::performing(st);
    let scored = borg_attack_aux_object_score(st, &mut sc);
    sc.end_performing(st);
    let Some((_, (b_k, b_n, ))) = scored else {
        return 0;
    };

    /* Do it */
    let mut m = b"# Throwing painful object '".to_vec();
    m.extend_from_slice(&desc(&st.items.items[b_k as usize]));
    m.push(b'\'');
    borg_note_bytes(&st.log, &m);

    /* Fire */
    /* Use the object */
    borg_execute(&st.cmds, Command::Throw(Slot(b_k)));

    /* Use target */
    borg_execute(&st.cmds, Command::UseTarget);

    /* Set our shooting flag */
    borg_record(&st.cmds, Record::SuccessfulTarget(-2));

    /* Value */
    b_n
}

/// The score of `borg_attack_aux_object` (Track O, O3): the donor's simulation of it,
/// with the locals its act part reads. `None` where the donor returned 0.
pub(super) fn borg_attack_aux_object_score(st: &BorgState, sc: &mut FightScratch) -> Option<(i32, (i32, i32, ))> {
    // The shopping supply estimate is needed only for a throwable flask
    // while a fuel-burning lantern is worn. It is independent of the return
    // policy and reused within this evaluation.
    let mut supply_journey: Option<crate::borg_town_utility::Journey> = None;
    let mut b_k: i32 = -1;
    let mut b_d: i32 = -1;

    /* Scan the pack */
    for k in 0..i32::from(crate::knowledge::z_info().pack_size) {
        let item = st.items.items[k as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip my spell/prayer book */
        if st.game.can_browse(crate::borg_types::KindIdx(item.kind as u16)) {
            continue;
        }

        /* Skip "equipment" items (not ammo) */
        if borg_wield_slot(&item).is_some() {
            continue;
        }

        /* Determine average damage from object */
        let kind = crate::knowledge::kind(crate::borg_types::KindIdx(item.kind as u16));
        let d = kind.dd * (kind.ds + 1) / 2;

        /* Skip things that are worth money unless they do a lot of damage */
        if item.value > 100 && d < 5 {
            continue;
        }

        /* Skip useless stuff */
        if d <= 0 {
            continue;
        }

        /* Save Heals and cool stuff */
        if u32::from(item.tval) == TV_POTION {
            continue;
        }

        /* Save last flasks for fuel, if needed */
        if u32::from(item.tval) == TV_FLASK {
            let light = st.items.items[(crate::borg_item::inven_wield() + 5) as usize];
            let lantern = u32::from(light.tval) == crate::headers::list_tvals_h::TV_LIGHT
                && i32::from(light.sval) == st.item_val.sv_light_lantern
                && !crate::knowledge::flag_has(&light.flags, crate::headers::list_object_flags_h::OF_NO_FUEL as i32);
            let policy = st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
            let reserve = if policy && lantern {
                let journey = supply_journey.get_or_insert_with(||
                    crate::borg_town_utility::Journey::of(st));
                ((journey.turns - i64::from(light.timeout)).max(0) as u64)
                    .div_ceil(i64::from(item.pval).max(1) as u64) as i32
            } else { 0 };
            if oil_reserved(policy, reserve, tr(&st.borg, BI_AFUEL), st.borg.near.unique != 0) { continue; }
        }

        /* Dont throw wands or rods */
        if u32::from(item.tval) == TV_WAND || u32::from(item.tval) == TV_ROD {
            continue;
        }

        /* Ignore worse damage */
        if b_k >= 0 && d <= b_d {
            continue;
        }

        /* Track */
        b_k = k;
        b_d = d;

        /* (C also computes a throwing range here, `b_r`, which is never
         * used; it only reads `adj_str_blow`) */
        let _ = crate::knowledge::adj_str_blow(tr(&st.borg, BI_STR_INDEX) as usize);
    }

    /* Nothing to use */
    if b_k < 0 {
        return None;
    }

    /* No firing while blind, confused, or hallucinating */
    if cant_aim(&st.borg) {
        return None;
    }

    /* Choose optimal location */
    let power = 6 + 2 * tr(&st.borg, BI_AMMO_POWER);
    let b_n = borg_launch_bolt_score(st, sc, 0, b_d, BORG_ATTACK_ARROW as i32, power, b_k);

    Some((b_n, (b_k, b_n, )))
}

/// The experimental supply model may stock oil for throwing with a torch.
/// Preserve the control's gate; reserve fuel only for a fuel-burning lantern
/// under the new policy. The unique-fight emergency exception stays intact.
pub(super) fn oil_reserved(capability_policy: bool, required: i32, fuel: i32, unique: bool) -> bool {
    !unique && fuel <= if capability_policy { required } else { 1 } && (!capability_policy || required > 0)
}
