//! Port of `borg-item.c`: the Borg's view of its items.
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

use crate::borg_io::borg_note;
use crate::borg_types::Slot;
use crate::borg_danger::Me;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_tvals_h::TV_FOOD;
use crate::state::BorgState;

/// One item as the Borg sees it (`borg_item`), with the C field names.
#[derive(Copy, Clone)]
pub struct BorgItem {
    pub desc: [core::ffi::c_char; 80],
    /// `note` (C: `char *note`, NULL = `None`): where the inscription
    /// starts, as the live element whose `desc` C's pointer points into
    /// plus the offset in it. See `borg_item::item_note`.
    pub note: Option<NoteRef>,
    pub kind: u32,
    pub ident: bool,
    pub needs_ident: bool,
    pub aware: bool,
    /// The game's flavour awareness (`object_flavor_is_aware`), unlike
    /// `aware`, which C forces true in a store. Rust-only, read by the
    /// town plan alone: a shop's `{unseen}` ware is `!flavour_aware`.
    pub flavour_aware: bool,
    /// `xxxx` (never read, in C either)
    #[allow(dead_code)]
    pub xxxx: bool,
    pub tval: u8,
    pub sval: u8,
    pub pval: i16,
    pub iqty: u8,
    pub weight: i16,
    pub art_idx: crate::borg_types::ArtIdx,
    pub ego_idx: crate::borg_types::EgoIdx,
    pub activ_idx: crate::borg_types::ActIdx,
    pub one_ring: bool,
    pub timeout: i16,
    pub to_h: i16,
    pub to_d: i16,
    pub to_a: i16,
    pub ac: i16,
    pub dd: u8,
    pub ds: u8,
    pub level: u8,
    pub cost: i32,
    pub value: i32,
    pub cursed: bool,
    pub uncursable: bool,
    pub curses: [bool; 28],
    pub flags: [u8; 5],
    pub modifiers: [i16; 16],
    pub el_info: [crate::headers::object_h::element_info; 25],
    /// By the Borg's brand index; read and written through `brand` and
    /// `set_brand` (#492).
    brands: [bool; crate::borg_headers::borg_item_h::BORG_BRAND_MAX],
    pub slays: [i32; 85],
}

/// The items (`borg_items`) and the snapshot taken after each full read
/// (`safe_items`, the "safety inventory").
///
/// Slots: `0..pack_size` the pack, `pack_size..pack_size + 12` the
/// equipment (`INVEN_WIELD` = `pack_size`), then the quiver.
///
/// An item's `note` is a `NoteRef`: the live origin element (pack/equipment
/// slot or shop ware) plus an offset into *that* element's `desc`, read at
/// each use, as C's pointer is (see `NoteRef`, `item_note`).
#[derive(Default)]
pub struct ItemState {
    pub items: Vec<borg_item>,
    pub safe_items: Vec<borg_item>,
}

impl BorgItem {
    /// Does the item carry this brand? (`item->brands[index]`, #492)
    pub fn brand(&self, index: crate::borg_types::BrandIdx) -> bool {
        self.brands[index.ix()]
    }

    /// Note that the item carries this brand (`item->brands[index] = true`).
    pub fn set_brand(&mut self, index: crate::borg_types::BrandIdx) {
        self.brands[index.ix()] = true;
    }
}

/// The item list read by slot (Track O2, #433): `items[slot]`.
impl core::ops::Index<crate::borg_types::Slot> for Vec<BorgItem> {
    type Output = BorgItem;
    fn index(&self, slot: crate::borg_types::Slot) -> &BorgItem {
        &self[slot.ix()]
    }
}

impl core::ops::IndexMut<crate::borg_types::Slot> for Vec<BorgItem> {
    fn index_mut(&mut self, slot: crate::borg_types::Slot) -> &mut BorgItem {
        &mut self[slot.ix()]
    }
}

/// `INVEN_WIELD`: the first equipment slot.
pub fn inven_wield() -> i32 {
    i32::from(crate::knowledge::z_info().pack_size)
}

