//! Port of `borg-junk.c`: handle junk items or clear the inventory to make
//! space.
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
//! `borg_notice` / `borg_power`, and restore the slots exactly as C does
//! (`memcpy` from `safe_items` is a struct copy; `borg_drop_slow` only
//! undoes its `iqty--`). C reads the item through a pointer after the
//! restore, so the item is read again from `st.items.items` there. The
//! swap slots (`weapon_swap`, `armour_swap`) are re-read at each use:
//! `borg_notice(true)` recomputes them.

use crate::borg_danger::borg_danger;
use crate::borg_inventory::{borg_first_empty_inventory_slot, borg_item_worth_id};
use crate::borg_io::{borg_keypress, borg_keypresses, borg_note, borg_note_bytes, KC_ENTER};
use crate::borg_item::{borg_item_weight, inven_feet, inven_wield, quiver_end, quiver_start};
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_item_use::{borg_eat, borg_quaff_potion, borg_read_scroll};
use crate::borg_power::borg_power;
use crate::engine;
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_WORSHIPS_GOLD};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::{
    BI_AMISSILES, BI_AMMO_TVAL, BI_ASTFDEST, BI_ATELEPORTLVL, BI_ATPORTOTHER, BI_CCON, BI_CDEPTH,
    BI_CDEX, BI_CINT, BI_CLASS, BI_CLEVEL, BI_CSTR, BI_CURHP, BI_CWIS, BI_FOOD, BI_GOLD,
    BI_GOOD_S_CHG, BI_ISFULL, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT, BI_MAXCLEVEL, BI_MAXDEPTH,
    BI_MAXHP, BI_MAXSP, BI_QUIVER_SLOTS, BI_SPEED,
};
use crate::headers::list_options_h::OPT_birth_randarts;
use crate::headers::list_stats_h::{OBJ_MOD_CON, OBJ_MOD_DEX, OBJ_MOD_INT, OBJ_MOD_STR, OBJ_MOD_WIS};
use crate::headers::list_terrain_h::FEAT_FLOOR;
use crate::headers::list_tvals_h::*;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r::cleanup::{CleanupAction, CleanupCheck};
use crate::track_r::{self, disposal::{DisposalCheck, DisposalPath, DisposalValue, KnowledgeKind, PotionClass, PotionStat, ReserveReason, StackPricing}, effects::Effect, junk::{JunkGuard, JunkValue}};

/// `CLASS_WARRIOR` .. `CLASS_RANGER` (player-calcs.h class indexes)
const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_RANGER: i32 = 7;

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS)
}

/// `z_info->pack_size`
fn pack_size() -> i32 {
    i32::from(engine::z_info().pack_size)
}

/// `INVEN_TOTAL`
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// `borg_timer(t)`: the turns since `t`.
fn borg_timer(st: &BorgState, t: i32) -> i32 {
    st.borg.time.now - t
}

/// `all_letters_nohjkl[i]` as a key (a C `char` widened to `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A character literal as a key.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `'0' + n` as a key (C `int` converted to `keycode_t`).
fn digit(n: i32) -> keycode_t {
    (i32::from(b'0') + n) as keycode_t
}

/// The bytes of a C `desc` buffer, up to its NUL (`%s`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format(fmt, item->desc, ...))` with the description between
/// `before` and `after`.
fn note_desc(st: &mut BorgState, before: &str, i: i32, after: &str) {
    let mut s = before.as_bytes().to_vec();
    s.extend_from_slice(&desc(&st.items.items[i as usize]));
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

/// `borg_grids[borg.c.y][borg.c.x].feat != FEAT_FLOOR`
fn off_floor(st: &BorgState) -> bool {
    u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) != FEAT_FLOOR
}

/// `i == weapon_swap - 1` or `i == armour_swap - 1` (each swap is the
/// slot + 1, 0 = none; both read now, as C reads the globals).
fn is_swap(st: &mut BorgState, i: i32) -> bool {
    let w = st.trait_swap.weapon_swap;
    if w != 0 && i == w - 1 {
        return true;
    }
    let a = st.trait_swap.armour_swap;
    a != 0 && i == a - 1
}

/// `memcpy(&borg_items[to], &safe_items[from], sizeof(borg_item))`
fn from_safe(st: &mut BorgState, to: i32, from: i32) {
    st.items.items[to as usize] = st.items.safe_items[from as usize];
}

/// `borg_items[i].iqty += d` (an `uint8_t`).
fn add_iqty(st: &mut BorgState, i: i32, d: i8) {
    let q = &mut st.items.items[i as usize].iqty;
    *q = q.wrapping_add_signed(d);
}

/// `borg.antibounce_count++` (an `int16_t`).
fn antibounce(st: &mut BorgState) {
    st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1);
}

/// `value += n` with a `long` constant, stored back into an `int32_t`.
fn add_long(value: i32, n: i64) -> i32 {
    (i64::from(value) + n) as i32
}

/// The item gives a bonus to a stat (`modifiers[OBJ_MOD_STR..CON] > 0`).
fn stat_bonus(item: &borg_item) -> bool {
    [OBJ_MOD_STR, OBJ_MOD_INT, OBJ_MOD_WIS, OBJ_MOD_DEX, OBJ_MOD_CON]
        .iter()
        .any(|&m| item.modifiers[m as usize] > 0)
}

/// `item->tval == tval && item->sval == sval`
fn is(item: &borg_item, tval: u32, sval: i32) -> bool {
    u32::from(item.tval) == tval && i32::from(item.sval) == sval
}

/// `TV_DIGGING <= tval <= TV_SWORD` while wielding a digger.
fn weapon_while_digging(st: &BorgState, item: &borg_item) -> bool {
    let t = u32::from(item.tval);
    (TV_DIGGING..=TV_SWORD).contains(&t)
        && u32::from(st.items.items[inven_wield() as usize].tval) == TV_DIGGING
}

/// `borg_keypress` of the item letter for slot `b_i` (pack, `/` +
/// equipment letter, or `|` + quiver digit), as in `borg_drop_slow`.
fn slot_keys(st: &mut BorgState, b_i: i32) {
    if b_i < inven_wield() {
        borg_keypress(st, letter(b_i));
    } else if b_i < quiver_start() {
        borg_keypress(st, key(b'/'));

        borg_keypress(st, letter(b_i - inven_wield()));
    } else {
        /* Quiver Slot */
        borg_keypress(st, key(b'|'));
        borg_keypress(st, digit(b_i - quiver_start()));
    }
}

