//! Cast readiness and failure rules for a spell found in the Borg's book table.

use super::minimum::{
    CLASS_MAGE, CLASS_NECROMANCER, CLASS_PALADIN, CLASS_PRIEST, CLASS_RANGER, CLASS_ROGUE,
};
use super::{decide, Entry};
use crate::borg_headers::borg_magic_h::{borg_spells, MAGIC_MISSILE};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLASS, BI_CLEVEL, BI_CURSP, BI_FAIL1, BI_FAIL2, BI_ISAFRAID, BI_ISBLIND,
    BI_ISCONFUSED, BI_ISFORGET, BI_ISHEAVYSTUN, BI_ISSTUN,
};
use crate::headers::list_effects_h::{EF_NOURISH, EF_TELEPORT};

pub(crate) struct Readiness {
    pub spell: borg_spells,
    pub power: u8,
}

impl Readiness {
    pub(crate) fn allows(
        self,
        no_light: impl FnOnce() -> bool,
        mut read: impl FnMut(u32) -> i32,
        legal: impl FnOnce() -> bool,
        mut has_effect: impl FnMut(u16) -> bool,
    ) -> bool {
        decide(Entry::SpellCastReadiness, || {
            if no_light() {
                return false;
            }

            let reserve = match read(BI_CLASS) {
                CLASS_MAGE => 6,
                CLASS_RANGER => 22,
                CLASS_ROGUE | CLASS_PALADIN => 20,
                CLASS_NECROMANCER => 10,
                CLASS_PRIEST => 8,
                _ => 0,
            };
            let reserve = if read(BI_CLEVEL) < 35 { 0 } else { reserve };

            if !legal() || read(BI_ISBLIND) != 0 || read(BI_ISCONFUSED) != 0 {
                return false;
            }

            let power = i32::from(self.power);
            if power > read(BI_CURSP) {
                return false;
            }

            read(BI_CURSP) - power >= reserve
                || has_effect(EF_NOURISH as u16)
                || has_effect(EF_TELEPORT as u16)
                || (self.spell == MAGIC_MISSILE && read(BI_CDEPTH) <= 35)
        })
    }
}

pub(crate) struct Failure {
    pub base: u8,
    pub level: u8,
}

