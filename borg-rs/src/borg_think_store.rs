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

use crate::borg_danger::Means;
use crate::borg_decision::{Change, Decision};
use crate::borg_goal::GoalChange;
use crate::borg::BorgTime;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_think::{Check, Run};
use crate::borg_io::borg_note_bytes;
use crate::borg_item::inven_wield;
use crate::borg_item_wear::{borg_best_stuff, borg_wear_stuff};
use crate::borg_store::{borg_home_full, borg_inventory_full, SHOP_MENU_ITEMS};
use crate::borg_store_buy::{
    borg_think_home_buy_swap_armour, borg_think_home_buy_swap_weapon, borg_think_home_buy_useful,
    borg_think_home_grab_useless, borg_think_shop_buy, borg_think_shop_buy_useful,
    borg_think_shop_grab_interesting,
};
use crate::borg_store_sell::{
    borg_think_home_sell_useful, borg_think_shop_sell, borg_think_shop_sell_useless,
};
use crate::borg_headers::borg_h::{BORG_MONEY_SCUM_AMOUNT, BORG_SELF_SCUM, BORG_TOWN_NO_STORES};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_FOOD, BI_GOLD, BI_ISCUT, BI_ISPOISONED, BI_LIGHT,
};
use crate::headers::list_tvals_h::TV_DIGGING;
use crate::state::BorgState;

/// `borg_timer(t)` (borg-think-dungeon-util.h): game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// A C string up to its NUL (`%s` of a `char` array).
fn cstr(buf: &[core::ffi::c_char]) -> impl Iterator<Item = u8> + '_ {
    buf.iter().take_while(|&&c| c != 0).map(|&c| c as u8)
}

/// `borg_shops[borg.goal.shop].ware[borg.goal.ware].desc`
fn goal_ware_desc(borg: &crate::borg::Borg, store: &crate::borg_store::StoreState) -> Vec<u8> {
    let shop = borg.goal.shop_raw() as usize;
    let ware = borg.goal.ware_raw() as usize;
    cstr(&store.shops[shop].ware[ware].desc).collect()
}

/// `borg_items[borg.goal.item].desc`
fn goal_item_desc(borg: &crate::borg::Borg, items: &crate::borg_item::ItemState) -> Vec<u8> {
    cstr(&items.items[borg.goal.item.raw() as usize].desc).collect()
}

/// `f_info[stores[borg.goal.shop].feat].name`
fn goal_shop_name(borg: &crate::borg::Borg) -> Vec<u8> {
    crate::knowledge::store_feat_name(borg.goal.shop_raw() as usize)
}

/// `borg_note(format(...))` from byte pieces.
fn note(log: &crate::borg_io::NoteLog, parts: &[&[u8]]) {
    let s = parts.concat();
    // The town-visit dump reads this back as the reason for the decision.
    crate::borg_town_dump::record_reason(&s);
    borg_note_bytes(&log, &s);
}

/// `"# <what> '<ware>' at '<shop>'<after>"` for the goal ware.
fn note_ware_at(borg: &crate::borg::Borg, log: &crate::borg_io::NoteLog, store: &crate::borg_store::StoreState, what: &str, after: &str) {
    let desc = goal_ware_desc(&borg, &store);
    let name = goal_shop_name(&borg);
    note(&log, &[what.as_bytes(), b" '", &desc, b"' at '", &name, b"'", after.as_bytes()]);
}

/// `"# <what> '<ware>'<after>"` for the goal ware.
fn note_ware(borg: &crate::borg::Borg, log: &crate::borg_io::NoteLog, store: &crate::borg_store::StoreState, what: &str, after: &str) {
    let desc = goal_ware_desc(&borg, &store);
    note(&log, &[what.as_bytes(), b" '", &desc, b"'", after.as_bytes()]);
}

/// Four `ESCAPE`s: clear possible errors and leave the store.
fn leave(cmds: &crate::borg_execute::CommandLog) {
    borg_execute(&cmds, Command::Escape);
    borg_execute(&cmds, Command::Escape);
    borg_execute(&cmds, Command::Escape);
    borg_execute(&cmds, Command::Escape);
}

/// The negative-baseline arm is on (`borg_town_no_stores`): the town
/// inventory strategy does nothing at all and the Borg never walks into
/// a shop, not even the one a human asked for.
pub fn town_strategy_disabled(core: &crate::borg::CoreState) -> bool {
    core.cfg(BORG_TOWN_NO_STORES) != 0
}

