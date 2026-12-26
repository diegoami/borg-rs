//! Stack compatibility and duplicate holdings in the store and home.
use crate::borg_headers::borg_item_h::{borg_item, BORG_CURSE_MAX};
use crate::headers::list_tvals_h::*;
use crate::headers::obj_properties_h::OBJ_MOD_MAX;
use crate::headers::object_h::{ELEM_MAX, EL_INFO_HATES, EL_INFO_IGNORE};

/// Determine if an item can "absorb" a second item
///
/// See "object_absorb()" for the actual "absorption" code.
///
/// If permitted, we allow wands/staffs (if they are known to have equal
/// charges) and rods (if fully charged) to combine.
///
/// Note that rods/staffs/wands are then unstacked when they are used.
///
/// If permitted, we allow weapons/armor to stack, if they both known.
///
/// Food, potions, scrolls, and "easy know" items always stack.
///
/// Chests never stack (for various reasons).
///
/// We do NOT allow activatable items (artifacts or dragon scale mail)
/// to stack, to keep the "activation" code clean.  Artifacts may stack,
/// but only with another identical artifact (which does not exist).
///
/// Ego items may stack as long as they have the same ego-item type.
/// This is primarily to allow ego-missiles to stack.
pub(super) fn similar(
    destination: &borg_item,
    source: &borg_item,
    mut note: impl FnMut(&borg_item) -> Vec<u8>,
    max_stack: impl FnOnce(usize) -> i32,
) -> bool {
    if destination.kind != source.kind || destination.flags != source.flags {
        return false;
    }

    let mask = (EL_INFO_HATES | EL_INFO_IGNORE) as u8;
    if destination.el_info[..ELEM_MAX as usize]
        .iter()
        .zip(&source.el_info[..ELEM_MAX as usize])
        .any(|(a, b)| a.res_level != b.res_level || (a.flags & mask) != (b.flags & mask))
    {
        return false;
    }

    let aware = destination.aware && source.aware;
    let compare_bonuses = match u32::from(destination.tval) {
        TV_CHEST => return false,
        TV_FOOD | TV_POTION | TV_SCROLL | TV_ROD => false,
        TV_SHOT | TV_ARROW | TV_BOLT => true,
        _ if !aware => return false,
        TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
        | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
        | TV_DRAG_ARMOR | TV_RING | TV_AMULET | TV_LIGHT => true,
        _ => false,
    };

    if compare_bonuses && !matching_bonuses(destination, source) {
        return false;
    }

    if destination.ident != source.ident {
        return false;
    }
    match (destination.note, source.note) {
        (Some(_), Some(_)) if note(destination) != note(source) => return false,
        (Some(_), None) | (None, Some(_)) => return false,
        _ => {}
    }
    // C adds one item and requires the result to be strictly below the limit.
    i32::from(destination.iqty) + 1 < max_stack(destination.kind as usize)
}

fn matching_bonuses(a: &borg_item, b: &borg_item) -> bool {
    a.to_h == b.to_h
        && a.to_d == b.to_d
        && a.to_a == b.to_a
        && a.modifiers[..OBJ_MOD_MAX as usize] == b.modifiers[..OBJ_MOD_MAX as usize]
        && a.cursed == b.cursed
        && a.uncursable == b.uncursable
        && (!a.cursed || a.curses[..BORG_CURSE_MAX as usize] == b.curses[..BORG_CURSE_MAX as usize])
        && a.art_idx == b.art_idx
        && a.ego_idx == b.ego_idx
        && a.flags.iter().all(|&byte| byte == 0)
        && a.timeout == 0
        && b.timeout == 0
        && a.ac == b.ac
        && a.dd == b.dd
        && a.ds == b.ds
}

