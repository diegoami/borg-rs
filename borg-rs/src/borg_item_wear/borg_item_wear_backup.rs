//! The backup swap: which item to keep as a swap and wearing it.
//!
//! Moved from `borg_item_wear.rs` (Track O2, O14), no body changed.

use super::*;

/// Try one backup item in its slot (`borg_backup_swap`'s per-item block,
/// up to the evaluation) on a candidate loadout: wear `safe_items[i]`
/// there, examine with `borg_notice(false)` and return the slot, the danger
/// and the loadout (whose traits the donor's live records held until its
/// restoring notice), or `None` when the item cannot be worn. The live
/// inventory is not changed.
pub(super) fn backup_try(st: &mut BorgState, i: i32) -> Option<(i32, i32, Kit)> {
    /* Where does it go */
    /* safety check in case slot = -1 */
    let Some(crate::borg_types::Slot(slot)) = borg_wield_slot(&st.items.items[i as usize]) else {
        return None;
    };

    let mut kit = Kit::effective(st, None);

    /* Wear new item */
    kit.items[slot as usize] = st.items.safe_items[i as usize];

    /* Only a single item */
    kit.items[slot as usize].iqty = 1;

    let replaced = st.items.safe_items[slot as usize];
    let quantity = kit.items[i as usize].iqty;
    if !cfg!(feature = "vanilla-angband") && quantity == 1 {
        kit.items[i as usize] = replaced;
    } else {
        kit.items[i as usize].iqty = quantity.wrapping_sub(1);
        if !cfg!(feature = "vanilla-angband") && replaced.iqty != 0 {
            if let Some(empty) = crate::borg_inventory::borg_first_empty_inventory_slot_as(&kit.me()) {
                kit.items[empty.ix()] = replaced;
            }
        }
    }

    /* Examine the benefits of the swap item */
    kit.notice(st, false);

    /* Evaluate the power with the new item worn */
    let d = danger_here_as(st, &kit.me());

    Some((slot, d, kit))
}

/// The resists that must not be swapped out
/// (`borg_backup_swap`'s "critical skills" tests).
pub(super) fn lost_critical(me: &Me, save_rconf: i32, save_rblind: i32, save_fract: i32) -> [bool; 3] {
    let t = |i| me.borg.tr(i);
    [
        save_rconf != 0 && t(BI_RCONF) == 0,
        save_rblind != 0
            && (t(BI_RBLIND) == 0 && t(BI_RLITE) == 0 && t(BI_RDARK) == 0 && t(BI_SAV) < 100),
        save_fract != 0 && (t(BI_FRACT) == 0 && t(BI_SAV) < 100),
    ]
}

/// The swap item may not be used: an un-*ID*'d random artifact or a
/// curse that cannot be removed.
pub(super) fn backup_forbidden(game: &crate::game_view::LiveGame, items: &crate::borg_item::ItemState, i: i32) -> [bool; 2] {
    let item = &items.items[i as usize];
    [randarts(&game) && item.art_idx != crate::borg_types::ArtIdx::NONE && !item.ident, item.cursed && !item.uncursable]
}

/// Whether wearing the backup `swap` is followed by the choice of the ring
/// to replace. The game asks only when both ring slots are occupied; the
/// carried Borg (patched-borg-c 0146) sends the key only then, where the
/// stock Borg sent it for any ring. A swap index with no item (the
/// armour-swap sentinel -1) names no ring (the checked lookup of
/// docs/FORK-CORRECTIONS.md, "Backup ring item lookup").
pub(super) fn backup_ring_choice_asked(items: &crate::borg_item::ItemState, swap: i32) -> bool {
    let is_ring = items.items.get(swap as usize).is_some_and(|item| u32::from(item.tval) == TV_RING);
    let both_full = items.items[inven_left() as usize].iqty != 0 && items.items[inven_right() as usize].iqty != 0;
    is_ring && (cfg!(feature = "vanilla-angband") || both_full)
}

/// The emergency-swap choice (`borg_backup_swap`).
///
/// The candidate with the lower danger is worn; the weapon wins a tie. A
/// candidate that does not exist keeps the 9999 sentinel, so it can only be
/// chosen in a 9999 tie, where the acceptance threshold rejects the swap
/// anyway.
pub(super) fn backup_swap_choice(armour_swap: i32, weapon_swap: i32, b_p1: i32, b_p2: i32) -> (i32, i32) {
    if b_p2 <= b_p1 {
        (b_p2, weapon_swap - 1)
    } else {
        (b_p1, armour_swap - 1)
    }
}

