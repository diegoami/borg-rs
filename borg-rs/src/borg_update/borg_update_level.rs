//! A new level and the time on the old one.
//!
//! Moved from `borg_update.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use super::*;

/// The level changed: reset the clocks, goals, lists and the map.
pub(super) fn new_level(st: &mut BorgState) {
    let b = &mut st.borg;
    // Restart the clock
    b.time.level = b.time.now;
    b.time.morgoth = 0;
    b.time.antisummon = 0;

    // When leaving town, reset the town clock
    if b.status.old_depth == 0 {
        b.time.town = b.time.now;
    }

    // reset our anti-bounce count
    b.antibounce_count = 1;

    // reset our vault/unique check
    b.status.vault = false;
    b.mon.unique = 0;
    b.mon.scary = false;

    // reset our breeder flag
    b.near.breeder = false;

    // reset our need to see inviso clock
    b.need_see_invis = 0;

    // reset our 'shoot in the dark' flag
    st.fight_attack.successful_target = 0;

    // New danger thresh-hold
    st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;

    // Wipe the danger
    st.work.get_mut().wipe = true;

    // Clear our bought/sold flags
    st.store_sell.sold_item_num = 0;
    st.store_sell.sold_item_nxt = 1;
    st.buy.bought_item_nxt = 1;
    st.buy.bought_item_num = 0;
    for i in 0..10 {
        st.store_sell.sold_item_tval[i] = 0;
        st.store_sell.sold_item_sval[i] = 0;
        st.store_sell.sold_item_pval[i] = 0;
        st.store_sell.sold_item_store[i] = 0;
        st.buy.bought_item_tval[i] = 0;
        st.buy.bought_item_sval[i] = 0;
        st.buy.bought_item_pval[i] = 0;
        st.buy.bought_item_store[i] = 0;
    }

    // Update some stuff
    st.update.do_update_view = true;
    st.update.do_update_lite = true;

    // Examine the world
    st.think.do_spell = true;

    // Enable some functions
    st.inventory.do_crush_junk = true;

    // Mega-Hack -- Clear "call lite", "wizard lite", "detect traps",
    // "detect doors", "detect walls", DETECT_EVIL and "detect obj" stamps
    let t = &mut st.borg.time;
    t.call_light = 0;
    t.wizard_light = 0;
    t.detect_traps = 0;
    t.detect_doors = 0;
    t.detect_walls = 0;
    t.detect_evil = 0;
    t.detect_obj = 0;

    // Clear "panel" flags
    for y in 0..st.borg.panels.y {
        for x in 0..st.borg.panels.x {
            st.update.set_detect(Detect::Wall, loc { y: y, x: x }, false);
            st.update.set_detect(Detect::Trap, loc { y: y, x: x }, false);
            st.update.set_detect(Detect::Door, loc { y: y, x: x }, false);
            st.update.set_detect(Detect::Evil, loc { y: y, x: x }, false);
            // the stock Borg leaves the object flags as they were (0046)
            if !cfg!(feature = "vanilla-angband") {
                st.update.set_detect(Detect::Obj, loc { y: y, x: x }, false);
            }
        }
    }

    // Clear "fear"
    let max_x = (AUTO_MAX_X / 11) + 1;
    let max_y = (AUTO_MAX_Y / 11) + 1;
    for y in 0..max_y {
        for x in 0..max_x {
            st.danger.fear_region[idx(y)][idx(x)] = 0;
        }
    }

    // Remove regional fear from monsters, it gets added back in later.
    for y in 0..AUTO_MAX_Y {
        for x in 0..AUTO_MAX_X {
            st.danger.fear_monsters[idx(y)][idx(x)] = 0;
        }
    }

    let b = &mut st.borg;
    // No goal yet
    b.goal.forget();

    // Clear "shop" goals
    b.goal.choose_item(None);
    b.goal.choose_ware(None);
    b.goal.visit_shop(None);

    // Do not use any stairs
    b.stair_more = false;
    b.time.flee_less = 0;
    b.time.flee_more = 0;
    b.stair_less = false;

    // Cannot rise past town
    if b.tr(BI_CDEPTH) == 0 {
        b.goal.set_rising(false);
    }

    // Assume not leaving the level
    b.goal.set_leaving(false);

    // Assume not fleeing the level
    b.goal.set_fleeing(false);

    // Assume not ignoring monsters
    b.goal.set_ignoring(false);

    // clear stuff feeling - danger feeling is automatic
    st.think_dungeon.feeling_stuff = 0;

    // clear our best shopping spree when entering town
    if st.borg.tr(BI_CDEPTH) == 0 {
        st.borg.goal.clear_best();
    }

    // Assume not fleeing the level
    if st.borg.tr(BI_CDEPTH) == 0 {
        st.borg.goal.set_fleeing_to_town(false);
    }
    if st.borg.tr(BI_CDEPTH) >= 2 {
        st.borg.goal.set_fleeing_to_town(false);
    }

    // No known stairs, glyph, steps, doors, veins
    st.stairs.less.num = 0;
    st.stairs.more.num = 0;
    st.glyph.track.num = 0;
    st.flow.track_step.num = 0;
    st.flow.track_door.num = 0;
    st.flow.track_closed.num = 0;
    st.flow_misc.track_vein.num = 0;

    // No artifacts swapping in and out
    st.wear.track_worn_num = 0;

    // No objects here
    st.takes.cnt = 0;
    st.takes.nxt = 1;

    // Forget old objects
    st.takes.takes[..256].fill(BorgTake::default());

    // No monsters here
    st.kills.cnt = 0;
    st.kills.nxt = 1;

    // Hack- Assume that Morgoth is on Level 100 unless we know he is dead
    st.borg.near.morgoth = false;
    if (st.borg.tr(BI_CDEPTH) >= 100 && st.borg.tr(BI_KING) == 0)
        || st.borg.mon.unique == st.borg.id.morgoth
    {
        // We assume Morgoth is on this level
        st.borg.near.morgoth = true;

        // Must build a new sea of runes
        st.glyph.needs_new_sea = true;
    }

    // Reset nasties to 0
    for i in 0..usize::from(st.kills.nasties_num) {
        st.kills.nasties_count[i] = 0;

        // Assume there are some Hounds on the Level
        if st.kills.nasties[i] == b'Z' {
            st.kills.nasties_count[i] = 25;
        }
    }

    // Forget old monsters
    st.kills.kills[..256].fill(BorgKill::BLANK);

    // Forget race counters
    let r_max = usize::from(crate::knowledge::z_info().r_max);
    st.kills.race_count[..r_max].fill(0);

    // Rarely, a Unique can die off screen and the borg will miss it. This
    // check will cheat to see if uniques are dead.
    count_live_uniques(st);

    // Forget the map
    borg_forget_map(st);
}

