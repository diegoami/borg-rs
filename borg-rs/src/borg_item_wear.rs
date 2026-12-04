//! Port of `borg-item-wear.c`: wearing, swapping and removing equipment.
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
//!
//! The "what if" evaluations change `st.items.items` in place, call
//! `borg_notice` / `borg_power` / `borg_danger`, and restore the slots
//! from `safe_items` exactly as C does. Struct copies copy the `note`
//! reference (`borg_item::NoteRef`), so a copied item's note reads the
//! *live origin's* current `desc`, as C's copied pointer does: e.g. the
//! pack hole holding the old equipment reads the candidate's `desc` while
//! the candidate is worn (review of 4c06cec08, finding 1).

use crate::borg::BorgBest;
use crate::borg_danger::borg_danger;
use crate::borg_inventory::{borg_first_empty_inventory_slot, borg_item_worth_id, borg_wield_slot};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, ESCAPE, KC_ENTER};
use crate::borg_item::{inven_wield, quiver_end, quiver_start};
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_magic::{borg_spell, borg_spell_legal};
use crate::borg_power::borg_power;
use crate::borg_store::{borg_home_full, borg_inventory_full, BORG_HOME, SHOP_MENU_ITEMS};
use crate::borg_flow_misc;
use crate::engine;
use crate::borg_headers::borg_h::BORG_VERBOSE;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::IDENTIFY_RUNE;
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CURSP, BI_FRACT, BI_ISENCUMB, BI_ISHUNGRY, BI_ISWEAK, BI_MAXDEPTH,
    BI_QUIVER_SLOTS, BI_RBLIND, BI_RCONF, BI_RDARK, BI_RLITE, BI_SAV,
};
use crate::headers::list_options_h::OPT_birth_randarts;
use crate::headers::list_stats_h::OBJ_MOD_STR;
use crate::headers::list_tvals_h::*;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::item_maintenance::{Action, Check, IdentifyScore, Plan, Selection, Stage, UnknownKind};
use crate::track_r::effects::{Effect, RingChange};
use crate::track_r::best_equipment::{Check as BestEquipmentCheck, Movement, Step as BestStep, NO_SLOT};
use crate::track_r::equipment::{BackupSwap, WearPreference, WearTarget};
use crate::track_r::rings::{Check as RingCheck, Fingers, Swap as RingSwap};
use crate::track_r::wear_selection::Check as WearCheck;
use crate::track_r::wear_selection_check as check_wear;
use crate::track_r::wear_recharge::{Action as RechargeAction, Candidate as RechargeCandidate, REST_TURNS};

/// borg-item-wear.c globals: the artifacts worn recently, to avoid
/// wear/take-off loops.
#[derive(Default)]
pub struct WearState {
    /// `track_worn_num`
    pub track_worn_num: i16,
    /// `track_worn_size`
    pub track_worn_size: i16,
    /// `track_worn_name1`: `track_worn_size` artifact indexes (empty = NULL).
    pub track_worn_name1: Vec<u8>,
    /// `track_worn_time` (an `int16_t`: `borg.time.now` is truncated).
    pub track_worn_time: i16,
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS)
}

/// `borg_timer(t)`: the turns since `t`.
fn borg_timer(st: &BorgState, t: i32) -> i32 {
    st.borg.time.now - t
}

/// `all_letters_nohjkl[i]` as a key (a C `char` widened to `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// `all_letters_nohjkl[swap]` in `borg_backup_swap`, where `swap` can be
/// -1 (an armour swap with no weapon swap, see docs/c-bugs.md). C then
/// reads the byte before the array: in both the C and the Rust build that
/// is alignment padding (0; checked with `objdump` on the harness
/// binaries), so the key is 0 and `borg_keypress` refuses it with its
/// "BAD KEY" note.
fn swap_letter(swap: i32) -> keycode_t {
    if swap == -1 {
        return 0;
    }
    letter(swap)
}

/// The bytes of a C `desc` buffer, up to its NUL (`%s`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format(fmt, desc))` with one `%s` (written as `{}`).
fn note_desc(st: &mut BorgState, before: &str, item: &borg_item, after: &str) {
    let mut s = before.as_bytes().to_vec();
    s.extend_from_slice(&desc(item));
    s.extend_from_slice(after.as_bytes());
    borg_note_bytes(st, &s);
}

/// `OPT(player, birth_randarts)`
fn randarts() -> bool {
    engine::player_opt(OPT_birth_randarts)
}

/// `borg_danger(borg.c.y, borg.c.x, 1, true, false)`: the danger here.
fn danger_here(st: &mut BorgState) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, y, x, 1, true, false)
}

/// `memcpy(&borg_items[to], &safe_items[from], sizeof(borg_item))`
fn from_safe(st: &mut BorgState, to: i32, from: i32) {
    st.items.items[to as usize] = st.items.safe_items[from as usize];
}

/// `borg_items[i].iqty--` / `++` (an `uint8_t`).
fn add_iqty(st: &mut BorgState, i: i32, d: i8) {
    let q = &mut st.items.items[i as usize].iqty;
    *q = q.wrapping_add_signed(d);
}

/// `borg.antibounce_count++` (an `int16_t`).
fn antibounce(st: &mut BorgState) {
    st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1);
}

/// `long` arithmetic stored back into an `int`: `(int)(a + b)`.
fn add_long(a: i32, b: i64) -> i32 {
    (i64::from(a) + b) as i32
}

fn native_identify_score(input: IdentifyScore) -> i32 {
    match input {
        IdentifyScore::Equipment { value, artifact, random_ego, marked } => {
            let mut score = 0;
            if artifact { score = add_long(value, 150000); }
            if random_ego { score = add_long(value, 100000); }
            if marked { score = add_long(value, 20000); }
            score
        }
        IdentifyScore::Pack { value, artifact, marked, worth_id } => {
            let mut score = 0;
            if artifact { score = add_long(value, 150000); }
            if marked { score = add_long(value, 20000); }
            else if worth_id { score = value; }
            score
        }
        IdentifyScore::Unaware { score, depth, kind } => {
            let depth = i64::from(depth);
            match kind {
                UnknownKind::Jewelry => add_long(score, depth * 5000),
                UnknownKind::Rod => add_long(score, depth * 3000),
                UnknownKind::Device => add_long(score, depth * 2000),
                UnknownKind::Consumable if depth >= 5 => add_long(score, depth * 500),
                UnknownKind::Food => add_long(score, depth * 10),
                _ => score,
            }
        }
    }
}

