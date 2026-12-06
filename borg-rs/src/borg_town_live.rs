//! Execute the town plan through the existing store UI, refreshing after
//! every transaction. Default-off: the historical chooser remains control.
use crate::borg_types::Slot;
use crate::borg_headers::borg_h::{BORG_TOWN_NO_STORES, BORG_TOWN_PLAN};
use crate::borg_store::BORG_HOME;
use crate::borg_headers::borg_trait_h::BI_CDEPTH;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_io::borg_note;
use crate::borg_town_record::action;
use crate::borg_town_shadow::TownAction;
use crate::state::BorgState;
use crate::game_view::{ObjectAt, ObjectQuery};

use crate::borg_types::{ShopIdx, StockSlot};

/// What the Borg saw of an item it tried to sell or buy, to tell later
/// whether the attempt changed anything. `S` is where the item was: a pack
/// [`Slot`] for a sale, a shop's [`StockSlot`] for a purchase.
#[derive(Clone, PartialEq, Eq)]
struct Stamp<S> {
    shop: ShopIdx,
    slot: S,
    desc: [core::ffi::c_char; 80],
    qty: u8,
    value: i32,
}

/// A sale: the pack item offered.
type SaleStamp = Stamp<Slot>;
/// A purchase: the shop's ware bought.
type OfferStamp = Stamp<StockSlot>;

impl<S> Stamp<S> {
    fn of(shop: ShopIdx, slot: S, item: &crate::borg_headers::borg_item_h::borg_item) -> Self {
        Self { shop, slot, desc: item.desc, qty: item.iqty, value: item.value }
    }
    fn matches(&self, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
        self.desc == item.desc && self.qty == item.iqty && self.value == item.value
    }
}

#[derive(Clone, PartialEq, Eq)]
struct CarryContext {
    gold: i32,
    inventory: Vec<([core::ffi::c_char; 80], u8)>,
}
impl CarryContext {
    fn of(st: &BorgState) -> Self {
        Self { gold: st.borg.tr(crate::borg_headers::borg_trait_h::BI_GOLD),
            inventory: st.items.items.iter().map(|i| (i.desc, i.iqty)).collect() }
    }
    fn quantity(&self) -> u32 { self.inventory.iter().map(|i| u32::from(i.1)).sum() }
}
#[derive(Clone)]
struct BuyAttempt {
    offer: OfferStamp,
    context: CarryContext,
    item: crate::borg_headers::borg_item_h::borg_item,
    keep: bool,
}

struct HomeMove {
    kind: u32,
    stored: bool,
    carried: u32,
}

fn carried_kind(items: &crate::borg_item::ItemState, kind: u32) -> u32 {
    items.items.iter().filter(|i| i.kind == kind).map(|i| u32::from(i.iqty)).sum()
}

impl HomeMove {
    fn pending(st: &BorgState, a: TownAction) -> Option<Self> {
        let (item, stored) = match a.code {
            action::STORE => (st.items.items.get(a.at[1] as usize)?, true),
            action::TAKE_HOME => (st.store.shops[BORG_HOME].ware.get(a.at[1] as usize)?, false),
            _ => return None,
        };
        Some(Self { kind: item.kind, stored, carried: carried_kind(&st.items, item.kind) })
    }
}

#[derive(Default)]
pub struct LiveState {
    clock: Option<i32>,
    pending_sale: Option<SaleStamp>,
    rejected_sales: Vec<SaleStamp>,
    pending_buy: Option<BuyAttempt>,
    rejected_buys: Vec<BuyAttempt>,
    pending_home: Option<HomeMove>,
    /// Home transactions confirmed this visit: (item kind, true = stored,
    /// false = taken out). The planner re-solves after every action and one
    /// unit can look better on each side in turn; the reverse of a confirmed
    /// Home move is not offered again within the visit (borg-rs#90).
    home_moves: Vec<(u32, bool)>,
}

