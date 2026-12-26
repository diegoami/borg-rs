//! Decision-only transcription of the pinned C home paths. Notice and restore
//! are adapter operations, so the trial scores and observed fields are inputs.

use super::home_trade::*;
use crate::{
    borg_headers::borg_item_h::borg_item, borg_item::blank_item, borg_store_buy::BoughtItem,
};
use std::cell::Cell;

fn donor_grab(
    hole: i32,
    slots: impl FnOnce() -> i32,
    initial: i32,
    trials: &[i32],
) -> (bool, Option<i32>) {
    if hole == -1 {
        return (false, None);
    }
    if hole + 1 >= slots() {
        return (false, None);
    }
    let mut best = initial;
    let mut selected = -1;
    for (ware, &score) in trials.iter().enumerate() {
        if score < best {
            continue;
        }
        selected = ware as i32;
        best = score;
    }
    (true, (selected >= 0).then_some(selected))
}

fn donor_swap(
    slot: i32,
    value: i32,
    weapon: bool,
    trials: &[(u8, bool, i32)],
    refreshed: impl FnOnce() -> i32,
) -> (Option<i32>, Option<i32>) {
    let existing = if slot <= 0 || value <= 0 {
        None
    } else {
        Some(slot - 1)
    };
    let mut best = if existing.is_some() { value } else { -1 };
    let mut selected = -1;
    for (ware, &(quantity, wields_as_weapon, score)) in trials.iter().enumerate() {
        if quantity == 0 {
            continue;
        }
        if weapon && !wields_as_weapon {
            continue;
        }
        if score <= best {
            continue;
        }
        selected = ware as i32;
        best = score;
    }
    if selected >= 0 && best > refreshed() {
        return (existing, Some(selected));
    }
    (existing, None)
}

fn donor_grab_candidate(item: &borg_item, history: &[(i32, i32, i32)]) -> (bool, usize) {
    if item.iqty == 0 {
        return (false, 0);
    }
    let mut skip = false;
    for &(tval, sval, store) in history {
        if tval == i32::from(item.tval) && sval == i32::from(item.sval) && store == 7 {
            skip = true;
        }
    }
    (!skip, history.len())
}

fn donor_deposit(
    item: &borg_item,
    swap: bool,
    randarts: impl FnOnce() -> bool,
    history: &[BoughtItem],
    home_empty: i32,
    home_with: i32,
    player_current: i32,
    player_without: i32,
) -> bool {
    if item.iqty == 0 || !item.aware {
        return false;
    }
    if swap {
        return false;
    }
    if randarts() && item.art_idx != 0 && !item.ident {
        return false;
    }
    if item.value == 0 {
        return false;
    }
    for purchase in history {
        if purchase.tval == i32::from(item.tval)
            && purchase.sval == i32::from(item.sval)
            && purchase.pval == i32::from(item.pval)
            && purchase.store == 7
        {
            return false;
        }
    }
    if home_with <= home_empty {
        return false;
    }
    if player_without < player_current {
        return false;
    }
    true
}

#[test]
fn withdrawal_decisions_match_c_at_ties_and_slot_boundaries() {
    for initial in [-1, 0, 1, 4] {
        for slot in [-1, 0, 1, 3] {
            for slots in [1, 2, 4, 5] {
                for score in -2..=5 {
                    let trials = [score - 1, score, score];
                    let room = super::home_grab_room(slot, || slots);
                    let mut grab = BestWare::new(initial);
                    if room {
                        for (ware, score) in trials.into_iter().enumerate() {
                            grab.consider_grab(ware as i32, score);
                        }
                    }
                    assert_eq!(
                        (room, grab.grab_ware()),
                        donor_grab(slot, || slots, initial, &trials)
                    );
                    for weapon in [false, true] {
                        for refreshed in [score - 1, score, score + 1] {
                            let trial = [
                                (0, true, 100),
                                (1, false, score + 1),
                                (1, true, score),
                                (1, true, score),
                            ];
                            let existing = super::home_existing_swap_slot(slot, initial);
                            let mut swap =
                                BestWare::new(if existing.is_some() { initial } else { -1 });
                            for (ware, (quantity, wields, score)) in trial.into_iter().enumerate() {
                                if swap_candidate(quantity, || !weapon || wields) {
                                    swap.consider_swap(ware as i32, score);
                                }
                            }
                            let candidate_reads = Cell::new(0);
                            let donor_reads = Cell::new(0);
                            let candidate = swap.swap_ware(|| {
                                candidate_reads.set(1);
                                refreshed
                            });
                            let donor = donor_swap(slot, initial, weapon, &trial, || {
                                donor_reads.set(1);
                                refreshed
                            });
                            assert_eq!((existing, candidate), donor);
                            assert_eq!(candidate_reads.get(), donor_reads.get());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn home_history_and_power_decisions_match_c() {
    for flags in 0u8..128 {
        let item = borg_item {
            iqty: flags & 1,
            aware: flags & 2 != 0,
            art_idx: (flags >> 2) & 1,
            ident: flags & 8 != 0,
            value: i32::from((flags >> 4) & 1),
            tval: 4,
            sval: 5,
            pval: 6,
            ..blank_item()
        };
        let swap = flags & 32 != 0;
        let randarts = flags & 64 != 0;
        for store in [1, 7] {
            for pval in [5, 6] {
                let purchases = [BoughtItem {
                    tval: 4,
                    sval: 5,
                    pval,
                    store,
                }];
                let sales = [(4, 5, store), (5, 6, 7)];
                let mut visits = 0;
                let candidate = grab_candidate(&item, sales.into_iter().inspect(|_| visits += 1));
                assert_eq!((candidate, visits), donor_grab_candidate(&item, &sales));
                for home_with in 99..=101 {
                    for player_without in 99..=101 {
                        let query = Cell::new(false);
                        let donor_query = Cell::new(false);
                        assert_eq!(
                            super::home_deposit_candidate(
                                &item,
                                || swap,
                                || {
                                    query.set(true);
                                    randarts
                                },
                                purchases.into_iter()
                            ) && increases_home_power(home_with, 100)
                                && preserves_player_power(player_without, 100),
                            donor_deposit(
                                &item,
                                swap,
                                || {
                                    donor_query.set(true);
                                    randarts
                                },
                                &purchases,
                                100,
                                home_with,
                                100,
                                player_without
                            ),
                        );
                        assert_eq!(query.get(), donor_query.get());
                    }
                }
            }
        }
    }
}