impl Failure {
    pub(crate) fn rate(
        self,
        mut read: impl FnMut(u32) -> i32,
        zero_fail: impl FnOnce() -> bool,
        in_bounds: impl FnOnce() -> bool,
        lit: impl FnOnce() -> bool,
    ) -> i32 {
        decide(Entry::SpellFailureRate, || {
            let mut chance = i32::from(self.base);
            chance -= 3 * (read(BI_CLEVEL) - i32::from(self.level));
            chance -= read(BI_FAIL1);
            if read(BI_ISAFRAID) != 0 {
                chance += 20;
            }

            let mut minimum = read(BI_FAIL2);
            if !zero_fail() && minimum < 5 {
                minimum = 5;
            }

            // The remembered coordinates can still point into the previous level.
            if read(BI_CLASS) == CLASS_NECROMANCER && in_bounds() && lit() {
                chance += 25;
            }

            chance = chance.max(minimum).min(50);
            if read(BI_ISHEAVYSTUN) != 0 {
                chance += 25;
            }
            if read(BI_ISSTUN) != 0 {
                chance += 15;
            }
            if read(BI_ISFORGET) != 0 {
                chance *= 2;
            }
            chance.min(95)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_magic_h::PHASE_DOOR;
    use std::cell::RefCell;

    #[test]
    fn cast_readiness_preserves_reserves_and_effect_order() {
        let probes = RefCell::new(Vec::new());
        let cast = |spell, class, level, mana, depth, effect| {
            probes.borrow_mut().clear();
            Readiness { spell, power: 4 }.allows(
                || false,
                |trait_id| match trait_id {
                    BI_CLASS => class,
                    BI_CLEVEL => level,
                    BI_CURSP => mana,
                    BI_ISBLIND | BI_ISCONFUSED => 0,
                    BI_CDEPTH => depth,
                    _ => panic!("unexpected trait {trait_id}"),
                },
                || true,
                |candidate| {
                    probes.borrow_mut().push(candidate);
                    Some(candidate) == effect
                },
            )
        };
        for (class, reserve) in [
            (CLASS_MAGE, 6),
            (CLASS_RANGER, 22),
            (CLASS_ROGUE, 20),
            (CLASS_NECROMANCER, 10),
            (CLASS_PRIEST, 8),
            (CLASS_PALADIN, 20),
        ] {
            assert!(cast(PHASE_DOOR, class, 35, reserve + 4, 36, None));
            assert!(probes.borrow().is_empty());
            assert!(!cast(PHASE_DOOR, class, 35, reserve + 3, 36, None));
            assert_eq!(*probes.borrow(), [EF_NOURISH as u16, EF_TELEPORT as u16]);
        }
        assert!(cast(PHASE_DOOR, CLASS_RANGER, 34, 4, 36, None));
        assert!(!cast(
            PHASE_DOOR,
            CLASS_RANGER,
            34,
            3,
            36,
            Some(EF_NOURISH as u16)
        ));
        assert!(probes.borrow().is_empty());
        assert!(cast(
            PHASE_DOOR,
            CLASS_MAGE,
            35,
            4,
            36,
            Some(EF_NOURISH as u16)
        ));
        assert_eq!(*probes.borrow(), [EF_NOURISH as u16]);
        assert!(cast(
            PHASE_DOOR,
            CLASS_MAGE,
            35,
            4,
            36,
            Some(EF_TELEPORT as u16)
        ));
        assert_eq!(*probes.borrow(), [EF_NOURISH as u16, EF_TELEPORT as u16]);
        assert!(cast(MAGIC_MISSILE, CLASS_MAGE, 35, 4, 35, None));
        assert!(!cast(MAGIC_MISSILE, CLASS_MAGE, 35, 4, 36, None));
    }

    #[test]
    fn darkness_skips_all_later_cast_checks() {
        assert!(!Readiness {
            spell: MAGIC_MISSILE,
            power: 1
        }
        .allows(
            || true,
            |_| panic!("trait read in darkness"),
            || panic!("legal check in darkness"),
            |_| panic!("effect checked in darkness"),
        ));
    }

    #[test]
    fn illegal_blind_and_confused_casts_stop_before_mana_checks() {
        for (legal, blind, confused) in [(false, 0, 0), (true, 1, 0), (true, 0, 1)] {
            assert!(!Readiness {
                spell: PHASE_DOOR,
                power: 2
            }
            .allows(
                || false,
                |tr| match tr {
                    BI_CLASS => CLASS_MAGE,
                    BI_CLEVEL => 35,
                    BI_ISBLIND if legal => blind,
                    BI_ISCONFUSED if legal && blind == 0 => confused,
                    _ => panic!("unexpected trait read {tr}"),
                },
                || legal,
                |_| panic!("unexpected effect probe"),
            ));
        }
    }

    #[test]
    fn failure_caps_and_queries_follow_the_donor_order() {
        let seen = RefCell::new(Vec::new());
        let rate = |base, class, minimum, zero, bounds, light, fear, heavy, stun, forget| {
            seen.borrow_mut().clear();
            Failure { base, level: 20 }.rate(
                |tr| {
                    let (name, value) = match tr {
                        BI_CLEVEL => ("level", 21),
                        BI_FAIL1 => ("stat", 2),
                        BI_ISAFRAID => ("fear", fear),
                        BI_FAIL2 => ("minimum", minimum),
                        BI_CLASS => ("class", class),
                        BI_ISHEAVYSTUN => ("heavy stun", heavy),
                        BI_ISSTUN => ("stun", stun),
                        BI_ISFORGET => ("amnesia", forget),
                        _ => panic!("unexpected trait {tr}"),
                    };
                    seen.borrow_mut().push(name);
                    value
                },
                || {
                    seen.borrow_mut().push("zero");
                    zero
                },
                || {
                    seen.borrow_mut().push("bounds");
                    bounds
                },
                || {
                    seen.borrow_mut().push("light");
                    light
                },
            )
        };

        assert_eq!(
            rate(5, CLASS_NECROMANCER, 0, true, false, true, 0, 0, 0, 0),
            0
        );
        assert_eq!(
            *seen.borrow(),
            [
                "level",
                "stat",
                "fear",
                "minimum",
                "zero",
                "class",
                "bounds",
                "heavy stun",
                "stun",
                "amnesia",
            ]
        );
        assert_eq!(rate(5, CLASS_MAGE, 0, false, true, true, 0, 0, 0, 0), 5);
        assert!(!seen.borrow().contains(&"bounds"));
        assert_eq!(
            rate(5, CLASS_NECROMANCER, 0, false, true, true, 1, 0, 0, 0),
            45
        );
        assert_eq!(&seen.borrow()[6..8], ["bounds", "light"]);
        assert_eq!(rate(200, CLASS_MAGE, 0, true, true, true, 0, 1, 1, 0), 90);
        assert_eq!(rate(40, CLASS_MAGE, 51, true, true, true, 0, 1, 0, 1), 95);
        assert_eq!(rate(20, CLASS_MAGE, 0, true, true, true, 0, 0, 0, 1), 30);
        assert_eq!(rate(40, CLASS_MAGE, 51, true, true, true, 0, 0, 0, 0), 50);
    }
}