/// Consume one queued Home attempt after refreshing inventory. Count the kind
/// across all slots, so stack merging/reordering cannot confirm a canceled move.
fn settle_home(st: &mut BorgState) {
    if let Some(attempt) = st.think.town_live.pending_home.take() {
        let carried = carried_kind(&st.items, attempt.kind);
        let confirmed = if attempt.stored { carried < attempt.carried } else { carried > attempt.carried };
        if confirmed {
            st.think.town_live.home_moves.push((attempt.kind, attempt.stored));
        }
    }
}

/// Whether this visit already moved `kind` into (`stored`) or out of the Home.
pub fn home_moved(think: &crate::borg_think::ThinkState, kind: u32, stored: bool) -> bool {
    think.town_live.home_moves.iter().any(|&(k, s)| k == kind && s == stored)
}

/// The native store may reject an otherwise plausible offer (for example,
/// its stock is full). A queued command is not proof of a transaction.
fn settle_sale(st: &mut BorgState) {
    if st.think.town_live.clock != Some(st.borg.time.level) {
        st.think.town_live = LiveState { clock: Some(st.borg.time.level), ..LiveState::default() };
    }
    settle_home(st);
    if let Some(attempt) = st.think.town_live.pending_buy.take() {
        let now = CarryContext::of(st);
        if now.quantity() > attempt.context.quantity() || now.gold < attempt.context.gold {
            crate::borg_store_buy::confirm_purchase(st, &attempt.item, attempt.offer.shop, attempt.keep);
        } else {
            st.think.town_live.rejected_buys.push(attempt);
            borg_note(&st.log, "# Town plan: purchase made no progress; exclude unchanged offer/context");
        }
    }
    if let Some(attempt) = st.think.town_live.pending_sale.take() {
        if st.items.items.get(attempt.slot.ix()).is_some_and(|it| attempt.matches(it)) {
            st.think.town_live.rejected_sales.push(attempt);
            borg_note(&st.log, "# Town plan: sale made no inventory change; exclude that offer this visit");
        }
    }
}

pub fn sale_rejected(think: &crate::borg_think::ThinkState, shop: ShopIdx, item: &crate::borg_headers::borg_item_h::borg_item) -> bool {
    think.town_live.rejected_sales.iter().any(|s| s.shop == shop && s.matches(item))
}

pub fn buy_rejected(st: &BorgState, shop: ShopIdx, slot: StockSlot) -> bool {
    let Some(item) = st.store.shops.get(shop.ix()).and_then(|s| s.ware.get(slot.ix())) else { return true; };
    let context = CarryContext::of(st);
    st.think.town_live.rejected_buys.iter().any(|a|
        a.offer.shop == shop && a.offer.slot == slot && a.offer.matches(item) && a.context == context)
}

pub fn active(core: &crate::borg::CoreState) -> bool { core.cfg(BORG_TOWN_PLAN) == 1 }

fn clear(st: &mut BorgState) {
    st.borg.goal.visit_shop(None);
    st.borg.goal.choose_ware(None);
    st.borg.goal.choose_item(None);
    st.think.town_action = None;
}

/// Map model actions to shop goals. A Home sale first withdraws from Home;
/// the next solve then sees an ordinary carried stack eligible for sale.
fn goal(a: TownAction) -> Option<(Option<ShopIdx>, Option<StockSlot>, Option<crate::borg_types::Slot>)> {
    let slot = i16::try_from(a.at[1]).ok()?;
    if slot < 0 || a.at[2] <= 0 { return None; }
    // A shop or Home slot is the game's `u8` (`StockSlot`).
    let ware = || u8::try_from(slot).ok().map(StockSlot);
    let shop = ShopIdx(a.at[0] as u8);
    match a.code {
        action::BUY if (0..7).contains(&a.at[0]) => Some((Some(shop), Some(ware()?), None)),
        action::SELL if (0..7).contains(&a.at[0]) => Some((Some(shop), None, Some(crate::borg_types::Slot(i32::from(slot))))),
        action::STORE => Some((Some(ShopIdx::HOME), None, Some(crate::borg_types::Slot(i32::from(slot))))),
        action::TAKE_HOME | action::SELL_HOME => Some((Some(ShopIdx::HOME), Some(ware()?), None)),
        action::DROP => Some((None, None, Some(crate::borg_types::Slot(i32::from(slot))))),
        _ => None,
    }
}