fn identify_priority(input: IdentifyScore) -> i32 {
    track_r::identify_score(input, native_identify_score)
}

/// Identify items if possible. Failure message handling can cancel the
/// selected keys if the identify action fails in the engine.
pub fn borg_test_stuff(st: &mut BorgState) -> bool {
    let mut selected = None;
    let mut best = -1;
    let mut inv_item_needs_id = false;
    let free_id = borg_spell_legal(st, IDENTIFY_RUNE);

    let mana = st.borg.tr(BI_CURSP);
    let legal = mana < 50 && borg_spell_legal(st, IDENTIFY_RUNE);
    if track_r::maintenance_check(Check::IdentifyRest { mana, legal }, || mana < 50 && legal) {
        let (y, x) = (st.borg.c.y, st.borg.c.x);
        if !borg_flow_misc::borg_check_rest(st, y, x) {
            return false;
        }
    }

    let danger = danger_here(st);
    if !track_r::maintenance_check(Check::IdentifyDanger(danger), || danger <= 1) {
        return false;
    }

    let needs_rune = |item: &borg_item| track_r::maintenance_check(
        Check::IdentifyCandidate { quantity: item.iqty, needs_rune: item.needs_ident },
        || item.iqty != 0 && item.needs_ident,
    );
    let prefers = |score, best| track_r::maintenance_check(
        Check::IdentifyPreference { score, best }, || score != 0 && score > best,
    );
    for slot in inven_wield()..quiver_end() {
        let item = &st.items.items[slot as usize];
        if !needs_rune(item) {
            continue;
        }
        let score = identify_priority(IdentifyScore::Equipment {
            value: item.value,
            artifact: item.art_idx != 0,
            random_ego: borg_ego_has_random_power(usize::from(item.ego_idx)),
            marked: borg_item_note_needs_id(st, item),
        });
        if prefers(score, best) {
            selected = Some(slot);
            best = score;
        }
    }

    for slot in 0..quiver_end() {
        let item = st.items.items[slot as usize];
        if !needs_rune(&item) {
            continue;
        }
        if slot < inven_wield() {
            inv_item_needs_id = true;
        }

        let marked = borg_item_note_needs_id(st, &item);
        let worth_id = !marked && (free_id || borg_item_worth_id(st, &item));
        let mut score = identify_priority(IdentifyScore::Pack {
            value: item.value, artifact: item.art_idx != 0, marked, worth_id,
        });
        if !item.aware {
            let depth = st.borg.tr(BI_MAXDEPTH);
            let kind = match u32::from(item.tval) {
                TV_RING | TV_AMULET => UnknownKind::Jewelry,
                TV_ROD => UnknownKind::Rod,
                TV_WAND | TV_STAFF => UnknownKind::Device,
                TV_POTION | TV_SCROLL => UnknownKind::Consumable,
                TV_FOOD => UnknownKind::Food,
                _ => UnknownKind::Other,
            };
            score = identify_priority(IdentifyScore::Unaware { score, depth, kind });
        }
        if prefers(score, best) {
            selected = Some(slot);
            best = score;
        }
    }

    let Some(slot) = selected else { return false; };
    let scroll = st.item_val.sv_scroll_identify;
    let plan = track_r::maintenance_plan(Stage::Identify, || Plan(&[Action::IdentifySpell, Action::IdentifyScroll]));
    if !plan.0.iter().any(|action| match action {
        Action::IdentifySpell => borg_spell(st, IDENTIFY_RUNE),
        Action::IdentifyScroll => crate::borg_item_use::borg_read_scroll(st, scroll),
        _ => unreachable!("identify action"),
    }) {
        return false;
    }

    let item = st.items.items[slot as usize];
    note_desc(st, "# Identifying ", &item, ".");
    let start = track_r::observing().then(|| st.io.queued_position());
    let (prefix, item_key) = if slot >= inven_wield() && slot < quiver_start() {
        (inv_item_needs_id.then_some(keycode_t::from(b'/')), letter(slot - inven_wield()))
    } else if slot >= quiver_start() {
        (Some(keycode_t::from(b'|')), (slot - quiver_start() + i32::from(b'0')) as keycode_t)
    } else {
        (None, letter(slot))
    };

    let keys = prefix.into_iter().chain([item_key, ESCAPE]);
    for key in keys.clone() {
        borg_keypress(st, key);
    }
    if let Some(start) = start {
        track_r::observe(Effect::MaintenanceSelection {
            selection: Selection::Identify,
            queue_matches: st.io.queued_since(start).eq(keys),
        });
    }
    true
}

