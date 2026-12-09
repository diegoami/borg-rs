//! Buying useful wares in a shop or from the home.
//!
//! Moved from `borg_store_buy.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// Step 3 -- buy "useful" things from a shop (to be used)
/// (`borg_think_shop_buy_useful`).
pub fn borg_think_shop_buy_useful(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(&Means::of(st));

    /* Require one empty slot */
    let Some(hole) = hole else {
        return false;
    };

    /* Already have a target 9-4-05*/
    if st.borg.goal.ware.is_some() {
        return false;
    }

    // Post-M10 family variant: only an explicitly selected reserve410 changes
    // this decision. `current` goes straight to the v10 valuation below.
    if reserve410_unmet(st) {
        return borg_buy_reserve410(st);
    }
    if buy_identify_enabled(&st.borg, &st.core) && borg_buy_identify(st) {
        return true;
    }

    {
        let mut tr = crate::borg_trait::Trials::new(st);
        let r = borg_think_shop_buy_useful_in(st, &mut tr, hole);
        tr.finish(st);
        r
    }
}

/// `borg_think_shop_buy_useful` on a sequence of trials (Track O, O4; see
/// `Trials`), from its valuation on.
pub(super) fn borg_think_shop_buy_useful_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, hole: crate::borg_types::Slot) -> bool {
    let hole = hole.0;
    let mut b_k: i32 = -1;
    let mut b_n: i32 = -1;
    let mut b_c: i32 = 0;

    let mut fix = false;

    /* Extract the "power" */
    let mut b_p: i32 = st.borg.power;

    /* Check the shops */
    for k in 0..(store_max() - 1) {
        /* If I am bad shape up, only see certain stores */
        if (tr.view(st).borg.tr(BI_LIGHT) == 0 || tr.view(st).borg.tr(BI_FOOD) == 0)
            && k != 0
            && k != BORG_HOME as i32
            /* (the stock Borg has no exception for the Alchemist, 0087/0090, #502) */
            && (cfg!(feature = "vanilla-angband") || !(tr.view(st).borg.tr(BI_FOOD) == 0 && k == 4))
        {
            continue;
        }
        /* Cures for poison and cuts are sold in the Alchemy shop; the stock
         * Borg looks in shop 3 (0087, #502) */
        if (tr.view(st).borg.tr(BI_ISCUT) != 0 || tr.view(st).borg.tr(BI_ISPOISONED) != 0) && k != if cfg!(feature = "vanilla-angband") { 3 } else { 4 } {
            continue;
        }

        /* Scan the wares */
        for n in 0..store_inven_max() {
            /* Skip empty items */
            if ware(&st.store, k, n).iqty == 0 {
                continue;
            }

            /* Skip "bad" buys */
            if !borg_good_buy_in(st, tr, k, n) {
                continue;
            }

            /* Attempting to scum money, don't buy other stuff unless it is our
             * home or food-store */
            if st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] != 0
                && (k != st.buy.money_scum_who || n != st.buy.money_scum_ware)
            {
                continue;
            }

            /* Require "sufficient" cash */
            if tr.view(st).borg.tr(BI_GOLD) < ware(&st.store, k, n).cost {
                continue;
            }

            let tval = u32::from(ware(&st.store, k, n).tval);
            let sval = i32::from(ware(&st.store, k, n).sval);

            /* Special check for 'immediate shopping' */
            /* (the stock Borg's test: neither a scroll nor Satisfy Hunger, 0090, #502) */
            if tr.view(st).borg.tr(BI_FOOD) == 0
                && tval != TV_FOOD
                && (if cfg!(feature = "vanilla-angband") {
                    tval != TV_SCROLL && sval != st.item_val.sv_scroll_satisfy_hunger
                } else {
                    !(tval == TV_SCROLL && sval == st.item_val.sv_scroll_satisfy_hunger)
                })
            {
                continue;
            }

            /* Don't fill up on attack wands, its ok to buy a few */
            if tval == TV_WAND
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud)
                && tr.view(st).borg.tr(BI_GOOD_W_CHG) > 40
            {
                continue;
            }

            /* These wands are not useful later on, we need beefier attacks */
            if tval == TV_WAND
                && (sval == st.item_val.sv_wand_magic_missile
                    || sval == st.item_val.sv_wand_stinking_cloud)
                && tr.view(st).borg.tr(BI_MAXCLEVEL) > 30
            {
                continue;
            }

            /* Save the number to trade */
            let qty = min_quantity_as(&st.store, &tr.view(st), k, n);

            /* Remove one item from shop (sometimes) */
            sub_iqty(&mut ware_mut(st, k, n).iqty, qty);

            let mut slot: Option<crate::borg_types::Slot> = None;

            /* require two empty slots to buy things to wield */
            if (hole + 1) < pack_slots_as( &tr.view(st)) {
                /* Obtain "slot" */
                slot = borg_wield_slot(ware(&st.store, k, n));

                /* XXX what if the item is a ring?  we have 2 ring slots --- copy it
                 * from the Home code */

                /* special cases for buying torches */
                if tval == TV_LIGHT && sval == st.item_val.sv_light_torch {
                    let light = &tr.items[inven_light() as usize];

                    /* the borg will not replace his Brightness Torch with a plain one,
                     * so it ends up not buying any torches.  Force plain torches for
                     * purchase to be seen as fuel only
                     */
                    if crate::knowledge::flag_has(&light.flags, OF_BURNS_OUT as i32) {
                        slot = None;
                    }

                    /* the borg will buy torches to replace a lantern when he should
                     *  just refuel the lantern.  Again, make the torches just go to
                     *  inventory rather than equipment.
                     */
                    if i32::from(light.sval) == st.item_val.sv_light_lantern
                        && crate::knowledge::flag_has(&light.flags, OF_TAKES_FUEL as i32)
                    {
                        slot = None;
                    }
                }

                /* Hack, we keep diggers as a back-up, not to
                 * replace our current weapon
                 */
                if tval == TV_DIGGING {
                    slot = None;
                }
            }

            let p: i32;

            /* Consider new equipment */
            if let Some(crate::borg_types::Slot(slot)) = slot {
                /* Move equipment into inventory */
                tr_from_safe(&st.items, tr, hole, slot);

                /* Move new item into equipment */
                tr_from_safe_ware(&st.store, tr, slot, k, n);

                /* Only a single item */
                tr_item(tr, slot).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                tr.notice(st, true);

                /* Evaluate the inventory */
                p = tr.power(st);

                /* Restore old item */
                tr_from_safe(&st.items, tr, slot, slot);

                /* restore the hole */
                tr_item(tr, hole).iqty = 0;
            }
            /* Consider new inventory */
            else {
                /* Move new item into inventory */
                tr_from_safe_ware(&st.store, tr, hole, k, n);

                /* Only a single item */
                tr_item(tr, hole).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                tr.notice(st, true);

                /* Evaluate the equipment */
                p = tr.power(st);
            }

            /* Restore hole */
            tr_item(tr, hole).iqty = 0;

            /* Restore shop item */
            restore_ware(st, k, n);

            /* Obtain the "cost" of the item */
            let c = ware(&st.store, k, n).cost.wrapping_mul(qty);

            /* Ignore "bad" purchases */
            if p <= b_p {
                continue;
            }

            /* Ignore "expensive" purchases */
            if (p == b_p) && (c >= b_c) {
                continue;
            }

            /* Save the item and cost */
            b_k = k;
            b_n = n;
            b_p = p;
            b_c = c;
        }
    }

    /* Examine the inventory */
    if fix {
        tr.end(st);
    }

    /* Buy something */
    if (b_k >= 0) && (b_n >= 0) {
        /* Visit that shop */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(b_k as u8)));

        /* Buy that item */
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(b_n as u8)));

        /* Success */
        return true;
    }

    /* Nope */
    false
}

