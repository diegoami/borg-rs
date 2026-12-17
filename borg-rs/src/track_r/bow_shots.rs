//! The bow section of the equipment notice (R10.1): the launcher's real
//! bonuses, the heavy-bow penalty, the ammunition by launcher, and the shots
//! per turn. The module also holds which item field, trait and trait index
//! each value uses, so the tests can check them against the donor.

use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;
use crate::borg_item_val::ItemValState;
use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_SHOT};

/// The launcher item after the bare-hands reset.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BowItem {
    /// There is an item in the slot (its quantity is not zero).
    pub(crate) present: bool,
    pub(crate) to_hit: i32,
    pub(crate) to_dam: i32,
    pub(crate) identified: bool,
    pub(crate) sval: i32,
    pub(crate) artifact: i32,
    pub(crate) weight: i32,
}

impl BowItem {
    pub(crate) fn from_item(item: &BorgItem) -> Self {
        Self {
            present: item.iqty != 0,
            to_hit: i32::from(item.to_h),
            to_dam: i32::from(item.to_d),
            identified: item.ident,
            sval: i32::from(item.sval),
            artifact: i32::from(item.art_idx),
            weight: i32::from(item.weight),
        }
    }
}

/// The subtypes of the five launchers, as the item tables number them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Launchers {
    pub(crate) sling: i32,
    pub(crate) short_bow: i32,
    pub(crate) long_bow: i32,
    pub(crate) light_crossbow: i32,
    pub(crate) heavy_crossbow: i32,
}