/// Make sure that, if possible, the "best" ring is on the "right" (tight)
/// finger (`borg_swap_rings`), so that the other functions can assume the
/// right ring is "good for us" and should never be removed.
pub fn borg_swap_rings(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);
    let left = inven_left();
    let right = inven_right();

    if hole == -1 {
        return false;
    }
    let slots = pack_slots(st);
    if !track_r::ring_check(RingCheck::TwoPackSlots { hole, slots }, || (hole + 1) < slots) {
        return false;
    }

    let level_age = borg_timer(st, st.borg.time.level);
    let depth = st.borg.tr(BI_CDEPTH);
    if !track_r::ring_check(
        RingCheck::SwapWindow { level_age, depth },
        || level_age <= 1000 && depth == 0,
    ) {
        return false;
    }

    let fingers = Fingers {
        loose: st.items.items[left as usize].iqty != 0,
        tight: st.items.items[right as usize].iqty != 0,
        loose_one_ring: st.items.items[left as usize].one_ring,
        tight_one_ring: st.items.items[right as usize].one_ring,
    };
    let native = || if fingers.loose && !fingers.tight && !fingers.loose_one_ring {
        RingSwap::RemoveLoose
    } else if !fingers.tight || fingers.tight_one_ring {
        RingSwap::Keep
    } else {
        RingSwap::Compare
    };
    match track_r::ring_swap(fingers, native) {
        RingSwap::Keep => return false,
        RingSwap::RemoveLoose => {
            borg_note(st, "# Taking off naked loose ring.");
            queue_ring_change(st, RingChange::Loose, b't', left - inven_wield());
            return true;
        }
        RingSwap::Compare => {}
    }

    /*** Remove nasty "tight" rings ***/

    let v1: i32 = if st.items.items[left as usize].iqty == 0 {
        /* Take off the ring */
        st.items.items[hole as usize] = st.items.items[left as usize];

        /* Erase left ring */
        st.items.items[left as usize].iqty = 0;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let v1 = borg_power(st);

        /* Restore the ring */
        from_safe(st, left, left);

        /* Restore the hole */
        st.items.items[hole as usize].iqty = 0;
        v1
    } else {
        st.borg.power
    };

    /*** Consider taking off the "right" ring ***/

    /* Take off the ring */
    st.items.items[hole as usize] = st.items.items[right as usize];

    /* Erase the ring */
    st.items.items[right as usize].iqty = 0;

    /* Examine the inventory */
    crate::borg_trait::borg_notice(st, false);

    /* Evaluate the inventory */
    let v2 = borg_power(st);

    /* Restore the ring */
    from_safe(st, right, right);

    /* Restore the hole */
    st.items.items[hole as usize].iqty = 0;

    if track_r::observing() {
        track_r::observe(Effect::RingSwapTrial {
            right_restored: st.items.items[right as usize] == st.items.safe_items[right as usize],
            hole_empty: st.items.items[hole as usize].iqty == 0,
        });
    }

    /*** Swap rings if necessary ***/

    /* Remove "useless" ring */
    if track_r::ring_check(RingCheck::Improves { score: v2, power: v1 }, || v2 > v1) {
        /* Log */
        borg_note(st, "# Taking off less valuable right ring.");

        /* Take it off */
        if st.items.items[right as usize].iqty != 0 {
            queue_ring_change(st, RingChange::Tight, b't', right - inven_wield());
        }

        /* make sure one is on the left */
        if st.items.items[left as usize].iqty != 0 {
            borg_note(st, "# Taking off more valuable left ring.");
            queue_ring_change(st, RingChange::Loose, b't', left - inven_wield());
        }

        /* Success */
        return true;
    }

    /* fix the inventory */
    crate::borg_trait::borg_notice(st, true);

    /* Nope */
    false
}

/// Place our "best" ring on the "tight" finger if needed
/// (`borg_wear_rings`): each ring is tried on the left hand and the one
/// that gives the most "power" is worn. Only used when both ring fingers
/// are empty.
pub fn borg_wear_rings(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);
    let left = inven_left() as usize;

    let mut b_p: i32 = 0;
    let mut b_i: i32 = -1;

    let mut fix = false;

    if hole == -1 {
        return false;
    }

    let loose = st.items.items[left].iqty != 0;
    let tight = st.items.items[inven_right() as usize].iqty != 0;
    if !track_r::ring_check(RingCheck::EmptyFingers { loose, tight }, || !loose && !tight) {
        return false;
    }

    let slots = pack_slots(st);
    if !track_r::ring_check(RingCheck::TwoPackSlots { hole, slots }, || hole + 1 < slots) {
        return false;
    }
    let next_slot_empty = st.items.items[(hole + 1) as usize].iqty == 0;
    let hungry = st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = st.borg.tr(BI_ISWEAK) != 0;
    // The timer is only observed after the donor's other gates.
    let eligible = next_slot_empty && !hungry && !weak;
    let level_age = if eligible { borg_timer(st, st.borg.time.level) } else { 0 };
    if !track_r::ring_check(
        RingCheck::InitialWindow { next_slot_empty, hungry, weak, level_age },
        || eligible && level_age <= 2000,
    ) {
        return false;
    }

    /* Scan inventory */
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

        let (present, aware, value) = (item.iqty != 0, item.aware, item.value);
        if !track_r::ring_check(
            RingCheck::Candidate { present, aware, value },
            || present && aware && value != 0,
        ) {
            continue;
        }
        let randarts = randarts();
        let (artifact, identified, ring) = (item.art_idx != 0, item.ident, u32::from(item.tval) == TV_RING);
        if !track_r::ring_check(
            RingCheck::RingKind { randarts, artifact, identified, ring },
            || !(randarts && !identified && artifact) && ring,
        ) {
            continue;
        }
        let pack_before = track_r::observing().then(|| st.items.items[i as usize]);

        /* Wear new item */
        st.items.items[left] = st.items.items[i as usize];

        /* Only a single item */
        st.items.items[left].iqty = 1;

        /* Reduce the inventory quantity by one */
        add_iqty(st, i, -1);

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let measured = borg_power(st);
        let one_ring = st.items.items[i as usize].one_ring;
        let baseline = st.borg.power;
        let native = || if one_ring { baseline.wrapping_mul(2) } else { measured };
        let p = track_r::ring_score(one_ring, measured, baseline, native);

        st.items.items[left].iqty = 0;
        add_iqty(st, i, 1);
        if let Some(pack_before) = pack_before {
            track_r::observe(Effect::RingTrial {
                pack_restored: st.items.items[i as usize] == pack_before,
                loose_empty: st.items.items[left].iqty == 0,
            });
        }
        let existing = b_i >= 0;
        if !track_r::ring_check(
            RingCheck::ReplaceBest { score: p, best: b_p, existing },
            || !(existing && p < b_p),
        ) {
            continue;
        }

        /* Maintain the "best" */
        b_i = i;
        b_p = p;
    }

    /* Restore bonuses */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* No item */
    let power = st.borg.power;
    if b_i >= 0 && track_r::ring_check(RingCheck::Improves { score: b_p, power }, || b_p > power) {
        /* Get the item */
        let item = st.items.items[b_i as usize];

        /* Log */
        borg_note(st, "# Putting on best tight ring.");

        /* Log */
        note_desc(st, "# Wearing ", &item, ".");

        /* Wear it */
        queue_ring_change(st, RingChange::Wear, b'w', b_i);

        /* Did something */
        antibounce(st);
        return true;
    }

    /* Nope */
    false
}

fn queue_ring_change(st: &mut BorgState, change: RingChange, command: u8, slot: i32) {
    let start = track_r::observing().then(|| st.io.queued_position());
    let command = keycode_t::from(command);
    borg_keypress(st, command);
    let selection = letter(slot);
    borg_keypress(st, selection);
    if let Some(start) = start {
        let queue_matches = st.io.queued_since(start).eq([command, selection]);
        track_r::observe(Effect::RingChange { change, queue_matches });
    }
}