/// Check if there is an object that needs to be trashed under the borg
/// and destroy it (`borg_destroy_floor`).
pub fn borg_destroy_floor(st: &mut BorgState) -> bool {
    let (x, y) = (st.borg.c.x, st.borg.c.y);
    let t = st.cave.grid(x, y).take;
    if !track_r::cleanup_check(CleanupCheck::TrackedFloor { take: t }, || t != 0) {
        return false;
    }

    /* double check that there is an object here.  This is simulating doing */
    /* "look" so it is okay */
    if engine::top_floor_object(&st.access, x, y).is_none() {
        return false;
    }

    let take = st.takes.takes[usize::from(t)];
    if !track_r::cleanup_check(CleanupCheck::FloorJunk { value: take.value }, || take.value == -10) {
        return false;
    }

    let base = if take.kidx != 0 { engine::kind_base_name(take.kidx as usize) } else { None };
    if let Some(base) = base {
        let s = [b"# Destroying floor item ", base, engine::kind_name(take.kidx as usize)].concat();
        borg_note_bytes(st, &s);
    } else {
        borg_note(st, "# Destroying floor item.");
    }

    /* ignore it now */
    let start = track_r::observing().then(|| st.io.queued_position());
    let keys = [key(b'k'), key(b'-'), key(b'a'), key(b'a')];
    for key in keys {
        borg_keypress(st, key);
    }
    observe_cleanup_command(st, start, CleanupAction::Floor, keys);
    true
}

/// Attempt to consume an item as a method of destroying it
/// (`borg_consume`).
fn borg_consume(st: &mut BorgState, i: i32) -> bool {
    let item = st.items.items[i as usize];
    let sval = i32::from(item.sval);
    let class = match st.borg.tr(BI_CLASS) {
        CLASS_MAGE => PotionClass::Mage,
        CLASS_DRUID => PotionClass::Druid,
        CLASS_PRIEST => PotionClass::Priest,
        CLASS_NECROMANCER => PotionClass::Necromancer,
        _ => PotionClass::Other,
    };
    let v = &st.item_val;

    if !item.aware {
        return false;
    }

    /* Special destruction */
    match u32::from(item.tval) {
        TV_POTION => {
            /* Check the potion */
            if [
                v.sv_potion_slime_mold,
                v.sv_potion_cure_light,
                v.sv_potion_cure_serious,
                v.sv_potion_cure_critical,
                v.sv_potion_healing,
                v.sv_potion_star_healing,
                v.sv_potion_life,
                v.sv_potion_restore_life,
                v.sv_potion_restore_mana,
                v.sv_potion_heroism,
                v.sv_potion_berserk,
                v.sv_potion_resist_heat,
                v.sv_potion_resist_cold,
                v.sv_potion_infravision,
                v.sv_potion_detect_invis,
                v.sv_potion_cure_poison,
                v.sv_potion_speed,
                v.sv_potion_inc_exp,
            ]
            .contains(&sval)
            {
                /* Try quaffing the potion */
                return borg_quaff_potion(st, sval);
            }

            /* Gain one/lose one potions */
            let (str2, int2, wis2, dex2, con2) = (
                v.sv_potion_inc_str2,
                v.sv_potion_inc_int2,
                v.sv_potion_inc_wis2,
                v.sv_potion_inc_dex2,
                v.sv_potion_inc_con2,
            );
            let accepts = |stat, current| disposal_check(DisposalCheck::ConsumeStat { stat, current, class });
            if sval == str2 {
                if !accepts(PotionStat::Strength, st.borg.tr(BI_CSTR)) {
                    return false;
                }
                if borg_quaff_potion(st, sval) {
                    return true;
                }
                // Failed strength quaffs can fall through on colliding item IDs.
            }

            for (id, stat, trait_id) in [
                (int2, PotionStat::Intelligence, BI_CINT),
                (wis2, PotionStat::Wisdom, BI_CWIS),
                (dex2, PotionStat::Dexterity, BI_CDEX),
                (con2, PotionStat::Constitution, BI_CCON),
            ] {
                if sval == id {
                    return accepts(stat, st.borg.tr(trait_id)) && borg_quaff_potion(st, sval);
                }
            }
        }

        TV_SCROLL => {
            let scrolls = [
                v.sv_scroll_light,
                v.sv_scroll_monster_confusion,
                v.sv_scroll_trap_door_destruction,
                v.sv_scroll_satisfy_hunger,
                v.sv_scroll_dispel_undead,
                v.sv_scroll_blessing,
                v.sv_scroll_holy_chant,
                v.sv_scroll_holy_prayer,
            ];

            /* Check the scroll */
            if scrolls.contains(&sval) {
                /* Try reading the scroll */
                return borg_read_scroll(st, sval);
            }
        }

        TV_FOOD => {
            let grub = [v.sv_food_ration, v.sv_food_slime_mold, v.sv_food_waybread];

            /* Check the grub */
            if grub.contains(&sval) {
                /* Try eating the food (unless Bloated) */
                return disposal_check(DisposalCheck::ConsumeFood { full: st.borg.tr(BI_ISFULL) != 0 })
                    && borg_eat(st, i32::from(item.tval), sval);
            }
        }

        TV_MUSHROOM => {
            let grub = [
                v.sv_mush_second_sight,
                v.sv_mush_fast_recovery,
                v.sv_mush_cure_mind,
                v.sv_mush_restoring,
                v.sv_mush_emergency,
                v.sv_mush_terror,
                v.sv_mush_stoneskin,
                v.sv_mush_debility,
                v.sv_mush_sprinting,
                v.sv_mush_purging,
            ];

            /* Check the grub */
            if grub.contains(&sval) {
                /* Try eating the food (unless Bloated) */
                return disposal_check(DisposalCheck::ConsumeFood { full: st.borg.tr(BI_ISFULL) != 0 })
                    && borg_eat(st, i32::from(item.tval), sval);
            }
        }

        _ => {}
    }

    /* Nope */
    false
}