/// The negative-baseline arm's gate, extracted pure so a test binary can
/// link it: `borg_choose_shop`'s call graph reaches engine FFI symbols the
/// test binary cannot resolve. Returns true when `borg_town_no_stores`
/// forbids the visit; the shop goal is cleared so that no TownAction is
/// ever executed (borg-rs#36).
fn null_arm_gate(st: &mut BorgState) -> bool {
    if town_strategy_disabled(&st.core) {
        st.borg.goal.clear_shop();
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
    let live = crate::borg_town_live::active(&st.core);
    let decided = if live { crate::borg_town_live::choose(st) } else { borg_choose_shop_inner(st) };
    if decided {
        crate::borg_town_dump::dump_town_visit(st);
        // The plan in shadow mode, on the same state: observation only.
        if !live { crate::borg_town_shadow::shadow_visit(st); }
    }
    decided
}

/// The body of `borg_choose_shop`.
fn borg_choose_shop_inner(st: &mut BorgState) -> bool {
    let mut best_home_power: i32 = 0;

    /* Must be in town */
    if st.borg.tr(BI_CDEPTH) != 0 {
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
        st.borg.goal.visit_shop(Some(shop));
        st.borg.goal.choose_ware(None);
        st.borg.goal.choose_item(None);
        return true;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(&st.borg, st.borg.time.level) > 2000 {
        return false;
    }
    if i32::from(st.borg.antibounce_count) > 1350 {
        return false;
    }

    /* Already flowing to a store to sell something */
    if st.borg.goal.shop.is_some() && st.borg.goal.ware.is_some() {
        return true;
    }

    /* If poisoned or bleeding -- flow to the Alchemy shop (the stock Borg
     * flows to the Temple, shop 3, #502) */
    if st.borg.tr(BI_ISCUT) != 0 || st.borg.tr(BI_ISPOISONED) != 0 {
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(if cfg!(feature = "vanilla-angband") { 3 } else { 4 })));
    }

    /* If Starving  -- flow to general store */
    if st.borg.tr(BI_FOOD) == 0 || (st.borg.tr(BI_LIGHT) == 0 && st.borg.tr(BI_CLEVEL) >= 2) {
        /* G Store first */
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(0)));
    }

    /* if No Lantern -- flow to general store */
    if st.borg.tr(BI_LIGHT) == 1 && st.borg.tr(BI_GOLD) >= 100 {
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(0)));
    }

    /* If poisoned, bleeding, or needing to shop instantly
     * Buy items straight away, without having to see each shop
     */
    if (st.borg.tr(BI_LIGHT) == 0
        || st.borg.tr(BI_FOOD) == 0
        || st.borg.tr(BI_ISCUT) != 0
        || st.borg.tr(BI_ISPOISONED) != 0)
        || (st.borg.tr(BI_LIGHT) == 1 && st.borg.tr(BI_GOLD) >= 100 && st.borg.tr(BI_CLEVEL) < 10)
    {
        if borg_think_shop_buy_useful(st) {
            /* Message */
            note_ware_at(&st.borg, &st.log, &st.store, "# Buying", " immediately");

            /* Success */
            return true;
        }

        /* if temple is out of healing stuff, try the house */
        if borg_think_home_buy_useful(st) {
            /* Message */
            note_ware(&st.borg, &st.log, &st.store, "# Buying", " from the home immediately.");

            /* Success */
            return true;
        }
    }

    /* if we are already flowing toward a shop do not check again... */
    if st.borg.goal.shop.is_some() && st.borg.goal.ware.is_some() {
        return true;
    }

    /* Assume no important shop */
    st.borg.goal.clear_shop();

    /* If it is time to try to put on our best stuff, and we have free slots, go
     * home */
    if st.borg.goal.do_best && !borg_home_full(&st.store) && !borg_inventory_full(&Means::of(st)) {
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx::HOME));
        return true;
    }

    /* if the borg is scumming for cash for the human player and not himself,
     * we don't want him messing with the home inventory
     */
    let scum = st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize];
    if st.borg.tr(BI_GOLD) < scum
        && scum != 0
        && st.borg.tr(BI_CDEPTH) == 0
        && st.borg.tr(BI_LIGHT) != 0
        && st.core.cfg[BORG_SELF_SCUM as usize] == 0
    {
        /* Step 0 -- Buy items from the shops (for the player while scumming) */
        if borg_think_shop_buy_useful(st) {
            /* Message */
            note_ware_at(&st.borg, &st.log, &st.store, "# Buying", " (money scumming)");

            /* Success */
            return true;
        } else {
            return false;
        }
    }

    /* Step 1 -- Sell items to the home */
    if borg_think_home_sell_useful(st, &mut best_home_power) {
        /* Message */
        if st.borg.goal.item.0.is_some() {
            let desc = goal_item_desc(&st.borg, &st.items);
            note(&st.log, &[b"# Selling '", &desc, b"' to the home"]);
        } else {
            note_ware(&st.borg, &st.log, &st.store, "# Buying", " from the home (step 1)");
        }

        /* Success */
        return true;
    }

    /* Step 2 -- Sell items to the shops */
    if borg_think_shop_sell_useless(st) {
        /* Message */
        let desc = goal_item_desc(&st.borg, &st.items);
        let name = goal_shop_name(&st.borg);
        note(&st.log, &[b"# Selling '", &desc, b"' at '", &name, b"'"]);

        /* Success */
        return true;
    }

    /* Step 3 -- Buy items from the shops (for the player) */
    if borg_think_shop_buy_useful(st) {
        /* Message */
        let desc = goal_ware_desc(&st.borg, &st.store);
        // `%c` of a C `char`: the byte itself
        let letter = SHOP_MENU_ITEMS[st.borg.goal.ware_raw() as usize];
        let name = goal_shop_name(&st.borg);
        note(
            &st.log,
            &[b"# Buying '", &desc, b"'(", &[letter], b") at '", &name, b"' (for player 'b')"],
        );

        /* Success */
        return true;
    }

    /* Step 4 -- Buy items from the home (for the player) */
    if borg_think_home_buy_useful(st) {
        /* Message */
        note_ware(&st.borg, &st.log, &st.store, "# Buying", " from the home (step 4)");

        /* Success */
        return true;
    }

    /* get rid of junk from home first.  That way the home is 'uncluttered' */
    /* before you buy stuff for it.  This will prevent the problem where an */
    /* item has become a negative value and swapping in a '0' gain item */
    /* (like pottery) is better. */

    /* Step 5 -- Grab items from the home (for the shops) */
    if borg_think_home_grab_useless(st) {
        /* Message */
        note_ware(&st.borg, &st.log, &st.store, "# Grabbing (to sell)", " from the home");

        /* Success */
        return true;
    }

    /* Do not Stock Up the home while money scumming */
    if st.core.cfg[BORG_MONEY_SCUM_AMOUNT as usize] != 0 {
        return false;
    }

    /* Step 6 -- Buy items from the shops (for the home) */
    if borg_think_shop_grab_interesting(st) {
        /* Message */
        note_ware_at(&st.borg, &st.log, &st.store, "# Grabbing (for home)", "");

        /* Success */
        return true;
    }

    /* Step 7A -- Buy weapons from the home (as a backup item) */
    if crate::borg_trait::borg_uses_swaps(st) && borg_think_home_buy_swap_weapon(st) {
        /* Message */
        note_ware(&st.borg, &st.log, &st.store, "# Buying", " from the home as a backup");

        /* Success */
        return true;
    }
    /* Step 7B -- Buy armour from the home (as a backup item) */
    if crate::borg_trait::borg_uses_swaps(st) && borg_think_home_buy_swap_armour(st) {
        /* Message */
        note_ware(&st.borg, &st.log, &st.store, "# Buying", " from the home as a backup");

        /* Success */
        return true;
    }

    /* Failure */
    false
}