/// Try one backup item in its slot (`borg_backup_swap`'s per-item block,
/// up to the evaluation): wear `safe_items[i]` there, examine with
/// `borg_notice(false)` and return `(slot, danger)`, or `None` when the
/// item cannot be worn. The caller restores the slots.
fn backup_try(st: &mut BorgState, i: i32) -> Option<(i32, i32)> {
    /* Where does it go */
    let slot = borg_wield_slot(&st.items.items[i as usize]);

    /* safety check in case slot = -1 */
    if slot < 0 {
        return None;
    }

    /* Wear new item */
    from_safe(st, slot, i);

    /* Only a single item */
    st.items.items[slot as usize].iqty = 1;

    /* Reduce the inventory quantity by one */
    add_iqty(st, i, -1);

    /* Examine the benefits of the swap item */
    crate::borg_trait::borg_notice(st, false);

    /* Evaluate the power with the new item worn */
    Some((slot, danger_here(st)))
}

/// The resists that must not be swapped out
/// (`borg_backup_swap`'s "critical skills" tests).
fn lost_critical(st: &BorgState, save_rconf: i32, save_rblind: i32, save_fract: i32) -> [bool; 3] {
    let t = |i| st.borg.tr(i);
    [
        save_rconf != 0 && t(BI_RCONF) == 0,
        save_rblind != 0
            && (t(BI_RBLIND) == 0 && t(BI_RLITE) == 0 && t(BI_RDARK) == 0 && t(BI_SAV) < 100),
        save_fract != 0 && (t(BI_FRACT) == 0 && t(BI_SAV) < 100),
    ]
}

/// The swap item may not be used: an un-*ID*'d random artifact or a
/// curse that cannot be removed.
fn backup_forbidden(st: &BorgState, i: i32) -> [bool; 2] {
    let item = &st.items.items[i as usize];
    [randarts() && item.art_idx != 0 && !item.ident, item.cursed && !item.uncursable]
}

/// The emergency-swap choice (`borg_backup_swap`).
///
/// The candidate with the lower danger is worn; the weapon wins a tie. A
/// candidate that does not exist keeps the 9999 sentinel, so it can only be
/// chosen in a 9999 tie, where the acceptance threshold rejects the swap
/// anyway.
fn backup_swap_choice(armour_swap: i32, weapon_swap: i32, b_p1: i32, b_p2: i32) -> (i32, i32) {
    if b_p2 <= b_p1 {
        (b_p2, weapon_swap - 1)
    } else {
        (b_p1, armour_swap - 1)
    }
}

fn native_backup_swap(input: BackupSwap) -> i32 {
    let (danger, index) = backup_swap_choice(1, 2, input.armour_danger, input.weapon_danger);
    let limit = if input.near_unique { (input.avoidance * 2) / 3 } else { input.avoidance / 2 };
    if input.current_danger > danger && danger <= limit {
        index
    } else {
        -1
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

    let mut fix = false;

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

        let Some((slot, d)) = backup_try(st, i) else {
            return false;
        };
        fix = true;
        b_p1 = d;

        /* Restore the old item */
        from_safe(st, slot, slot);

        /* Restore the new item */
        from_safe(st, i, i);

        /* Examine the critical skills */
        let lost = lost_critical(st, save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p1 = 9999;
            }
        }

        /* Restore bonuses */
        if fix {
            crate::borg_trait::borg_notice(st, true);
        }

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(st, i) {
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

        let Some((slot, d)) = backup_try(st, i) else {
            return false;
        };
        fix = true;
        b_p2 = d;

        /* Examine the critical skills */
        let lost = lost_critical(st, save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p2 = 9999;
            }
        }

        /* Restore the old item (empty) */
        from_safe(st, slot, slot);

        /* Restore the new item */
        from_safe(st, i, i);

        /* Restore bonuses */
        if fix {
            crate::borg_trait::borg_notice(st, true);
        }

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(st, i) {
            if f {
                b_p2 = 9999;
            }
        }
    }

    let input = BackupSwap {
        armour_danger: b_p1,
        weapon_danger: b_p2,
        current_danger: p,
        avoidance: i32::from(st.borg.avoidance),
        near_unique: st.borg.near.unique != 0,
    };
    let choice = track_r::backup_swap(input, native_backup_swap);
    if choice >= 0 {
        let (b_p, swap) = if choice == 1 {
            (b_p2, st.trait_swap.weapon_swap - 1)
        } else {
            (b_p1, st.trait_swap.armour_swap - 1)
        };
        /* Log */
        borg_note(st, &format!("# Swapping backup.  ({} < {}).", b_p, p));

        /* Wear it */
        borg_keypress(st, keycode_t::from(b'w'));
        borg_keypress(st, swap_letter(swap));
        let left = inven_left();
        let right = inven_right();
        // The equipment prompt only appears when both rings are occupied.
        if st.items.items.get(swap as usize).is_some_and(|item| u32::from(item.tval) == TV_RING)
            && st.items.items[left as usize].iqty != 0
            && st.items.items[right as usize].iqty != 0
        {
            borg_keypress(st, letter(left - inven_wield()));
        }

        /* Did something */
        return true;
    }

    /* Nope */
    false
}

/// Wear `safe_items[i]` in `slot` (the old item goes to `hole`), evaluate
/// power and danger, then restore (`borg_wear_stuff`'s trial block).
fn wear_trial(st: &mut BorgState, hole: i32, slot: i32, i: i32) -> (i32, i32) {
    /* Take off old item */
    from_safe(st, hole, slot);

    /* Wear new item */
    from_safe(st, slot, i);

    /* Only a single item */
    st.items.items[slot as usize].iqty = 1;

    /* Reduce the inventory quantity by one */
    add_iqty(st, i, -1);

    /* Examine the inventory */
    crate::borg_trait::borg_notice(st, true);

    /* Evaluate the inventory */
    let p = borg_power(st);

    /* Evaluate local danger */
    let d = danger_here(st);

    /* Restore the old item */
    from_safe(st, slot, slot);

    /* Restore the new item */
    from_safe(st, i, i);

    /* Restore the hole */
    st.items.items[hole as usize].iqty = 0;

    if track_r::observing() {
        track_r::observe(Effect::WearTrial {
            pack_restored: st.items.items[i as usize] == st.items.safe_items[i as usize],
            equipment_restored: st.items.items[slot as usize] == st.items.safe_items[slot as usize],
            hole_quantity: st.items.items[hole as usize].iqty,
        });
    }

    (p, d)
}