fn visit_gate(st: &mut BorgState) -> Option<bool> {
    if st.borg.tr(BI_CDEPTH) != 0 { return Some(false); }
    if st.cfg(BORG_TOWN_NO_STORES) != 0 { clear(st); return Some(false); }
    if let Some(shop) = st.borg.shop_override {
        clear(st);
        st.borg.goal.visit_shop(Some(shop));
        return Some(true);
    }
    None
}

pub fn choose(st: &mut BorgState) -> bool {
    settle_sale(st);
    if let Some(result) = visit_gate(st) { return result; }
    if st.borg.time.now.wrapping_sub(st.borg.time.level) > 2000
        || st.borg.antibounce_count > 1350 { clear(st); return false; }
    // While walking, retain only the destination. On entering a store the
    // plan is recomputed against freshly read inventory and stock indices.
    if !st.borg.in_shop && st.borg.goal.shop.is_some() && st.think.town_action.is_some() {
        return true;
    }
    let a = crate::borg_town_shadow::live_action(st);
    let Some((shop, ware, item)) = goal(a) else { clear(st); return false; };
    st.borg.goal.visit_shop(shop);
    st.borg.goal.choose_ware(ware);
    st.borg.goal.choose_item(item);
    st.think.town_action = Some(a);
    true
}

pub fn execute_store(st: &mut BorgState) -> bool {
    let Some(a) = st.think.town_action else { return false; };
    if st.borg.goal.shop_raw() != st.think.shop_num || st.think.shop_num < 0 { return false; }
    if matches!(a.code, action::BUY | action::TAKE_HOME | action::SELL_HOME) {
        let shop = st.think.shop_num as usize;
        let slot = a.at[1] as usize;
        // A ware that exists has a slot below the store's stock size, which
        // fits the game's u8.
        let Some((ware, item)) = u8::try_from(slot).ok().zip(st.store.shops[shop].ware.get(slot).copied().filter(|i| i.iqty > 0)) else { clear(st); return false; };
        let attempt = BuyAttempt { offer: OfferStamp::of(ShopIdx(shop as u8), StockSlot(ware), &item),
            context: CarryContext::of(st), item, keep: a.code != action::SELL_HOME };
        let fits = st.game.objects.get(ObjectAt::Ware(shop, slot), ObjectQuery::CarryCapacity)
            .is_some_and(|a| a.number() > 0);
        if !fits {
            st.think.town_live.rejected_buys.push(attempt);
            borg_note(&st.log, "# Town plan: native carrying preflight rejected purchase");
            clear(st);
            return false;
        }
        st.think.town_live.pending_buy = Some(attempt);
    }
    borg_note(&st.log, &format!("# Town plan executing action {} at shop {} slot {}", a.code, st.think.shop_num, a.at[1]));
    let moved = HomeMove::pending(st, a);
    let executed = match a.code {
        action::BUY | action::TAKE_HOME => crate::borg_store_buy::borg_think_shop_buy(st),
        action::SELL_HOME => crate::borg_store_buy::take_selected_for_sale(st),
        action::SELL | action::STORE => {
            if a.code == action::SELL {
                st.think.town_live.pending_sale = Some(SaleStamp::of(ShopIdx(st.think.shop_num as u8), Slot(a.at[1] as i32), &st.items.items[Slot(a.at[1] as i32)]));
            }
            crate::borg_store_sell::sell_one_selected(st)
        }
        _ => false,
    };
    if executed {
        st.think.town_live.pending_home = moved;
        st.think.town_action = None;
    }
    else { st.think.town_live.pending_buy = None; }
    executed
}