/// Step 4 -- buy "useful" things from the home (to be used)
/// (`borg_think_home_buy_useful`).
pub fn borg_think_home_buy_useful(st: &mut BorgState) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = borg_think_home_buy_useful_in(st, &mut tr);
    tr.finish(st);
    r
}

/// `borg_think_home_buy_useful` on a sequence of trials (Track O, O4; see `Trials`).
pub(super) fn borg_think_home_buy_useful_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials) -> bool {
    let home = BORG_HOME as i32;
    let mut b_n: i32 = -1;
    // these keep their values from one ware to the next, as in C
    let mut charge_each: i32 = 0;
    let mut p_left: i32 = 0;
    let mut p_right: i32 = 0;

    let mut fix = false;

    /* Extract the "power" */
    let mut b_p: i32 = st.borg.power;

    /* Scan the home */
    for n in 0..store_inven_max() {
        /* Skip empty items */
        if ware(&st.store, home, n).iqty == 0 {
            continue;
        }

        let tval = ware(&st.store, home, n).tval;
        let sval = ware(&st.store, home, n).sval;

        /* Skip it if I just sold it */
        let mut skip_it = false;
        let mut i = 0;
        while i < st.store_sell.sold_item_num {
            let (s_tval, s_sval, _) = crate::borg_store_sell::sold_item(&st.store_sell, i as usize);
            if s_tval == i32::from(tval) && s_sval == i32::from(sval) {
                if st.core.cfg[BORG_VERBOSE as usize] != 0 {
                    let w = *ware(&st.store, home, n);
                    note_desc(&st.log, "# Choosing not to buy back '", &w, "' from home.");
                }
                skip_it = true;
            }
            i += 1;
        }
        if skip_it {
            continue;
        }

        /* Reset the 'hole' in case it was changed by the last stacked item.*/
        let Some(crate::borg_types::Slot(mut hole)) = borg_first_empty_inventory_slot_as( &tr.view(st)) else {
            continue;
        };

        /* for wands and staffs adjust charges */
        if is_device(tval) {
            let w = ware(&st.store, home, n);
            charge_each = i32::from(w.pval) / i32::from(w.iqty);
        }

        /* Save the number */
        let qty = min_quantity_as(&st.store, &tr.view(st), home, n);

        /* Remove one item from shop (sometimes) */
        sub_iqty(&mut ware_mut(st, home, n).iqty, qty);

        /* for wands and staffs adjust charges */
        if is_device(tval) {
            let w = ware_mut(st, home, n);
            w.pval = (i32::from(w.pval) - qty * charge_each) as i16;
        }

        /* Obtain "slot" */
        let slot = borg_wield_slot(ware(&st.store, home, n));
        let stack = borg_slot_as( &tr.view(st), i32::from(tval), i32::from(sval));

        /* Consider new equipment-- Must check both ring slots */
        let mut p: i32 = 0;
        if let Some(crate::borg_types::Slot(slot)) = slot {
            /* Require two empty slots */
            if (hole + 1) >= pack_slots_as( &tr.view(st)) {
                /* Restore shop item; the stock Borg leaves it reduced
                 * (0093, #502) */
                if !cfg!(feature = "vanilla-angband") {
                    restore_ware(st, home, n);
                }
                continue;
            }

            /* Check Rings */
            if slot == inven_left() {
                /* First Check Left Hand */

                /* special curse check for left ring */
                if !tr.items[inven_left() as usize].one_ring {
                    /* Move equipment into inventory */
                    tr_from_safe(&st.items, tr, hole, slot);

                    /* Move new item into equipment */
                    tr_from_safe_ware(&st.store, tr, slot, home, n);

                    /* Only a single item */
                    tr_item(tr, slot).iqty = 1;

                    /* Fix later */
                    fix = true;

                    /* Examine the inventory */
                    tr.notice(st, true);

                    /* Evaluate the inventory */
                    p_left = tr.power(st);

                    /* Restore old item */
                    tr_from_safe(&st.items, tr, slot, slot);
                }

                /* Second Check Right Hand */
                /* special curse check for right ring */
                if !tr.items[inven_right() as usize].one_ring {
                    /* Move equipment into inventory */
                    tr_from_safe(&st.items, tr, hole, inven_right());

                    /* Move new item into equipment */
                    tr_from_safe_ware(&st.store, tr, inven_right(), home, n);

                    /* Only a single item */
                    tr_item(tr, inven_right()).iqty = qty as u8;

                    /* Fix later */
                    fix = true;

                    /* Examine the inventory */
                    tr.notice(st, true);

                    /* Evaluate the inventory */
                    p_right = tr.power(st);

                    /* Restore old item */
                    tr_from_safe(&st.items, tr, inven_right(), inven_right());
                }

                /* Is this ring better than one of mine? */
                p = if p_right < p_left { p_left } else { p_right };

                /* Restore hole */
                tr_from_safe(&st.items, tr, hole, hole);
            } else {
                /* non rings */

                /* Move equipment into inventory */
                tr_from_safe(&st.items, tr, hole, slot);

                /* Move new item into equipment */
                tr_from_safe_ware(&st.store, tr, slot, home, n);

                /* Only a single item */
                tr_item(tr, slot).iqty = qty as u8;

                /* Fix later */
                fix = true;

                /* Examine the inventory */
                tr.notice(st, true);

                /* Evaluate the inventory */
                p = tr.power(st);

                /* Restore old item */
                tr_from_safe(&st.items, tr, slot, slot);
            }
        }

        /* Consider new inventory.*/
        /* note, we may grab an equip able if, for example, we want to ID it */
        if p <= b_p {
            /* Restore hole if we are trying an item in inventory that didn't
             * work equipped */
            if slot.is_some() {
                tr_item(tr, hole).iqty = 0;
            }

            if let Some(crate::borg_types::Slot(stack)) = stack {
                hole = stack;
            }

            /* Require two empty slots */
            if stack.is_none() && (hole + 1) >= pack_slots_as( &tr.view(st)) {
                /* Restore shop item; the stock Borg leaves it reduced
                 * (0093, #502) */
                if !cfg!(feature = "vanilla-angband") {
                    restore_ware(st, home, n);
                }
                continue;
            }

            /* Move new item into inventory */
            tr_from_safe_ware(&st.store, tr, hole, home, n);

            /* Is this new item merging into an existing stack? */
            if stack.is_some() {
                /* Add a quantity to the stack */
                let safe_qty = i32::from(st.items.safe_items[hole as usize].iqty);
                tr_item(tr, hole).iqty = (safe_qty + qty) as u8;

                /* for wands and staffs adjust charges */
                if is_device(ware(&st.store, home, n).tval) {
                    let it = tr_item(tr, hole);
                    it.pval = (i32::from(it.pval) + qty * charge_each) as i16;
                }
            } else {
                /* Only a single item */
                tr_item(tr, hole).iqty = qty as u8;

                /* for wands and staffs adjust charges */
                if is_device(ware(&st.store, home, n).tval) {
                    tr_item(tr, hole).pval = (qty * charge_each) as i16;
                }
            }

            /* Fix later */
            fix = true;

            /* Examine the inventory */
            tr.notice(st, true);

            /* Evaluate the equipment */
            p = tr.power(st);
        }

        /* Restore hole */
        tr_from_safe(&st.items, tr, hole, hole);

        /* Restore shop item */
        restore_ware(st, home, n);

        /* Ignore "silly" purchases */
        if p <= b_p {
            continue;
        }

        /* Save the item and cost */
        b_n = n;
        b_p = p;
    }

    /* Examine the inventory */
    if fix {
        tr.end(st);
    }

    /* Buy something */
    if (b_n >= 0) && (b_p > st.borg.power) {
        /* Go to the home */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));

        /* Buy that item */
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(b_n as u8)));

        /* Success */
        return true;
    }

    /* Nope */
    false
}
