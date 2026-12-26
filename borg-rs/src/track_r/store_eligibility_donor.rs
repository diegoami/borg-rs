//! Test transcription of the C store rules, based on the pre-extraction Rust
//! port at cd29f68d. Engine observations are replaced by traced probes.

use super::store_buy_eligibility::{Buyer, Decision, Probe as BuyProbe};
use super::store_sell_eligibility::{Probe as SellProbe, Seller};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_item::blank_item;
use crate::borg_item_val::ItemValState;
use crate::headers::list_tvals_h::*;
use std::cell::RefCell;

fn donor_buy(
    buyer: &Buyer,
    item: &borg_item,
    who: i32,
    ids: &ItemValState,
    mut probe: impl FnMut(BuyProbe) -> bool,
    book_copies: impl FnOnce() -> i32,
    dex_safe: impl FnOnce() -> i32,
    sales: impl Iterator<Item = (i32, i32, i32)>,
) -> Decision {
    let tval = u32::from(item.tval);
    let sval = i32::from(item.sval);

    /* Check the object */
    match tval {
        TV_SHOT | TV_ARROW | TV_BOLT => {
            if buyer.level < 35 {
                if item.to_h != 0 {
                    return Decision::Reject;
                }
                if item.to_d != 0 {
                    return Decision::Reject;
                }
            }
        }
        /* not our book */
        TV_PRAYER_BOOK | TV_MAGIC_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK
            if !probe(BuyProbe::CanBrowse) =>
        {
            return Decision::Reject;
        }
        _ => {}
    }

    /* Don't buy from the BM until we are rich */
    if who == 6 {
        /* buying Remove Curse scroll is acceptable */
        if tval == TV_SCROLL && sval == ids.sv_scroll_remove_curse && buyer.cursed_item {
            return Decision::Buy;
        }

        /* Buying certain special items are acceptable */
        let class = buyer.class;
        if (tval == TV_POTION
            && (sval == ids.sv_potion_star_healing
                || sval == ids.sv_potion_life
                || sval == ids.sv_potion_healing
                || (sval == ids.sv_potion_inc_str && buyer.stats[0] < (18 + 100))
                || (sval == ids.sv_potion_inc_int && buyer.stats[1] < (18 + 100))
                || (sval == ids.sv_potion_inc_wis && buyer.stats[2] < (18 + 100))
                || (sval == ids.sv_potion_inc_dex && buyer.stats[3] < (18 + 100))
                || (sval == ids.sv_potion_inc_con && buyer.stats[4] < (18 + 100))))
            || (tval == TV_ROD
                && (sval == ids.sv_rod_healing
                    /* priests and paladins can cast recall */
                    || (sval == ids.sv_rod_recall
                        && class != 3
                        && class != 5)
                    /* druid and ranger can cast haste*/
                    || (sval == ids.sv_rod_speed && class != 2 && class != 7)
                    /* mage and rogue can cast teleport away */
                    || (sval == ids.sv_rod_teleport_other
                        && class != 1
                        && class != 6)
                    || (sval == ids.sv_rod_illumination && buyer.light_sources == 0)))
            || (probe(BuyProbe::CanBrowse) && book_copies() == 0 && probe(BuyProbe::DungeonBook))
            || (tval == TV_SCROLL
                && (sval == ids.sv_scroll_teleport_level || sval == ids.sv_scroll_teleport))
        {
            /* Hack-- Allow the borg to scum for this Item */
            if buyer.self_scum /* borg is allowed to scum */
                && buyer.level >= 10 /* Be of sufficient level */
                && buyer.light != 0 /* Have some Perma lite source */
                && buyer.food >= 100 /* Have plenty of food */
                && item.cost <= 85000
            /* Its not too expensive */
            {
                /* Good chance to thwart mugging */
                if dex_safe() + buyer.level > 90 {
                    /* Record the amount that I need to make purchase */
                    return Decision::BuyAndSetScumTarget;
                }
            }

            /* Ok to buy this */
            return Decision::Buy;
        }

        if buyer.level < 15 && buyer.gold < 20000 {
            return Decision::Reject;
        }
        if buyer.level < 35 && buyer.gold < 15000 {
            return Decision::Reject;
        }
        if buyer.gold < 10000 {
            return Decision::Reject;
        }
    }

    /* do not buy the item if I just sold it. */
    for (sold_tval, sold_sval, sold_store) in sales {
        if sold_tval == tval as i32 && sold_sval == sval && sold_store == who {
            return Decision::RecentlySold;
        }
    }

    /* Do not buy a second digger */
    if tval == TV_DIGGING {
        if probe(BuyProbe::HasDigger) {
            return Decision::Reject;
        }
    }

    /* Low level borgs should not waste the money on certain things */
    if buyer.max_level < 5 {
        /* next book, cant read it */
        if probe(BuyProbe::CanBrowse) && sval >= 1 {
            return Decision::Reject;
        }
    }

    /* Not direct spell casters and the extra books */
    /* classes that are direct spell casters get more than 3 books */
    if !probe(BuyProbe::PrimarilyCaster)
        && buyer.max_level <= 8
        && probe(BuyProbe::CanBrowse)
        && sval >= 1
    {
        return Decision::Reject;
    }

    /* Okay */
    Decision::Buy
}

