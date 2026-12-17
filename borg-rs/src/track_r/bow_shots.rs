//! The bow section of the equipment notice (R10.1): the launcher's real
//! bonuses, the heavy-bow penalty, the ammunition by launcher, and the shots
//! per turn.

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

/// The subtypes of the five launchers, as the item tables number them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Launchers {
    pub(crate) sling: i32,
    pub(crate) short_bow: i32,
    pub(crate) long_bow: i32,
    pub(crate) light_crossbow: i32,
    pub(crate) heavy_crossbow: i32,
}

/// The ammunition traits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ammo {
    pub(crate) tval: i32,
    pub(crate) sides: i32,
    pub(crate) power: i32,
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
    /// The ammunition traits as they stand: reset at the start of the notice.
    pub(crate) ammo: Ammo,
}

/// What the section writes. An `Option` is written only when it is `Some`.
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
            let mut ammo = self.ammo;
            if let Some((tval, sides, power)) = known {
                ammo = Ammo { tval, sides, power };
                out.ammo_type = Some((tval, sides));
            }

            /* Add in extra power */
            ammo.power += self.extra_might;
            out.ammo_power = Some(ammo.power);

            /* Reward high level rangers using bows */
            let mut shots = self.shots_before;
            if has_fast_shot() {
                /* Extra shot at level 20, with arrows */
                if ammo.tval == TV_ARROW as i32 && self.character_level >= 20 {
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
            ammo: Ammo { tval: -1, sides: 4, power: 0 },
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
        b.ammo = Ammo { tval: -1, sides: 4, power: 1 };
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
        b.ammo = Ammo { tval: TV_ARROW as i32, sides: 4, power: 0 };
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

    /// The block as it was written before R10.1, with the engine read counted.
    fn original(b: Bow, fast: bool, reads: &Cell<usize>) -> (Vec<(&'static str, i32)>, Option<i32>) {
        let mut writes = Vec::new();
        let mut tohit_delta = None;
        let mut ammo = b.ammo;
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
            if let Some((tval, sides, power)) = known {
                ammo = Ammo { tval: tval as i32, sides, power };
                writes.push(("AMMO_TVAL", ammo.tval));
                writes.push(("AMMO_SIDES", ammo.sides));
                writes.push(("AMMO_POWER", ammo.power));
            }
            ammo.power += b.extra_might;
            writes.push(("AMMO_POWER", ammo.power));
            reads.set(reads.get() + 1);
            if fast {
                if ammo.tval == TV_ARROW as i32 && b.character_level >= 20 {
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

    /// The new output as the same ordered list of writes.
    fn written(out: BowTraits) -> (Vec<(&'static str, i32)>, Option<i32>) {
        let mut writes = vec![
            ("BTOHIT", out.bonus_to_hit),
            ("BTODAM", out.bonus_to_dam),
            ("BID", out.identified),
            ("SLING", out.sling),
            ("BART", out.artifact),
        ];
        if out.heavy_penalty.is_some() {
            writes.push(("HEAVYBOW", 1));
        }
        if let Some((tval, sides)) = out.ammo_type {
            writes.push(("AMMO_TVAL", tval));
            writes.push(("AMMO_SIDES", sides));
        }
        if let Some(power) = out.ammo_power {
            writes.push(("AMMO_POWER", power));
        }
        if out.fast_shots {
            writes.push(("FAST_SHOTS", 1));
        }
        writes.push(("SHOTS", out.shots));
        (writes, out.heavy_penalty)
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
                    weight: next(120) as i32,
                },
                launchers: LAUNCHERS,
                hold: next(16) as i32,
                extra_might: next(5) as i32 - 1,
                extra_shots: next(5) as i32 - 2,
                shots_before: 1,
                character_level: next(50) as i32 + 1,
                ammo: Ammo { tval: [-1, TV_ARROW as i32, TV_SHOT as i32][next(3) as usize], sides: 4, power: next(4) as i32 },
            };
            let fast = next(2) == 0;
            let old_reads = Cell::new(0);
            let (old, old_delta) = original(b, fast, &old_reads);
            let (new_out, new_reads) = apply(b, fast);
            let (new, new_delta) = written(new_out);
            assert_eq!(new_delta, old_delta, "{b:?}");
            assert_eq!(new_reads, old_reads.get(), "the flag is read the same number of times: {b:?}");
            // The final value of every trait agrees. The donor wrote the launcher's
            // power and then the total; the new code writes only the total.
            let last = |writes: &[(&str, i32)], key: &str| writes.iter().rev().find(|(k, _)| *k == key).map(|w| w.1);
            for key in ["BTOHIT", "BTODAM", "BID", "SLING", "BART", "HEAVYBOW", "AMMO_TVAL", "AMMO_SIDES", "FAST_SHOTS", "SHOTS"] {
                assert_eq!(last(&new, key), last(&old, key), "{key}: {b:?}");
            }
            assert_eq!(
                new.iter().any(|(k, _)| *k == "AMMO_POWER"),
                old.iter().any(|(k, _)| *k == "AMMO_POWER"),
                "ammo power written or not: {b:?}"
            );
            assert_eq!(last(&new, "AMMO_POWER"), last(&old, "AMMO_POWER"), "{b:?}");
        }
    }
}