/// Clear the unique counters and count the live uniques, keeping the
/// depths of the shallowest three (the `borg_prepared` numbers).
///
/// The fourth unique found is stored unsorted, and later ones are only
/// sorted in when they are shallower than the third (C bug 46).
pub(super) fn count_live_uniques(st: &mut BorgState) {
    // Clear our Uniques vars
    st.prepared.numb_live_unique = 0;
    st.prepared.first_living_unique = crate::borg_types::RaceIdx(0);
    st.prepared.depth_hunted_unique = 0;
    let mut unique_depths = [0i32; 4];

    // Extract dead uniques and set some Prep code numbers
    let r_max = i32::from(crate::knowledge::z_info().r_max);
    let mut u_i: u32 = 1;
    while u_i < (r_max - 1) as u32 {
        let u = u_i as usize;
        u_i += 1;
        let r = crate::knowledge::race(crate::borg_types::RaceIdx(u as u16));

        // Skip non-monsters
        if r.name.is_none() {
            continue;
        }

        // Skip non-uniques
        if !crate::knowledge::race_flag_has(crate::borg_types::RaceIdx(u as u16), RF_UNIQUE) {
            continue;
        }

        // Mega-Hack -- Access "dead unique" list
        if engine::race_max_num(u) == 0 {
            st.kills.race_death[u] = 1;
        }

        // If any have been killed it is not a live unique
        if st.kills.race_death[u] != 0 {
            continue;
        }

        // skip certain questor or seasonal Monsters
        if crate::knowledge::race_flag_has(crate::borg_types::RaceIdx(u as u16), RF_QUESTOR) || crate::knowledge::race_flag_has(crate::borg_types::RaceIdx(u as u16), RF_SEASONAL) {
            continue;
        }

        // skip things that are just a shape of a different entry
        if r.rarity == 0 {
            continue;
        }

        // Keep track of the three shallowest uniques; they might not be in
        // depth order
        let p = &mut st.prepared;
        if p.numb_live_unique < 4 {
            // track the depth of the three shallowest live uniques
            unique_depths[idx(p.numb_live_unique)] = r.level;

            p.numb_live_unique += 1;

            // this is the first living unique
            if p.numb_live_unique == 1 {
                p.first_living_unique = crate::borg_types::RaceIdx(u as u16);
            }

            // sort the top 3
            if p.numb_live_unique == 3 {
                unique_depths[..3].sort_unstable();
            }
        } else {
            p.numb_live_unique += 1;

            // sort this in to only keep top (lowest) 3
            if r.level < unique_depths[2] {
                unique_depths[3] = r.level;
                unique_depths.sort_unstable();
            }
        }
    }

    // slight cheat here since we know if there is less than 3 live uniques
    // the deepest one is likely to be morgoth and if there is 3 or more we
    // have sorted the list
    let p = &mut st.prepared;
    if p.numb_live_unique >= 3 {
        p.depth_hunted_unique = unique_depths[2];
    } else if p.numb_live_unique != 0 {
        p.depth_hunted_unique = unique_depths[idx(p.numb_live_unique - 1)];
    } else {
        p.depth_hunted_unique = 127;
    }
}

