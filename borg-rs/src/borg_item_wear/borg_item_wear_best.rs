//! Wearing the best equipment: the order, one step at a time, the search.
//!
//! Moved from `borg_item_wear.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// Order of the slots (`borg_best_stuff_order`).
pub(super) fn borg_best_stuff_order(n: i32) -> u16 {
    let w = inven_wield();
    let slot = match n {
        0 => w + 1,  // INVEN_BOW
        1 => w,      // INVEN_WIELD
        2 => w + 6,  // INVEN_BODY
        3 => w + 7,  // INVEN_OUTER
        4 => w + 8,  // INVEN_ARM
        5 => w + 9,  // INVEN_HEAD
        6 => w + 10, // INVEN_HANDS
        7 => w + 11, // INVEN_FEET
        8 => w + 3,  // INVEN_LEFT
        9 => w + 2,  // INVEN_RIGHT
        10 => w + 5, // INVEN_LIGHT
        11 => w + 4, // INVEN_NECK
        _ => return NO_SLOT,
    };
    slot as u16
}

/// `z_info->equip_slots_max`
pub(super) fn equip_slots_max() -> usize {
    usize::from(crate::knowledge::z_info().equip_slots_max)
}

/// Take one step in wearing the optimized equipment
/// (`borg_one_step_wearing_best`). The `skipping` counter is set once,
/// before the loop (better-borg-c milestone7 patch 0075).
pub(super) fn borg_one_step_wearing_best(st: &mut BorgState, skip: i32) -> bool {
    let mut item_num: usize = 0;

    if st.borg.goal.best_item.is_empty() {
        return false;
    }

    /* skip some if there are issues with full inventory */
    let mut skipping = skip;

    /* find a change */
    loop {
        /* the stock Borg declares `skipping` inside the loop, so it starts
         * again at `skip` on every pass (0075, #502) */
        if cfg!(feature = "vanilla-angband") {
            skipping = skip;
        }
        let b = st.borg.goal.best_item[item_num];
        if b.tval != 0 || b.pval != 0 || b.sval != 0 {
            if skipping != 0 {
                item_num += 1;
                skipping -= 1;

                /* skipping the last item means we need to make room */
                /* before continuing */
                if item_num >= equip_slots_max() {
                    return false;
                }

                continue;
            }

            break;
        }

        item_num += 1;
        if item_num >= equip_slots_max() {
            st.borg.goal.clear_best();

            /* If we aren't skipping we have done our best optimization.  */
            /* if we are skipping and got to the end, we probably need */
            /*  to start over */
            if skip == 0 {
                st.borg.goal.set_do_best(false);
            }

            return false;
        }
    }

    /* Extract the slot */
    let slot = i32::from(borg_best_stuff_order(item_num as i32));
    let want = st.borg.goal.best_item[item_num];
    let matches = |item: &borg_item| {
        item.pval == want.pval && item.tval == want.tval && item.sval == want.sval
    };

    /* if the item is a home item to be worn, */
    /*  * drop any item you already have in the slot */
    /*  * if the slot is empty, pick up the item and mark */
    /*    as not in the home */
    /* if the item is not a home item to be worn, */
    /*      it is an inventory item.  */
    /*  * take off any item you already have in the slot */
    /*  * if the slot is empty, wear the item */
    /* NOTE that items need to be found again because they could have */
    /*   moved slots since other objects are being taken off and dropped */
    /*   into inventory and the home*/
    if want.home {
        /* if wearing an item in that slot, drop it */
        if st.items.items[slot as usize].iqty != 0 {
            /* if we can't drop an item into the home try the next change */
            if borg_home_full(&st.store) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            borg_execute(&st.cmds, Command::Drop);
            borg_execute(&st.cmds, Command::ChooseEquip { slot: Slot(slot), switch: true });
            return true;
        }

        /* if we can't get an item from the home, try the next change */
        if borg_inventory_full(&Means::of(st)) {
            return borg_one_step_wearing_best(st, skip + 1);
        }

        let n = usize::from(crate::knowledge::z_info().store_inven_max);
        for (i, &menu) in SHOP_MENU_ITEMS.iter().enumerate().take(n) {
            let item = &st.store.shops[BORG_HOME].ware[i];

            if !matches(item) {
                continue;
            }
            let qty = item.iqty;

            /* "Buy" the desired item from the home */
            borg_execute(&st.cmds, Command::ChooseWare(menu));
            borg_execute(&st.cmds, Command::Purchase);
            if qty > 1 {
                borg_execute(&st.cmds, Command::Accept);
            }

            st.borg.goal.best_mut(item_num as usize).home = false;
            return true;
        }
        crate::borg_think::borg_oops(st, "unable to find item in home");
    } else {
        /* if wearing an item in that slot, take it off */
        if st.items.items[slot as usize].iqty != 0 {
            /* take off an item because there is no room, try next */
            if borg_inventory_full(&Means::of(st)) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            borg_execute(&st.cmds, Command::TakeOff(Slot(slot)));
            return true;
        }
        /* (INVEN_TOTAL: the pack and the equipment) */
        for i in 0..quiver_start() {
            if !matches(&st.items.items[i as usize]) {
                continue;
            }
            borg_execute(&st.cmds, Command::Wear(Slot(i)));

            *st.borg.goal.best_mut(item_num as usize) = BorgBest::default();
            return true;
        }
        crate::borg_think::borg_oops(st, "unable to find item in inventory");
    }

    false
}

