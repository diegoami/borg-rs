//! Port of `borg-think-store.c`: prepare to perform an action while in a
//! store.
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
//! This processing handles the highest level goals, and store interaction.
//!
//! Store interaction strategy
//!
//!   (1) Sell items to the home (for later use)
//!       optimize the stuff in the home... this involves buying and selling
//!       stuff not in the 'best' list.
//!       We sell anything we may need later (see step 4)
//!
//!   (2) Sell items to the shops (for money)
//!       We sell anything we do not actually need
//!
//!   (3) Buy items from the shops (for the player)
//!       We buy things that we actually need
//!
//!   (4) Buy items from the home (for the player)
//!       We buy things that we actually need (see step 1)
//!
//!   (5) Buy items from the shops (for the home)
//!       We buy things we may need later (see step 1)
//!
//!   (6) Buy items from the home (for the stores)
//!       We buy things we no longer need (see step 2)
//!
//!   The basic principle is that we should always act to improve our
//!   "status", and we should sometimes act to "maintain" our status,
//!   especially if there is a monetary reward.  But first we should
//!   attempt to use the home as a "stockpile", even though that is
//!   not worth any money, since it may save us money eventually.

use crate::borg::BorgTime;
use crate::borg_io::{borg_keypress, borg_note_bytes, ESCAPE};
use crate::borg_item::inven_wield;
use crate::borg_item_wear::{borg_best_stuff, borg_wear_stuff};
use crate::borg_store::{borg_home_full, borg_inventory_full, BORG_HOME, SHOP_MENU_ITEMS};
use crate::borg_store_buy::{
    borg_think_home_buy_swap_armour, borg_think_home_buy_swap_weapon, borg_think_home_buy_useful,
    borg_think_home_grab_useless, borg_think_shop_buy, borg_think_shop_buy_useful,
    borg_think_shop_grab_interesting,
};
use crate::borg_store_sell::{
    borg_think_home_sell_useful, borg_think_shop_sell, borg_think_shop_sell_useless,
};
use crate::engine;
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_SELF_SCUM, BORG_TOWN_NO_STORES};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_FOOD, BI_GOLD, BI_ISCUT, BI_ISPOISONED, BI_LIGHT,
};
use crate::headers::list_tvals_h::TV_DIGGING;
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::shop_route::{ShopAttempt, ShopGuard, ShopNeeds, ShopPhase, ShopPlan, ShopUrgency};

/// `borg_timer(t)` (borg-think-dungeon-util.h): game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// A C string up to its NUL (`%s` of a `char` array).
fn cstr(buf: &[core::ffi::c_char]) -> impl Iterator<Item = u8> + '_ {
    buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8)
}

/// `borg_shops[borg.goal.shop].ware[borg.goal.ware].desc`
fn goal_ware_desc(st: &BorgState) -> Vec<u8> {
    let shop = st.borg.goal.shop as usize;
    let ware = st.borg.goal.ware as usize;
    cstr(&st.store.shops[shop].ware[ware].desc).collect()
}

/// `borg_items[borg.goal.item].desc`
fn goal_item_desc(st: &BorgState) -> Vec<u8> {
    cstr(&st.items.items[st.borg.goal.item as usize].desc).collect()
}

/// `f_info[stores[borg.goal.shop].feat].name`
fn goal_shop_name(st: &BorgState) -> Vec<u8> {
    engine::store_feat_name(st.borg.goal.shop as usize)
}

/// `borg_note(format(...))` from byte pieces.
fn note(st: &mut BorgState, parts: &[&[u8]]) {
    let s = parts.concat();
    // The town-visit dump reads this back as the reason for the decision.
    crate::borg_town_dump::record_reason(&s);
    borg_note_bytes(st, &s);
}

/// `"# <what> '<ware>' at '<shop>'<after>"` for the goal ware.
fn note_ware_at(st: &mut BorgState, what: &str, after: &str) {
    let desc = goal_ware_desc(st);
    let name = goal_shop_name(st);
    note(st, &[what.as_bytes(), b" '", &desc, b"' at '", &name, b"'", after.as_bytes()]);
}

/// `"# <what> '<ware>'<after>"` for the goal ware.
fn note_ware(st: &mut BorgState, what: &str, after: &str) {
    let desc = goal_ware_desc(st);
    note(st, &[what.as_bytes(), b" '", &desc, b"'", after.as_bytes()]);
}

/// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1`
fn clear_shop_goal(st: &mut BorgState) {
    st.borg.goal.item = -1;
    st.borg.goal.ware = st.borg.goal.item;
    st.borg.goal.shop = st.borg.goal.ware;
}

