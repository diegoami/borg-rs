//! Purchase eligibility and black-market money-scumming policy.
//
// Enchanted ammunition is temporary power and can drain gold at lower levels.
// The donor lifts that restriction at level 35. Book and black-market rules
// reserve pack space and gold for supplies the character can use.

use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_item_val::ItemValState;
use crate::headers::list_tvals_h::*;

const BLACK_MARKET: i32 = 6;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_PALADIN: i32 = 5;
const CLASS_ROGUE: i32 = 6;
const CLASS_RANGER: i32 = 7;

#[derive(Default)]
pub(crate) struct Buyer {
    pub level: i32,
    pub max_level: i32,
    pub class: i32,
    pub gold: i32,
    pub cursed_item: bool,
    pub stats: [i32; 5],
    pub light_sources: i32,
    pub light: i32,
    pub food: i32,
    pub self_scum: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Probe {
    CanBrowse,
    DungeonBook,
    HasDigger,
    PrimarilyCaster,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Decision {
    Reject,
    RecentlySold,
    Buy,
    BuyAndSetScumTarget,
}

impl Buyer {
    pub(super) fn evaluate(
        &self,
        item: &borg_item,
        store: i32,
        ids: &ItemValState,
        mut probe: impl FnMut(Probe) -> bool,
        book_copies: impl FnOnce() -> i32,
        dex_safe: impl FnOnce() -> i32,
        sales: impl Iterator<Item = (i32, i32, i32)>,
    ) -> Decision {
        let tval = u32::from(item.tval);
        let sval = i32::from(item.sval);

        match tval {
            TV_SHOT | TV_ARROW | TV_BOLT
                if self.level < 35 && (item.to_h != 0 || item.to_d != 0) =>
            {
                return Decision::Reject;
            }
            TV_PRAYER_BOOK | TV_MAGIC_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK
                if !probe(Probe::CanBrowse) =>
            {
                return Decision::Reject;
            }
            _ => {}
        }

        if store == BLACK_MARKET {
            if tval == TV_SCROLL && sval == ids.sv_scroll_remove_curse && self.cursed_item {
                return Decision::Buy;
            }
            if self.special_stock(tval, sval, ids)
                || (probe(Probe::CanBrowse) && book_copies() == 0 && probe(Probe::DungeonBook))
                || (tval == TV_SCROLL
                    && (sval == ids.sv_scroll_teleport_level || sval == ids.sv_scroll_teleport))
            {
                if self.self_scum
                    && self.level >= 10
                    && self.light != 0
                    && self.food >= 100
                    && item.cost <= 85000
                    && dex_safe() + self.level > 90
                {
                    return Decision::BuyAndSetScumTarget;
                }
                return Decision::Buy;
            }
            if (self.level < 15 && self.gold < 20000)
                || (self.level < 35 && self.gold < 15000)
                || self.gold < 10000
            {
                return Decision::Reject;
            }
        }

        let mut sales = sales;
        if sales.any(|sale| sale == (tval as i32, sval, store)) {
            return Decision::RecentlySold;
        }
        if tval == TV_DIGGING && probe(Probe::HasDigger) {
            return Decision::Reject;
        }
        if self.max_level < 5 && probe(Probe::CanBrowse) && sval >= 1 {
            return Decision::Reject;
        }
        if !probe(Probe::PrimarilyCaster)
            && self.max_level <= 8
            && probe(Probe::CanBrowse)
            && sval >= 1
        {
            return Decision::Reject;
        }
        Decision::Buy
    }

    fn special_stock(&self, tval: u32, sval: i32, ids: &ItemValState) -> bool {
        match tval {
            TV_POTION => {
                [
                    ids.sv_potion_star_healing,
                    ids.sv_potion_life,
                    ids.sv_potion_healing,
                ]
                .contains(&sval)
                    || [
                        ids.sv_potion_inc_str,
                        ids.sv_potion_inc_int,
                        ids.sv_potion_inc_wis,
                        ids.sv_potion_inc_dex,
                        ids.sv_potion_inc_con,
                    ]
                    .into_iter()
                    .zip(self.stats)
                    .any(|(id, stat)| sval == id && stat < 118)
            }
            TV_ROD => {
                sval == ids.sv_rod_healing
                    || (sval == ids.sv_rod_recall
                        && !matches!(self.class, CLASS_PRIEST | CLASS_PALADIN))
                    || (sval == ids.sv_rod_speed
                        && !matches!(self.class, CLASS_DRUID | CLASS_RANGER))
                    || (sval == ids.sv_rod_teleport_other
                        && !matches!(self.class, CLASS_MAGE | CLASS_ROGUE))
                    || (sval == ids.sv_rod_illumination && self.light_sources == 0)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::RefCell;

    #[test]
    fn ammunition_and_books_keep_their_level_and_class_gates() {
        let ids = ItemValState::default();
        let decide = |buyer: Buyer, item: borg_item, browsable, caster| {
            buyer.evaluate(
                &item,
                0,
                &ids,
                |query| match query {
                    Probe::CanBrowse => browsable,
                    Probe::PrimarilyCaster => caster,
                    _ => panic!("unexpected query {query:?}"),
                },
                || panic!("ordinary shop queried book count"),
                || panic!("ordinary shop queried dexterity"),
                std::iter::empty(),
            )
        };
        let buyer = |level| Buyer {
            level,
            max_level: level,
            ..Buyer::default()
        };
        for (to_h, to_d) in [(-1, 0), (0, 1)] {
            let arrow = borg_item {
                tval: TV_ARROW as u8,
                to_h,
                to_d,
                ..blank_item()
            };
            assert_eq!(decide(buyer(34), arrow, false, false), Decision::Reject);
            assert_eq!(decide(buyer(35), arrow, false, false), Decision::Buy);
        }
        let book = borg_item {
            tval: TV_MAGIC_BOOK as u8,
            sval: 1,
            ..blank_item()
        };
        assert_eq!(decide(buyer(20), book, false, true), Decision::Reject);
        assert_eq!(decide(buyer(4), book, true, true), Decision::Reject);
        assert_eq!(decide(buyer(5), book, true, true), Decision::Buy);
        assert_eq!(decide(buyer(8), book, true, false), Decision::Reject);
        assert_eq!(decide(buyer(9), book, true, false), Decision::Buy);
    }

    #[test]
    fn black_market_gold_tiers_and_scumming_boundaries() {
        let ids = ItemValState {
            sv_scroll_remove_curse: 12,
            sv_potion_healing: 6,
            ..ItemValState::default()
        };
        let wand = borg_item {
            tval: TV_WAND as u8,
            ..blank_item()
        };
        for (level, gold, expected) in [
            (14, 19999, Decision::Reject),
            (14, 20000, Decision::Buy),
            (15, 14999, Decision::Reject),
            (15, 15000, Decision::Buy),
            (34, 14999, Decision::Reject),
            (35, 10000, Decision::Buy),
            (35, 9999, Decision::Reject),
        ] {
            let buyer = Buyer {
                level,
                max_level: level,
                gold,
                ..Buyer::default()
            };
            assert_eq!(
                buyer.evaluate(
                    &wand,
                    BLACK_MARKET,
                    &ids,
                    |_| false,
                    || 0,
                    || 0,
                    std::iter::empty()
                ),
                expected
            );
        }
        let buyer = Buyer {
            level: 10,
            max_level: 10,
            self_scum: true,
            light: 1,
            food: 100,
            cursed_item: true,
            ..Buyer::default()
        };
        let potion = borg_item {
            tval: TV_POTION as u8,
            sval: 6,
            cost: 85000,
            ..blank_item()
        };
        assert_eq!(
            buyer.evaluate(
                &potion,
                BLACK_MARKET,
                &ids,
                |_| panic!("special potion queried book"),
                || 0,
                || 80,
                std::iter::empty()
            ),
            Decision::Buy
        );
        assert_eq!(
            buyer.evaluate(
                &potion,
                BLACK_MARKET,
                &ids,
                |_| panic!("special potion queried book"),
                || 0,
                || 81,
                std::iter::empty()
            ),
            Decision::BuyAndSetScumTarget
        );
        let expensive = borg_item {
            cost: 85001,
            ..potion
        };
        assert_eq!(
            buyer.evaluate(
                &expensive,
                BLACK_MARKET,
                &ids,
                |_| false,
                || 0,
                || panic!("over budget"),
                std::iter::empty()
            ),
            Decision::Buy
        );
        let scroll = borg_item {
            tval: TV_SCROLL as u8,
            sval: 12,
            ..blank_item()
        };
        assert_eq!(
            buyer.evaluate(
                &scroll,
                BLACK_MARKET,
                &ids,
                |_| panic!("remove curse queried book"),
                || 0,
                || panic!("remove curse must not set scum target"),
                std::iter::empty()
            ),
            Decision::Buy
        );
    }

    #[test]
    fn dungeon_book_probes_precede_the_recent_sale_guard() {
        let book = borg_item {
            tval: TV_MAGIC_BOOK as u8,
            sval: 2,
            ..blank_item()
        };
        let buyer = Buyer {
            level: 20,
            max_level: 20,
            gold: 15000,
            ..Buyer::default()
        };
        let ids = ItemValState::default();
        for (owned, expected) in [(0, Decision::Buy), (1, Decision::RecentlySold)] {
            let calls = RefCell::new(Vec::new());
            let decision = buyer.evaluate(
                &book,
                BLACK_MARKET,
                &ids,
                |query| {
                    calls.borrow_mut().push(match query {
                        Probe::CanBrowse => "browse",
                        Probe::DungeonBook => "dungeon book",
                        _ => panic!("unexpected query {query:?}"),
                    });
                    true
                },
                || {
                    calls.borrow_mut().push("book count");
                    owned
                },
                || panic!("self scumming disabled"),
                [(i32::from(book.tval), 2, BLACK_MARKET)].into_iter(),
            );
            assert_eq!(decision, expected);
            let mut expected_calls = vec!["browse", "browse", "book count"];
            if owned == 0 {
                expected_calls.push("dungeon book");
            }
            assert_eq!(calls.into_inner(), expected_calls);
        }
    }
}