/// `INVEN_FEET`: the last equipment slot that has a letter.
pub fn inven_feet() -> i32 {
    inven_wield() + 11
}

/// `QUIVER_START`
pub fn quiver_start() -> i32 {
    inven_wield() + 12
}

/// `QUIVER_END`: the number of item slots.
pub fn quiver_end() -> i32 {
    let z = crate::knowledge::z_info();
    i32::from(z.pack_size) + 12 + i32::from(z.quiver_size)
}

/// A zeroed item (as `mem_zalloc` makes them): every field 0, `note`
/// NULL.
pub fn blank_item() -> borg_item {
    use crate::headers::object_h::element_info;
    borg_item {
        desc: [0; 80],
        note: None,
        kind: 0,
        ident: false,
        needs_ident: false,
        flavour_aware: false,
        aware: false,
        xxxx: false,
        tval: 0,
        sval: 0,
        pval: 0,
        iqty: 0,
        weight: 0,
        art_idx: crate::borg_types::ArtIdx::NONE,
        ego_idx: crate::borg_types::EgoIdx::NONE,
        activ_idx: crate::borg_types::ActIdx::NONE,
        one_ring: false,
        timeout: 0,
        to_h: 0,
        to_d: 0,
        to_a: 0,
        ac: 0,
        dd: 0,
        ds: 0,
        level: 0,
        cost: 0,
        value: 0,
        cursed: false,
        uncursable: false,
        curses: [false; 28],
        flags: [0; 5],
        modifiers: [0; 16],
        el_info: [element_info { res_level: 0, flags: 0 }; 25],
        brands: [false; crate::borg_headers::borg_item_h::BORG_BRAND_MAX],
        slays: [0; 85],
    }
}

/// The live element a note points into. C sets `note` only in
/// `borg_item_analyze`, and only on `borg_items[i]` (borg-inventory.c) or
/// `borg_shops[shop].ware[slot]` (borg-store.c), as a pointer into that
/// element's own `desc`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum NoteOrigin {
    /// `borg_items[i]`
    Item(u16),
    /// `borg_shops[shop].ware[slot]`
    Ware { shop: crate::borg_types::ShopIdx, slot: crate::borg_types::StockSlot },
}

/// C's `note` pointer: `origin->desc + offset`.
///
/// A struct copy of an item (the `safe_items`/`safe_shops` snapshots, the
/// what-if trials that copy items between slots) copies the pointer, so a
/// copy's note still reads the *origin's* `desc` as it is when the note is
/// read, not the copy's own bytes. Example (a wear trial): the old
/// equipment is copied from `safe_items[slot]` into the pack hole, then the
/// candidate is copied over `borg_items[slot]`; the hole's note now reads
/// the candidate's `desc` at the old offset. Resolving the note against the
/// live origin at every read reproduces this exactly (see
/// `tests::wear_trial_hole_reads_live_origin`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct NoteRef {
    pub origin: NoteOrigin,
    pub offset: u8,
}

/// `item->note = item->desc + offset` (borg-item-analyze.c), where `item`
/// is the live element `origin`.
pub fn set_item_note(item: &mut borg_item, origin: NoteOrigin, offset: usize) {
    assert!(offset < item.desc.len(), "note offset outside desc");
    item.note = Some(NoteRef { origin, offset: offset as u8 });
}

/// The `desc` buffer a note points into, as it is now.
fn note_origin_desc<'a>(items: &'a crate::borg_item::ItemState, store: &'a crate::borg_store::StoreState, origin: NoteOrigin) -> &'a [core::ffi::c_char; 80] {
    match origin {
        NoteOrigin::Item(i) => &items.items[usize::from(i)].desc,
        NoteOrigin::Ware { shop, slot } => &store.shops[usize::from(shop)].ware[usize::from(slot)].desc,
    }
}