/// Still on the same level: count down the timers, guess where Morgoth
/// is, check the resistances, let the fear decay and notice a panel
/// change.
pub(super) fn old_level(st: &mut BorgState) {
    // reduce Resistance count. NOTE: do not reduce below 1. That is done
    // when the spell is cast.
    if st.borg.resistance >= 1 {
        let r = st.traits.game_ratio;
        st.borg.resistance = (i32::from(st.borg.resistance) - i32::from(r)) as i16;
    }

    // reduce the No-resting-because-I-just-did-a-prep-spell
    if st.borg.no_rest_prep >= 1 {
        let r = st.traits.game_ratio;
        st.borg.no_rest_prep -= i32::from(r);
    }

    // Count down to blast off
    if st.borg.goal.recalling >= 1 {
        let r = st.traits.game_ratio;
        st.borg.goal.count_down_recall(i32::from(r));

        // dont let it get to 0 or borg will recast the spell
        if st.borg.goal.recalling <= 0 {
            st.borg.goal.recall_in(1);
        }
    }

    // when we need to cast this spell again
    if st.borg.see_inv >= 1 {
        let r = st.traits.game_ratio;
        st.borg.see_inv = (i32::from(st.borg.see_inv) - i32::from(r)) as i16;
    }

    // Hack- Assume that Morgoth is on Level 100
    st.borg.near.morgoth = false;
    if (st.borg.tr(BI_CDEPTH) >= 100 && st.borg.tr(BI_KING) == 0)
        || st.borg.mon.unique == st.borg.id.morgoth
    {
        // We assume Morgoth is on this level
        st.borg.near.morgoth = true;
    }

    // If been sitting on level 100 for a long time and Morgoth is a no
    // show, or was here but has not been around in a very long time, then
    // assume he is not here so borg can continue to explore the dungeon.
    if st.borg.near.morgoth && borg_timer(&st.borg, st.borg.time.level) >= 500 {
        // Morgoth is a no show
        if st.borg.mon.unique != st.borg.id.morgoth {
            st.borg.near.morgoth = false;
        }

        // Morgoth has not been seen in a long time
        if st.borg.mon.unique == st.borg.id.morgoth && borg_timer(&st.borg, st.borg.time.morgoth) > 500 {
            let t = borg_timer(&st.borg, st.borg.time.morgoth);
            borg_note(&st.log,
                &format!("# Morgoth has not been seen in {t} turns.  Going to hunt him."),
            );
            st.borg.near.morgoth = false;
        }

        // Morgoth has not been seen in a very long time
        if borg_timer(&st.borg, st.borg.time.morgoth) > 2500 {
            let t = borg_timer(&st.borg, st.borg.time.morgoth);
            borg_note(&st.log,
                &format!("# Morgoth has not been seen in {t} turns.  No show."),
            );
            st.borg.mon.unique = 0;
        }
    }

    // Slight Cheat for the borg. He would like to keep an eye on the
    // Resist All spell: if all resistances are on, give himself the flag,
    // but not if the flag is already on.
    let tm = st.borg.temp;
    if st.borg.resistance <= 0
        && tm.res_fire
        && tm.res_elec
        && tm.res_cold
        && tm.res_acid
        && tm.res_pois
    {
        // Set the flag on with some average count
        st.borg.resistance = 20000;
    }

    // Slight safety check for borg to make sure he really does resist all
    // if he thinks he does.
    if st.borg.resistance >= 1
        && i32::from(tm.res_fire)
            + i32::from(tm.res_elec)
            + i32::from(tm.res_cold)
            + i32::from(tm.res_acid)
            + i32::from(tm.res_pois)
            != 5
    {
        st.borg.resistance = 0;
    }

    // Reduce fear over time every 10 steps
    if st.borg.time.now % 10 == 0 {
        let max_x = (AUTO_MAX_X / 11) + 1;
        let max_y = (AUTO_MAX_Y / 11) + 1;

        for y in 0..max_y {
            for x in 0..max_x {
                let f = &mut st.danger.fear_region[idx(y)][idx(x)];
                if *f != 0 {
                    *f -= 1;
                }
            }
        }
    }

    // Remove regional fear from monsters, it gets added back in later.
    for y in 0..AUTO_MAX_Y {
        for x in 0..AUTO_MAX_X {
            st.danger.fear_monsters[idx(y)][idx(x)] = 0;
        }
    }

    // Handle changing map panel
    if st.update.o_w_x != st.core.w_x || st.update.o_w_y != st.core.w_y {
        // Forget the previous map panel
        let mut dy = 0;
        while dy < screen_hgt(&st.game) {
            let mut dx = 0;
            while dx < screen_wid(&st.game) {
                // Access the actual location
                let x = st.update.o_w_x + dx;
                let y = st.update.o_w_y + dy;
                dx += 1;

                if y >= AUTO_MAX_Y || x >= AUTO_MAX_X {
                    continue;
                }

                // Clear the "okay" field
                st.cave.grid_mut(loc { x: x, y: y }).info &= !BORG_OKAY;
            }
            dy += 1;
        }

        // reset the anti-bounce count to avoid a repeated motion bug
        st.borg.antibounce_count = 1;
    }
}