fn native_junk_guard(input: JunkGuard) -> bool {
    use JunkGuard::*;
    match input {
        Available { town_plan, requested, recalling } => !town_plan && requested && !recalling,
        Dangerous { danger, hp } => danger > hp / 10,
        KeepUnidentified { scroll, boots, aware, identified } => {
            (scroll && !aware) || (boots && !identified)
        }
        KeepUnvalued { below_chest, identified, value } => below_chest || (!identified && value > 0),
        ReserveSupply { always, restore_mana, max_mana, warrior_supply, warrior } => {
            (restore_mana && max_mana >= 1) || always || (warrior && warrior_supply)
        }
        ReserveTeleportLevel { scroll, available } => scroll && available < 1000,
        KeepForGold { value, worship, level, target, gold, cursed } => {
            value > 0 && ((worship || level < 10) || (target < gold && target != 0))
                && level <= 20 && !cursed
        }
        KeepAtDepth { depth, value } => [
            (5, 0), (10, 15), (15, 100), (30, 500), (40, 1000),
            (60, 1200), (80, 1400), (90, 1600), (95, 4800), (127, 5600),
        ].iter().any(|&(d, v)| depth < d && value > v),
        KeepRandomArtifact { enabled, artifact, identified } => enabled && artifact && !identified,
        SplitStack { quantity } => quantity > 1,
    }
}

fn native_junk_value(input: JunkValue) -> i32 {
    use JunkValue::*;
    match input {
        Uncharged { mut value, device, aware, quantity, charges } => {
            if device && aware && i32::from(quantity) > i32::from(charges) {
                value = 0;
            }
            value
        }
        Bonuses { mut value, raises_stat, matching_ammo } => {
            if raises_stat && value > 0 {
                value = add_long(value, 2000);
            }
            if matching_ammo && value > 0 {
                value = add_long(value, 5000);
            }
            value
        }
        Supply { mut value, reserve, digger, mismatched_ammo } => {
            if reserve {
                value = add_long(value, 5000);
            }
            if digger || mismatched_ammo {
                value = 0;
            }
            value
        }
    }
}

/// `borg_drop_junk`: "keep some stuff" (the +5000 list).
fn junk_keep_some(st: &BorgState, item: &borg_item) -> bool {
    if !item.aware {
        return false;
    }

    let v = &st.item_val;
    let always = is(item, TV_POTION, v.sv_potion_healing)
        || is(item, TV_POTION, v.sv_potion_star_healing)
        || is(item, TV_POTION, v.sv_potion_life)
        || is(item, TV_POTION, v.sv_potion_speed)
        || is(item, TV_ROD, v.sv_rod_drain_life)
        || is(item, TV_ROD, v.sv_rod_healing)
        || is(item, TV_STAFF, v.sv_staff_dispel_evil)
        || is(item, TV_STAFF, v.sv_staff_power)
        || is(item, TV_STAFF, v.sv_staff_holiness)
        || is(item, TV_WAND, v.sv_wand_drain_life)
        || is(item, TV_WAND, v.sv_wand_annihilation);
    let restore_mana = is(item, TV_POTION, v.sv_potion_restore_mana);
    let warrior_supply = is(item, TV_ROD, v.sv_rod_mapping)
        || is(item, TV_WAND, v.sv_wand_teleport_away);
    let supply = JunkGuard::ReserveSupply {
        always,
        restore_mana,
        max_mana: st.borg.tr(BI_MAXSP),
        warrior_supply,
        warrior: st.borg.tr(BI_CLASS) == CLASS_WARRIOR,
    };
    track_r::junk_guard(supply, native_junk_guard)
        || (item.ego_idx != 0 && borg_ego_has_random_power(usize::from(item.ego_idx)))
        || track_r::junk_guard(JunkGuard::ReserveTeleportLevel {
            scroll: is(item, TV_SCROLL, v.sv_scroll_teleport_level),
            available: st.borg.tr(BI_ATELEPORTLVL),
        }, native_junk_guard)
        || is(item, TV_SCROLL, v.sv_scroll_protection_from_evil)
}

/// Drop "junk" items, marking them for destruction (`borg_drop_junk`).
pub fn borg_drop_junk(st: &mut BorgState) -> bool {
    let guard = |input| track_r::junk_guard(input, native_junk_guard);
    let score = |input| track_r::junk_value(input, native_junk_value);
    let town_plan = st.borg.tr(BI_CDEPTH) == 0 && crate::borg_town_live::active(st)
        && st.cfg(crate::borg_headers::borg_h::BORG_TOWN_NO_STORES) == 0;
    if !guard(JunkGuard::Available {
        town_plan,
        requested: st.inventory.do_crush_junk,
        recalling: st.borg.goal.recalling != 0,
    }) {
        return false;
    }

    let mut b_i: i32 = -1;
    let mut fix = false;
    let mut b_p: i32 = st.borg.power;
    let mut value: i32 = 0;

    if guard(JunkGuard::Dangerous { danger: danger_here(st), hp: st.borg.tr(BI_CURHP) }) {
        return false;
    }

    /* Destroy actual "junk" items */
    for i in 0..pack_size() {
        let item = st.items.items[i as usize];
        let tval = u32::from(item.tval);

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* dont crush the swap */
        if is_swap(st, i) {
            continue;
        }

        /* dont crush our spell books */
        if engine::obj_kind_can_browse(item.kind as usize) {
            continue;
        }

        if guard(JunkGuard::KeepUnidentified {
            scroll: tval == TV_SCROLL,
            boots: tval == TV_BOOTS,
            aware: item.aware,
            identified: item.ident,
        }) {
            continue;
        }

        // The eventual note uses the last evaluated value, even for an item
        // rejected after this point.
        value = score(JunkValue::Uncharged {
            value: item.value,
            device: tval == TV_STAFF || tval == TV_WAND,
            aware: item.aware,
            quantity: item.iqty,
            charges: item.pval,
        });
        if guard(JunkGuard::KeepUnvalued {
            below_chest: tval < TV_CHEST,
            identified: item.ident,
            value,
        }) {
            continue;
        }

        let ammo_type = i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL);
        value = score(JunkValue::Bonuses {
            value,
            raises_stat: stat_bonus(&item),
            matching_ammo: ammo_type,
        });
        value = score(JunkValue::Supply {
            value,
            reserve: junk_keep_some(st, &item),
            digger: tval == TV_DIGGING,
            mismatched_ammo: matches!(tval, TV_SHOT | TV_ARROW | TV_BOLT) && !ammo_type,
        });

        if guard(JunkGuard::KeepForGold {
            value: item.value,
            worship: st.cfg(BORG_WORSHIPS_GOLD) != 0,
            level: st.borg.tr(BI_MAXCLEVEL),
            target: st.cfg(BORG_MONEY_SCUM_AMOUNT),
            gold: st.borg.tr(BI_GOLD),
            cursed: item.cursed,
        }) || guard(JunkGuard::KeepAtDepth { depth: st.borg.tr(BI_CDEPTH), value }) {
            continue;
        }

        if borg_item_note_needs_id(st, &item) || guard(JunkGuard::KeepRandomArtifact {
            enabled: randarts(),
            artifact: item.art_idx != 0,
            identified: item.ident,
        }) {
            continue;
        }

        /* Destroy one item */
        add_iqty(st, i, -1);

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let p = borg_power(st);

        /* Restore the item */
        from_safe(st, i, i);

        if track_r::observing() {
            track_r::observe(Effect::JunkTrial {
                restored: st.items.items[i as usize] == st.items.safe_items[i as usize],
            });
        }
        if track_r::junk_preference(p, b_p, || p > b_p) {
            b_p = p;
            b_i = i;
        }
    }

    if b_i != -1 {
        note_desc(st, "# Dropping junk ", b_i, &format!(" (valued at {})", value));

        let start = track_r::observing().then(|| st.io.queued_position());
        let slot_key = letter(b_i);
        borg_keypress(st, key(b'{'));
        borg_keypress(st, slot_key);
        borg_keypresses(st, b"borg ignore");
        borg_keypress(st, KC_ENTER);

        borg_keypress(st, key(b'd'));
        let drop_key = letter(b_i);
        borg_keypress(st, drop_key);
        let split = guard(JunkGuard::SplitStack { quantity: st.items.items[b_i as usize].iqty });
        if split {
            borg_keypress(st, key(b'1'));
            borg_keypress(st, KC_ENTER);
        }
        if let Some(start) = start {
            let expected = [key(b'{'), slot_key]
                .into_iter().chain(b"borg ignore".iter().copied().map(key))
                .chain([KC_ENTER, key(b'd'), drop_key])
                .chain(split.then_some([key(b'1'), KC_ENTER]).into_iter().flatten());
            track_r::observe(Effect::JunkCommand {
                queue_matches: st.io.queued_since(start).eq(expected),
            });
        }

        /* Success */
        return true;
    }

    /* re-examine the inventory */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* No need */
    st.inventory.do_crush_junk = false;

    /* Nothing to destroy */
    false
}