/// The bytes of `borg_get_note(item)` for any item (a live one or a copy):
/// the bytes from the note pointer up to the next NUL, read from the
/// origin's current `desc`; "" when `note` is NULL. Panics when the buffer
/// has no NUL after the offset (C would read past `desc`).
pub fn item_note(st: &BorgState, item: &borg_item) -> Vec<u8> {
    item_note_as(&st.store, &Me::of(st), item)
}

/// `item_note` reading the item descriptions from `me` (Track O, O4).
pub fn item_note_as(store: &crate::borg_store::StoreState, me: &Me, item: &borg_item) -> Vec<u8> {
    match item.note {
        None => Vec::new(),
        Some(n) => {
            let desc = match n.origin {
                NoteOrigin::Item(i) => &me.items[usize::from(i)].desc,
                NoteOrigin::Ware { shop, slot } => &store.shops[usize::from(shop)].ware[usize::from(slot)].desc,
            };
            let tail = &desc[usize::from(n.offset)..];
            let len = tail.iter().position(|&c| c == 0).expect("note runs past desc without a NUL");
            tail[..len].iter().map(|&c| c as u8).collect()
        }
    }
}

/// `borg_get_note(&borg_items[i])`, as bytes.
pub fn borg_get_note(st: &BorgState, i: usize) -> Vec<u8> {
    item_note(st, &st.items.items[i])
}

/// Does the note of slot `j` start with `{` (an inscription)? C reads
/// `borg_items[j].note[0]` without a check; a NULL note would crash C, so
/// it panics here.
fn note_starts_with_brace(items: &crate::borg_item::ItemState, store: &crate::borg_store::StoreState, j: i32) -> bool {
    let n = items.items[j as usize].note.unwrap_or_else(|| panic!("borg_items[{j}].note is NULL"));
    note_origin_desc(&items, &store, n.origin)[usize::from(n.offset)] as u8 == b'{'
}

/// Remove the inscription of slot `i` (`borg_deinscribe`).
pub fn borg_deinscribe(st: &BorgState, i: i32) {
    let it = &st.items.items[i as usize];
    if u32::from(it.tval) == TV_FOOD
        && i32::from(it.sval) == st.item_val.sv_food_slime_mold
    {
        return;
    }

    borg_execute(&st.cmds, Command::Uninscribe);

    if i < inven_wield() {
        borg_execute(&st.cmds, Command::ChoosePack(Slot(i)));
    } else if i < inven_feet() {
        // The prompt opens on the pack when a pack item is inscribed.
        let switch = (0..inven_wield())
            .any(|j| st.items.items[j as usize].iqty != 0 && note_starts_with_brace(&st.items, &st.store, j));
        borg_execute(&st.cmds, Command::ChooseEquip { slot: Slot(i), switch });
    } else {
        // C sends the feet slot down this quiver branch too (donor kept).
        let switch = (0..=inven_feet())
            .any(|j| st.items.items[j as usize].iqty != 0 && note_starts_with_brace(&st.items, &st.store, j));
        borg_execute(&st.cmds, Command::ChooseQuiver { slot: Slot(i), switch });
    }
    borg_execute(&st.cmds, Command::Yes);
    borg_execute(&st.cmds, Command::Yes);
}

/// Weight of the whole stack, as C's `int16_t` (`borg_item_weight`).
pub fn borg_item_weight(item: &borg_item) -> i16 {
    (i32::from(item.iqty) * i32::from(item.weight)) as i16
}

/// Read the equipment, the pack and the store, then snapshot the items
/// (`borg_find_all_items`).
pub fn borg_find_all_items(st: &mut BorgState) {
    crate::borg_inventory::borg_equipment(st);
    crate::borg_inventory::borg_inventory(st);
    crate::borg_store::borg_notice_store(st);
    let n = quiver_end() as usize;
    let snapshot = st.items.items[..n].to_vec();
    st.items.safe_items[..n].copy_from_slice(&snapshot);
}