/// Helper of `borg_best_stuff` (`borg_best_stuff_aux`): try every usable
/// pack and home item in slot `n` of the order, then recurse. The items are
/// tried in a candidate inventory (`trial.items`); the live inventory is
/// not changed.
pub(super) fn borg_best_stuff_aux(
    st: &mut BorgState,
    trial: &mut BestTrial,
    n: i32,
    test: &mut [u16],
    best: &mut [u16],
    vp: &mut i32,
) {
    /* Extract the slot */
    let order = borg_best_stuff_order(n);

    /* All done */
    if order == NO_SLOT {
        let mut kit = Kit::effective(st, trial.last.as_ref());
        kit.items.clone_from(&trial.items);

        /* Examine */
        kit.notice(st, true);

        /* Evaluate */
        let p = kit.power(st);
        trial.last = Some(kit);

        /* Track best */
        if p > *vp {
            /* Save the results */
            let k = equip_slots_max();
            best[..k].copy_from_slice(&test[..k]);

            /* Use it */
            *vp = p;
        }

        /* Success */
        return;
    }
    let slot = i32::from(order);
    let nu = n as usize;

    /* Note the attempt */
    test[nu] = order;

    /* Evaluate the default item */
    borg_best_stuff_aux(st, trial, n + 1, test, best, vp);

    let pack_size = i32::from(crate::knowledge::z_info().pack_size);
    let total = pack_size + i32::from(crate::knowledge::z_info().store_inven_max);

    /* Try other possible object combination */
    for i in 0..total {
        let in_pack = i < pack_size;
        /* the test list entry: pack index, or home index + 100 */
        let mark = if in_pack { i } else { (i - pack_size) + 100 };
        {
            let item = if in_pack {
                &trial.items[i as usize]
            } else {
                &st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
            };

            /* Skip empty items */
            if item.iqty == 0 {
                continue;
            }

            /* Require aware */
            if !item.aware {
                continue;
            }

            /* Ignore "worthless" items */
            if item.value == 0 {
                continue;
            }

            /* Skip it if it is not decursable */
            if item.cursed && !item.uncursable {
                continue;
            }

            /* Do not wear not *idd* artifacts */
            if randarts(&st.game) && item.art_idx != crate::borg_types::ArtIdx::NONE && !item.ident {
                continue;
            }

            /* Make sure it goes in this slot, special consideration for checking
             * rings */
            let ws = borg_wield_slot(item).map(|s| s.0);
            if !((ws == Some(slot)) || (slot == inven_right() && ws == Some(inven_left()))) {
                continue;
            }
        }

        /* don't test the same item in both ring slots; the left ring is
         * chosen first, so only the right ring needs the check */
        if slot == inven_right() && i32::from(test[nu - 1]) == mark {
            continue;
        }
        /* the stock Borg also checks the left ring against the right
         * ring's slot, which still holds the last choice (0113, #502) */
        if cfg!(feature = "vanilla-angband") && slot == inven_left() && i32::from(test[nu + 1]) == mark {
            continue;
        }

        /* Make sure that slot does not have an item that can't be removed */
        if trial.items[slot as usize].one_ring {
            continue;
        }

        /* Wear the new item (what the slot held goes back after the trial) */
        let worn = trial.items[slot as usize];
        trial.items[slot as usize] = if in_pack {
            trial.items[i as usize]
        } else {
            st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
        };

        /* Note the attempt */
        /* if in home, note by adding 100 to item number. */
        test[nu] = mark as u16;

        /* Use recursion to test other slot changes */
        borg_best_stuff_aux(st, trial, n + 1, test, best, vp);

        /* Restore equipment */
        trial.items[slot as usize] = worn;
    }
}