/// `borg_drop_hole`: "never crush cool stuff that we might be needing
/// later" (aware items only).
fn hole_cool_stuff(st: &BorgState, item: &borg_item) -> bool {
    let v = &st.item_val;
    disposal_check(DisposalCheck::KeepSpaceSupply {
        guaranteed: is(item, TV_POTION, v.sv_potion_healing)
            || is(item, TV_POTION, v.sv_potion_star_healing)
            || is(item, TV_POTION, v.sv_potion_life)
            || is(item, TV_POTION, v.sv_potion_speed)
            || is(item, TV_SCROLL, v.sv_scroll_protection_from_evil)
            || is(item, TV_SCROLL, v.sv_scroll_rune_of_protection),
        restore_mana: is(item, TV_POTION, v.sv_potion_restore_mana),
        mana: st.borg.tr(BI_MAXSP),
        teleport_level: is(item, TV_SCROLL, v.sv_scroll_teleport_level),
        escape_scrolls: st.borg.tr(BI_ATELEPORTLVL),
        healing_rod: is(item, TV_ROD, v.sv_rod_healing),
        mapping_rod: is(item, TV_ROD, v.sv_rod_mapping),
        quantity: item.iqty,
        teleport_wand: is(item, TV_WAND, v.sv_wand_teleport_away),
        teleports: st.borg.tr(BI_ATPORTOTHER),
        warrior: st.borg.tr(BI_CLASS) == CLASS_WARRIOR,
        light_rod: is(item, TV_ROD, v.sv_rod_light),
        light: st.borg.tr(BI_LIGHT),
    })
}

fn native_disposal_check(input: DisposalCheck) -> bool {
    use DisposalCheck::*;
    match input {
        BlockedTown { town_plan } => town_plan,
        MakeSpace { full, on_floor } => full && on_floor,
        CheckSpaceDanger { danger, hp } => danger > hp / 10,
        CheckSpaceDangerAgain { hp, max_hp } => hp == max_hp,
        ExcessSpaceDanger { danger, hp } => danger > (hp * 2) / 3,
        OverweightDanger { danger, hp } => danger > hp / 20,
        Overweight { depth, speed } => depth != 0 && speed < 110,
        KeepProtected { desperate } => !desperate,
        ConsumeFood { full } => !full,
        ConsumeStat { stat, current, class } => {
            use PotionClass::*;
            if current >= 118 {
                return false;
            }
            match stat {
                PotionStat::Strength => !matches!(class, Mage | Druid | Necromancer),
                PotionStat::Intelligence => matches!(class, Mage | Necromancer),
                PotionStat::Wisdom => matches!(class, Priest | Druid),
                PotionStat::Dexterity => !matches!(class, Mage | Priest | Druid | Necromancer),
                PotionStat::Constitution => true,
            }
        }
        KeepSpaceSupply {
            guaranteed, restore_mana, mana, teleport_level, escape_scrolls,
            healing_rod, mapping_rod, quantity, teleport_wand, teleports, warrior, light_rod, light,
        } => {
            (restore_mana && mana >= 1) || guaranteed || (teleport_level && escape_scrolls < 1000)
                || ((healing_rod || (mapping_rod && warrior)) && quantity <= 5)
                || (teleport_wand && warrior && teleports <= 8) || (light_rod && light <= 0)
        }
        KeepFood { food, supply } => food && supply < 5,
        KeepOverweightRod { light_rod, healing_rod, light } => (light_rod && light <= 0) || healing_rod,
        SpaceRank { found, after, best, weight, best_weight } => {
            !(found && after < best) && !(best == after && weight < best_weight)
        }
        OverweightRank { after, best } => !(after < best),
        AcceptOverweight { found, best, baseline } => found && best >= baseline,
        RetrySpace { desperate } => !desperate,
    }
}