/// Place our "swap" if needed (`borg_backup_swap`). Both the armour and
/// the weapon swap are evaluated and the one with the lower danger (but
/// see docs/c-bugs.md) is worn when it lowers the danger `p` enough.
/// The borg is forbidden to swap out certain resistances.
pub fn borg_backup_swap(st: &mut BorgState, p: i32) -> bool {
    let mut b_p1: i32 = 9999;
    let mut b_p2: i32 = 9999;

    let mut save_rconf: i32 = 0;
    let mut save_rblind: i32 = 0;
    let mut save_fract: i32 = 0;

    /* hack prevent the swap till you drop loop */
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if st.borg.antibounce_count > 300 {
        return false;
    }

    /* (`armour_swap` / `weapon_swap` are read where C reads them:
     * `borg_notice(true)` recomputes them) */

    if st.trait_swap.armour_swap != 0 {
        /* Save our normal condition */
        save_rconf = st.borg.tr(BI_RCONF);
        save_rblind = st.borg.tr(BI_RBLIND);
        save_fract = st.borg.tr(BI_FRACT);

        /* Check the items, first armour then weapon */
        let mut i = st.trait_swap.armour_swap - 1;

        /* make sure it is not a -1 */
        if i == -1 {
            i = 0;
        }

        let Some((_slot, d, kit)) = backup_try(st, i) else {
            return false;
        };
        b_p1 = d;

        /* Examine the critical skills */
        let lost = lost_critical(&kit.me(), save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p1 = 9999;
            }
        }

        /* Restore bonuses: the trial left the live records as they were
         * (the donor's restoring notice recomputed them) */
        crate::borg_trait::end_trials(st, &mut Some(kit), "backup_swap restore");

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(&st.game, &st.items, i) {
            if f {
                b_p1 = 9999;
            }
        }
    }

    /* Now we check the weapon */
    if st.trait_swap.weapon_swap != 0 {
        /* get the item */
        let mut i = st.trait_swap.weapon_swap - 1;

        /* make sure it is not a -1 */
        if i == -1 {
            i = 0;
        }

        let Some((_slot, d, kit)) = backup_try(st, i) else {
            return false;
        };
        b_p2 = d;

        /* Examine the critical skills */
        let lost = lost_critical(&kit.me(), save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p2 = 9999;
            }
        }

        /* Restore bonuses: the trial left the live records as they were
         * (the donor's restoring notice recomputed them) */
        crate::borg_trait::end_trials(st, &mut Some(kit), "backup_swap restore");

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(&st.game, &st.items, i) {
            if f {
                b_p2 = 9999;
            }
        }
    }

    /* Pass on the swap which yields the best result */
    let (b_p, swap) = backup_swap_choice(
        st.trait_swap.armour_swap,
        st.trait_swap.weapon_swap,
        b_p1,
        b_p2,
    );

    /* good swap.  Make sure it helps a significant amount */
    let avoidance = i32::from(st.borg.avoidance);
    let limit = if st.borg.near.unique != 0 { (avoidance * 2) / 3 } else { avoidance / 2 };
    if p > b_p && b_p <= limit {
        /* Log */
        borg_note(&st.log, &format!("# Swapping backup.  ({} < {}).", b_p, p));

        /* Wear it */
        borg_execute(&st.cmds, Command::WearBackup(Slot(swap)));
        if backup_ring_choice_asked(&st.items, swap) {
            borg_execute(&st.cmds, Command::ChooseEquip { slot: Slot(inven_left()), switch: false });
        }

        /* Did something */
        return true;
    }

    /* Nope */
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::list_tvals_h::{TV_RING, TV_SWORD};

    /// Patched carry 0146 (patched-borg-c): the key that names the ring to
    /// replace is queued only when both ring slots are occupied. The pack
    /// holds the backup (slot 0); the cases are the ring slots, left and
    /// right, empty or full.
    #[test]
    fn the_ring_choice_is_asked_only_with_both_ring_slots_full() {
        let mut st = crate::test_state::warrior_in_a_room();
        let items = &mut st.items;
        items.items[0].tval = TV_RING as u8;
        items.items[1].tval = TV_SWORD as u8;
        let mut ask = |left: u8, right: u8, swap: i32| {
            items.items[inven_left() as usize].iqty = left;
            items.items[inven_right() as usize].iqty = right;
            backup_ring_choice_asked(items, swap)
        };
        let stock = cfg!(feature = "vanilla-angband");
        // a ring as the backup: the game asks only with both slots full
        assert_eq!(ask(0, 0, 0), stock);
        assert_eq!(ask(1, 0, 0), stock);
        assert_eq!(ask(0, 1, 0), stock);
        assert!(ask(1, 1, 0));
        // controls, unchanged: a backup that is not a ring never asks, and
        // neither does a swap index with no item
        assert!(!ask(1, 1, 1));
        assert!(!ask(1, 1, -1));
    }
}
