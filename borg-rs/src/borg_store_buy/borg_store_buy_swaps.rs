//! Taking swap weapons and armour from the home.
//!
//! Moved from `borg_store_buy.rs` (Track O2, O14), no body changed.

use super::*;

/// `swaps` reading the Borg's own records from `me` (Track O, O4).
pub(super) fn swaps_as( me: &Me) -> Swaps {
    let t = &me.trait_swap;
    (t.weapon_swap, t.weapon_swap_value, t.armour_swap, t.armour_swap_value)
}

/// Set the four `Swaps` globals (in C's order).
pub(super) fn set_swaps(st: &mut BorgState, v: Swaps) {
    let t = &mut st.trait_swap;
    t.weapon_swap = v.0;
    t.weapon_swap_value = v.1;
    t.armour_swap = v.2;
    t.armour_swap_value = v.3;
}

/// `swap_value` reading the Borg's own records from `me` (Track O, O4).
pub(super) fn swap_value_as( me: &Me, which: Swap) -> i32 {
    match which {
        Swap::Weapon => me.trait_swap.weapon_swap_value,
        Swap::Armour => me.trait_swap.armour_swap_value,
    }
}

/// Steps 7A and 7B: `borg_think_home_buy_swap_weapon` and
/// `borg_think_home_buy_swap_armour`, two C copies that differ only in
/// the swap they read and in the weapon test (same order of steps).
pub(super) fn home_buy_swap(st: &mut BorgState, which: Swap) -> bool {
    let mut tr = crate::borg_trait::Trials::new(st);
    let r = home_buy_swap_in(st, &mut tr, which);
    tr.finish(st);
    r
}

/// `home_buy_swap` on a sequence of trials (Track O, O4; see `Trials`).
pub(super) fn home_buy_swap_in(st: &mut BorgState, tr: &mut crate::borg_trait::Trials, which: Swap) -> bool {
    let home = BORG_HOME as i32;
    let mut b_n: i32 = -1;
    // keeps its value from one ware to the next, as in C
    let mut p: i32 = 0;

    let mut fix = false;

    /* save the current values */
    let old: Swaps = swaps_as( &tr.view(st));
    let (swap, value) = match which {
        Swap::Weapon => (old.0, old.1),
        Swap::Armour => (old.2, old.3),
    };

    let hole = if swap <= 0 || value <= 0 {
        let h = borg_first_empty_inventory_slot_as( &tr.view(st));
        match which {
            Swap::Weapon => st.trait_swap.weapon_swap_value = -1,
            Swap::Armour => st.trait_swap.armour_swap_value = -1,
        }
        h
    } else {
        Some(crate::borg_types::Slot(swap - 1))
    };
    let Some(crate::borg_types::Slot(hole)) = hole else {
        // C returns without restoring the value (docs/c-bugs.md)
        return false;
    };

    /* Extract the "power" */
    let mut b_p: i32 = swap_value_as( &tr.view(st), which);

    /* Scan the home */
    for n in 0..store_inven_max() {
        /* Skip empty items */
        if ware(&st.store, home, n).iqty == 0 {
            continue;
        }

        if which == Swap::Weapon {
            /* Obtain "slot" make sure its a weapon */
            let slot = borg_wield_slot(ware(&st.store, home, n));
            if slot != Some(crate::borg_types::Slot(inven_wield())) {
                continue;
            }
        }

        /* Remove one item from shop */
        let w = ware_mut(st, home, n);
        w.iqty = w.iqty.wrapping_sub(1);

        /* Consider new equipment (the weapon copy tests
         * `slot == INVEN_WIELD` again: always true here) */

        /* Move new item into inventory */
        tr_from_safe_ware(&st.store, tr, hole, home, n);

        /* Only a single item */
        tr_item(tr, hole).iqty = 1;

        /* Fix later */
        fix = true;

        /* Examine the inventory and swap value*/
        tr.notice(st, true);

        /* Evaluate the new equipment */
        p = swap_value_as( &tr.view(st), which);

        /* Restore hole (the current swap, if the trial used its slot); the
         * stock Borg only empties it (0114, #502) */
        if cfg!(feature = "vanilla-angband") {
            tr_item(tr, hole).iqty = 0;
        } else {
            tr_from_safe(&st.items, tr, hole, hole);
        }

        /* Restore shop item */
        restore_ware(st, home, n);

        /* Ignore "silly" purchases */
        if p <= b_p {
            continue;
        }

        /* Save the item and value */
        b_n = n;
        b_p = p;
    }

    /* Examine the inventory */
    if fix {
        tr.end(st);
    }

    /* Buy something */
    if (b_n >= 0) && (b_p > swap_value_as( &tr.view(st), which)) {
        /* Go to the home */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));

        /* Buy that item */
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(b_n as u8)));

        /* Restore the values */
        set_swaps(st, old);

        /* Success */
        return true;
    }

    /* Restore the values */
    set_swaps(st, old);

    /* Nope */
    false
}

/// Step 7A -- buy "useful" weapons from the home (to be used as a swap)
/// (`borg_think_home_buy_swap_weapon`).
pub fn borg_think_home_buy_swap_weapon(st: &mut BorgState) -> bool {
    home_buy_swap(st, Swap::Weapon)
}

/// Step 7B -- buy "useful" armour from the home (to be used as a swap)
/// (`borg_think_home_buy_swap_armour`).
pub fn borg_think_home_buy_swap_armour(st: &mut BorgState) -> bool {
    home_buy_swap(st, Swap::Armour)
}