fn native_disposal_value(input: DisposalValue) -> i32 {
    use DisposalValue::*;
    match input {
        Greed { gold, level, speed } => {
            let mut greed = (i64::from(gold) / 100 + 100) as i32;
            if greed < 500 && level > 35 { greed = 500; }
            if greed > 25000 { greed = 25000; }
            greed = greed.wrapping_sub((110 - speed).wrapping_mul(500));
            if greed <= 0 { greed = 0; }
            greed
        }
        AdjustWeight { mut power, value, weight, greed } => {
            let mut price = if value < 30000 { value } else { 30000 };
            if price < greed { price = 0; }
            power = power.wrapping_sub(price);
            power.wrapping_add(weight.wrapping_mul(100))
        }
        AdjustSpace { power, mut value, town_without_food } => {
            value /= 100;
            if town_without_food { value /= 500; }
            power.wrapping_sub(value)
        }
        SpaceBoost { mut value, stat, ammo, missiles, depth } => {
            if stat { value = add_long(value, 20000); }
            if ammo && value > 0 && missiles <= 35 && depth >= 1 {
                value = add_long(value, 5000);
            }
            value
        }
        SpaceReserve(reason) => match reason {
            ReserveReason::BootsOrWeapon => 10000,
            ReserveReason::Runes => 5000,
            ReserveReason::DesperatePass => 7000,
            ReserveReason::RandomEgo => 10000,
        },
        UnknownDepth { depth, kind, value } => match kind {
            KnowledgeKind::Jewelry => (i64::from(depth) * 5000) as i32,
            KnowledgeKind::Rod => (i64::from(depth) * 3000) as i32,
            KnowledgeKind::Device => (i64::from(depth) * 2000) as i32,
            KnowledgeKind::Consumable => (i64::from(depth) * 500) as i32,
            KnowledgeKind::Food => (i64::from(depth) * 10) as i32,
            _ => value,
        },
        UnidentifiedValue { value, kind } => match kind {
            KnowledgeKind::Ammo => add_long(value, 100),
            KnowledgeKind::Bow => add_long(value, 20000),
            KnowledgeKind::Digger => add_long(value, 10),
            KnowledgeKind::Weapon => add_long(value, 10000),
            KnowledgeKind::Armor => add_long(value, 15000),
            KnowledgeKind::Jewelry => add_long(value, 5000),
            KnowledgeKind::Device => add_long(value, 1000),
            _ => value,
        },
        StackPrice { quantity, unit, pricing } => {
            let qty = |value: i32| i32::from(quantity).wrapping_mul(value);
            let reserve = |value: i64| (i64::from(quantity) * value) as i32;
            use StackPricing::*;
            match pricing {
                Standard => qty(unit),
                Ring => qty(unit).wrapping_mul(10),
                Gear => qty(unit).wrapping_mul(5),
                Cloak { random_ego } => if random_ego { reserve(300000) } else { qty(unit) },
                Rod { reserve: keep } => if keep { reserve(300000) } else { qty(unit) },
                Staff { always, strong, strong_charges, destroys, destruction_charges } => {
                    if always || (strong && strong_charges < 2) || (destroys && destruction_charges < 2) {
                        reserve(300000)
                    } else { qty(unit / 2) }
                }
                Wand { reserve: keep } => if keep { reserve(300000) } else { qty(unit / 2) },
                Scroll { reserve: keep } => if keep { reserve(30000) } else { qty(unit / 10) },
                Potion { reserve: keep } => if keep { reserve(300000) } else { qty(unit / 10) },
                Other => qty(unit / 3),
            }
        },
    }
}

fn disposal_check(input: DisposalCheck) -> bool {
    track_r::disposal_check(input, native_disposal_check)
}

fn disposal_value(input: DisposalValue) -> i32 {
    track_r::disposal_value(input, native_disposal_value)
}

fn hole_stack_pricing(st: &BorgState, item: &borg_item) -> StackPricing {
    let v = &st.item_val;
    let sval = i32::from(item.sval);
    match u32::from(item.tval) {
        TV_RING => StackPricing::Ring,
        TV_AMULET | TV_BOW | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
        | TV_HELM | TV_CROWN | TV_SHIELD | TV_SOFT_ARMOR | TV_HARD_ARMOR | TV_DRAG_ARMOR => StackPricing::Gear,
        TV_CLOAK => StackPricing::Cloak {
            random_ego: item.ego_idx != 0 && borg_ego_has_random_power(usize::from(item.ego_idx)),
        },
        TV_ROD => StackPricing::Rod {
            reserve: [v.sv_rod_drain_life, v.sv_rod_acid_ball, v.sv_rod_elec_ball,
                v.sv_rod_fire_ball, v.sv_rod_cold_ball].contains(&sval),
        },
        TV_STAFF => StackPricing::Staff {
            always: sval == v.sv_staff_dispel_evil,
            strong: sval == v.sv_staff_power || sval == v.sv_staff_holiness,
            strong_charges: st.borg.tr(BI_GOOD_S_CHG),
            destroys: sval == v.sv_staff_destruction,
            destruction_charges: st.borg.tr(BI_ASTFDEST),
        },
        TV_WAND => StackPricing::Wand {
            reserve: [v.sv_wand_drain_life, v.sv_wand_teleport_away, v.sv_wand_acid_ball,
                v.sv_wand_elec_ball, v.sv_wand_fire_ball, v.sv_wand_cold_ball, v.sv_wand_annihilation,
                v.sv_wand_dragon_fire, v.sv_wand_dragon_cold].contains(&sval),
        },
        TV_SCROLL => StackPricing::Scroll {
            reserve: sval == v.sv_scroll_protection_from_evil || sval == v.sv_scroll_rune_of_protection,
        },
        TV_POTION => StackPricing::Potion {
            reserve: [v.sv_potion_healing, v.sv_potion_star_healing, v.sv_potion_life,
                v.sv_potion_restore_mana].contains(&sval),
        },
        _ => StackPricing::Other,
    }
}

fn knowledge_kind(tval: u32) -> KnowledgeKind {
    match tval {
        TV_SHOT | TV_ARROW | TV_BOLT => KnowledgeKind::Ammo,
        TV_BOW => KnowledgeKind::Bow,
        TV_DIGGING => KnowledgeKind::Digger,
        TV_HAFTED | TV_POLEARM | TV_SWORD => KnowledgeKind::Weapon,
        TV_BOOTS | TV_GLOVES | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK
        | TV_SOFT_ARMOR | TV_HARD_ARMOR | TV_DRAG_ARMOR => KnowledgeKind::Armor,
        TV_AMULET | TV_RING => KnowledgeKind::Jewelry,
        TV_ROD => KnowledgeKind::Rod,
        TV_STAFF | TV_WAND => KnowledgeKind::Device,
        TV_SCROLL | TV_POTION => KnowledgeKind::Consumable,
        TV_FOOD => KnowledgeKind::Food,
        _ => KnowledgeKind::Other,
    }
}