/// Four `ESCAPE`s: clear possible errors and leave the store.
fn leave(st: &mut BorgState) {
    borg_keypress(st, ESCAPE);
    borg_keypress(st, ESCAPE);
    borg_keypress(st, ESCAPE);
    borg_keypress(st, ESCAPE);
}

/// The negative-baseline arm is on (`borg_town_no_stores`): the town
/// inventory strategy does nothing at all and the Borg never walks into
/// a shop, not even the one a human asked for.
pub fn town_strategy_disabled(st: &BorgState) -> bool {
    let config = st.cfg(BORG_TOWN_NO_STORES);
    track_r::live_town_check(track_r::live_town::Check::StoresDisabled { config }, || config != 0)
}

/// The negative-baseline arm's gate, extracted pure so a test binary can
/// link it: `borg_choose_shop`'s call graph reaches engine FFI symbols the
/// test binary cannot resolve. Returns true when `borg_town_no_stores`
/// forbids the visit; the shop goal is cleared so that no TownAction is
/// ever executed (borg-rs#36).
fn null_arm_gate(st: &mut BorgState) -> bool {
    if town_strategy_disabled(st) {
        clear_shop_goal(st);
        return true;
    }
    false
}

/// Choose a shop to visit (`borg_choose_shop`).
///
/// When the Borg takes a town decision, the town-visit dump records that
/// decision together with the state and the shop stock. The dump is
/// observation only, so the keypress stream is unchanged.
pub fn borg_choose_shop(st: &mut BorgState) -> bool {
    let live = crate::borg_town_live::active(st);
    let decided = if live { crate::borg_town_live::choose(st) } else { borg_choose_shop_inner(st) };
    if decided {
        crate::borg_town_dump::dump_town_visit(st);
        // The plan in shadow mode, on the same state: observation only.
        if !live { crate::borg_town_shadow::shadow_visit(st); }
    }
    decided
}

fn native_shop_urgency(input: ShopNeeds) -> ShopUrgency {
    let alchemist = input.cut || input.poisoned;
    let general_store = input.food == 0 || (input.light == 0 && input.level >= 2)
        || (input.light == 1 && input.gold >= 100);
    let immediate = input.light == 0 || input.food == 0 || input.cut || input.poisoned
        || (input.light == 1 && input.gold >= 100 && input.level < 10);
    ShopUrgency { alchemist, general_store, immediate }
}

fn native_shop_guard(input: ShopGuard) -> bool {
    match input {
        ShopGuard::Visit { depth } => depth == 0,
        ShopGuard::Overdue { dwell, bounces } => dwell > 2000 || i32::from(bounces) > 1350,
        ShopGuard::KeepGoal { shop, ware } => shop != -1 && ware != -1,
        ShopGuard::PlayerMoneyScum { gold, target, depth, light, self_scum } => {
            gold < target && target != 0 && depth == 0 && light != 0 && !self_scum
        }
        ShopGuard::StockHome { target } => target == 0,
        ShopGuard::StoreClock { dwell } => dwell >= 20000 && dwell <= 20010,
        ShopGuard::WieldingDigger { digger, artifact } => digger && !artifact,
    }
}

fn native_shop_plan(phase: ShopPhase) -> ShopPlan {
    use ShopAttempt::*;
    ShopPlan(match phase {
        ShopPhase::Urgent => &[UrgentPurchase, UrgentHomeRetrieval],
        ShopPhase::MoneyScum => &[ScumPurchase],
        ShopPhase::Routine => &[Deposit, Sell, Purchase, Retrieve, ClearHome],
        ShopPhase::StockHome => &[StockHome, WeaponBackup, ArmorBackup],
        ShopPhase::Transact => &[SellCurrent, BuyCurrent],
    })
}