/// A drop is an outside action, not a request to route to shop -1.
pub fn execute_outside(st: &mut BorgState) -> bool {
    if !active(&st.core) || st.borg.in_shop { return false; }
    let Some(a) = st.think.town_action else { return false; };
    if a.code != action::DROP { return false; }
    let slot = a.at[1] as usize;
    let Some(item) = st.items.items.get(slot) else { clear(st); return false; };
    let qty = item.iqty;
    if qty == 0 || slot >= crate::borg_item::inven_wield() as usize { clear(st); return false; }
    borg_note(&st.log, "# Town plan dropping worthless stack");
    borg_execute(&st.cmds, Command::Inscribe);
    borg_execute(&st.cmds, Command::ChoosePack(Slot(slot as i32)));
    borg_execute(&st.cmds, Command::Inscription(b"borg ignore".to_vec()));
    borg_execute(&st.cmds, Command::Accept);
    borg_execute(&st.cmds, Command::Drop);
    borg_execute(&st.cmds, Command::ChoosePack(Slot(slot as i32)));
    if qty > 1 {
        borg_execute(&st.cmds, Command::Quantity(i32::from(qty)));
    }
    clear(st);
    true
}

/// Controlled refreshed-inventory observations for the native regression fixture.
/// UI commands are queued by production code, then discarded by the fixture.
#[cfg(feature = "test-town-review")]
pub(crate) fn test_home_attempt(st: &mut BorgState, stored: bool, success: bool, kind: u32) -> u32 {
    // A fresh state, keeping the live game values the boundary read (O7)
    let game = std::mem::take(&mut st.game);
    *st = BorgState { game, ..BorgState::default() };
    st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
    st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
    st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
    st.borg.time.level = 100;
    st.think.town_live.clock = Some(100);
    let mut item = crate::borg_item::blank_item();
    item.kind = kind;
    item.tval = crate::headers::list_tvals_h::TV_FLASK as u8;
    item.iqty = 2;
    st.items.items = vec![if stored { item } else { crate::borg_item::blank_item() }];
    st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop::default()).collect();
    st.store.shops[BORG_HOME].ware = vec![item];
    st.borg.goal.visit_shop(Some(ShopIdx::HOME));
    st.borg.goal.choose_ware((!stored).then_some(StockSlot(0)));
    st.borg.goal.choose_item(stored.then_some(crate::borg_types::Slot(0)));
    st.think.shop_num = 7;
    st.borg.in_shop = true;
    st.think.town_action = Some(TownAction {
        code: if stored { action::STORE } else { action::TAKE_HOME }, at: [7, 0, 1, 0],
    });
    crate::borg_io::borg_init_io(st);
    let queued = execute_store(st);
    let before = home_moved(&st.think, kind, stored);
    if success {
        item.iqty = 1;
        st.items.items[0] = item;
    }
    settle_sale(st);
    let after = home_moved(&st.think, kind, stored);
    let rejected = !stored && buy_rejected(st, ShopIdx::HOME, StockSlot(0));
    // The new visit must clear both confirmed and pending history.
    st.borg.time.level += 1;
    settle_sale(st);
    let reset = !home_moved(&st.think, kind, stored) && st.think.town_live.pending_home.is_none();
    crate::borg_io::borg_free_io(st);
    u32::from(queued) | (u32::from(before) << 1) | (u32::from(after) << 2)
        | (u32::from(rejected) << 3) | (u32::from(reset) << 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_queued_sale_requires_observed_inventory_progress() {
        let mut it = crate::borg_item::blank_item();
        it.iqty = 3;
        it.value = 20;
        let stamp = SaleStamp::of(crate::borg_types::ShopIdx(4), Slot(0), &it);
        assert!(stamp.matches(&it), "unchanged item is not a completed sale");
        it.iqty = 2;
        assert!(!stamp.matches(&it), "one copy really left");
        it.iqty = 3;
        it.desc[0] = b'K' as core::ffi::c_char;
        assert!(!stamp.matches(&it), "a different item in the slot must not be rejected");
    }
    fn state() -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.core.cfg[BORG_TOWN_PLAN as usize] = 1;
        st
    }
    #[test]
    fn disabled_stores_cancel_a_live_destination() {
        let mut st = state();
        st.core.cfg[BORG_TOWN_NO_STORES as usize] = 1;
        st.borg.goal.visit_shop(Some(ShopIdx(4)));
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 2, 1, 10] });
        assert_eq!(visit_gate(&mut st), Some(false));
        assert_eq!(st.borg.goal.shop_raw(), -1);
        assert!(st.think.town_action.is_none());
    }
    #[test]
    fn manual_shop_override_cancels_cached_actions() {
        let mut st = state();
        st.borg.shop_override = Some(ShopIdx::HOME);
        st.think.town_action = Some(TownAction { code: action::BUY, at: [4, 2, 1, 10] });
        assert_eq!(visit_gate(&mut st), Some(true));
        assert_eq!((st.borg.goal.shop_raw(), st.borg.goal.ware_raw(), st.borg.goal.item.raw()), (7, -1, -1));
        assert!(st.think.town_action.is_none());
    }
    #[test]
    fn actions_route_pack_and_home_indices_to_the_correct_ui() {
        let a = |code, shop, slot| TownAction { code, at: [shop, slot, 1, 0] };
        // the goal as the donor's integers (-1 for none)
        let goal = |a| goal(a).map(|(s, w, i): (Option<ShopIdx>, Option<StockSlot>, _)|
            (s.map_or(-1, |s| i16::from(s.0)), w.map_or(-1, |w| i16::from(w.0)), i));
        assert_eq!(goal(a(action::BUY, 4, 2)), Some((4, 2, None)));
        assert_eq!(goal(a(action::SELL, 1, 3)), Some((1, -1, Some(crate::borg_types::Slot(3)))));
        assert_eq!(goal(a(action::STORE, 7, 3)), Some((7, -1, Some(crate::borg_types::Slot(3)))));
        assert_eq!(goal(a(action::TAKE_HOME, 7, 5)), Some((7, 5, None)));
        assert_eq!(goal(a(action::SELL_HOME, 4, 5)), Some((7, 5, None)));
        assert_eq!(goal(a(action::DROP, -1, 3)), Some((-1, -1, Some(crate::borg_types::Slot(3)))));
        assert_eq!(goal(a(action::LEAVE, -1, -1)), None);
        assert_eq!(goal(a(action::BUY, 99, 2)), None);
        assert_eq!(goal(a(action::SELL, 1, -1)), None);
    }
    #[test]
    fn home_moves_are_remembered_per_direction() {
        let mut st = state();
        st.think.town_live.home_moves.push((42, true));
        assert!(home_moved(&st.think, 42, true));
        assert!(!home_moved(&st.think, 42, false), "only the executed direction is recorded");
        assert!(!home_moved(&st.think, 43, true));
        // A new visit rebuilds LiveState (settle_sale), dropping the moves.
        st.think.town_live = LiveState::default();
        assert!(!home_moved(&st.think, 42, true));
    }
    fn home_state() -> BorgState {
        let mut st = state();
        let mut item = crate::borg_item::blank_item();
        item.kind = 42;
        item.iqty = 3;
        st.items.items = vec![item, crate::borg_item::blank_item()];
        st.store.shops = (0..8).map(|_| crate::borg_store::BorgShop::default()).collect();
        st.store.shops[BORG_HOME].ware = vec![item];
        st
    }
    #[test]
    fn home_history_waits_for_successful_store_and_take() {
        for (code, stored, after) in [(action::STORE, true, 2), (action::TAKE_HOME, false, 4)] {
            let mut st = home_state();
            st.think.town_live.pending_home = HomeMove::pending(&st, TownAction { code, at: [7, 0, 1, 0] });
            assert!(!home_moved(&st.think, 42, stored), "queuing is not confirmation");
            st.items.items[0].iqty = after;
            // A refreshed inventory may put the stack in another slot.
            st.items.items.swap(0, 1);
            settle_home(&mut st);
            assert!(home_moved(&st.think, 42, stored));
            assert!(!home_moved(&st.think, 42, !stored));
            assert!(st.think.town_live.pending_home.is_none());
            settle_home(&mut st);
            assert_eq!(st.think.town_live.home_moves.len(), 1);
        }
    }
    #[test]
    fn canceled_home_moves_do_not_constrain_the_visit() {
        for code in [action::STORE, action::TAKE_HOME] {
            let mut st = home_state();
            st.think.town_live.pending_home = HomeMove::pending(&st, TownAction { code, at: [7, 0, 1, 0] });
            st.items.items.swap(0, 1);
            settle_home(&mut st);
            assert!(st.think.town_live.home_moves.is_empty());
            assert!(st.think.town_live.pending_home.is_none());
            // Later unrelated progress cannot resurrect a rejected attempt.
            st.items.items[1].iqty = 2;
            settle_home(&mut st);
            assert!(st.think.town_live.home_moves.is_empty());
        }
    }

    #[test]
    fn rejected_buys_are_scoped_to_the_offer_and_carrying_context() {
        let mut st=state();st.items.items=vec![crate::borg_item::blank_item()];
        st.store.shops=(0..8).map(|_|crate::borg_store::BorgShop::default()).collect();
        st.store.shops[4].ware=vec![crate::borg_item::blank_item()];st.store.shops[4].ware[0].iqty=3;
        let item=st.store.shops[4].ware[0];
        st.think.town_live.rejected_buys.push(BuyAttempt {offer:OfferStamp::of(crate::borg_types::ShopIdx(4),StockSlot(0),&item),context:CarryContext::of(&st),item,keep:true});
        assert!(buy_rejected(&st,crate::borg_types::ShopIdx(4),StockSlot(0)));st.items.items[0].iqty=1;assert!(!buy_rejected(&st,crate::borg_types::ShopIdx(4),StockSlot(0)));
        st.items.items[0].iqty=0;st.store.shops[4].ware[0].iqty=2;assert!(!buy_rejected(&st,crate::borg_types::ShopIdx(4),StockSlot(0)));
    }

}
#[cfg(test)]
mod engine_free_tests {
    //! The town planner on the test state (Track O2, O15): the live
    //! choice (`choose`) from the Borg's records and the stores the tests
    //! stock, the room standing for the town. The sales (#438) take the
    //! engine's answers about live objects (sale quotes, merge room) from
    //! the test's game view.
    use super::choose;
    use crate::borg_headers::borg_trait_h::{BI_FOOD, BI_ISHUNGRY};
    use crate::headers::list_player_timed_h::TMD_FOOD;
    use crate::state::BorgState;
    use crate::game_view::{GameView, ObjectAnswer, ObjectAt, ObjectQuery, Objects};
    use crate::headers::list_options_h::OPT_birth_no_selling;
    use crate::test_state::{carry, snapshot, stock, think_before_dungeon, warrior_in_a_room_with};
    use crate::test_tables::{FOOD_LEVELS, KIND_CSW, KIND_PHASE, KIND_RATION, SV_FOOD_RATION, SV_SCROLL_PHASE};