fn native_wear_preference(input: WearPreference) -> bool {
    match input.target {
        WearTarget::OpenSlot => {
            if input.current_danger < input.candidate_danger {
                return false;
            }
            if input.candidate_power <= input.best_power + 50 {
                return false;
            }
        }
        WearTarget::OccupiedRing => {
            if input.candidate_power < input.best_power {
                return false;
            }
            if input.current_danger <= input.candidate_danger && input.current_danger != 0 {
                return false;
            }
        }
    }
    true
}

/// Wear useful equipment (`borg_wear_stuff`).
///
/// Look through the inventory for equipment that is better than the
/// current equipment, and take one step towards the world with the most
/// "power". With both hands full, a ring is now and then (or always, the
/// One Ring) tried on each hand.
pub fn borg_wear_stuff(st: &mut BorgState) -> bool {
    let left = inven_left();
    let right = inven_right();

    let mut b_i: i32 = -1;
    let mut b_ii: i32 = -1;

    let mut fix = false;

    /* Start with current power */
    let mut b_p: i32 = st.borg.power;

    /*  hack to prevent the swap till you drop loop */
    let hungry = st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = !hungry && st.borg.tr(BI_ISWEAK) != 0;
    if check_wear(WearCheck::Hungry { hungry, weak }, || hungry || weak) {
        return false;
    }

    /* We need an empty slot to simulate pushing equipment */
    let hole = borg_first_empty_inventory_slot(st);
    if hole == -1 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    let level_age = borg_timer(st, st.borg.time.level);
    let bounce = i32::from(st.borg.antibounce_count);
    if !check_wear(WearCheck::Timing { level_age, bounce }, || level_age <= 2000 && bounce <= 1300) {
        return false;
    }

    /* Scan inventory */
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

        /* reset this item marker */
        let mut recently_worn = false;

        let quantity = item.iqty;
        let aware = item.aware;
        let value = item.value;
        if !check_wear(WearCheck::Item { quantity, aware, value }, || quantity != 0 && aware && value != 0) {
            continue;
        }

        let random = randarts();
        let artifact = item.art_idx != 0;
        let identified = item.ident;
        if check_wear(
            WearCheck::UnidentifiedArtifact { random, artifact, identified },
            || random && artifact && !identified,
        ) {
            continue;
        }

        /* Do not consider wearing this item if I worn it already this level,
         * I might be stuck in a loop.
         */
        let wear = &st.wear;
        for o in 0..i32::from(wear.track_worn_num) {
            /* Examine the worn list */
            let same_artifact = wear.track_worn_num >= 1
                && wear.track_worn_name1[o as usize] == item.art_idx;
            let age = if same_artifact { borg_timer(st, i32::from(wear.track_worn_time)) } else { 0 };
            if check_wear(WearCheck::Worn { same_artifact, age }, || same_artifact && age > 10) {
                /* Recently worn item */
                recently_worn = true;
            }
        }

        /* Note and fail out */
        if recently_worn {
            let item = *item;
            note_desc(st, "# Not considering a ", &item, "; it was recently worn.");
            continue;
        }

        /* Where does it go */
        let slot = borg_wield_slot(item);

        /* Cannot wear this item */
        if slot < 0 {
            continue;
        }

        /* Do not wear certain items if I am over weight limit.  It induces
         * loops */
        if st.borg.tr(BI_ISENCUMB) != 0 {
            /* Compare Str bonuses */
            let m = OBJ_MOD_STR as usize;
            let current = st.items.items[slot as usize].modifiers[m];
            let candidate = item.modifiers[m];
            if check_wear(WearCheck::LosesStrength { current, candidate }, || current > candidate) {
                continue;
            }
        }

        /* Obtain danger */
        let danger = danger_here(st);

        /* If this is a ring and both hands are full, then check each hand
         * and compare the two.  If needed the tight ring can be removed then
         * the better ring placed there on.
         */

        /*** Process regular items and non full rings ***/

        /* Non ring, non full hands */
        let ring = slot == left;
        let loose_empty = ring && st.items.items[left as usize].iqty == 0;
        let tight_empty = ring && !loose_empty && st.items.items[right as usize].iqty == 0;
        if check_wear(
            WearCheck::OpenSlot { ring, loose_empty, tight_empty },
            || !ring || loose_empty || tight_empty,
        ) {
            /* Fix later */
            fix = true;
            let (mut p, d) = wear_trial(st, hole, slot, i);

            /* Need to be careful not to put the One Ring onto
             * the Left Hand
             */
            let one_ring = st.items.items[i as usize].one_ring;
            let loose_slot = one_ring && st.items.items[left as usize].tval == 0;
            if check_wear(WearCheck::LooseOneRing { one_ring, loose_slot }, || one_ring && loose_slot) {
                p = -99999;
            }

            let input = WearPreference {
                target: WearTarget::OpenSlot,
                candidate_power: p,
                best_power: b_p,
                candidate_danger: d,
                current_danger: danger,
            };
            if !track_r::wear_preferred(input, native_wear_preference) {
                continue;
            }

            /* Maintain the "best" */
            b_i = i;
            b_p = p;
        } /* non-rings, non full */

        // Even a non-ring reaching this point consumes the donor's draw.
        let draw = engine::randint0(100);
        track_r::observe(Effect::WearSelectionRoll { draw });
        let one_ring = draw != 10 && st.items.items[i as usize].one_ring;
        if check_wear(WearCheck::RingRoll { draw, one_ring }, || draw == 10 || one_ring) {
            let loose_empty = ring && st.items.items[left as usize].iqty == 0;
            let tight_empty = ring && !loose_empty && st.items.items[right as usize].iqty == 0;
            if check_wear(
                WearCheck::FullHands { ring, loose_empty, tight_empty },
                || ring && !loose_empty && !tight_empty,
            ) {
                for ii in right..=left {
                    /* Does One Ring need to be handled here? */
                    fix = true;
                    let (mut p, d) = wear_trial(st, hole, ii, i);

                    /* Need to be careful not to put the One Ring onto
                     * the Left Hand
                     */
                    let loose_slot = ii == left;
                    let one_ring = loose_slot && st.items.items[i as usize].one_ring;
                    if check_wear(WearCheck::LooseOneRing { one_ring, loose_slot }, || loose_slot && one_ring) {
                        p = -99999;
                    }

                    let input = WearPreference {
                        target: WearTarget::OccupiedRing,
                        candidate_power: p,
                        best_power: b_p,
                        candidate_danger: d,
                        current_danger: danger,
                    };
                    if !track_r::wear_preferred(input, native_wear_preference) {
                        continue;
                    }

                    /* Maintain the "best" */
                    b_i = i;
                    b_p = p;
                    b_ii = ii;
                }
            } /* ring, looking at replacing each ring */
        } /* Random ring check */
    } /* end scanning inventory */

    /* Restore bonuses */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* item */
    let current = st.borg.power;
    if check_wear(WearCheck::Improved { item: b_i, best: b_p, current }, || b_i >= 0 && b_p > current) {
        /* Get the item */
        let item = st.items.items[b_i as usize];

        /* (C copies the desc into an unused `target_ring_desc` here) */

        /* Remove old ring to make room for good one */
        let ring = b_ii >= right && u32::from(item.tval) == TV_RING;
        if check_wear(WearCheck::RemoveRing { chosen: b_ii, tight_slot: right, ring }, || b_ii >= right && ring) {
            /* Log */
            let mut s = b"# Removing ".to_vec();
            s.extend_from_slice(&desc(&st.items.items[b_ii as usize]));
            s.extend_from_slice(b" to make room for ");
            s.extend_from_slice(&desc(&item));
            s.push(b'.');
            borg_note_bytes(st, &s);

            /* Make room */
            queue_selected_wear(st, b't', letter(b_ii - inven_wield()));

            /* Did something */
            antibounce(st);
            return true;
        }

        /* Log */
        note_desc(st, "# Wearing ", &item, ".");

        /* Wear it */
        queue_selected_wear(st, b'w', letter(b_i));
        antibounce(st);

        /* Track the newly worn artifact item to avoid loops */
        let artifact = item.art_idx != 0;
        let space = artifact && st.wear.track_worn_num < st.wear.track_worn_size;
        if check_wear(WearCheck::Remember { artifact, space }, || artifact && space) {
            borg_note(st, "# Noting the wearing of artifact.");
            let w = &mut st.wear;
            w.track_worn_name1[w.track_worn_num as usize] = item.art_idx;
            w.track_worn_time = st.borg.time.now as i16;
            w.track_worn_num += 1;
        }
        return true;
    }

    /* Nope */
    false
}