impl Launchers {
    pub(crate) fn from_values(values: &ItemValState) -> Self {
        Self {
            sling: values.sv_sling,
            short_bow: values.sv_short_bow,
            long_bow: values.sv_long_bow,
            light_crossbow: values.sv_light_xbow,
            heavy_crossbow: values.sv_heavy_xbow,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bow {
    pub(crate) item: BowItem,
    pub(crate) launchers: Launchers,
    /// How much the player can hold before a weapon is too heavy.
    pub(crate) hold: i32,
    /// The extra might and shots the equipment gave.
    pub(crate) extra_might: i32,
    pub(crate) extra_shots: i32,
    /// The shots per turn before this section (one).
    pub(crate) shots_before: i32,
    pub(crate) character_level: i32,
    /// The ammunition type and power as they stand: the type is reset to -1 at
    /// the start of the notice and the power to zero.
    pub(crate) ammo_tval: i32,
    pub(crate) ammo_power: i32,
}

impl Bow {
    /// Reads the item, the launcher subtypes and three traits through
    /// `trait_value`. The caller passes the values that are not read from
    /// those: the hold, the extra might and shots, and the shots so far.
    pub(crate) fn from_sources(
        item: &BorgItem,
        values: &ItemValState,
        trait_value: impl Fn(u32) -> i32,
        hold: i32,
        extra_might: i32,
        extra_shots: i32,
        shots_before: i32,
    ) -> Self {
        Self {
            item: BowItem::from_item(item),
            launchers: Launchers::from_values(values),
            hold,
            extra_might,
            extra_shots,
            shots_before,
            character_level: trait_value(BI_CLEVEL),
            ammo_tval: trait_value(BI_AMMO_TVAL),
            ammo_power: trait_value(BI_AMMO_POWER),
        }
    }
}

/// A write to the trait array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Write {
    Set(u32, i32),
    Add(u32, i32),
}

/// What the section decided. An `Option` is written only when it is `Some`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BowTraits {
    pub(crate) bonus_to_hit: i32,
    pub(crate) bonus_to_dam: i32,
    pub(crate) identified: i32,
    pub(crate) sling: i32,
    pub(crate) artifact: i32,
    /// The to-hit penalty for a bow that is too heavy to hold.
    pub(crate) heavy_penalty: Option<i32>,
    /// The ammunition tval and sides, when the launcher is a known one.
    pub(crate) ammo_type: Option<(i32, i32)>,
    /// The ammunition power, when a bow is held.
    pub(crate) ammo_power: Option<i32>,
    pub(crate) fast_shots: bool,
    pub(crate) shots: i32,
}

impl BowTraits {
    /// The writes to the trait array, in the order the donor made them. The
    /// donor stored the launcher's power and then added the might; the total is
    /// stored once here, at the first of the two places.
    pub(crate) fn writes(self) -> impl Iterator<Item = Write> {
        [
            Some(Write::Set(BI_BTOHIT, self.bonus_to_hit)),
            Some(Write::Set(BI_BTODAM, self.bonus_to_dam)),
            Some(Write::Set(BI_BID, self.identified)),
            Some(Write::Set(BI_SLING, self.sling)),
            Some(Write::Set(BI_BART, self.artifact)),
            self.heavy_penalty.map(|_| Write::Set(BI_HEAVYBOW, 1)),
            self.heavy_penalty.map(|penalty| Write::Add(BI_TOHIT, penalty)),
            self.ammo_type.map(|(tval, _)| Write::Set(BI_AMMO_TVAL, tval)),
            self.ammo_type.map(|(_, sides)| Write::Set(BI_AMMO_SIDES, sides)),
            self.ammo_power.map(|power| Write::Set(BI_AMMO_POWER, power)),
            self.fast_shots.then_some(Write::Set(BI_FAST_SHOTS, 1)),
            Some(Write::Set(BI_SHOTS, self.shots)),
        ]
        .into_iter()
        .flatten()
    }
}

impl Bow {
    /// `has_fast_shot` is called once, and only when a bow is held, as the
    /// donor read the flag only then.
    pub(crate) fn apply(self, has_fast_shot: impl FnOnce() -> bool) -> BowTraits {
        let item = self.item;
        let weight10 = item.weight / 10;
        let held = item.present && self.hold >= weight10;
        let mut out = BowTraits {
            bonus_to_hit: item.to_hit,
            bonus_to_dam: item.to_dam,
            identified: i32::from(item.identified),
            sling: i32::from(item.sval == self.launchers.sling),
            artifact: item.artifact,
            heavy_penalty: None,
            ammo_type: None,
            ammo_power: None,
            fast_shots: false,
            shots: self.shots_before,
        };

        /* It is hard to hold a heavy bow */
        if self.hold < weight10 {
            out.heavy_penalty = Some(2 * (self.hold - weight10));
        }

        /* Compute "extra shots" if needed */
        if held {
            let l = self.launchers;
            let known = if item.sval == l.sling {
                Some((TV_SHOT as i32, 3, 2))
            } else if item.sval == l.short_bow {
                Some((TV_ARROW as i32, 4, 2))
            } else if item.sval == l.long_bow {
                Some((TV_ARROW as i32, 4, 3))
            } else if item.sval == l.light_crossbow {
                Some((TV_BOLT as i32, 5, 3))
            } else if item.sval == l.heavy_crossbow {
                Some((TV_BOLT as i32, 5, 4))
            } else {
                None
            };
            let (mut tval, mut power) = (self.ammo_tval, self.ammo_power);
            if let Some((known_tval, sides, known_power)) = known {
                (tval, power) = (known_tval, known_power);
                out.ammo_type = Some((known_tval, sides));
            }

            /* Add in extra power */
            power += self.extra_might;
            out.ammo_power = Some(power);

            /* Reward high level rangers using bows */
            let mut shots = self.shots_before;
            if has_fast_shot() {
                /* Extra shot at level 20, with arrows */
                if tval == TV_ARROW as i32 && self.character_level >= 20 {
                    shots += 1;
                }
                /* Extra shot at level 40 */
                if self.character_level >= 40 {
                    shots += 1;
                }
                out.fast_shots = true;
            }

            /* Add in the "bonus shots", and require at least one shot */
            shots += self.extra_shots;
            out.shots = shots.max(1);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;
    use std::cell::Cell;

    const LAUNCHERS: Launchers =
        Launchers { sling: 11, short_bow: 12, long_bow: 13, light_crossbow: 14, heavy_crossbow: 15 };
    const NONE: i32 = 99;

    /// The ammunition by launcher, copied from the donor's source.
    const DONOR_AMMO: [(&str, u32, i32, i32); 5] = [
        ("sv_sling", TV_SHOT, 3, 2),
        ("sv_short_bow", TV_ARROW, 4, 2),
        ("sv_long_bow", TV_ARROW, 4, 3),
        ("sv_light_xbow", TV_BOLT, 5, 3),
        ("sv_heavy_xbow", TV_BOLT, 5, 4),
    ];

    fn sval_of(name: &str) -> i32 {
        match name {
            "sv_sling" => LAUNCHERS.sling,
            "sv_short_bow" => LAUNCHERS.short_bow,
            "sv_long_bow" => LAUNCHERS.long_bow,
            "sv_light_xbow" => LAUNCHERS.light_crossbow,
            "sv_heavy_xbow" => LAUNCHERS.heavy_crossbow,
            other => panic!("unknown launcher {other}"),
        }
    }

    fn bow(sval: i32) -> Bow {
        Bow {
            item: BowItem {
                present: true,
                to_hit: 3,
                to_dam: 4,
                identified: true,
                sval,
                artifact: 0,
                weight: 30,
            },
            launchers: LAUNCHERS,
            hold: 10,
            extra_might: 0,
            extra_shots: 0,
            shots_before: 1,
            character_level: 10,
            ammo_tval: -1,
            ammo_power: 0,
        }
    }

    fn apply(b: Bow, fast: bool) -> (BowTraits, usize) {
        let reads = Cell::new(0);
        let out = b.apply(|| {
            reads.set(reads.get() + 1);
            fast
        });
        (out, reads.get())
    }

    #[test]
    fn each_launcher_takes_the_donors_ammunition() {
        for (name, tval, sides, power) in DONOR_AMMO {
            let (out, _) = apply(bow(sval_of(name)), false);
            assert_eq!(out.ammo_type, Some((tval as i32, sides)), "{name}");
            assert_eq!(out.ammo_power, Some(power), "{name}");
        }
    }

    #[test]
    fn an_unknown_launcher_keeps_the_ammunition_and_adds_the_might() {
        let mut b = bow(NONE);
        b.ammo_power = 1;
        b.extra_might = 2;
        let (out, _) = apply(b, false);
        assert_eq!(out.ammo_type, None);
        assert_eq!(out.ammo_power, Some(3));
    }

    #[test]
    fn extra_might_adds_to_the_launcher_power() {
        let mut b = bow(LAUNCHERS.long_bow);
        b.extra_might = 2;
        assert_eq!(apply(b, false).0.ammo_power, Some(3 + 2));
    }

    #[test]
    fn a_heavy_bow_is_not_held_and_costs_to_hit() {
        let mut b = bow(LAUNCHERS.long_bow);
        b.hold = 2;
        b.item.weight = 70; // 7 tenth-pounds against a hold of 2
        let (out, reads) = apply(b, true);
        assert_eq!(out.heavy_penalty, Some(2 * (2 - 7)));
        assert_eq!((out.ammo_type, out.ammo_power, out.fast_shots, out.shots), (None, None, false, 1));
        assert_eq!(reads, 0, "the fast shot flag is not read for a bow that is not held");
    }

    #[test]
    fn an_empty_slot_is_not_held_and_does_not_read_the_flag() {
        let mut b = bow(LAUNCHERS.sling);
        b.item.present = false;
        let (out, reads) = apply(b, true);
        assert_eq!((out.ammo_type, out.ammo_power, out.fast_shots), (None, None, false));
        assert_eq!(reads, 0);
    }

    #[test]
    fn fast_shot_gives_an_arrow_shot_at_20_and_any_shot_at_40() {
        for (level, arrows, other) in [(19, 1, 1), (20, 2, 1), (39, 2, 1), (40, 3, 2)] {
            let mut b = bow(LAUNCHERS.long_bow);
            b.character_level = level;
            let (out, reads) = apply(b, true);
            assert_eq!((out.shots, out.fast_shots, reads), (arrows, true, 1), "arrows at level {level}");
            let mut b = bow(LAUNCHERS.light_crossbow);
            b.character_level = level;
            assert_eq!(apply(b, true).0.shots, other, "bolts at level {level}");
        }
    }

    #[test]
    fn a_fast_shot_arrow_check_uses_the_ammunition_the_launcher_sets() {
        // An unknown launcher keeps the earlier ammunition, so an arrow tval from
        // before still earns the level 20 shot.
        let mut b = bow(NONE);
        b.ammo_tval = TV_ARROW as i32;
        b.character_level = 20;
        assert_eq!(apply(b, true).0.shots, 2);
    }

    #[test]
    fn at_least_one_shot() {
        let mut b = bow(LAUNCHERS.sling);
        b.extra_shots = -5;
        assert_eq!(apply(b, false).0.shots, 1);
        b.shots_before = 0;
        b.extra_shots = 0;
        assert_eq!(apply(b, false).0.shots, 1);
    }

    #[test]
    fn the_real_bonuses_are_copied() {
        let mut b = bow(LAUNCHERS.sling);
        b.item.artifact = 7;
        b.item.identified = false;
        let out = apply(b, false).0;
        assert_eq!((out.bonus_to_hit, out.bonus_to_dam, out.identified, out.sling, out.artifact), (3, 4, 0, 1, 7));
        assert_eq!(apply(bow(LAUNCHERS.long_bow), false).0.sling, 0);
    }

    /// The bindings the adapter used to spell out: which item field feeds which
    /// input. Distinct values, so a swapped field shows.
    #[test]
    fn the_item_fields_feed_the_donors_inputs() {
        let mut item = blank_item();
        item.iqty = 1;
        item.to_h = 7;
        item.to_d = 3;
        item.ident = true;
        item.sval = 5;
        item.art_idx = 9;
        item.weight = 120;
        let b = BowItem::from_item(&item);
        assert_eq!(
            (b.present, b.to_hit, b.to_dam, b.identified, b.sval, b.artifact, b.weight),
            (true, 7, 3, true, 5, 9, 120)
        );
        item.iqty = 0;
        assert!(!BowItem::from_item(&item).present);
    }

    #[test]
    fn the_launcher_subtypes_feed_the_right_names() {
        let values = ItemValState {
            sv_sling: 1,
            sv_short_bow: 2,
            sv_long_bow: 3,
            sv_light_xbow: 4,
            sv_heavy_xbow: 5,
            ..ItemValState::default()
        };
        let l = Launchers::from_values(&values);
        assert_eq!((l.sling, l.short_bow, l.long_bow, l.light_crossbow, l.heavy_crossbow), (1, 2, 3, 4, 5));
    }

    /// The traits the section reads, by index, as the donor read them. The fake
    /// accessor refuses any other index.
    #[test]
    fn the_inputs_read_the_donors_traits() {
        let mut item = blank_item();
        item.iqty = 1;
        let b = Bow::from_sources(
            &item,
            &ItemValState::default(),
            |index| match index {
                BI_CLEVEL => 41,
                BI_AMMO_TVAL => 42,
                BI_AMMO_POWER => 43,
                other => panic!("the donor did not read trait {other} here"),
            },
            10,
            2,
            3,
            1,
        );
        assert_eq!((b.character_level, b.ammo_tval, b.ammo_power), (41, 42, 43));
        assert_eq!((b.hold, b.extra_might, b.extra_shots, b.shots_before), (10, 2, 3, 1));
    }

    /// The donor's trait writes for a bow that is too heavy, in its order,
    /// taken from the donor's source text.
    #[test]
    fn a_heavy_bow_writes_the_donors_traits_in_its_order() {
        let mut b = bow(LAUNCHERS.long_bow);
        b.hold = 2;
        b.item.weight = 70;
        b.item.to_hit = 7;
        b.item.to_dam = 3;
        b.item.identified = true;
        b.item.artifact = 9;
        let writes: Vec<Write> = apply(b, true).0.writes().collect();
        assert_eq!(
            writes,
            [
                Write::Set(BI_BTOHIT, 7),
                Write::Set(BI_BTODAM, 3),
                Write::Set(BI_BID, 1),
                Write::Set(BI_SLING, 0),
                Write::Set(BI_BART, 9),
                Write::Set(BI_HEAVYBOW, 1),
                Write::Add(BI_TOHIT, 2 * (2 - 7)),
                Write::Set(BI_SHOTS, 1),
            ]
        );
    }

    /// The same for a bow that is held, with a known launcher and the flag.
    #[test]
    fn a_held_bow_writes_the_donors_traits_in_its_order() {
        let mut b = bow(LAUNCHERS.sling);
        b.item.to_hit = 7;
        b.item.to_dam = 3;
        b.item.identified = false;
        b.item.artifact = 9;
        b.extra_might = 1;
        b.extra_shots = 1;
        let writes: Vec<Write> = apply(b, true).0.writes().collect();
        assert_eq!(
            writes,
            [
                Write::Set(BI_BTOHIT, 7),
                Write::Set(BI_BTODAM, 3),
                Write::Set(BI_BID, 0),
                Write::Set(BI_SLING, 1),
                Write::Set(BI_BART, 9),
                Write::Set(BI_AMMO_TVAL, TV_SHOT as i32),
                Write::Set(BI_AMMO_SIDES, 3),
                Write::Set(BI_AMMO_POWER, 2 + 1),
                Write::Set(BI_FAST_SHOTS, 1),
                Write::Set(BI_SHOTS, 2),
            ]
        );
    }

    /// The block as it was written before R10.1, with the engine read counted.
    fn original(b: Bow, fast: bool, reads: &Cell<usize>) -> (Vec<(&'static str, i32)>, Option<i32>) {
        let mut writes = Vec::new();
        let mut tohit_delta = None;
        let (mut tval, mut power) = (b.ammo_tval, b.ammo_power);
        let mut my_num_fire = b.shots_before;
        let item = b.item;
        writes.push(("BTOHIT", item.to_hit));
        writes.push(("BTODAM", item.to_dam));
        writes.push(("BID", i32::from(item.identified)));
        writes.push(("SLING", i32::from(item.sval == b.launchers.sling)));
        writes.push(("BART", item.artifact));
        let w10 = item.weight / 10;
        if b.hold < w10 {
            writes.push(("HEAVYBOW", 1));
            tohit_delta = Some(2 * (b.hold - w10));
        }
        if item.present && b.hold >= w10 {
            let l = b.launchers;
            let known = if item.sval == l.sling {
                Some((TV_SHOT, 3, 2))
            } else if item.sval == l.short_bow {
                Some((TV_ARROW, 4, 2))
            } else if item.sval == l.long_bow {
                Some((TV_ARROW, 4, 3))
            } else if item.sval == l.light_crossbow {
                Some((TV_BOLT, 5, 3))
            } else if item.sval == l.heavy_crossbow {
                Some((TV_BOLT, 5, 4))
            } else {
                None
            };
            if let Some((known_tval, sides, known_power)) = known {
                tval = known_tval as i32;
                power = known_power;
                writes.push(("AMMO_TVAL", tval));
                writes.push(("AMMO_SIDES", sides));
                writes.push(("AMMO_POWER", power));
            }
            power += b.extra_might;
            writes.push(("AMMO_POWER", power));
            reads.set(reads.get() + 1);
            if fast {
                if tval == TV_ARROW as i32 && b.character_level >= 20 {
                    my_num_fire += 1;
                }
                if b.character_level >= 40 {
                    my_num_fire += 1;
                }
                writes.push(("FAST_SHOTS", 1));
            }
            my_num_fire += b.extra_shots;
            if my_num_fire < 1 {
                my_num_fire = 1;
            }
        }
        writes.push(("SHOTS", my_num_fire));
        (writes, tohit_delta)
    }

    /// The new output as the same named writes.
    fn named(out: BowTraits) -> Vec<(&'static str, i32)> {
        out.writes()
            .map(|w| match w {
                Write::Set(BI_BTOHIT, v) => ("BTOHIT", v),
                Write::Set(BI_BTODAM, v) => ("BTODAM", v),
                Write::Set(BI_BID, v) => ("BID", v),
                Write::Set(BI_SLING, v) => ("SLING", v),
                Write::Set(BI_BART, v) => ("BART", v),
                Write::Set(BI_HEAVYBOW, v) => ("HEAVYBOW", v),
                Write::Add(BI_TOHIT, v) => ("TOHIT", v),
                Write::Set(BI_AMMO_TVAL, v) => ("AMMO_TVAL", v),
                Write::Set(BI_AMMO_SIDES, v) => ("AMMO_SIDES", v),
                Write::Set(BI_AMMO_POWER, v) => ("AMMO_POWER", v),
                Write::Set(BI_FAST_SHOTS, v) => ("FAST_SHOTS", v),
                Write::Set(BI_SHOTS, v) => ("SHOTS", v),
                other => panic!("unexpected write {other:?}"),
            })
            .collect()
    }

    #[test]
    fn matches_the_original_block_and_its_flag_read_on_many_inputs() {
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut next = move |modulus: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % modulus
        };
        for _ in 0..30_000 {
            let svals = [11, 12, 13, 14, 15, 99, 0];
            let b = Bow {
                item: BowItem {
                    present: next(5) != 0,
                    to_hit: next(41) as i32 - 20,
                    to_dam: next(41) as i32 - 20,
                    identified: next(2) == 0,
                    sval: svals[next(7) as usize],
                    artifact: next(4) as i32,
                    weight: next(120) as i32 - 20,
                },
                launchers: LAUNCHERS,
                hold: next(16) as i32,
                extra_might: next(5) as i32 - 1,
                extra_shots: next(5) as i32 - 2,
                shots_before: 1,
                character_level: next(50) as i32 + 1,
                ammo_tval: [-1, TV_ARROW as i32, TV_SHOT as i32][next(3) as usize],
                ammo_power: next(4) as i32,
            };
            let fast = next(2) == 0;
            let old_reads = Cell::new(0);
            let (old, old_delta) = original(b, fast, &old_reads);
            let (new_out, new_reads) = apply(b, fast);
            let mut new = named(new_out);
            assert_eq!(new_out.heavy_penalty, old_delta, "{b:?}");
            assert_eq!(new_reads, old_reads.get(), "the flag is read the same number of times: {b:?}");
            // The donor stored the launcher's power and then the total; the new
            // code stores the total once. Drop the first of the donor's two stores.
            let mut collapsed = Vec::new();
            for (i, write) in old.iter().enumerate() {
                let next_is_power = old.get(i + 1).is_some_and(|(k, _)| *k == "AMMO_POWER");
                if write.0 == "AMMO_POWER" && next_is_power {
                    continue;
                }
                collapsed.push(*write);
            }
            let old = collapsed;
            // The heavy penalty is an add; the donor's list holds only the stores.
            new.retain(|(k, _)| *k != "TOHIT");
            assert_eq!(new, old, "ordered writes: {b:?}");
        }
    }
}