    /// The warrior, carrying no food, at `depth` (0: the town) with its food
    /// timer at `food`, Rations of Food in the General Store (ware 2) and
    /// Phase Door in the Alchemist's (ware 0), the town plan on.
    fn in_town(depth: i16, food: i16) -> BorgState {
        in_town_selling(depth, food, |_| {}, |_| {})
    }

    /// [`in_town`], with `carry` filling the pack and the Home before the
    /// Borg examines them, and `game` setting what the game answers (the
    /// engine's answers about live objects, such as sale quotes; options).
    fn in_town_selling(depth: i16, food: i16, carry: impl FnOnce(&mut BorgState), game: impl FnOnce(&mut GameView)) -> BorgState {
        let mut st = warrior_in_a_room_with(|view| {
            view.notice.as_mut().unwrap().depth = depth;
            view.timed[TMD_FOOD as usize] = food;
            game(view);
        });
        carry(&mut st);
        st.item_val.sv_scroll_phase_door = i32::from(SV_SCROLL_PHASE);
        st.item_val.sv_food_ration = i32::from(SV_FOOD_RATION);
        stock(&mut st, 0, 2, KIND_RATION, 10, 3, "Rations of Food");
        stock(&mut st, 4, 0, KIND_PHASE, 10, 15, "Scrolls of Phase Door");
        snapshot(&mut st);
        think_before_dungeon(&mut st);
        st.core.cfg[super::BORG_TOWN_PLAN as usize] = 1;
        st.borg.goal.clear_shop();
        st
    }