fn queue_selected_wear(st: &mut BorgState, command: u8, selection: keycode_t) {
    let start = track_r::observing().then(|| st.io.queued_position());
    let keys = [keycode_t::from(command), selection];
    for key in keys {
        borg_keypress(st, key);
    }
    if let Some(start) = start {
        track_r::observe(Effect::WearCommand {
            remove_ring: command == b't',
            queue_matches: st.io.queued_since(start).eq(keys),
        });
    }
}

/// Order of the slots (`borg_best_stuff_order`).
fn borg_best_stuff_order(n: i32) -> u16 {
    let w = inven_wield();
    let native = || match n {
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
        _ => i32::from(NO_SLOT),
    };
    track_r::best_equipment_slot(n, w, || native() as u16)
}

/// `z_info->equip_slots_max`
fn equip_slots_max() -> usize {
    usize::from(engine::z_info().equip_slots_max)
}

/// Take one step in wearing the optimized equipment
/// (`borg_one_step_wearing_best`). The `skipping` counter is set once,
/// before the loop (better-borg-c milestone7 patch 0075).
fn borg_one_step_wearing_best(st: &mut BorgState, skip: i32) -> bool {
    let mut item_num = 0;
    if st.borg.goal.best_item.is_empty() {
        return false;
    }

    let mut remaining = skip;
    loop {
        let item = st.borg.goal.best_item[item_num];
        let change = item.tval != 0 || item.pval != 0 || item.sval != 0;
        if track_r::best_equipment_next(
            BestStep::Select { change, remaining },
            || change && remaining == 0,
        ) {
            break;
        }
        item_num += 1;
        if change {
            remaining -= 1;
        }
        if item_num >= equip_slots_max() {
            if !track_r::best_equipment_next(BestStep::RetainPending { skipped_last: change }, || change) {
                borg_clear_best(st);
                if skip == 0 {
                    st.borg.goal.do_best = false;
                }
            }
            return false;
        }
    }

    let slot = i32::from(borg_best_stuff_order(item_num as i32));
    let want = st.borg.goal.best_item[item_num];
    // Re-find the item because previous moves may have reordered the lists.
    let matches = |item: &borg_item| {
        let item = (item.pval, item.tval, item.sval);
        let wanted = (want.pval, want.tval, want.sval);
        track_r::best_equipment_next(BestStep::Match { item, wanted }, || item == wanted)
    };

    let occupied = st.items.items[slot as usize].iqty != 0;
    let native = || if want.home {
        if occupied { Movement::StoreCurrent } else { Movement::FetchHome }
    } else if occupied {
        Movement::RemoveCurrent
    } else {
        Movement::Wear
    };
    let movement = track_r::best_equipment_move(want.home, occupied, native);
    let position = track_r::observing().then(|| st.io.queued_position());
    match movement {
        Movement::StoreCurrent => {
            if borg_home_full(st) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            let command = keycode_t::from(b'd');
            let prompt = keycode_t::from(b'/');
            borg_keypress(st, command);
            borg_keypress(st, prompt);
            let selection = letter(slot - inven_wield());
            borg_keypress(st, selection);
            observe_best_step(st, position, movement, [command, prompt, selection]);
            true
        }
        Movement::FetchHome => {
            if borg_inventory_full(st) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            let n = usize::from(engine::z_info().store_inven_max);
            for (i, &menu) in SHOP_MENU_ITEMS.iter().enumerate().take(n) {
                let item = &st.store.shops[BORG_HOME].ware[i];
                if !matches(item) {
                    continue;
                }
                let qty = item.iqty;
                let menu = menu as i8 as keycode_t;
                let take = keycode_t::from(b'p');
                borg_keypress(st, menu);
                borg_keypress(st, take);
                if qty > 1 {
                    borg_keypress(st, KC_ENTER);
                }

                st.borg.goal.best_item[item_num].home = false;
                let keys = [menu, take].into_iter().chain((qty > 1).then_some(KC_ENTER));
                observe_best_step(st, position, movement, keys);
                return true;
            }
            crate::borg_think::borg_oops(st, "unable to find item in home");
            false
        }
        Movement::RemoveCurrent => {
            if borg_inventory_full(st) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            let command = keycode_t::from(b't');
            borg_keypress(st, command);
            let selection = letter(slot - inven_wield());
            borg_keypress(st, selection);
            observe_best_step(st, position, movement, [command, selection]);
            true
        }
        Movement::Wear => {
            for i in 0..quiver_start() {
                if !matches(&st.items.items[i as usize]) {
                    continue;
                }
                let command = keycode_t::from(b'w');
                borg_keypress(st, command);
                let selection = letter(i);
                borg_keypress(st, selection);
                st.borg.goal.best_item[item_num] = BorgBest::default();
                observe_best_step(st, position, movement, [command, selection]);
                return true;
            }
            crate::borg_think::borg_oops(st, "unable to find item in inventory");
            false
        }
    }
}