/// Some unidentified equipment can only be counted as a duplicate within
/// a single stack. Otherwise look for a matching nonempty pack or equipment slot.
pub(super) fn has_duplicate<'a, I: Iterator<Item = &'a borg_item>>(
    in_item: &borg_item,
    candidates: impl FnOnce() -> I,
) -> bool {
    if in_item.iqty > 1 {
        return true;
    }

    // Some types of items we only want to count as a dupe in a stack
    // for example two unIDd swords may look the same (both rapiers)
    // but have different powers
    if !in_item.ident {
        match u32::from(in_item.tval) {
            TV_BOOTS | TV_GLOVES | TV_HELM | TV_CROWN | TV_SHIELD | TV_SOFT_ARMOR
            | TV_HARD_ARMOR | TV_SHOT | TV_BOLT | TV_ARROW | TV_BOW | TV_DIGGING | TV_HAFTED
            | TV_POLEARM | TV_SWORD => return false,
            _ => {}
        }
    }

    candidates()
        .any(|item| item.tval == in_item.tval && item.sval == in_item.sval && item.iqty != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn donor_similar(
        o_ptr: &borg_item,
        j_ptr: &borg_item,
        mut note: impl FnMut(&borg_item) -> Vec<u8>,
        max_stack: impl FnOnce(usize) -> i32,
    ) -> bool {
        // NOTE: This assumes the giving of one item at a time
        let total = i32::from(o_ptr.iqty) + 1;

        // Require identical object types
        if o_ptr.kind != j_ptr.kind {
            return false;
        }

        // Different flags don't stack (of_is_equal: the whole flag set)
        if o_ptr.flags != j_ptr.flags {
            return false;
        }

        // Different elements don't stack
        let mask = (EL_INFO_HATES | EL_INFO_IGNORE) as u8;
        for i in 0..ELEM_MAX as usize {
            if o_ptr.el_info[i].res_level != j_ptr.el_info[i].res_level {
                return false;
            }
            if (o_ptr.el_info[i].flags & mask) != (j_ptr.el_info[i].flags & mask) {
                return false;
            }
        }

        // Analyze the items: does the "identical bonuses" block apply?
        let aware = o_ptr.aware && j_ptr.aware;
        let bonuses = match u32::from(o_ptr.tval) {
            // Chests: never okay
            TV_CHEST => return false,

            // Food and Potions and Scrolls: assume okay
            TV_FOOD | TV_POTION | TV_SCROLL => false,

            // Staffs and Wands: require knowledge (then as rods)
            TV_STAFF | TV_WAND => {
                if !aware {
                    return false;
                }
                false
            }

            // Staffs and Wands and Rods: probably okay
            TV_ROD => false,

            // Weapons and Armor (fall through), Rings, Amulets, Lites:
            // require full knowledge of both items (fall through)
            //
            // Not clippy's `aware` (needless_bool, clippy 1.100): the `return`
            // leaves the whole function ("not similar") for an unaware item,
            // while the arm's value only sets `bonuses`. The suggestion would
            // let an unaware weapon fall through with `bonuses = false` and
            // change what stacks, and so the key log.
            #[allow(clippy::needless_bool)]
            TV_BOW | TV_DIGGING | TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOOTS | TV_GLOVES
            | TV_HELM | TV_CROWN | TV_SHIELD | TV_CLOAK | TV_SOFT_ARMOR | TV_HARD_ARMOR
            | TV_DRAG_ARMOR | TV_RING | TV_AMULET | TV_LIGHT => {
                if !aware {
                    return false;
                }
                true
            }

            // Missiles
            TV_BOLT | TV_ARROW | TV_SHOT => true,

            // Various: require knowledge
            _ => {
                if !aware {
                    return false;
                }
                false
            }
        };

        if bonuses {
            // Require identical "bonuses"
            if o_ptr.to_h != j_ptr.to_h {
                return false;
            }
            if o_ptr.to_d != j_ptr.to_d {
                return false;
            }
            if o_ptr.to_a != j_ptr.to_a {
                return false;
            }

            // Require identical modifiers
            for i in 0..OBJ_MOD_MAX as usize {
                if o_ptr.modifiers[i] != j_ptr.modifiers[i] {
                    return false;
                }
            }

            // Require identical curses; note that curse powers are not
            // available so this is not the same as what object_similar() does
            if o_ptr.cursed != j_ptr.cursed || o_ptr.uncursable != j_ptr.uncursable {
                return false;
            }
            if o_ptr.cursed {
                for i in 0..BORG_CURSE_MAX as usize {
                    if o_ptr.curses[i] != j_ptr.curses[i] {
                        return false;
                    }
                }
            }

            // Require identical "artifact" names
            if o_ptr.art_idx != j_ptr.art_idx {
                return false;
            }

            // Require identical "ego-item" names
            if o_ptr.ego_idx != j_ptr.ego_idx {
                return false;
            }

            // HACK: Never stack "powerful" items (of_is_empty)
            if o_ptr.flags.iter().any(|&b| b != 0) || j_ptr.flags.iter().any(|&b| b != 0) {
                return false;
            }

            // Never stack recharging items
            if o_ptr.timeout != 0 || j_ptr.timeout != 0 {
                return false;
            }

            // Require identical "values"
            if o_ptr.ac != j_ptr.ac {
                return false;
            }
            if o_ptr.dd != j_ptr.dd {
                return false;
            }
            if o_ptr.ds != j_ptr.ds {
                return false;
            }
        }

        // Require identical "broken" status
        if o_ptr.ident != j_ptr.ident {
            return false;
        }

        // The stuff with 'note' is not right but it is close.  I think it
        // has him assuming that he can't stack sometimes when he can.  This
        // is alright, it just causes him to take a bit more time to do
        // some exchanges.
        // Require semi-matching "inscriptions"
        let o_note = o_ptr.note.is_some();
        let j_note = j_ptr.note.is_some();
        if (o_note && !j_note) || (!o_note && j_note) {
            return false;
        }

        if o_note && j_note {
            let a = note(o_ptr);
            let b = note(j_ptr);
            if !a.is_empty() && !b.is_empty() && a != b {
                return false;
            }

            // Normally require matching "inscriptions"
            if a != b {
                return false;
            }
        }

        // Maximal "stacking" limit
        if total >= max_stack(o_ptr.kind as usize) {
            return false;
        }

        // They match, so they must be similar
        true
    }

    #[test]
    fn stacking_matches_the_donor_field_checks_and_query_order() {
        use crate::borg_item::{blank_item, NoteOrigin, NoteRef};
        use std::cell::RefCell;

        for tval in [
            TV_FOOD, TV_POTION, TV_SCROLL, TV_CHEST, TV_STAFF, TV_WAND, TV_ROD, TV_BOW, TV_SWORD,
            TV_BOOTS, TV_RING, TV_LIGHT, TV_SHOT, TV_ARROW, TV_BOLT, TV_FLASK,
        ] {
            for aware in [false, true] {
                for change in 0..28 {
                    let mut a = borg_item {
                        tval: tval as u8,
                        aware,
                        ident: true,
                        kind: 7,
                        iqty: 4,
                        ..blank_item()
                    };
                    let mut b = a;
                    let note = |slot| {
                        Some(NoteRef {
                            origin: NoteOrigin::Item(slot),
                            offset: 2,
                        })
                    };
                    match change {
                        1 => b.kind += 1,
                        2 => b.flags[0] = 4,
                        3 => b.el_info[0].res_level += 1,
                        4 => b.el_info[1].flags = EL_INFO_HATES as u8,
                        5 => b.el_info[1].flags = EL_INFO_IGNORE as u8,
                        6 => b.aware = !a.aware,
                        7 => b.to_h += 1,
                        8 => b.to_d += 1,
                        9 => b.to_a += 1,
                        10 => b.modifiers[OBJ_MOD_MAX as usize - 1] += 1,
                        11 => b.uncursable = true,
                        12 => b.cursed = true,
                        13 => {
                            a.cursed = true;
                            b.cursed = true;
                            b.curses[BORG_CURSE_MAX as usize - 1] = true;
                        }
                        14 => b.art_idx += 1,
                        15 => b.ego_idx += 1,
                        16 => {
                            a.flags[0] = 4;
                            b.flags[0] = 4;
                        }
                        17 => b.timeout += 1,
                        18 => b.ac += 1,
                        19 => b.dd += 1,
                        20 => b.ds += 1,
                        21 => b.ident = false,
                        22 => a.note = note(0),
                        23..=25 => {
                            a.note = note(0);
                            b.note = note(1);
                        }
                        26 => a.iqty = 5,
                        27 => b.iqty = 20,
                        _ => {}
                    }
                    let run = |donor| {
                        let events = RefCell::new(Vec::new());
                        let read_note = |item: &borg_item| {
                            events
                                .borrow_mut()
                                .push(if std::ptr::eq(item, &a) { 0 } else { 1 });
                            if std::ptr::eq(item, &a) || change == 23 {
                                b"{keep}".to_vec()
                            } else if change == 24 {
                                Vec::new()
                            } else {
                                b"{sell}".to_vec()
                            }
                        };
                        let max = |kind| {
                            assert_eq!(kind, 7);
                            events.borrow_mut().push(2);
                            6
                        };
                        let result = if donor {
                            donor_similar(&a, &b, read_note, max)
                        } else {
                            similar(&a, &b, read_note, max)
                        };
                        (result, events.into_inner())
                    };
                    assert_eq!(
                        run(false),
                        run(true),
                        "tval {tval}, aware {aware}, change {change}"
                    );
                }
            }
        }
    }

    #[test]
    fn duplicate_holdings_distinguish_quantity_and_unknown_equipment() {
        use crate::borg_item::blank_item;
        let item = borg_item {
            tval: TV_ARROW as u8,
            sval: 3,
            iqty: 1,
            ..blank_item()
        };
        assert!(!has_duplicate(&item, || panic_duplicate_scan()));
        assert!(has_duplicate(&borg_item { iqty: 2, ..item }, || {
            panic_duplicate_scan()
        }));
        let known = borg_item {
            ident: true,
            ..item
        };
        let empty = borg_item { iqty: 0, ..known };
        let another_kind = borg_item { sval: 4, ..known };
        assert!(!has_duplicate(&known, || [&empty, &another_kind].into_iter()));
        assert!(has_duplicate(&known, || [&empty, &another_kind, &item].into_iter()));
        let ring = borg_item {
            tval: TV_RING as u8,
            ..item
        };
        assert!(has_duplicate(&ring, || [&ring].into_iter()));

        fn panic_duplicate_scan() -> std::iter::Empty<&'static borg_item> {
            panic!("this case should decide without scanning slots")
        }
    }
}