    /// Hungry: between the Weak and Hungry levels (player_timed.txt).
    const HUNGRY: i16 = ((FOOD_LEVELS.0 + FOOD_LEVELS.1) / 2) as i16;

    fn goal(st: &BorgState) -> (i16, i16, i16) {
        (st.borg.goal.shop_raw(), st.borg.goal.ware_raw(), st.borg.goal.item.raw())
    }

    #[test]
    fn a_hungry_borg_without_food_buys_a_ration_first() {
        // Hungry and nothing to eat makes food an urgent need
        // (urgent_needs), and the first action serves the urgent needs
        // first: one ration from the General Store's ware 2.
        let mut st = in_town(0, HUNGRY);
        assert_eq!((st.borg.tr(BI_ISHUNGRY), st.borg.tr(BI_FOOD)), (1, 0));
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (0, 2, -1));
        let a = st.think.town_action.unwrap();
        assert_eq!((a.code, a.at[0], a.at[1], a.at[2]), (super::action::BUY, 0, 2, 1));
    }

    #[test]
    fn below_the_town_there_is_no_town_plan() {
        let mut st = in_town(5, HUNGRY);
        assert!(!choose(&mut st));
        assert_eq!(goal(&st), (-1, -1, -1));
        assert!(st.think.town_action.is_none());
    }

    #[test]
    fn with_the_stores_off_the_goal_is_cleared() {
        let mut st = in_town(0, HUNGRY);
        st.core.cfg[super::BORG_TOWN_NO_STORES as usize] = 1;
        st.borg.goal.visit_shop(Some(crate::borg_types::ShopIdx(4)));
        assert!(!choose(&mut st));
        assert_eq!(goal(&st), (-1, -1, -1));
    }

    #[test]
    fn a_shop_override_sends_the_borg_to_that_shop() {
        let mut st = in_town(0, HUNGRY);
        st.borg.shop_override = Some(crate::borg_types::ShopIdx(5));
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (5, -1, -1));
        assert!(st.think.town_action.is_none());
    }

    /// The engine's quotes for the stack in pack slot `slot` at the
    /// Alchemist (shop 4): `whole` for the stack, `one` for one copy.
    fn quotes(at: ObjectAt, whole: (i32, i32), one: i32) -> Vec<((ObjectAt, ObjectQuery), Option<ObjectAnswer>)> {
        vec![
            ((at, ObjectQuery::SaleQuote { shop: crate::borg_types::ShopIdx(4), quantity: whole.0 }), Some(ObjectAnswer::Number(whole.1))),
            ((at, ObjectQuery::SaleQuote { shop: crate::borg_types::ShopIdx(4), quantity: 1 }), Some(ObjectAnswer::Number(one))),
        ]
    }

    /// Fed: between the Hungry and Full levels.
    const FED: i16 = (FOOD_LEVELS.1 + 1000) as i16;

    #[test]
    fn a_worthless_carried_potion_is_sold_to_the_alchemist() {
        // The test's item values name no Cure Serious Wounds, so the potion
        // serves no need (ware_role), and a potion's power is not counted
        // (a consumable): its keep value is 0, and an aware, identified
        // stack worth nothing is sold (dispose) to the first shop that buys
        // potions, the Alchemist (shop 4). The pack's sales come first
        // (first_action_with_room); the live action sells one copy at the
        // engine's one-copy quote (10), not the stack's (30).
        let mut st = in_town_selling(0, FED, |st| carry(st, 0, KIND_CSW, 3, "Potions of Cure Serious Wounds"),
                                     |view| view.objects = Objects::known(quotes(ObjectAt::Pack(0), (3, 30), 10)));
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (4, -1, 0));
        let a = st.think.town_action.unwrap();
        assert_eq!((a.code, a.at), (super::action::SELL, [4, 0, 1, 10]));
    }

    #[test]
    fn an_escape_is_kept_and_the_potion_beside_it_sold() {
        // Phase Door serves the escape need (ware_role), so its keep value
        // is positive and it stays, though the Alchemist would buy it (the
        // planner prices every saleable stack); the worthless potion in
        // slot 1 is sold.
        let mut st = in_town_selling(0, FED, |st| {
            carry(st, 0, KIND_PHASE, 5, "Scrolls of Phase Door");
            carry(st, 1, KIND_CSW, 3, "Potions of Cure Serious Wounds");
        }, |view| view.objects = Objects::known([quotes(ObjectAt::Pack(0), (5, 50), 10), quotes(ObjectAt::Pack(1), (3, 30), 10)].concat()));
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (4, -1, 1));
        let a = st.think.town_action.unwrap();
        assert_eq!((a.code, a.at), (super::action::SELL, [4, 1, 1, 10]));
    }

    /// The warrior with a worthless stack of three potions in the Home
    /// (ware 0), which joins no pack stack, and the engine's quotes for it.
    fn with_a_worthless_home_stack(no_selling: bool) -> BorgState {
        let mut answers = quotes(ObjectAt::Ware(7, 0), (3, 30), 10);
        answers.push(((ObjectAt::Ware(7, 0), ObjectQuery::MergeCapacity), Some(ObjectAnswer::Number(0))));
        in_town_selling(0, FED, |st| stock(st, 7, 0, KIND_CSW, 3, 0, "Potions of Cure Serious Wounds"), |view| {
            view.objects = Objects::known(answers);
            view.opts[OPT_birth_no_selling as usize] = no_selling;
        })
    }

    #[test]
    fn a_worthless_home_stack_is_sold_when_the_sale_pays() {
        // The Home's worthless stack is sold only when the sale pays gold
        // (dispose, owner 2026-11-14): with selling on, the stack's quote
        // (30) is its proceeds, and the Home's sale goes to the Alchemist
        // (the goal is the Home, ware 0, from which it is taken to sell).
        let mut st = with_a_worthless_home_stack(false);
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (7, 0, -1));
        let a = st.think.town_action.unwrap();
        assert_eq!((a.code, a.at), (super::action::SELL_HOME, [4, 0, 1, 10]));
    }

    #[test]
    fn under_no_selling_a_worthless_home_stack_stays() {
        // birth_no_selling: a sale pays nothing, so the Home keeps the
        // stack (it is a free stash). With no disposition, the first action
        // is the best purchase: one Phase Door (the warrior carries no
        // escape) from the Alchemist's ware 0 at 15.
        let mut st = with_a_worthless_home_stack(true);
        assert!(choose(&mut st));
        assert_eq!(goal(&st), (4, 0, -1));
        let a = st.think.town_action.unwrap();
        assert_eq!((a.code, a.at), (super::action::BUY, [4, 0, 1, 15]));
    }
}