/// Attempt to instantiate the *best* possible equipment
/// (`borg_best_stuff`): out of everything worn, in the pack and in the
/// home. Only at home, once per trip to town; the changes are then made
/// one step at a time.
pub fn borg_best_stuff(st: &mut BorgState) -> bool {
    /* only do this at home */
    if i32::from(st.think.shop_num) != BORG_HOME as i32 {
        return false;
    }

    /* if we don't need to do "best", check if we need to process the list */
    if !st.borg.goal.do_best {
        return borg_one_step_wearing_best(st, 0);
    }

    /* must have a free inventory slot and a free home slot */
    if borg_home_full(&st.store) || borg_inventory_full(&Means::of(st)) {
        return false;
    }

    /* only do this once per trip to town */
    if !st.borg.goal.do_best {
        return false;
    }

    let esm = equip_slots_max();
    let mut best = vec![NO_SLOT; esm];
    let mut test = vec![NO_SLOT; esm];

    /* Evaluate the inventory */
    let mut value = st.borg.power;

    /* Determine the best possible equipment */
    let mut trial = BestTrial { items: st.items.items.clone(), last: None };
    borg_best_stuff_aux(st, &mut trial, 0, &mut test, &mut best, &mut value);

    /* Restore bonuses: the search left the live records as they were (the
     * donor's restoring notice recomputed them from the live inventory) */
    crate::borg_trait::end_trials(st, &mut trial.last, "best_stuff restore");

    /* convert the list into a list of items we can find even if they */
    /* change locations due to picking up and dropping items */
    /* Make first change. */
    st.borg.goal.set_best_list(vec![BorgBest::default(); esm]);
    let mut found = false;
    for (k, &i) in best.iter().enumerate() {
        /* Get choice: i */

        /* Ignore non-changes */
        if i == borg_best_stuff_order(k as i32) || NO_SLOT == i {
            continue;
        }

        found = true;
        let item = if i < 100 {
            &st.items.items[usize::from(i)]
        } else {
            st.borg.goal.best_mut(k as usize).home = true;
            &st.store.shops[BORG_HOME].ware[usize::from(i - 100)]
        };

        /* hopefully this is enough to get a unique item */
        let (tval, pval, sval) = (item.tval, item.pval, item.sval);
        let b = st.borg.goal.best_mut(k);
        b.tval = tval;
        b.pval = pval;
        b.sval = sval;
    }
    /* if we didn't change anything, clear out the changes */
    if !found {
        st.borg.goal.clear_best();
    }

    /* we have done our best optimization.  */
    st.borg.goal.set_do_best(false);

    /* if we are being super chatty, spit out the new list of best */
    if st.cfg(BORG_VERBOSE) != 0 {
        if found {
            for &b in &best {
                let item = if b >= 100 {
                    st.store.shops[BORG_HOME].ware[usize::from(b - 100)]
                } else {
                    st.items.items[usize::from(b)]
                };
                note_desc(&st.log, "new best: ", &item, "");
            }
        } else {
            borg_note(&st.log, "new best: no changes");
        }
    }

    borg_one_step_wearing_best(st, 0)
}