fn execute_shop_attempt(st: &mut BorgState, action: ShopAttempt) -> bool {
    use ShopAttempt::*;
    let found = match action {
        UrgentPurchase | ScumPurchase | Purchase => borg_think_shop_buy_useful(st),
        UrgentHomeRetrieval | Retrieve => borg_think_home_buy_useful(st),
        Deposit => {
            let mut best_home_power = 0;
            borg_think_home_sell_useful(st, &mut best_home_power)
        }
        Sell => borg_think_shop_sell_useless(st),
        ClearHome => borg_think_home_grab_useless(st),
        StockHome => borg_think_shop_grab_interesting(st),
        WeaponBackup => crate::borg_trait::borg_uses_swaps(st) && borg_think_home_buy_swap_weapon(st),
        ArmorBackup => crate::borg_trait::borg_uses_swaps(st) && borg_think_home_buy_swap_armour(st),
        SellCurrent => borg_think_shop_sell(st),
        BuyCurrent => borg_think_shop_buy(st),
    };
    if !found {
        return false;
    }
    match action {
        UrgentPurchase => note_ware_at(st, "# Buying", " immediately"),
        UrgentHomeRetrieval => note_ware(st, "# Buying", " from the home immediately."),
        ScumPurchase => note_ware_at(st, "# Buying", " (money scumming)"),
        Deposit if st.borg.goal.item != -1 => {
            let desc = goal_item_desc(st);
            note(st, &[b"# Selling '", &desc, b"' to the home"]);
        }
        Deposit => note_ware(st, "# Buying", " from the home (step 1)"),
        Sell => {
            let desc = goal_item_desc(st);
            let name = goal_shop_name(st);
            note(st, &[b"# Selling '", &desc, b"' at '", &name, b"'"]);
        }
        Purchase => {
            let desc = goal_ware_desc(st);
            let letter = SHOP_MENU_ITEMS[st.borg.goal.ware as usize];
            let name = goal_shop_name(st);
            note(
                st,
                &[b"# Buying '", &desc, b"'(", &[letter], b") at '", &name, b"' (for player 'b')"],
            );
        }
        Retrieve => note_ware(st, "# Buying", " from the home (step 4)"),
        ClearHome => note_ware(st, "# Grabbing (to sell)", " from the home"),
        StockHome => note_ware_at(st, "# Grabbing (for home)", ""),
        WeaponBackup | ArmorBackup => note_ware(st, "# Buying", " from the home as a backup"),
        SellCurrent | BuyCurrent => {},
    }
    true
}

fn run_shop_phase(st: &mut BorgState, phase: ShopPhase) -> bool {
    track_r::shop_plan(phase, native_shop_plan).0.iter().any(|&action| execute_shop_attempt(st, action))
}

/// The body of `borg_choose_shop`.
fn borg_choose_shop_inner(st: &mut BorgState) -> bool {
    let guard = |input| track_r::shop_guard(input, native_shop_guard);
    if !guard(ShopGuard::Visit { depth: st.borg.tr(BI_CDEPTH) }) {
        return false;
    }

    /* The negative-baseline arm (borg_town_no_stores): the town inventory
     * strategy does nothing at all. The borg never buys, never sells, never
     * uses the home as a stash, never grabs from the home, never swaps a
     * spare weapon or armour out of the home, and never walks into a shop.
     * Everything else is unchanged: it still recalls to town, still equips
     * itself, still dives. The C borg reads this field and ignores it.
     */
    if null_arm_gate(st) {
        return false;
    }

    /* A shop the human asked for in the Borg's command menu ("1" .. "8",
     * "+", "-"): it overrides the strategy's own choice and holds until
     * the Borg has been to that shop. */
    if let Some(shop) = st.borg.shop_override {
        st.borg.goal.shop = shop;
        st.borg.goal.ware = -1;
        st.borg.goal.item = -1;
        return true;
    }

    if guard(ShopGuard::Overdue {
        dwell: borg_timer(st, st.borg.time.level),
        bounces: st.borg.antibounce_count,
    }) {
        return false;
    }
    if guard(ShopGuard::KeepGoal { shop: st.borg.goal.shop, ware: st.borg.goal.ware }) {
        return true;
    }

    let needs = ShopNeeds {
        cut: st.borg.tr(BI_ISCUT) != 0,
        poisoned: st.borg.tr(BI_ISPOISONED) != 0,
        food: st.borg.tr(BI_FOOD),
        light: st.borg.tr(BI_LIGHT),
        level: st.borg.tr(BI_CLEVEL),
        gold: st.borg.tr(BI_GOLD),
    };
    let urgency = track_r::shop_urgency(needs, native_shop_urgency);
    if urgency.alchemist {
        st.borg.goal.shop = 4;
    }
    if urgency.general_store {
        st.borg.goal.shop = 0;
    }
    if urgency.immediate && run_shop_phase(st, ShopPhase::Urgent) {
        return true;
    }

    if guard(ShopGuard::KeepGoal { shop: st.borg.goal.shop, ware: st.borg.goal.ware }) {
        return true;
    }
    clear_shop_goal(st);

    if st.borg.goal.do_best && !borg_home_full(st) && !borg_inventory_full(st) {
        st.borg.goal.shop = BORG_HOME as i16;
        return true;
    }

    if guard(ShopGuard::PlayerMoneyScum {
        gold: st.borg.tr(BI_GOLD),
        target: st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize],
        depth: st.borg.tr(BI_CDEPTH),
        light: st.borg.tr(BI_LIGHT),
        self_scum: st.core.cfg[BORG_SELF_SCUM as usize] != 0,
    }) {
        return run_shop_phase(st, ShopPhase::MoneyScum);
    }

    run_shop_phase(st, ShopPhase::Routine)
        || (guard(ShopGuard::StockHome { target: st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] })
            && run_shop_phase(st, ShopPhase::StockHome))
}