fn observe_best_step(
    st: &BorgState, position: Option<usize>, movement: Movement, keys: impl IntoIterator<Item = keycode_t>,
) {
    if let Some(position) = position {
        let queue_matches = st.io.queued_since(position).eq(keys);
        track_r::observe(Effect::BestEquipmentStep { movement, queue_matches });
    }
}

/// Helper of `borg_best_stuff` (`borg_best_stuff_aux`): try every usable
/// pack and home item in slot `n` of the order, then recurse.
fn borg_best_stuff_aux(
    st: &mut BorgState,
    n: i32,
    test: &mut [u16],
    best: &mut [u16],
    vp: &mut i32,
    restored: &mut Option<bool>,
) {
    /* Extract the slot */
    let order = borg_best_stuff_order(n);

    /* All done */
    if order == NO_SLOT {
        /* Examine */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate */
        let p = borg_power(st);

        /* Track best */
        if track_r::best_equipment_check(BestEquipmentCheck::Improves { score: p, best: *vp }, || p > *vp) {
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
    borg_best_stuff_aux(st, n + 1, test, best, vp, restored);

    let pack_size = i32::from(engine::z_info().pack_size);
    let total = pack_size + i32::from(engine::z_info().store_inven_max);

    /* Try other possible object combination */
    for i in 0..total {
        let in_pack = i < pack_size;
        /* the test list entry: pack index, or home index + 100 */
        let mark = if in_pack { i } else { (i - pack_size) + 100 };
        {
            let item = if in_pack {
                &st.items.items[i as usize]
            } else {
                &st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
            };

            let present = item.iqty != 0;
            let aware = item.aware;
            let valued = item.value != 0;
            let cursed = item.cursed;
            let removable = item.uncursable;
            if !track_r::best_equipment_check(
                BestEquipmentCheck::Item { present, aware, valued, cursed, removable },
                || present && aware && valued && !(cursed && !removable),
            ) {
                continue;
            }

            let random = randarts();
            let artifact = item.art_idx != 0;
            let identified = item.ident;
            if !track_r::best_equipment_check(
                BestEquipmentCheck::KnownArtifact { random, artifact, identified },
                || !(random && artifact && !identified),
            ) {
                continue;
            }

            let default_slot = borg_wield_slot(item);
            let right = if slot == default_slot { slot } else { inven_right() };
            let left = if slot != default_slot && slot == right { inven_left() } else { -1 };
            if !track_r::best_equipment_check(
                BestEquipmentCheck::Fits { tested: slot, default_slot, right, left },
                || slot == default_slot || (slot == right && default_slot == left),
            ) {
                continue;
            }
        }

        // The loose ring was chosen first. Reject its source from the tight slot.
        let duplicate_ring = slot == inven_right() && i32::from(test[nu - 1]) == mark;
        let protected = !duplicate_ring && st.items.items[slot as usize].one_ring;
        if !track_r::best_equipment_check(
            BestEquipmentCheck::Available { duplicate_ring, protected },
            || !duplicate_ring && !protected,
        ) {
            continue;
        }

        /* Wear the new item */
        st.items.items[slot as usize] = if in_pack {
            st.items.items[i as usize]
        } else {
            st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
        };

        /* Note the attempt */
        /* if in home, note by adding 100 to item number. */
        test[nu] = mark as u16;

        /* Use recursion to test other slot changes */
        borg_best_stuff_aux(st, n + 1, test, best, vp, restored);

        /* Restore equipment */
        from_safe(st, slot, slot);
        if let Some(ok) = restored {
            *ok &= st.items.items[slot as usize] == st.items.safe_items[slot as usize];
        }

    }
}

/// Attempt to instantiate the *best* possible equipment
/// (`borg_best_stuff`): out of everything worn, in the pack and in the
/// home. Only at home, once per trip to town; the changes are then made
/// one step at a time.
pub fn borg_best_stuff(st: &mut BorgState) -> bool {
    let shop = i32::from(st.think.shop_num);
    let home = BORG_HOME as i32;
    if !track_r::best_equipment_check(BestEquipmentCheck::AtHome { shop, home }, || shop == home) {
        return false;
    }

    /* if we don't need to do "best", check if we need to process the list */
    if !st.borg.goal.do_best {
        return borg_one_step_wearing_best(st, 0);
    }

    /* must have a free inventory slot and a free home slot */
    if borg_home_full(st) || borg_inventory_full(st) {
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
    let initial = st.borg.power;
    let mut value = initial;
    let mut restored = track_r::observing().then_some(true);
    borg_best_stuff_aux(st, 0, &mut test, &mut best, &mut value, &mut restored);

    /* Restore bonuses */
    crate::borg_trait::borg_notice(st, true);
    if let Some(restored) = restored {
        track_r::observe(Effect::BestEquipmentSearch { initial, selected: value, restored });
    }

    /* convert the list into a list of items we can find even if they */
    /* change locations due to picking up and dropping items */
    /* Make first change. */
    st.borg.goal.best_item = vec![BorgBest::default(); esm];
    let mut found = false;
    for (k, &i) in best.iter().enumerate() {
        /* Get choice: i */

        /* Ignore non-changes */
        let current = borg_best_stuff_order(k as i32);
        if !track_r::best_equipment_check(
            BestEquipmentCheck::Change { chosen: i, current },
            || i != current && i != NO_SLOT,
        ) {
            continue;
        }

        found = true;
        let item = if i < 100 {
            &st.items.items[usize::from(i)]
        } else {
            st.borg.goal.best_item[k].home = true;
            &st.store.shops[BORG_HOME].ware[usize::from(i - 100)]
        };

        /* hopefully this is enough to get a unique item */
        let (tval, pval, sval) = (item.tval, item.pval, item.sval);
        let b = &mut st.borg.goal.best_item[k];
        b.tval = tval;
        b.pval = pval;
        b.sval = sval;
    }
    /* if we didn't change anything, clear out the changes */
    if !found {
        borg_clear_best(st);
    }

    /* we have done our best optimization.  */
    st.borg.goal.do_best = false;

    /* if we are being super chatty, spit out the new list of best */
    if st.cfg(BORG_VERBOSE) != 0 {
        if found {
            for &b in &best {
                let item = if b >= 100 {
                    st.store.shops[BORG_HOME].ware[usize::from(b - 100)]
                } else {
                    st.items.items[usize::from(b)]
                };
                note_desc(st, "new best: ", &item, "");
            }
        } else {
            borg_note(st, "new best: no changes");
        }
    }

    borg_one_step_wearing_best(st, 0)
}

/// Clear out the "best" swap list and trigger to do another
/// (`borg_clear_best`).
pub fn borg_clear_best(st: &mut BorgState) {
    st.borg.goal.best_item = Vec::new();
    st.borg.goal.do_best = true;
}

/// Scan the item list and recharge items before leaving the level
/// (`borg_wear_recharge`). Rods are not recharged from this, except rods
/// of recall.
pub fn borg_wear_recharge(st: &mut BorgState) -> bool {
    let mut b_i: i32 = -1;
    let mut b_slot: i32 = -1;

    /* No resting in danger */
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    if !borg_flow_misc::borg_check_rest(st, y, x) {
        return false;
    }

    /* Not if hungry */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Look for an (wearable- non rod) item to recharge */
    /* (INVEN_TOTAL: the pack and the equipment) */
    for i in 0..quiver_start() {
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* skip items that are charged */
        if item.timeout == 0 {
            continue;
        }

        /* Where can it be worn? */
        let slot = borg_wield_slot(item);

        let rod = u32::from(item.tval) == TV_ROD;
        let recall = i32::from(item.sval) == st.item_val.sv_rod_recall;
        let town = rod && !recall && st.borg.tr(BI_CDEPTH) == 0;
        let plain_light = u32::from(item.tval) == TV_LIGHT
            && (i32::from(item.sval) == st.item_val.sv_light_torch
                || i32::from(item.sval) == st.item_val.sv_light_lantern);
        let input = RechargeCandidate { rod, recall, town, plain_light };
        if !track_r::wear_recharge_candidate(input, || !(rod && !recall && town || plain_light)) {
            continue;
        }

        /* note this one */
        b_i = i;
        b_slot = slot;
    }

    /* nothing found */
    if b_i == -1 {
        return false;
    }

    let equipped = b_i >= inven_wield();
    let rod = u32::from(st.items.items[b_i as usize].tval) == TV_ROD;
    let wearable = !(equipped || rod) && b_slot >= inven_wield();
    let native = || if equipped || rod {
        RechargeAction::Rest
    } else if wearable {
        RechargeAction::WearAndRest
    } else {
        RechargeAction::Ignore
    };
    let action = track_r::wear_recharge_action(equipped, rod, wearable, native);
    let observing = track_r::observing();
    let position = observing.then(|| st.io.queued_position());
    let wear_keys = match action {
        RechargeAction::Ignore => return false,
        RechargeAction::Rest => {
            let item = st.items.items[b_i as usize];
            note_desc(st, "# Waiting for '", &item, "' to Recharge.");
            None
        }
        RechargeAction::WearAndRest => {
            borg_note(st, "# Swapping Item for Recharge.");
            borg_keypress(st, ESCAPE);
            borg_keypress(st, keycode_t::from(b'w'));
            let selection = letter(b_i);
            borg_keypress(st, selection);
            Some([ESCAPE, keycode_t::from(b'w'), selection])
        }
    };
    let rest_keys = [
        keycode_t::from(b'R'),
        keycode_t::from(b'0' + REST_TURNS / 10),
        keycode_t::from(b'0' + REST_TURNS % 10),
        KC_ENTER,
    ];
    for key in rest_keys {
        borg_keypress(st, key);
    }
    if let Some(position) = position {
        let expected = wear_keys.into_iter().flatten().chain(rest_keys);
        let queue_matches = st.io.queued_since(position).eq(expected);
        track_r::observe(Effect::WearRecharge { action, queue_matches });
    }
    true

}

/// Check an item for being ammo (`borg_is_ammo`).
pub fn borg_is_ammo(tval: i32) -> bool {
    matches!(tval as u32, TV_SHOT | TV_ARROW | TV_BOLT)
}

/// `borg_init_item_wear`
pub fn borg_init_item_wear(st: &mut BorgState) {
    borg_free_item_wear(st);

    /* Track the worn items to avoid loops */
    let w = &mut st.wear;
    w.track_worn_num = 0;
    w.track_worn_size = 10;
    w.track_worn_time = 0;
    w.track_worn_name1 = vec![0; w.track_worn_size as usize];

    let z = engine::z_info();
    if i32::from(z.equip_slots_max) + i32::from(z.pack_size) >= 100 {
        engine::msg(st, b"pack size plus equipment slots exceeds 100.  Need a rewrite of best_item code");
        st.init.init_failure = true;
    }
}

/// `borg_free_item_wear`
pub fn borg_free_item_wear(st: &mut BorgState) {
    st.wear.track_worn_name1 = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ammo_tvals() {
        for tval in -2..300 {
            let want = tval == TV_SHOT as i32 || tval == TV_ARROW as i32 || tval == TV_BOLT as i32;
            assert_eq!(borg_is_ammo(tval), want, "tval {}", tval);
        }
    }

    /// v12R: the upstream emergency-swap rule. The lower danger wins and the
    /// weapon wins a tie; an absent candidate keeps the 9999 sentinel.
    #[test]
    fn emergency_swap_chooses_the_lower_danger() {
        // armour only: the armour is worn
        assert_eq!(backup_swap_choice(3, 0, 40, 9999), (40, 2));
        // weapon only: the weapon is worn
        assert_eq!(backup_swap_choice(0, 5, 9999, 30), (30, 4));
        // both: the lower danger wins
        assert_eq!(backup_swap_choice(3, 5, 40, 30), (30, 4));
        assert_eq!(backup_swap_choice(3, 5, 30, 40), (30, 2));
        // a tie goes to the weapon
        assert_eq!(backup_swap_choice(3, 5, 40, 40), (40, 4));
        // neither candidate: the sentinel is returned, and the acceptance
        // threshold rejects it, so no key is queued from it
        assert_eq!(backup_swap_choice(0, 0, 9999, 9999), (9999, -1));
    }
}