/// Allocate the item arrays (`borg_init_item`).
pub fn borg_init_item(st: &mut BorgState) {
    // The Borg's brand indices must be the game's (patched carry 0153,
    // official `d6649b9`): each brand of the game's table, by its resist
    // flag and multiplier, must be the Borg's brand of that index.
    // The stock Borg has no such check, so the vanilla build skips it.
    if !cfg!(feature = "vanilla-angband") {
        use crate::borg_headers::borg_item_h::BORG_BRAND_MAX;
        let brand_max = usize::from(crate::knowledge::z_info().brand_max);
        if BORG_BRAND_MAX != brand_max {
            borg_note(&st.log, &format!("borg init failure BORG_BRAND_MAX ({}) != z_info->brand_max ({})", BORG_BRAND_MAX, brand_max));
            st.init.init_failure = true;
        }
        for i in 1..BORG_BRAND_MAX.min(brand_max) {
            let (resist_flag, _, multiplier) = crate::knowledge::brand_resist_vuln_multiplier(i);
            if crate::borg_item_analyze::brand_index(resist_flag, multiplier) != Some(crate::borg_types::BrandIdx(i)) {
                borg_note(&st.log, &format!("borg init failure brand {i} (resist flag {resist_flag}, multiplier {multiplier}) is not the Borg's brand {i}"));
                st.init.init_failure = true;
            }
        }
    }

    let n = quiver_end() as usize;
    st.items.items = vec![blank_item(); n];
    st.items.safe_items = vec![blank_item(); n];
}

/// Free the item arrays (`borg_free_item`).
pub fn borg_free_item(st: &mut BorgState) {
    st.items.safe_items = Vec::new();
    st.items.items = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(it: &mut borg_item, desc: &str, origin: NoteOrigin, off: usize) {
        *it = blank_item();
        it.iqty = 1;
        for (d, c) in it.desc.iter_mut().zip(desc.bytes()) {
            *d = c as core::ffi::c_char;
        }
        set_item_note(it, origin, off);
    }

    /// Review of 4c06cec08, finding 1: in a wear trial the old equipment is
    /// copied from the snapshot into the pack hole and the candidate over the
    /// equipment slot; C's hole note then reads the candidate's `desc` at the
    /// old offset (expected values from the C side of
    /// harness/regress/note-alias, linked against the original C code).
    #[test]
    fn wear_trial_hole_reads_live_origin() {
        let mut st = BorgState::default();
        st.items.items = vec![blank_item(); 3];
        put(&mut st.items.items[0], "Old", NoteOrigin::Item(0), 3);
        put(&mut st.items.items[1], "New longer {??}", NoteOrigin::Item(1), 11);
        st.items.safe_items = st.items.items.clone();
        st.items.items[2] = st.items.safe_items[0];
        st.items.items[0] = st.items.safe_items[1];
        let hole = st.items.items[2];
        assert_eq!(item_note(&st, &hole), b" longer {??}");
        assert!(crate::borg_item_id::borg_item_note_needs_id(&st, &hole));
        // restored: the slot's own note again
        st.items.items[0] = st.items.safe_items[0];
        assert_eq!(item_note(&st, &st.items.items[0]), b"");
    }

    /// A ware copied into the pack keeps reading the live ware.
    #[test]
    fn ware_copy_reads_live_ware() {
        let mut st = BorgState::default();
        st.items.items = vec![blank_item(); 1];
        st.store.shops = vec![crate::borg_store::BorgShop { ware: vec![blank_item(); 1] }];
        let w = NoteOrigin::Ware { shop: crate::borg_types::ShopIdx(0), slot: crate::borg_types::StockSlot(0) };
        put(&mut st.store.shops[0].ware[0], "A ware {??}", w, 7);
        st.items.items[0] = st.store.shops[0].ware[0];
        put(&mut st.store.shops[0].ware[0], "Changed {magical}", w, 8);
        assert_eq!(item_note(&st, &st.items.items[0]), b" {magical}");
    }
}