fn donor_sell(
    seller: &Seller,
    item: &borg_item,
    mut probe: impl FnMut(SellProbe) -> bool,
    mana_supply: impl FnOnce() -> i32,
) -> bool {
    // do I have more than one, even if not stacked
    // only used for non-IDd items
    let mut multiple = false;
    let tval = u32::from(item.tval);

    // Never attempt to sell worthless items, shops won't buy them
    if item.value <= 0 {
        // except unidentified potions and scrolls.  Since these can't be IDd,
        // best to sell them
        if !((tval == TV_POTION || tval == TV_SCROLL) && !item.ident) {
            return false;
        }
    }

    // Patched-v19 donor 2505941e checks the game's price after the estimate.
    if item.value > 0 && probe(SellProbe::RefusedAsWorthless) {
        return false;
    }

    // make sure we are in the shop that buys this
    if !probe(SellProbe::ShopBuys) {
        return false;
    }

    // Never sell valuable non-id'd items
    // unless you have a stack, in which case, sell one to ID them
    if probe(SellProbe::NeedsId) {
        // note if we have more than one
        multiple = probe(SellProbe::HasMultiple);
        if !multiple {
            return false;
        }
    }

    // Worshipping gold or scumming will allow the sale
    let scum = seller.scum_amount;
    if item.value > 0
        && ((seller.worships_gold || seller.max_level < 10) || (scum < seller.gold && scum != 0))
    {
        // Borg is allowed to continue in this routine to sell
    } else {
        // Some items must be ID, or at least 'known'
        // Analyze the type
        match tval {
            TV_POTION | TV_SCROLL => {
                // Always sell potions and scrolls, it is the only way to ID other
                // than using
                if !item.ident {
                    return true;
                }

                // Spell casters should not sell ResMana to shop unless
                // they have tons in the house
                if tval == TV_POTION
                    && i32::from(item.sval) == seller.restore_mana_sval
                    && seller.max_sp > 100
                    && mana_supply() > 99
                {
                    return false;
                }
            }

            // Never sell if not "known"
            // unless we have more than one or are deep
            TV_FOOD | TV_ROD | TV_WAND | TV_STAFF | TV_RING | TV_AMULET | TV_LIGHT
                if probe(SellProbe::WorthId) && seller.max_depth < 35 && !multiple =>
            {
                return false;
            }

            // Only sell "known" items (unless we have more than one)
            TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
            | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
            | TV_DRAG_ARMOR
                if probe(SellProbe::WorthId) && !multiple =>
            {
                return false;
            }
            _ => {}
        }
    }

    // Do not sell stuff that is not fully id'd and should be
    if probe(SellProbe::Randarts) && item.art_idx != 0 && !item.ident {
        // CHECK THE ARTIFACTS
        // For now check all artifacts
        return false;
    }

    // Do not sell stuff that is not fully id'd and should be
    if !item.ident && item.ego_idx != 0 && item.iqty < 2 && probe(SellProbe::EgoHasRandomPower) {
        return false;
    }

    // Do not sell it if I just bought one
    // do not buy the item if I just sold it.
    if probe(SellProbe::RecentlyBought) {
        return false;
    }

    true
}

struct Cases(u32);

impl Cases {
    fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        values[((self.0 >> 8) as usize) % values.len()]
    }

    fn flag(&mut self) -> bool {
        self.pick(&[false, true])
    }
}

