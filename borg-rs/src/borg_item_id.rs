//! Port of `borg-item-id.c`: code around identification of items (objects).
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.

use crate::borg_types::Slot;
use crate::borg_danger::Me;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_item::{inven_wield, quiver_end};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::BI_CDEPTH;
use crate::headers::list_elements_h::{
    ELEM_ACID, ELEM_CHAOS, ELEM_COLD, ELEM_DARK, ELEM_DISEN, ELEM_ELEC, ELEM_FIRE, ELEM_LIGHT,
    ELEM_NETHER, ELEM_NEXUS, ELEM_POIS, ELEM_SHARD, ELEM_SOUND,
};
use crate::headers::list_object_flags_h::{
    OF_FREE_ACT, OF_HOLD_LIFE, OF_PROT_BLIND, OF_PROT_CONF, OF_SEE_INVIS, OF_TELEPATHY,
};
use crate::headers::list_object_modifiers_h::OBJ_MOD_SPEED;
use crate::headers::list_tvals_h::{TV_BOW, TV_RING};
use crate::state::BorgState;
use crate::borg_item_analyze::borg_ego_has_random_power;

/// `strstr(hay, needle) != NULL` on the bytes of a C string.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// `of_has(item->flags, flag)`
fn of_has(item: &borg_item, flag: u32) -> bool {
    crate::knowledge::flag_has(&item.flags, flag as i32)
}

/// `item->el_info[elem].res_level`
fn res_level(item: &borg_item, elem: u32) -> i16 {
    item.el_info[elem as usize].res_level
}

/// Look for an item that needs to be analyzed because it has been IDd
/// (`borg_object_fully_id`).
///
/// This goes through inventory and equipment and inscribes items with
/// random powers (egos with a random power, artifacts) with their powers.
pub fn borg_object_fully_id(st: &BorgState) -> bool {
    // look in inventory and equipment for something to *id*
    // (or INVEN_TOTAL)
    for i in 0..quiver_end() {
        // A copy: the keypresses below do not change the items.
        let item = st.items.items[i as usize];

        // inscribe certain objects
        let note = crate::borg_item::item_note(st, &item);
        if st.borg.tr(BI_CDEPTH) != 0
            && u32::from(item.tval) >= TV_BOW
            && u32::from(item.tval) <= TV_RING
            && (borg_ego_has_random_power(item.ego_idx) || item.art_idx != crate::borg_types::ArtIdx::NONE)
            && (note == b"{ }" || note.is_empty() || contains(&note, b"uncursed"))
        {
            // make the inscription
            borg_execute(&st.cmds, Command::Inscribe);

            if i >= inven_wield() {
                // C names quiver items by an equipment letter here too.
                borg_execute(&st.cmds, Command::ChooseEquip { slot: Slot(i), switch: true });
            } else {
                borg_execute(&st.cmds, Command::ChoosePack(Slot(i)));
            }
            let mut text = Vec::new();

            // make the inscription
            if item.modifiers[OBJ_MOD_SPEED as usize] != 0 {
                text.extend_from_slice(b"Spd");
            }
            // slays and immunities
            if res_level(&item, ELEM_POIS) > 0 {
                text.extend_from_slice(b"Poisn");
            }
            if res_level(&item, ELEM_FIRE) == 3 {
                text.extend_from_slice(b"IFir");
            }
            if res_level(&item, ELEM_COLD) == 3 {
                text.extend_from_slice(b"ICld");
            }
            if res_level(&item, ELEM_ACID) == 3 {
                text.extend_from_slice(b"IAcd");
            }
            if res_level(&item, ELEM_ELEC) == 3 {
                text.extend_from_slice(b"IElc");
            }
            if res_level(&item, ELEM_LIGHT) > 0 {
                text.extend_from_slice(b"Lite");
            }
            if res_level(&item, ELEM_DARK) > 0 {
                text.extend_from_slice(b"Dark");
            }
            if of_has(&item, OF_PROT_BLIND) {
                text.extend_from_slice(b"Blnd");
            }
            if of_has(&item, OF_PROT_CONF) {
                text.extend_from_slice(b"Conf");
            }
            if res_level(&item, ELEM_SOUND) > 0 {
                text.extend_from_slice(b"Sound");
            }
            if res_level(&item, ELEM_SHARD) > 0 {
                text.extend_from_slice(b"Shrd");
            }
            if res_level(&item, ELEM_NETHER) > 0 {
                text.extend_from_slice(b"Nthr");
            }
            if res_level(&item, ELEM_NEXUS) > 0 {
                text.extend_from_slice(b"Nxs");
            }
            if res_level(&item, ELEM_CHAOS) > 0 {
                text.extend_from_slice(b"Chaos");
            }
            if res_level(&item, ELEM_DISEN) > 0 {
                text.extend_from_slice(b"Disn");
            }
            // TR2_activate was removed
            if item.activ_idx != crate::borg_types::ActIdx::NONE {
                text.extend_from_slice(b"Actv");
            }
            if of_has(&item, OF_TELEPATHY) {
                text.extend_from_slice(b"ESP");
            }
            if of_has(&item, OF_HOLD_LIFE) {
                text.extend_from_slice(b"HL");
            }
            if of_has(&item, OF_FREE_ACT) {
                text.extend_from_slice(b"FA");
            }
            if of_has(&item, OF_SEE_INVIS) {
                text.extend_from_slice(b"SInv");
            }

            borg_execute(&st.cmds, Command::Inscription(text));

            // end the inscription
            borg_execute(&st.cmds, Command::Accept);
        }
    }
    true
}

/// The code currently inscribes items with {??} if they have unknown
/// powers. This helper keeps the check isolated in case this ever changes
/// (`borg_item_note_needs_id`).
pub fn borg_item_note_needs_id(st: &BorgState, item: &borg_item) -> bool {
    borg_item_note_needs_id_as(&st.store, &Me::of(st), item)
}

/// `borg_item_note_needs_id` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_item_note_needs_id_as(store: &crate::borg_store::StoreState, me: &Me, item: &borg_item) -> bool {
    if item.ident {
        return false;
    }

    // save a string check
    if item.needs_ident {
        return true;
    }

    contains(&crate::borg_item::item_note_as(&store, me, item), b"{??}")
}

/// Consumables whose unknown flavour can be learned by a successful sale.
/// Having a buyer is checked separately; Home storage teaches nothing.
pub(crate) fn flavour_sale_type(tval: u8) -> bool {
    use crate::headers::list_tvals_h::*;
    matches!(u32::from(tval), TV_POTION | TV_SCROLL | TV_FOOD | TV_MUSHROOM | TV_FLASK)
}

#[cfg(test)]
mod tests {
    use super::contains;

    #[test]
    fn contains_is_strstr() {
        assert!(contains(b"{??}", b"{??}"));
        assert!(contains(b"magic {??} x", b"{??}"));
        assert!(!contains(b"{?}", b"{??}"));
        assert!(!contains(b"", b"uncursed"));
        assert!(contains(b"{uncursed}", b"uncursed"));
    }
}