/// Drop something to make a free inventory slot (`borg_drop_hole`).
///
/// This function evaluates the possible worlds that result from
/// the getting rid of each inventory slot, and attempts to drop from
/// that slot which causes the best possible resulting world.
///
/// We attempt to avoid dropping unknown items by "rewarding" the
/// presence of unknown items by a massively heuristic value.
///
/// The borg makes two attempts to find something to drop.  The first
/// time important things are never dropped.  The second time, things
/// that are somewhat important, like things not identified yet, can be
/// considered.
///
/// If the Borg cannot find something to drop, which should only
/// happen if he fills up with artifacts, then he will probably act
/// rather twitchy for a while.
fn observe_disposal_command(st: &BorgState, start: Option<usize>, path: DisposalPath, consumed: bool) {
    if let Some(start) = start {
        let queued = st.io.queued_since(start).next().is_some();
        track_r::observe(Effect::DisposalCommand { path, consumed, queued });
    }
}

pub fn borg_drop_hole(st: &mut BorgState, desperate: bool) -> bool {
    let town_plan = st.borg.tr(BI_CDEPTH) == 0 && crate::borg_town_live::active(st)
        && st.cfg(crate::borg_headers::borg_h::BORG_TOWN_NO_STORES) == 0;
    if disposal_check(DisposalCheck::BlockedTown { town_plan }) {
        return false;
    }
    let mut b_i: i32 = -1;
    let mut b_p: i32 = 0;
    let mut b_w: i32 = 0;

    let mut fix = false;

    let full = st.items.items[(pack_slots(st) - 1) as usize].iqty != 0;
    if !disposal_check(DisposalCheck::MakeSpace { full, on_floor: full && !off_floor(st) }) {
        return false;
    }

    if st.borg.tr(BI_CDEPTH) != 0
        && disposal_check(DisposalCheck::CheckSpaceDanger {
            danger: danger_here(st), hp: st.borg.tr(BI_CURHP),
        })
        && (!disposal_check(DisposalCheck::CheckSpaceDangerAgain {
            hp: st.borg.tr(BI_CURHP), max_hp: st.borg.tr(BI_MAXHP),
        }) || disposal_check(DisposalCheck::ExcessSpaceDanger {
            danger: danger_here(st), hp: st.borg.tr(BI_CURHP),
        }))
    {
        return false;
    }

    /* Scan the inventory */
    for i in 0..pack_size() {
        let item = st.items.items[i as usize];
        let tval = u32::from(item.tval);

        let mut value_boost: i32 = 0;

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip "artifacts" */
        if item.art_idx != 0 {
            continue;
        }

        /* skip food */
        if disposal_check(DisposalCheck::KeepFood { food: tval == TV_FOOD, supply: st.borg.tr(BI_FOOD) }) {
            continue;
        }

        /* don't crush the swap weapon */
        if is_swap(st, i) {
            continue;
        }

        /* don't crush our spell books */
        if engine::obj_kind_can_browse(item.kind as usize) {
            continue;
        }

        let keep_protected = || disposal_check(DisposalCheck::KeepProtected { desperate });
        if tval == TV_BOOTS && !item.ident {
            if keep_protected() {
                continue;
            }
            value_boost = disposal_value(DisposalValue::SpaceReserve(ReserveReason::BootsOrWeapon));
        }
        if weapon_while_digging(st, &item) {
            if keep_protected() {
                continue;
            }
            value_boost = disposal_value(DisposalValue::SpaceReserve(ReserveReason::BootsOrWeapon));
        }
        if item.art_idx != 0 && !item.ident {
            continue;
        }
        if borg_item_note_needs_id(st, &item) {
            if keep_protected() {
                continue;
            }
            value_boost = disposal_value(DisposalValue::SpaceReserve(ReserveReason::Runes));
        }
        if desperate {
            value_boost = disposal_value(DisposalValue::SpaceReserve(ReserveReason::DesperatePass));
        } else if item.aware && hole_cool_stuff(st, &item) {
            continue;
        }
        if item.ego_idx != 0
            && borg_ego_has_random_power(usize::from(item.ego_idx))
            && !item.ident
        {
            if keep_protected() {
                continue;
            }
            value_boost = disposal_value(DisposalValue::SpaceReserve(ReserveReason::RandomEgo));
        }

        /* save the items value */
        let mut value = item.value.wrapping_add(value_boost);

        /* save the items weight */
        let w = i32::from(borg_item_weight(&item));

        /* Destroy the item */
        st.items.items[i as usize].iqty = 0;

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let mut p = borg_power(st);

        /* Restore the item */
        from_safe(st, i, i);
        if track_r::observing() {
            track_r::observe(Effect::DisposalTrial {
                path: DisposalPath::Space,
                restored: st.items.items[i as usize] == st.items.safe_items[i as usize],
            });
        }

        /* (C reads the item through its pointer from here on) */
        let item = st.items.items[i as usize];
        let tval = u32::from(item.tval);

        value = disposal_value(DisposalValue::SpaceBoost {
            value,
            stat: stat_bonus(&item),
            ammo: i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL),
            missiles: st.borg.tr(BI_AMISSILES),
            depth: st.borg.tr(BI_CDEPTH),
        });
        let pricing = if st.borg.tr(BI_CLEVEL) > 35 && item.aware {
            hole_stack_pricing(st, &item)
        } else {
            StackPricing::Standard
        };
        value = disposal_value(DisposalValue::StackPrice { quantity: item.iqty, unit: value, pricing });

        let kind = knowledge_kind(tval);
        if !item.aware && value > 0 {
            value = disposal_value(DisposalValue::UnknownDepth { depth: st.borg.tr(BI_MAXDEPTH), kind, value });
        }

        if !item.ident && value > 0 && borg_item_worth_id(st, &item) {
            value = disposal_value(DisposalValue::UnidentifiedValue { value, kind });
        }

        p = disposal_value(DisposalValue::AdjustSpace {
            power: p, value, town_without_food: st.borg.tr(BI_CDEPTH) == 0 && st.borg.tr(BI_FOOD) == 0,
        });
        if !track_r::disposal_rank(DisposalCheck::SpaceRank {
            found: b_i >= 0, after: p, best: b_p, weight: w, best_weight: b_w,
        }, native_disposal_check) {
            continue;
        }

        /* Maintain the "best" */
        b_i = i;
        b_p = p;
        b_w = w;
    }

    /* Examine the inventory */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* Attempt to destroy it */
    if b_i >= 0 {
        /* Debug */
        let gold = i64::from(st.borg.power) * 100 - i64::from(b_p);
        borg_note(st, &format!("# Junking {} gold (full)", gold));

        let start = track_r::observing().then(|| st.io.queued_position());
        if borg_consume(st, b_i) {
            observe_disposal_command(st, start, DisposalPath::Space, true);
            return true;
        }

        /* Message */
        note_desc(st, "# Dropping ", b_i, ".");

        /* Drop that item */
        /* inscribe "borg ignore". The borg crushes all items */
        /* on the floor that are inscribed this way */
        borg_keypress(st, key(b'{'));
        borg_keypress(st, letter(b_i));
        borg_keypresses(st, b"borg ignore");
        borg_keypress(st, KC_ENTER);

        /* drop it */
        borg_keypress(st, key(b'd'));
        borg_keypress(st, letter(b_i));
        if st.items.items[b_i as usize].iqty > 1 {
            borg_keypress(st, key(b'*'));
            borg_keypress(st, KC_ENTER);
        }

        observe_disposal_command(st, start, DisposalPath::Space, false);
        /* Success */
        return true;
    }

    /* if we got to here, we need to make room but have nothing we can crush */
    /* try again but allow more things to be crushed */
    if disposal_check(DisposalCheck::RetrySpace { desperate }) {
        return borg_drop_hole(st, true);
    }

    false
}

