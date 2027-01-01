//! Item curse, negative flag, and slay projection.
//!
//! Patched-v16 donor: `angband/src/borg/borg-item-analyze.c`, lines 322–421.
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

use crate::borg_headers::borg_item_h::*;
use crate::borg_item::BorgItem;

/// `FLAG_START` / `FLAG_END` (z-bitflag.h)
const FLAG_START: i32 = 1;
const FLAG_END: i32 = 0;

/// Convert from the object slays structure to a basic multiplier per race
/// (`borg_set_slays`); `o_slays` is the object's non-NULL `slays` array.
pub(crate) fn record_slays(
    item: &mut BorgItem,
    o_slays: &[bool],
    mut slay_info: impl FnMut(usize) -> (i32, i32),
) {
    for (i, &has) in o_slays.iter().enumerate() {
        if has {
            let (race_flag, multiplier) = slay_info(i);
            item.slays[race_flag as usize] = multiplier;
        }
    }
}

/// The Borg's curse index for a curse name (`BORG_CURSE_UNKNOWN` for one
/// it does not know).
fn borg_curse_index(name: &[u8]) -> C2RustUnnamedH_44 {
    match name {
        b"vulnerability" => BORG_CURSE_VULNERABILITY,
        b"teleportation" => BORG_CURSE_TELEPORTATION,
        b"dullness" => BORG_CURSE_DULLNESS,
        b"sickliness" => BORG_CURSE_SICKLINESS,
        b"enveloping" => BORG_CURSE_ENVELOPING,
        b"irritation" => BORG_CURSE_IRRITATION,
        b"weakness" => BORG_CURSE_WEAKNESS,
        b"clumsiness" => BORG_CURSE_CLUMSINESS,
        b"slowness" => BORG_CURSE_SLOWNESS,
        b"annoyance" => BORG_CURSE_ANNOYANCE,
        b"poison" => BORG_CURSE_POISON,
        b"siren" => BORG_CURSE_SIREN,
        b"hallucination" => BORG_CURSE_HALLUCINATION,
        b"paralysis" => BORG_CURSE_PARALYSIS,
        b"dragon summon" => BORG_CURSE_DRAGON_SUMMON,
        b"demon summon" => BORG_CURSE_DEMON_SUMMON,
        b"undead summon" => BORG_CURSE_UNDEAD_SUMMON,
        b"impair mana recovery" => BORG_CURSE_IMPAIR_MANA_RECOVERY,
        b"impair hitpoint recovery" => BORG_CURSE_IMPAIR_HITPOINT_RECOVERY,
        b"cowardice" => BORG_CURSE_COWARDICE,
        b"stone" => BORG_CURSE_STONE,
        b"anti-teleportation" => BORG_CURSE_ANTI_TELEPORTATION,
        b"treacherous weapon" => BORG_CURSE_TREACHEROUS_WEAPON,
        b"burning up" => BORG_CURSE_BURNING_UP,
        b"chilled to the bone" => BORG_CURSE_CHILLED_TO_THE_BONE,
        b"steelskin" => BORG_CURSE_STEELSKIN,
        b"air swing" => BORG_CURSE_AIR_SWING,
        _ => BORG_CURSE_UNKNOWN,
    }
}

/// Convert from the dynamic curses to the set the borg knows
/// (`borg_set_curses`); `powers` are the powers of the object's non-NULL
/// `curses` array.
pub(crate) fn record_curses<'a>(
    item: &mut BorgItem,
    powers: &[i32],
    mut curse_name: impl FnMut(usize) -> &'a [u8],
) {
    item.uncursable = false;
    for (i, &power) in powers.iter().enumerate() {
        if power > 0 {
            item.cursed = true;
            if power < 100 {
                item.uncursable = true;
            }
            item.curses[borg_curse_index(curse_name(i)) as usize] = true;
        }
    }
}

/// Look for a negative flag on the object (`borg_item_has_negative_flag`).
pub(crate) fn has_negative_flag(
    mut next_flag: impl FnMut(i32) -> i32,
    mut flag_power: impl FnMut(i32) -> Option<i32>,
) -> bool {
    let mut i = next_flag(FLAG_START);
    while i != FLAG_END {
        /* Get the flag details */
        if let Some(power) = flag_power(i) {
            if power < 0 {
                return true;
            }
        }
        i = next_flag(i + 1);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curse_names() {
        assert_eq!(borg_curse_index(b"vulnerability"), BORG_CURSE_VULNERABILITY);
        assert_eq!(borg_curse_index(b"air swing"), BORG_CURSE_AIR_SWING);
        assert_eq!(
            borg_curse_index(b"impair hitpoint recovery"),
            BORG_CURSE_IMPAIR_HITPOINT_RECOVERY
        );
        assert_eq!(borg_curse_index(b"Vulnerability"), BORG_CURSE_UNKNOWN);
        assert_eq!(borg_curse_index(b""), BORG_CURSE_UNKNOWN);
    }

    #[test]
    fn curse_names_are_read_in_order_only_for_positive_powers() {
        let mut item = crate::borg_item::blank_item();
        item.uncursable = true;
        let mut reads = Vec::new();
        let names = [
            b"unused".as_slice(),
            b"vulnerability",
            b"unrecognized",
            b"poison",
        ];
        record_curses(&mut item, &[-1, 100, 101, 0], |index| {
            reads.push(index);
            names[index]
        });
        assert_eq!(reads, [1, 2]);
        assert!(item.cursed);
        assert!(!item.uncursable);
        assert!(item.curses[BORG_CURSE_VULNERABILITY as usize]);
        assert!(item.curses[BORG_CURSE_UNKNOWN as usize]);
        assert!(!item.curses[BORG_CURSE_POISON as usize]);

        record_curses(&mut item, &[0, 0, 0, 99], |index| names[index]);
        assert!(item.uncursable);
        assert!(item.curses[BORG_CURSE_POISON as usize]);
    }

    #[test]
    fn negative_flag_scan_skips_missing_properties_and_stops_at_first_negative() {
        use std::cell::RefCell;

        let reads = RefCell::new(Vec::new());
        assert!(has_negative_flag(
            |start| {
                reads.borrow_mut().push(("next", start));
                match start {
                    1 => 3,
                    4 => 5,
                    6 => 7,
                    _ => panic!("unexpected flag scan from {start}"),
                }
            },
            |index| {
                reads.borrow_mut().push(("power", index));
                match index {
                    3 => None,
                    5 => Some(0),
                    7 => Some(-1),
                    _ => panic!("unexpected flag property {index}"),
                }
            },
        ));
        assert_eq!(
            reads.into_inner(),
            [
                ("next", 1),
                ("power", 3),
                ("next", 4),
                ("power", 5),
                ("next", 6),
                ("power", 7)
            ]
        );
        assert!(!has_negative_flag(
            |_| FLAG_END,
            |_| panic!("sentinel has no property")
        ));
    }

    #[test]
    fn slay_projection_keeps_the_last_active_entry_for_each_race() {
        let mut item = crate::borg_item::blank_item();
        let mut reads = Vec::new();
        record_slays(&mut item, &[true, false, true, true], |index| {
            reads.push(index);
            [(1, 5), (1, 9), (2, 4), (1, 3)][index]
        });
        assert_eq!(reads, [0, 2, 3]);
        assert_eq!(item.slays[1], 3);
        assert_eq!(item.slays[2], 4);
    }
}
