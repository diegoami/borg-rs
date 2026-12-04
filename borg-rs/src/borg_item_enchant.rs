//! Port of `borg-item-enchant.c`: enchant weapons and armor.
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
//! `borg_enchant_to_h` and `borg_enchant_to_d` are copies of each other in
//! C (bonus, traits and scroll differ); here they are one function,
//! `enchant_weapon`, with the same tests in the same order.

use crate::borg_io::borg_keypress;
use crate::borg_item::{inven_wield, quiver_end, quiver_start};
use crate::borg_item_decurse::{borg_decurse_any, borg_decurse_armour, borg_decurse_weapon};
use crate::borg_item_use::{borg_activate_item, borg_read_scroll};
use crate::borg_magic::{borg_spell_fail, borg_spell_okay_fail};
use crate::engine;
use crate::borg_headers::borg_h::BORG_ENCHANT_LIMIT;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{
    borg_spells, BRAND_AMMUNITION, ENCHANT_ARMOUR, ENCHANT_WEAPON,
};
use crate::borg_headers::borg_trait_h::{
    BI_ABRAND, BI_AENCH_ARM, BI_AENCH_SARM, BI_AENCH_SWEP, BI_AENCH_TOD, BI_AENCH_TOH,
    BI_AMMO_POWER, BI_AMMO_TVAL, BI_CDEPTH, BI_ISBLIND, BI_ISCONFUSED, BI_NEED_BRAND_WEAPON,
    BI_NEED_ENCHANT_TO_A, BI_NEED_ENCHANT_TO_D, BI_NEED_ENCHANT_TO_H,
};
use crate::headers::list_tvals_h::{
    TV_BOOTS, TV_BOW, TV_CLOAK, TV_CROWN, TV_DIGGING, TV_DRAG_ARMOR, TV_GLOVES, TV_HAFTED,
    TV_HARD_ARMOR, TV_HELM, TV_POLEARM, TV_SHIELD, TV_SOFT_ARMOR, TV_SWORD,
};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::item_maintenance::{Action, Check, Plan, Rank, Selection, Stage};

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`). `i` is never negative here.
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `INVEN_BOW`
fn inven_bow() -> i32 {
    inven_wield() + 1
}

/// `INVEN_BODY`
fn inven_body() -> i32 {
    inven_wield() + 6
}

/// `INVEN_TOTAL`
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// `borg_timer(t)`: the turns since `t`.
fn borg_timer(st: &BorgState, t: i32) -> i32 {
    st.borg.time.now - t
}

/// Is there a pack item (`iqty` set) with one of these tvals? (The
/// `found` scans of `borg_pick_armor` / `borg_pick_weapon`.)
fn pack_has(st: &BorgState, tvals: &[u32]) -> bool {
    let pack = i32::from(engine::z_info().pack_size);
    (0..pack).any(|e| {
        let it = &st.items.items[e as usize];
        it.iqty != 0 && tvals.contains(&u32::from(it.tval))
    })
}

/// The "Skip boring items" test: with the spell (65% fail allowed) or a
/// "*enchant*" scroll (`star_trait`) an item is done at `limit`, else at 8.
/// `borg_spell_okay_fail` is tested first, as in C (it has no side
/// effects).
fn enchanted(st: &BorgState, spell: borg_spells, star_trait: u32, bonus: i32, limit: i32) -> bool {
    let strong = borg_spell_okay_fail(st, spell, 65) || st.borg.tr(star_trait) >= 1;
    let native = || if strong { bonus >= limit } else { bonus >= 8 };
    track_r::maintenance_check(Check::Done { bonus, limit, strong }, native)
}

fn any_supply(first: i32, second: impl FnOnce() -> i32) -> bool {
    let second = if first == 0 { second() } else { 0 };
    track_r::maintenance_check(Check::AnySupply { first, second }, || first != 0 || second != 0)
}

fn enchantable(item: &borg_item, digger: bool) -> bool {
    track_r::maintenance_check(
        Check::EnchantCandidate { quantity: item.iqty, identified: item.ident, digger },
        || item.iqty != 0 && item.ident && !digger,
    )
}

fn ammo_candidate(st: &BorgState, item: &borg_item, minimum: u8) -> bool {
    let matches = item.iqty >= minimum && item.ident && i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL);
    track_r::maintenance_check(
        Check::Ammo { quantity: item.iqty, minimum, identified: item.ident, matches },
        || item.iqty >= minimum && item.ident && matches,
    )
}

fn queue_target(st: &mut BorgState, selection: Selection, prefix: Option<keycode_t>, target: keycode_t) {
    let start = track_r::observing().then(|| st.io.queued_position());
    let keys = prefix.into_iter().chain([target]);
    for key in keys.clone() {
        borg_keypress(st, key);
    }
    if let Some(start) = start {
        track_r::observe(Effect::MaintenanceSelection {
            selection,
            queue_matches: st.io.queued_since(start).eq(keys),
        });
    }
}

/// Select armour from the same inventory menu the donor uses.
fn borg_pick_armor(st: &mut BorgState, slot: i32) {
    let (prefix, target) = if slot >= inven_wield() {
        let found = pack_has(st, &[
            TV_BOOTS, TV_GLOVES, TV_CLOAK, TV_CROWN, TV_HELM, TV_SHIELD,
            TV_SOFT_ARMOR, TV_HARD_ARMOR, TV_DRAG_ARMOR,
        ]);
        (found.then_some(key(b'/')), letter(slot - inven_wield()))
    } else {
        (None, letter(slot))
    };
    queue_target(st, Selection::Armour, prefix, target);
}

/// Select a pack, equipment, or quiver weapon as in the donor.
fn borg_pick_weapon(st: &mut BorgState, slot: i32, selection: Selection) {
    let (prefix, target) = if slot < inven_wield() {
        (None, letter(slot))
    } else {
        let found = pack_has(st, &[TV_BOW, TV_DIGGING, TV_HAFTED, TV_POLEARM, TV_SWORD]);
        if slot < quiver_start() {
            (found.then_some(key(b'/')), letter(slot - inven_wield()))
        } else {
            let switch = found
                || st.items.items[inven_wield() as usize].iqty != 0
                || st.items.items[inven_bow() as usize].iqty != 0;
            (switch.then_some(key(b'|')), (i32::from(b'0') + (slot - quiver_start())) as keycode_t)
        }
    };
    queue_target(st, selection, prefix, target);
}

fn start_enchant(st: &mut BorgState, star: i32, plain: i32, spell: borg_spells) -> bool {
    use Action::*;
    track_r::maintenance_plan(Stage::Enchant, || Plan(&[StarScroll, Scroll, Spell]))
        .0.iter().any(|action| match action {
            StarScroll => borg_read_scroll(st, star),
            Scroll => borg_read_scroll(st, plain),
            Spell => borg_spell_fail(st, spell, 65),
            _ => unreachable!("enchant source"),
        })
}

fn prefers_bonus(bonus: i32, best: i32, found: bool, rank: Rank, native: impl FnOnce() -> bool) -> bool {
    track_r::maintenance_check(Check::Rank { bonus, best, found, rank }, native)
}

/// Enchant armor, not including my swap armour
fn borg_enchant_to_a(st: &mut BorgState) -> bool {
    let mut b_i = -1;
    let mut b_a = 99;

    /* Nothing to enchant */
    if !any_supply(st.borg.tr(BI_NEED_ENCHANT_TO_A), || 0) {
        return false;
    }

    /* Need "enchantment" ability */
    if !any_supply(st.borg.tr(BI_AENCH_ARM), || st.borg.tr(BI_AENCH_SARM)) {
        return false;
    }

    let limit = st.cfg(BORG_ENCHANT_LIMIT);

    /* Look for armor that needs enchanting */
    for i in inven_body()..inven_total() {
        let item = &st.items.items[i as usize];

        if !enchantable(item, false) {
            continue;
        }

        /* Obtain the bonus */
        let a = i32::from(item.to_a);

        /* Skip "boring" items */
        if enchanted(st, ENCHANT_ARMOUR, BI_AENCH_SARM, a, limit) {
            continue;
        }

        /* Find the least enchanted item */
        if !prefers_bonus(a, b_a, b_i >= 0, Rank::Least, || b_i < 0 || b_a >= a) {
            continue;
        }

        /* Save the info */
        b_i = i;
        b_a = a;
    }

    /* Nothing */
    if b_i < 0 {
        return false;
    }

    /* Enchant it */
    let sv_star = st.item_val.sv_scroll_star_enchant_armor;
    let sv_plain = st.item_val.sv_scroll_enchant_armor;
    if start_enchant(st, sv_star, sv_plain, ENCHANT_ARMOUR)
    {
        borg_pick_armor(st, b_i);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// Which weapon bonus `enchant_weapon` works on.
#[derive(Clone, Copy)]
enum Bonus {
    /// `borg_enchant_to_h`
    ToHit,
    /// `borg_enchant_to_d`
    ToDam,
}

impl Bonus {
    fn of(self, item: &borg_item) -> i32 {
        match self {
            Bonus::ToHit => i32::from(item.to_h),
            Bonus::ToDam => i32::from(item.to_d),
        }
    }
}

/// `borg_enchant_to_h` / `borg_enchant_to_d`: enchant weapons to hit or
/// to dam (the swap weapon and, failing that, the ammo too).
fn enchant_weapon(st: &mut BorgState, bonus: Bonus) -> bool {
    let mut b_i = -1;
    let mut b_a = 99;

    let (need, swap_needs, ability, sv_scroll) = match bonus {
        Bonus::ToHit => (
            BI_NEED_ENCHANT_TO_H,
            st.trait_swap.enchant_weapon_swap_to_h,
            BI_AENCH_TOH,
            st.item_val.sv_scroll_enchant_weapon_to_hit,
        ),
        Bonus::ToDam => (
            BI_NEED_ENCHANT_TO_D,
            st.trait_swap.enchant_weapon_swap_to_d,
            BI_AENCH_TOD,
            st.item_val.sv_scroll_enchant_weapon_to_dam,
        ),
    };

    /* Nothing to enchant */
    if !any_supply(st.borg.tr(need), || swap_needs) {
        return false;
    }

    /* Need "enchantment" ability */
    if !any_supply(st.borg.tr(ability), || st.borg.tr(BI_AENCH_SWEP)) {
        return false;
    }

    let limit = st.cfg(BORG_ENCHANT_LIMIT);

    /* Look for a weapon that needs enchanting */
    for i in inven_wield()..=inven_bow() {
        let item = &st.items.items[i as usize];

        if !enchantable(item, u32::from(item.tval) == TV_DIGGING) {
            continue;
        }

        /* Obtain the bonus */
        let a = bonus.of(item);

        /* Skip "boring" items */
        if enchanted(st, ENCHANT_WEAPON, BI_AENCH_SWEP, a, limit) {
            continue;
        }

        if i == inven_bow() {
            let power = st.borg.tr(BI_AMMO_POWER);
            let special = item.art_idx != 0 || item.ego_idx != 0;
            if track_r::maintenance_check(Check::LowPowerBow { power, special }, || power < 3 && !special) {
                continue;
            }
        }

        /* Find the least enchanted item */
        if !prefers_bonus(a, b_a, b_i >= 0, Rank::Least, || b_i < 0 || b_a >= a) {
            continue;
        }

        /* Save the info */
        b_i = i;
        b_a = a;
    }
    let weapon_swap = st.trait_swap.weapon_swap;
    if weapon_swap != 0 {
        let mut skip = false;
        let item = &st.items.items[(weapon_swap - 1) as usize];

        /* Skip my swap digger and anything unid'd */
        let digger = u32::from(item.tval) == TV_DIGGING;
        if track_r::maintenance_check(Check::SwapCandidate { identified: item.ident, digger }, || item.ident && !digger) {
            /* Obtain the bonus */
            let s_a = bonus.of(item);

            /* Skip items that are already enchanted */
            if enchanted(st, ENCHANT_WEAPON, BI_AENCH_SWEP, s_a, limit) {
                skip = true;
            }

            /* Find the least enchanted item */
            if prefers_bonus(s_a, b_a, b_i >= 0, Rank::Swap, || b_a > s_a) && !skip {
                /* Save the info */
                b_i = weapon_swap - 1;
                b_a = s_a;
            }
        }
    }
    /* Nothing, check ammo */
    if b_i < 0 {
        /* look through inventory for ammo */
        for i in quiver_start()..quiver_end() {
            /* Only enchant ammo if we have a good shooter,
             * otherwise, store the enchants in the home.
             * (borg_enchant_to_d tests BI_AMMO_POWER < 3 a second time:
             * no effect.) */
            let bow = &st.items.items[inven_bow() as usize];
            let power = st.borg.tr(BI_AMMO_POWER);
            let special = bow.art_idx != 0 || bow.ego_idx != 0;
            if !track_r::maintenance_check(Check::AmmoLauncher { power, special }, || power >= 3 && special) {
                continue;
            }

            let item = &st.items.items[i as usize];
            if !ammo_candidate(st, item, 5) {
                continue;
            }

            /* Obtain the bonus  */
            let a = bonus.of(item);

            /* Skip items that are already enchanted */
            if enchanted(st, ENCHANT_WEAPON, BI_AENCH_SWEP, a, 10) {
                continue;
            }

            /* Find the least enchanted item */
            if !prefers_bonus(a, b_a, b_i >= 0, Rank::Least, || b_i < 0 || b_a >= a) {
                continue;
            }

            /* Save the info  */
            b_i = i;
            b_a = a;
        }
    }

    /* Nothing */
    if b_i < 0 {
        return false;
    }

    /* Enchant it */
    let sv_star = st.item_val.sv_scroll_star_enchant_weapon;
    if start_enchant(st, sv_star, sv_scroll, ENCHANT_WEAPON) {
        let selection = match bonus {
            Bonus::ToHit => Selection::Hit,
            Bonus::ToDam => Selection::Damage,
        };
        borg_pick_weapon(st, b_i, selection);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// Brand Bolts
fn borg_brand_weapon(st: &mut BorgState) -> bool {
    let mut b_i = -1;
    let mut b_a = 0;

    /* Nothing to brand */
    if !any_supply(st.borg.tr(BI_NEED_BRAND_WEAPON), || 0) {
        return false;
    }

    /* Need "brand" ability */
    if !any_supply(st.borg.tr(BI_ABRAND), || 0) {
        return false;
    }

    /* look through inventory for ammo */
    for i in quiver_start()..quiver_end() {
        let item = &st.items.items[i as usize];

        if !ammo_candidate(st, item, 20) {
            continue;
        }

        /* Obtain the bonus  */
        let a = i32::from(item.to_h);

        /* Skip branded items */
        if !track_r::maintenance_check(Check::Unbranded { ego: item.ego_idx }, || item.ego_idx == 0) {
            continue;
        }

        /* Find the most enchanted item */
        if !prefers_bonus(a, b_a, b_i >= 0, Rank::Greatest, || b_i < 0 || b_a <= a) {
            continue;
        }

        /* Save the info  */
        b_i = i;
        b_a = a;
    }

    /* Nothing to Brand */
    if b_i == -1 {
        return false;
    }

    /* Enchant it */
    let act = st.act.firebrand;
    let plan = track_r::maintenance_plan(Stage::BrandAmmo, || Plan(&[Action::BrandActivation, Action::BrandSpell]));
    if plan.0.iter().any(|action| match action {
        Action::BrandActivation => borg_activate_item(st, act),
        Action::BrandSpell => borg_spell_fail(st, BRAND_AMMUNITION, 65),
        _ => unreachable!("branding source"),
    }) {
        borg_pick_weapon(st, b_i, Selection::Brand);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// Enchant things
pub fn borg_enchanting(st: &mut BorgState) -> bool {
    use Action::*;
    let blind = st.borg.tr(BI_ISBLIND) != 0;
    let confused = !blind && st.borg.tr(BI_ISCONFUSED) != 0;
    if !track_r::maintenance_check(Check::Sight { blind, confused }, || !blind && !confused) {
        return false;
    }

    let turns = borg_timer(st, st.borg.time.level);
    let depth = st.borg.tr(BI_CDEPTH);
    let available = || !((turns > 5500 && depth >= 1) || (turns > 3501 && depth == 0));
    if !track_r::maintenance_check(Check::EnchantClock { turns, depth }, available) {
        return false;
    }

    let decurse = track_r::maintenance_plan(Stage::Decurse, || Plan(&[DecurseArmour, DecurseWeapon, DecurseAny]));
    if decurse.0.iter().any(|action| match action {
        DecurseArmour => borg_decurse_armour(st),
        DecurseWeapon => borg_decurse_weapon(st),
        DecurseAny => borg_decurse_any(st),
        _ => unreachable!("decurse route"),
    }) {
        return true;
    }

    // Read depth again after the original decurse attempts.
    let depth = st.borg.tr(BI_CDEPTH);
    if !track_r::maintenance_check(Check::InTown(depth), || depth == 0) {
        return false;
    }
    track_r::maintenance_plan(Stage::Town, || Plan(&[Brand, Hit, Damage, Armour]))
        .0.iter().any(|action| match action {
            Brand => borg_brand_weapon(st),
            Hit => enchant_weapon(st, Bonus::ToHit),
            Damage => enchant_weapon(st, Bonus::ToDam),
            Armour => borg_enchant_to_a(st),
            _ => unreachable!("town enchant route"),
        })
}