#[test]
fn buy_matches_donor_decisions_and_query_order() {
    let ids = ItemValState {
        sv_potion_star_healing: 1,
        sv_potion_life: 2,
        sv_potion_healing: 3,
        sv_potion_inc_str: 4,
        sv_potion_inc_int: 5,
        sv_potion_inc_wis: 6,
        sv_potion_inc_dex: 7,
        sv_potion_inc_con: 8,
        sv_rod_healing: 1,
        sv_rod_recall: 2,
        sv_rod_speed: 3,
        sv_rod_teleport_other: 4,
        sv_rod_illumination: 5,
        sv_scroll_remove_curse: 1,
        sv_scroll_teleport_level: 2,
        sv_scroll_teleport: 3,
        ..ItemValState::default()
    };
    let mut cases = Cases(623);
    for case in 0..40000 {
        let buyer = Buyer {
            level: cases.pick(&[9, 10, 14, 15, 34, 35, 40]),
            max_level: cases.pick(&[4, 5, 8, 9, 40]),
            class: cases.pick(&[0, 1, 2, 3, 5, 6, 7]),
            gold: cases.pick(&[0, 9999, 10000, 14999, 15000, 19999, 20000]),
            cursed_item: cases.flag(),
            stats: std::array::from_fn(|_| cases.pick(&[117, 118, 119])),
            light_sources: i32::from(cases.flag()),
            light: i32::from(cases.flag()),
            food: cases.pick(&[99, 100]),
            self_scum: cases.flag(),
        };
        let item = borg_item {
            tval: cases.pick(&[
                TV_SHOT,
                TV_ARROW,
                TV_BOLT,
                TV_MAGIC_BOOK,
                TV_PRAYER_BOOK,
                TV_NATURE_BOOK,
                TV_SHADOW_BOOK,
                TV_OTHER_BOOK,
                TV_POTION,
                TV_ROD,
                TV_SCROLL,
                TV_DIGGING,
                TV_FOOD,
            ]) as u8,
            sval: cases.pick(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]),
            to_h: cases.pick(&[-1, 0, 1]),
            to_d: cases.pick(&[-1, 0, 1]),
            cost: cases.pick(&[85000, 85001]),
            ..blank_item()
        };
        let who = cases.pick(&[0, 6, 6, 7]);
        let answers = std::array::from_fn::<_, 4, _>(|_| cases.flag());
        let copies = i32::from(cases.flag());
        let safe = 90 - buyer.level + i32::from(cases.flag());
        let history = [(
            i32::from(item.tval),
            i32::from(item.sval),
            cases.pick(&[0, 6, 7]),
        )];
        let run = |donor| {
            let trace = RefCell::new(Vec::new());
            let probe = |p: BuyProbe| {
                trace.borrow_mut().push(p as u8);
                answers[p as usize]
            };
            let copies = || {
                trace.borrow_mut().push(4);
                copies
            };
            let dex = || {
                trace.borrow_mut().push(5);
                safe
            };
            let sales = history.into_iter().inspect(|_| trace.borrow_mut().push(6));
            let result = if donor {
                donor_buy(&buyer, &item, who, &ids, probe, copies, dex, sales)
            } else {
                buyer.evaluate(&item, who, &ids, probe, copies, dex, sales)
            };
            (result, trace.into_inner())
        };
        assert_eq!(run(false), run(true), "buy case {case}");
    }
}

#[test]
fn sell_matches_donor_decisions_and_query_order() {
    let mut cases = Cases(624);
    for case in 0..40000 {
        let seller = Seller {
            max_level: cases.pick(&[9, 10, 11, 40]),
            max_depth: cases.pick(&[34, 35, 36]),
            max_sp: cases.pick(&[99, 100, 101]),
            gold: cases.pick(&[999, 1000, 1001]),
            worships_gold: cases.flag(),
            scum_amount: cases.pick(&[0, 1000]),
            restore_mana_sval: 1,
        };
        let item = borg_item {
            tval: cases.pick(&[
                TV_POTION,
                TV_SCROLL,
                TV_FOOD,
                TV_ROD,
                TV_WAND,
                TV_STAFF,
                TV_RING,
                TV_AMULET,
                TV_LIGHT,
                TV_BOW,
                TV_DIGGING,
                TV_HAFTED,
                TV_POLEARM,
                TV_SWORD,
                TV_BOOTS,
                TV_GLOVES,
                TV_HELM,
                TV_CROWN,
                TV_SHIELD,
                TV_CLOAK,
                TV_SOFT_ARMOR,
                TV_HARD_ARMOR,
                TV_DRAG_ARMOR,
                TV_FLASK,
            ]) as u8,
            sval: cases.pick(&[1, 2]),
            value: cases.pick(&[-1, 0, 100, 100]),
            iqty: cases.pick(&[1, 2, 3]),
            art_idx: u8::from(cases.flag()),
            ego_idx: u8::from(cases.flag()),
            ident: cases.flag(),
            ..blank_item()
        };
        let answers = std::array::from_fn::<_, 8, _>(|_| cases.flag());
        let mana = cases.pick(&[99, 100]);
        let run = |donor| {
            let trace = RefCell::new(Vec::new());
            let probe = |p: SellProbe| {
                trace.borrow_mut().push(p as u8);
                answers[p as usize]
            };
            let mana = || {
                trace.borrow_mut().push(8);
                mana
            };
            let result = if donor {
                donor_sell(&seller, &item, probe, mana)
            } else {
                seller.evaluate(&mut (), &item, |_, p| probe(p), |_| mana())
            };
            (result, trace.into_inner())
        };
        assert_eq!(run(false), run(true), "sell case {case}");
    }
}