/// Deal with being in a store (`borg_think_store`).
pub fn borg_think_store(st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {
    for check in STORE_CHECKS {
        if check.run.call(st, rng, screen) {
            return true;
        }
    }
    /* No shop */
    if crate::borg_town_live::active(&st.core) { st.borg.in_shop = false; }
    st.borg.goal.clear_shop();

    /* Leave the store */
    leave(&st.cmds);

    /* Done */
    true
}

/// The store think's checks, in the donor's order (`borg_think_store`); after them the Borg leaves the store.
pub(crate) const STORE_CHECKS: &[Check] = &[
    Check { name: "shop_number", run: Run::Decides(store_shop_number) },
    Check { name: "shop_override", run: Run::Decides(store_shop_override) },
    Check { name: "forget_goal", run: Run::Decides(store_forget_goal) },
    Check { name: "allow_spell", run: Run::Decides(store_allow_spell) },
    Check { name: "cancel", run: Run::Reads(store_cancel) },
    Check { name: "in_shop", run: Run::Decides(store_in_shop) },
    Check { name: "night_leave", run: Run::Reads(store_night_leave) },
    Check { name: "best_stuff", run: Run::Plain(store_best_stuff) },
    Check { name: "wield_digger", run: Run::Draws(store_wield_digger) },
    Check { name: "choose_shop", run: Run::Plain(store_choose_shop) },
];

fn store_shop_number(st: &BorgState) -> Decision {
    /* Cheat the store number */
    Decision::change(Change::ShopNum(st.game.square(st.game.player_grid).shopnum as i16))
}

fn store_shop_override(st: &BorgState) -> Decision {
    /* The Borg is in the store the human asked for: the override has been
     * served, so the strategy chooses the next shop itself. */
    if st.borg.shop_override.map(|s| i16::from(s.0)) == Some(st.think.shop_num) {
        return Decision::change(Change::ShopOverride(None));
    }
    Decision::none()
}

fn store_forget_goal(_st: &BorgState) -> Decision {
    /* Clear the goal (the goal was probably going to a shop number) */
    Decision::goal(vec![GoalChange::Forget])
}

fn store_allow_spell(_st: &BorgState) -> Decision {
    /* Recheck spells */
    Decision::change(Change::CheckSpells)
}

fn store_cancel(st: &BorgState) -> bool {
    /* Allow user abort */
    if st.borg.status.cancel {
        return true;
    }
    false
}

fn store_in_shop(_st: &BorgState) -> Decision {
    /* Do not allow a user key to interrupt the borg while in a store */
    Decision::change(Change::InShop(true))
}

fn store_night_leave(st: &BorgState) -> bool {
    /* HACK: Prevent clock wrapping */
    if borg_timer(&st.borg, st.borg.time.level) >= 20000 && borg_timer(&st.borg, st.borg.time.level) <= 20010
    {
        /* Clear Possible errors and leave the store */
        leave(&st.cmds);
        return true;
    }
    false
}

fn store_best_stuff(st: &mut BorgState) -> bool {
    /* Wear "optimal" equipment */
    if borg_best_stuff(st) {
        return true;
    }
    false
}

fn store_wield_digger(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /* If using a digger, Wear "useful" equipment.
     * unless that digger is an artifact, then treat
     * it as a normal weapon
     */
    let wield = &st.items.items[inven_wield() as usize];
    if i32::from(wield.tval) == TV_DIGGING as i32 && wield.art_idx == crate::borg_types::ArtIdx::NONE && borg_wear_stuff(st, rng) {
        return true;
    }
    false
}

fn store_choose_shop(st: &mut BorgState) -> bool {
    /* Choose a shop to visit.  Goal_shop indicates he is trying to sell
     * something somewhere. */
    if borg_choose_shop(st) {
        if crate::borg_town_live::active(&st.core) {
            if crate::borg_town_live::execute_store(st) { return true; }
            leave(&st.cmds);
            st.borg.in_shop = false;
            return true;
        }
        /* Note Pref. */
        let shop_num = st.think.shop_num;
        if shop_num != st.borg.goal.shop_raw() {
            let s = format!(
                "# Currently in store '{}' would prefer '{}'.",
                i32::from(shop_num) + 1,
                i32::from(st.borg.goal.shop_raw()) + 1
            );
            borg_note_bytes(&st.log, s.as_bytes());
        } else {
            let s = format!("# Currently in preferred store '{}'.", i32::from(st.borg.goal.shop_raw()) + 1);
            borg_note_bytes(&st.log, s.as_bytes());
        }

        /* Try to sell stuff */
        if borg_think_shop_sell(st) {
            return true;
        }

        /* Try to buy stuff */
        if borg_think_shop_buy(st) {
            return true;
        }
    }
    false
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
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(0)));
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(3)));
        st.borg.goal.choose_item(Some(crate::borg_types::Slot(2)));
        assert!(null_arm_gate(&mut st));
        assert_eq!(st.borg.goal.shop_raw(), -1);
        assert_eq!(st.borg.goal.ware_raw(), -1);
        assert_eq!(st.borg.goal.item.0, None);
    }

    #[test]
    fn no_stores_false_is_inert() {
        let mut st = state(0);
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(0)));
        st.borg.goal.choose_ware(Some(crate::borg_types::StockSlot(3)));
        st.borg.goal.choose_item(Some(crate::borg_types::Slot(2)));
        assert!(!null_arm_gate(&mut st));
        assert_eq!(st.borg.goal.shop_raw(), 0);
        assert_eq!(st.borg.goal.ware_raw(), 3);
        assert_eq!(st.borg.goal.item.0, Some(crate::borg_types::Slot(2)));
    }
}
