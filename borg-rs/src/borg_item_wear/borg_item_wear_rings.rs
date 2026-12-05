//! Swapping and wearing rings.
//!
//! Moved from `borg_item_wear.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// Make sure that, if possible, the "best" ring is on the "right" (tight)
/// finger (`borg_swap_rings`), so that the other functions can assume the
/// right ring is "good for us" and should never be removed.
pub fn borg_swap_rings(st: &mut BorgState) -> bool {
    /* The loadout of the last trial (what the donor's live records held) */
    let mut last: Option<Kit> = None;

    let hole = borg_first_empty_inventory_slot(&Means::of(st));
    let left = inven_left();
    let right = inven_right();

    /*** Check conditions ***/

    /* Require two empty slots */
    if hole == -1 {
        return false;
    }

    if (hole + 1) >= pack_slots(&st.borg) {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(&st.borg, st.borg.time.level) > 1000 {
        return false;
    }
    if Kit::view(st, &last).borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    /*** Remove naked "loose" rings ***/

    /* Remove any naked loose ring */
    {
        let items = &st.items.items;
        if items[left as usize].iqty != 0
            && items[right as usize].iqty == 0
            && !items[left as usize].one_ring
        {
            /* Log */
            crate::borg_io::borg_note_now(st, "# Taking off naked loose ring.");

            /* Remove it */
            borg_execute(&st.cmds, Command::TakeOff(Slot(left)));

            /* Success */
            return true;
        }
    }

    /*** Check conditions ***/

    /* Require "tight" ring */
    if st.items.items[right as usize].iqty == 0 {
        return false;
    }

    /* Cannot remove the One Ring */
    if st.items.items[right as usize].one_ring {
        return false;
    }

    /*** Remove nasty "tight" rings ***/

    let v1: i32 = if st.items.items[left as usize].iqty == 0 {

        let mut kit = Kit::effective(st, None);

        /* Take off the ring */
        kit.items[hole as usize] = kit.items[left as usize];

        /* Erase left ring */
        kit.items[left as usize].iqty = 0;

        /* Examine the inventory */
        kit.notice(st, true);

        /* Evaluate the inventory */
        let v1 = kit.power(st);

        /* The donor's restore: the ring, the hole */
        let moved = st.items.items[left as usize];
        crate::borg_trait::restore_from_safe(&mut st.items, crate::borg_types::Slot(left));
        crate::borg_trait::leave_in_hole(&mut st.items, hole, moved);

        last = Some(kit);
        v1
    } else {
        st.borg.power
    };

    /*** Consider taking off the "right" ring ***/

    let mut kit = Kit::effective(st, last.as_ref());

    /* Take off the ring */
    kit.items[hole as usize] = kit.items[right as usize];

    /* Erase the ring */
    kit.items[right as usize].iqty = 0;

    /* Examine the inventory */
    kit.notice(st, false);

    /* Evaluate the inventory */
    let v2 = kit.power(st);

    /* The donor's restore: the ring, the hole */
    let moved = st.items.items[right as usize];
    crate::borg_trait::restore_from_safe(&mut st.items, crate::borg_types::Slot(right));
    crate::borg_trait::leave_in_hole(&mut st.items, hole, moved);

    /*** Swap rings if necessary ***/

    /* Remove "useless" ring */
    if v2 > v1 {
        /* The donor returned with this trial's traits in its live records */
        kit.leave(st);

        /* Log */
        crate::borg_io::borg_note_now(st, "# Taking off less valuable right ring.");

        /* Take it off */
        if st.items.items[right as usize].iqty != 0 {
            borg_execute(&st.cmds, Command::TakeOff(Slot(right)));
        }

        /* make sure one is on the left */
        if st.items.items[left as usize].iqty != 0 {
            crate::borg_io::borg_note_now(st, "# Taking off more valuable left ring.");
            borg_execute(&st.cmds, Command::TakeOff(Slot(left)));
        }

        /* Success */
        return true;
    }

    /* fix the inventory: the trials left the live records as they were
     * (the donor's restoring notice recomputed them) */
    crate::borg_trait::end_trials(st, &mut Some(kit), "swap_rings restore");

    /* Nope */
    false
}

/// Place our "best" ring on the "tight" finger if needed
/// (`borg_wear_rings`): each ring is tried on the left hand and the one
/// that gives the most "power" is worn. Only used when both ring fingers
/// are empty.
pub fn borg_wear_rings(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(&Means::of(st));
    let left = inven_left() as usize;

    let mut b_p: i32 = 0;
    let mut b_i: i32 = -1;

    let mut fix = false;

    /* The loadout of the last trial (what the donor's live records held) */
    let mut last: Option<Kit> = None;

    if hole == -1 {
        return false;
    }

    /* Require no rings */
    if st.items.items[left].iqty != 0 {
        return false;
    }
    if st.items.items[inven_right() as usize].iqty != 0 {
        return false;
    }

    /* Require two empty slots */
    if hole + 1 >= pack_slots(&st.borg) {
        return false;
    }
    if st.items.items[(hole + 1) as usize].iqty != 0 {
        return false;
    }

    /* hack prevent the swap till you drop loop */
    if Kit::view(st, &last).borg.tr(BI_ISHUNGRY) != 0 || Kit::view(st, &last).borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(&st.borg, st.borg.time.level) > 2000 {
        return false;
    }

    /* Scan inventory */
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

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

        /* skip artifact rings not star id'd  */
        if randarts(&st.game) && !item.ident && item.art_idx != 0 {
            continue;
        }

        /* Only process "rings" */
        if u32::from(item.tval) != TV_RING {
            continue;
        }

        let mut kit = Kit::effective(st, last.as_ref());

        /* Wear new item */
        kit.items[left] = kit.items[i as usize];

        /* Only a single item */
        kit.items[left].iqty = 1;

        /* Reduce the inventory quantity by one */
        let q = &mut kit.items[i as usize].iqty;
        *q = q.wrapping_sub(1);

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        kit.notice(st, true);

        /* Evaluate the inventory */
        let mut p = kit.power(st);

        /* the One Ring would be awesome */
        if kit.items[i as usize].one_ring {
            p = st.borg.power.wrapping_mul(2);
        }

        /* The donor's restore: the ring stays on the hand, emptied */
        let moved = st.items.items[i as usize];
        crate::borg_trait::leave_in_hole(&mut st.items, left as i32, moved);

        last = Some(kit);

        /* Ignore "bad" swaps */
        if (b_i >= 0) && (p < b_p) {
            continue;
        }

        /* Maintain the "best" */
        b_i = i;
        b_p = p;
    }

    /* Restore bonuses: the trials left the live records as they were (the
     * donor's restoring notice recomputed them from the live inventory) */
    if fix {
        crate::borg_trait::end_trials(st, &mut last, "wear_rings restore");
    }

    /* No item */
    if (b_i >= 0) && (b_p > st.borg.power) {
        /* Get the item */
        let item = st.items.items[b_i as usize];

        /* Log */
        borg_note(&st.log, "# Putting on best tight ring.");

        /* Log */
        note_desc(&st.log, "# Wearing ", &item, ".");

        /* Wear it */
        borg_execute(&st.cmds, Command::Wear(Slot(b_i)));

        /* Did something */
        antibounce(st);
        return true;
    }

    /* Nope */
    false
}
