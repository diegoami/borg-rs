//! Sale eligibility for pack items offered to a shop.

use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_tvals_h::*;

#[derive(Default)]
pub(crate) struct Seller {
    pub max_level: i32,
    pub max_depth: i32,
    pub max_sp: i32,
    pub gold: i32,
    pub worships_gold: bool,
    pub scum_amount: i32,
    pub restore_mana_sval: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Probe {
    ShopBuys,
    NeedsId,
    HasMultiple,
    WorthId,
    Randarts,
    EgoHasRandomPower,
    RecentlyBought,
    RefusedAsWorthless,
}

impl Seller {
    pub(super) fn evaluate<S>(
        &self,
        state: &mut S,
        item: &borg_item,
        mut probe: impl FnMut(&mut S, Probe) -> bool,
        mana_supply: impl FnOnce(&S) -> i32,
    ) -> bool {
        let tval = u32::from(item.tval);
        let flavour_consumable = matches!(tval, TV_POTION | TV_SCROLL);
        if item.value <= 0 && !(flavour_consumable && !item.ident) {
            return false;
        }
        // The v19 adapter checks whether the shop rejects the actual item.
        if item.value > 0 && probe(state, Probe::RefusedAsWorthless) {
            return false;
        }
        if !probe(state, Probe::ShopBuys) {
            return false;
        }
        let multiple = if probe(state, Probe::NeedsId) {
            if !probe(state, Probe::HasMultiple) {
                return false;
            }
            true
        } else {
            false
        };

        let prioritize_gold = item.value > 0
            && (self.worships_gold
                || self.max_level < 10
                || (self.scum_amount < self.gold && self.scum_amount != 0));
        if !prioritize_gold {
            match tval {
                TV_POTION | TV_SCROLL => {
                    // Selling an unknown flavour teaches it.
                    if !item.ident {
                        return true;
                    }
                    if tval == TV_POTION
                        && i32::from(item.sval) == self.restore_mana_sval
                        && self.max_sp > 100
                        && mana_supply(state) > 99
                    {
                        return false;
                    }
                }
                TV_FOOD | TV_ROD | TV_WAND | TV_STAFF | TV_RING | TV_AMULET | TV_LIGHT
                    if probe(state, Probe::WorthId) && self.max_depth < 35 && !multiple =>
                {
                    return false;
                }
                TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
                | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
                | TV_DRAG_ARMOR
                    if probe(state, Probe::WorthId) && !multiple =>
                {
                    return false;
                }
                _ => {}
            }
        }

        if probe(state, Probe::Randarts) && item.art_idx != 0 && !item.ident {
            return false;
        }
        if !item.ident
            && item.ego_idx != 0
            && item.iqty < 2
            && probe(state, Probe::EgoHasRandomPower)
        {
            return false;
        }
        !probe(state, Probe::RecentlyBought)
    }
}

pub(crate) fn matches_recent_purchase(
    item: &borg_item,
    tval: i32,
    sval: i32,
    same_store: bool,
    selling_to_home: bool,
) -> bool {
    tval == i32::from(item.tval) && sval == i32::from(item.sval) && (same_store || !selling_to_home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn eligibility_preserves_probe_order_and_unknown_flavour_exit() {
        let seller = Seller {
            max_level: 20,
            ..Seller::default()
        };
        let mut item = borg_item {
            tval: TV_SCROLL as u8,
            ..blank_item()
        };
        let mut queries = Vec::new();
        let can_sell = |queries: &mut Vec<Probe>, item: &borg_item| {
            seller.evaluate(
                queries,
                item,
                |log, query| {
                    log.push(query);
                    match query {
                        Probe::ShopBuys => true,
                        Probe::NeedsId => false,
                        _ => panic!("unexpected query {query:?}"),
                    }
                },
                |_| panic!("queried mana stock for scroll"),
            )
        };
        assert!(can_sell(&mut queries, &item));
        assert_eq!(queries, [Probe::ShopBuys, Probe::NeedsId]);
        queries.clear();
        item.ident = true;
        assert!(!can_sell(&mut queries, &item));
        assert!(queries.is_empty());

        let ring = borg_item {
            tval: TV_RING as u8,
            value: 500,
            ..blank_item()
        };
        assert!(!seller.evaluate(
            &mut queries,
            &ring,
            |log, query| {
                log.push(query);
                matches!(query, Probe::ShopBuys | Probe::NeedsId)
            },
            |_| panic!("queried mana stock for ring")
        ));
        assert_eq!(
            queries,
            [
                Probe::RefusedAsWorthless,
                Probe::ShopBuys,
                Probe::NeedsId,
                Probe::HasMultiple
            ]
        );
    }

    #[test]
    fn mana_reserve_and_recent_purchase_boundaries() {
        let seller = Seller {
            max_level: 20,
            max_sp: 101,
            restore_mana_sval: 6,
            ..Seller::default()
        };
        let mana = borg_item {
            tval: TV_POTION as u8,
            sval: 6,
            value: 250,
            ident: true,
            ..blank_item()
        };
        for (stock, eligible) in [(99, true), (100, false)] {
            assert_eq!(
                seller.evaluate(
                    &mut (),
                    &mana,
                    |_, probe| probe == Probe::ShopBuys,
                    |_| stock
                ),
                eligible
            );
        }
        let tval = i32::from(mana.tval);
        assert!(matches_recent_purchase(&mana, tval, 6, false, false));
        assert!(!matches_recent_purchase(&mana, tval, 6, false, true));
        assert!(matches_recent_purchase(&mana, tval, 6, true, true));
        assert!(!matches_recent_purchase(&mana, tval, 7, true, false));
    }
}