/// Deal with being in a store (`borg_think_store`).
pub fn borg_think_store(st: &mut BorgState) -> bool {
    let guard = |input| track_r::shop_guard(input, native_shop_guard);
    /* Cheat the store number */
    st.think.shop_num = engine::player_square_shopnum() as i16;

    /* The Borg is in the store the human asked for: the override has been
     * served, so the strategy chooses the next shop itself. */
    if st.borg.shop_override == Some(st.think.shop_num) {
        st.borg.shop_override = None;
    }

    /* Clear the goal (the goal was probably going to a shop number) */
    st.borg.goal.type_0 = 0;

    /* Recheck spells */
    st.think.do_spell = true;

    /* Allow user abort */
    if st.borg.status.cancel {
        return true;
    }

    /* Do not allow a user key to interrupt the borg while in a store */
    st.borg.in_shop = true;

    /* HACK: Prevent clock wrapping */
    if guard(ShopGuard::StoreClock { dwell: borg_timer(st, st.borg.time.level) }) {
        /* Clear Possible errors and leave the store */
        leave(st);
        return true;
    }

    /* Wear "optimal" equipment */
    if borg_best_stuff(st) {
        return true;
    }

    /* If using a digger, Wear "useful" equipment.
     * unless that digger is an artifact, then treat
     * it as a normal weapon
     */
    let wield = &st.items.items[inven_wield() as usize];
    if guard(ShopGuard::WieldingDigger {
        digger: u32::from(wield.tval) == TV_DIGGING,
        artifact: wield.art_idx != 0,
    }) && borg_wear_stuff(st) {
        return true;
    }

    /* Choose a shop to visit.  Goal_shop indicates he is trying to sell
     * something somewhere. */
    if borg_choose_shop(st) {
        if crate::borg_town_live::active(st) {
            if crate::borg_town_live::execute_store(st) { return true; }
            leave(st);
            st.borg.in_shop = false;
            return true;
        }
        /* Note Pref. */
        let shop_num = st.think.shop_num;
        if shop_num != st.borg.goal.shop {
            let s = format!(
                "# Currently in store '{}' would prefer '{}'.",
                i32::from(shop_num) + 1,
                i32::from(st.borg.goal.shop) + 1
            );
            borg_note_bytes(st, s.as_bytes());
        } else {
            let s = format!("# Currently in preferred store '{}'.", i32::from(st.borg.goal.shop) + 1);
            borg_note_bytes(st, s.as_bytes());
        }

        if run_shop_phase(st, ShopPhase::Transact) {
            return true;
        }
    }

    /* No shop */
    if crate::borg_town_live::active(st) { st.borg.in_shop = false; }
    clear_shop_goal(st);

    /* Leave the store */
    leave(st);

    /* Done */
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_init::BORG_SETTINGS;

    fn state(no_stores: i32) -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.core.cfg[BORG_TOWN_NO_STORES as usize] = no_stores;
        st
    }

    /// The null arm fires: the visit is forbidden and a standing shop goal
    /// is cleared, so no TownAction is ever executed (borg-rs#36). The
    /// wiring into `borg_choose_shop` is the zoo endpoint's invariant
    /// (goal.shop stays -1 for the whole run, borg-zoo#81): calling the
    /// wrapper from a test would drag engine FFI symbols into the test
    /// binary, so the gate is tested here in its pure form.
    #[test]
    fn no_stores_fires_and_clears_the_goal() {
        let mut st = state(1);
        st.borg.goal.shop = 0;
        st.borg.goal.ware = 3;
        st.borg.goal.item = 2;
        assert!(null_arm_gate(&mut st));
        assert_eq!(st.borg.goal.shop, -1);
        assert_eq!(st.borg.goal.ware, -1);
        assert_eq!(st.borg.goal.item, -1);
    }

    #[test]
    fn no_stores_false_is_inert() {
        let mut st = state(0);
        st.borg.goal.shop = 0;
        st.borg.goal.ware = 3;
        st.borg.goal.item = 2;
        assert!(!null_arm_gate(&mut st));
        assert_eq!(st.borg.goal.shop, 0);
        assert_eq!(st.borg.goal.ware, 3);
        assert_eq!(st.borg.goal.item, 2);
    }
}