/// Drop "junk" when slow (in the dungeon) (`borg_drop_slow`).
///
/// We penalize the loss of both power and monetary value, and reward
/// the loss of weight that may be slowing us down.  The weight loss
/// is worth one gold per tenth of a pound.  This causes things like
/// lanterns and chests and spikes to be considered "annoying".
pub fn borg_drop_slow(st: &mut BorgState) -> bool {
    let town_plan = st.borg.tr(BI_CDEPTH) == 0 && crate::borg_town_live::active(st)
        && st.cfg(crate::borg_headers::borg_h::BORG_TOWN_NO_STORES) == 0;
    if disposal_check(DisposalCheck::BlockedTown { town_plan }) {
        return false;
    }
    let mut b_i: i32 = -1;
    let mut b_p: i32 = 0;

    let mut fix = false;

    if disposal_check(DisposalCheck::OverweightDanger {
        danger: danger_here(st), hp: st.borg.tr(BI_CURHP),
    }) || !disposal_check(DisposalCheck::Overweight {
        depth: st.borg.tr(BI_CDEPTH), speed: st.borg.tr(BI_SPEED),
    }) {
        return false;
    }

    let greed = disposal_value(DisposalValue::Greed {
        gold: st.borg.tr(BI_GOLD), level: st.borg.tr(BI_CLEVEL), speed: st.borg.tr(BI_SPEED),
    });

    /* Scan for junk */
    for i in 0..quiver_end() {
        let item = st.items.items[i as usize];
        let tval = u32::from(item.tval);
        let sval = i32::from(item.sval);

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip our equipment, but do not skip the quiver */
        if i >= pack_size() && i <= inven_feet() {
            continue;
        }

        /* don't crush the swap weapon */
        if is_swap(st, i) {
            continue;
        }

        /* Skip "good" unknown items (unless "icky") */
        if !item.ident && borg_item_worth_id(st, &item) {
            continue;
        }

        /* Do not crush Boots, they could be SPEED */
        if tval == TV_BOOTS && !item.ident {
            continue;
        }

        /* Skip artifacts */
        if randarts() && item.art_idx != 0 && !item.ident {
            continue;
        }
        if borg_item_note_needs_id(st, &item) {
            continue;
        }

        /* Don't crush weapons if we are wielding a digger */
        if weapon_while_digging(st, &item) {
            continue;
        }

        let rod = tval == TV_ROD && item.aware;
        if disposal_check(DisposalCheck::KeepOverweightRod {
            light_rod: rod && sval == st.item_val.sv_rod_light,
            healing_rod: rod && sval == st.item_val.sv_rod_healing,
            light: st.borg.tr(BI_LIGHT),
        }) {
            continue;
        }

        /* Destroy one of the items */
        add_iqty(st, i, -1);

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let mut p = borg_power(st);

        /* Restore the item */
        add_iqty(st, i, 1);

        /* (C reads the item through its pointer from here on) */
        let restored = st.items.items[i as usize];
        if track_r::observing() {
            track_r::observe(Effect::DisposalTrial {
                path: DisposalPath::Overweight,
                restored: restored == item,
            });
        }

        p = disposal_value(DisposalValue::AdjustWeight {
            power: p, value: restored.value, weight: i32::from(restored.weight), greed,
        });
        if !track_r::disposal_rank(DisposalCheck::OverweightRank {
            after: p, best: b_p,
        }, native_disposal_check) {
            continue;
        }

        /* Maintain the "best" */
        b_i = i;
        b_p = p;
    }

    /* Examine the inventory */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* Destroy "useless" things */
    if disposal_check(DisposalCheck::AcceptOverweight { found: b_i >= 0, best: b_p, baseline: st.borg.power }) {
        /* Message */
        let gain = i64::from(b_p) - i64::from(st.borg.power);
        let value = st.items.items[b_i as usize].value;
        borg_note(st, &format!("# Junking {} power (slow) value {}", gain, value));

        let start = track_r::observing().then(|| st.io.queued_position());
        if borg_consume(st, b_i) {
            observe_disposal_command(st, start, DisposalPath::Overweight, true);
            return true;
        }

        /* Message */
        note_desc(st, "# Dropping ", b_i, ".");

        /* inscribe "borg ignore". The borg crushes all items */
        /* on the floor that are inscribed this way */
        borg_keypress(st, key(b'{'));
        slot_keys(st, b_i);
        borg_keypresses(st, b"borg ignore");
        borg_keypress(st, KC_ENTER);

        /* Drop one item */
        borg_keypress(st, key(b'd'));
        slot_keys(st, b_i);
        if st.items.items[b_i as usize].iqty > 1 {
            borg_keypress(st, key(b'1'));
            borg_keypress(st, KC_ENTER);
        }

        observe_disposal_command(st, start, DisposalPath::Overweight, false);
        return true;
    }
    /* Nothing to destroy */
    false
}

fn cleanup_ready(st: &BorgState) -> bool {
    let hungry = st.borg.tr(BI_ISHUNGRY) != 0;
    let weak = st.borg.tr(BI_ISWEAK) != 0;
    if !track_r::cleanup_check(CleanupCheck::Rested { hungry, weak }, || !hungry && !weak) {
        return false;
    }

    let elapsed = borg_timer(st, st.borg.time.level);
    let bounces = st.borg.antibounce_count;
    track_r::cleanup_check(
        CleanupCheck::WithinLevelBudget { elapsed, bounces },
        || !(elapsed > 2000 || bounces > 150),
    )
}

fn observe_cleanup_command(
    st: &BorgState,
    start: Option<usize>,
    action: CleanupAction,
    keys: impl IntoIterator<Item = keycode_t>,
) {
    if let Some(start) = start {
        track_r::observe(Effect::CleanupCommand {
            action,
            queue_matches: st.io.queued_since(start).eq(keys),
        });
    }
}

/// Drop unwanted ammunition from the lowest eligible quiver slot.
pub fn borg_dump_quiver(st: &mut BorgState) -> bool {
    if !cleanup_ready(st) || off_floor(st) {
        return false;
    }

    let max_stack = engine::kb_info()[TV_ARROW as usize].max_stack;
    let class = st.borg.tr(BI_CLASS);
    let martial = class == CLASS_RANGER || class == CLASS_WARRIOR;
    let slots = i32::from(engine::z_info().quiver_size);
    let capacity = track_r::quiver_capacity(max_stack, slots, martial, || {
        let stack_capacity = if martial { (max_stack - 1) * 2 } else { max_stack - 1 };
        stack_capacity * slots
    });

    let mut selected = None;
    for slot in (quiver_start()..quiver_end()).rev() {
        let item = &st.items.items[slot as usize];
        if !track_r::cleanup_check(CleanupCheck::QuiverSlot { quantity: item.iqty }, || item.iqty != 0) {
            continue;
        }

        let matching = i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL);
        if track_r::cleanup_check(
            CleanupCheck::ProtectAmmo { cursed: item.cursed, matching },
            || !item.cursed && matching,
        ) {
            if track_r::cleanup_check(
                CleanupCheck::ValuableAmmo { to_damage: item.to_d, to_hit: item.to_h },
                || item.to_d > 0 && item.to_h > 0,
            ) || borg_item_note_needs_id(st, item) {
                continue;
            }

            let carried = st.borg.tr(BI_AMISSILES);
            if track_r::cleanup_check(
                CleanupCheck::WithinAmmoLimit { carried, capacity, to_damage: item.to_d, to_hit: item.to_h },
                || carried <= capacity && item.to_d >= 0 && item.to_h >= 0,
            ) {
                continue;
            }
        }

        // The donor unconditionally replaces its choice during this descending scan.
        if track_r::cleanup_check(CleanupCheck::PreferQuiver { slot, selected }, || true) {
            selected = Some(slot);
        }
    }

    let Some(slot) = selected else { return false; };
    note_desc(st, "# Dumping ", slot, ".  Bad ammo in quiver.");

    let start = track_r::observing().then(|| st.io.queued_position());
    borg_keypress(st, key(b'{'));
    borg_keypress(st, key(b'|'));
    let inscribe_key = digit(slot - quiver_start());
    borg_keypress(st, inscribe_key);
    borg_keypresses(st, b"borg ignore");
    borg_keypress(st, KC_ENTER);

    borg_keypress(st, key(b'd'));
    borg_keypress(st, key(b'|'));
    let drop_key = digit(slot - quiver_start());
    borg_keypress(st, drop_key);
    let quantity = st.items.items[slot as usize].iqty;
    let split = track_r::cleanup_check(CleanupCheck::SplitStack { quantity }, || quantity > 1);
    if split {
        borg_keypress(st, key(b'*'));
        borg_keypress(st, KC_ENTER);
    }

    let expected = [key(b'{'), key(b'|'), inscribe_key]
        .into_iter().chain(b"borg ignore".iter().copied().map(key))
        .chain([KC_ENTER, key(b'd'), key(b'|'), drop_key])
        .chain(split.then_some([key(b'*'), KC_ENTER]).into_iter().flatten());
    observe_cleanup_command(st, start, CleanupAction::Quiver, expected);
    antibounce(st);
    true
}

/// Try removing equipment. Select the last trial that meets the starting power.
pub fn borg_remove_stuff(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);
    if !track_r::cleanup_check(CleanupCheck::PackHole { slot: hole }, || hole != -1) || !cleanup_ready(st) {
        return false;
    }

    let baseline = st.borg.power;
    let mut selected = None;
    let mut tried = false;
    for slot in inven_wield()..inven_total() {
        let item = &st.items.items[slot as usize];
        if !track_r::cleanup_check(
            CleanupCheck::KnownEquipment { quantity: item.iqty, aware: item.aware },
            || item.iqty != 0 && item.aware,
        ) {
            continue;
        }

        let needs_id = borg_item_note_needs_id(st, item);
        if !track_r::cleanup_check(
            CleanupCheck::Removable { needs_id, cursed: item.cursed, one_ring: item.one_ring },
            || !(needs_id && !item.cursed) && !item.one_ring,
        ) {
            continue;
        }

        st.items.items[hole as usize] = st.items.items[slot as usize];
        from_safe(st, slot, hole);
        tried = true;
        crate::borg_trait::borg_notice(st, true);
        let power = borg_power(st);

        from_safe(st, slot, slot);
        // The donor restores only the quantity of the formerly empty slot.
        st.items.items[hole as usize].iqty = 0;
        if track_r::observing() {
            track_r::observe(Effect::RemovalTrial {
                equipment_restored: st.items.items[slot as usize] == st.items.safe_items[slot as usize],
                pack_empty: st.items.items[hole as usize].iqty == 0,
            });
        }

        if track_r::removal_preference(power, baseline, || power >= baseline) {
            selected = Some((slot, power));
        }
    }

    if tried {
        crate::borg_trait::borg_notice(st, true);
    }

    let Some((slot, power)) = selected else { return false; };
    note_desc(
        st, "# Removing ", slot,
        &format!(".  Power with: ({baseline}) Power w/o ({power})"),
    );

    let start = track_r::observing().then(|| st.io.queued_position());
    borg_keypress(st, key(b't'));
    let item_key = letter(slot - inven_wield());
    borg_keypress(st, item_key);
    observe_cleanup_command(st, start, CleanupAction::Equipment, [key(b't'), item_key]);
    antibounce(st);
    true
}
