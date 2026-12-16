//! Port of `borg-item-use.c`: use potions, scrolls, rods, wands, staffs
//! and rings.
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

use crate::borg_danger::Means;
use crate::borg_types::Slot;
use crate::borg_danger::Me;
use crate::borg::BorgTime;
use crate::borg_inventory::{borg_slot, borg_slot_as};
use crate::borg_execute::{borg_execute, borg_record, Command, Record};
use crate::borg_goal::GoalChange;
use crate::borg_io::borg_note_bytes;
use crate::borg_item::inven_wield;
use crate::borg_item_analyze::borg_obj_has_effect;
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{
    HERBAL_CURING, RECHARGING, REMEMBRANCE, REMOVE_HUNGER, REVITALIZE, UNHOLY_REPRIEVE,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_CDEPTH, BI_CURHP, BI_DEV, BI_FRACT, BI_ISBLIND, BI_ISCONFUSED, BI_ISFIXCON,
    BI_ISFIXDEX, BI_ISFIXEXP, BI_ISFIXINT, BI_ISFIXSTR, BI_ISFIXWIS, BI_ISFORGET, BI_ISHUNGRY,
    BI_MAXHP, BI_RBLIND, BI_RCONF,
};
use crate::headers::list_effects_h::EF_NOURISH;
use crate::headers::list_tvals_h::{
    TV_DRAG_ARMOR, TV_FOOD, TV_MUSHROOM, TV_POTION, TV_RING, TV_ROD, TV_SCROLL, TV_STAFF, TV_WAND,
};
use crate::state::BorgState;

/// borg-item-use.c function statics.
#[derive(Default)]
pub struct ItemUseState {
    /// `when_last_quaff` (static in `borg_quaff_crit`).
    pub when_last_quaff: BorgTime,
}

/// The item description up to its NUL (`%s` of `item->desc`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format("<pre>%s<post>", item->desc))`.
fn note_desc(items: &crate::borg_item::ItemState, log: &crate::borg_io::NoteLog, pre: &[u8], item: crate::borg_types::Slot, post: &[u8]) {
    let mut note = pre.to_vec();
    note.extend_from_slice(&desc(&items.items[item]));
    note.extend_from_slice(post);
    borg_note_bytes(&log, &note);
}

/// `skill = BI_DEV`, cut by confusion: the device skill used for the
/// fail checks.
fn device_skill(m: &Means) -> i32 {
    device_skill_as( &m.me())
}

/// `device_skill` reading the Borg's own records from `me` (Track O, O4).
fn device_skill_as( me: &Me) -> i32 {
    /* Base chance of success */
    let mut skill = me.borg.tr(BI_DEV);

    /* Confusion hurts skill */
    if me.borg.tr(BI_ISCONFUSED) != 0 {
        skill = skill * 75 / 100;
    }
    skill
}

/// `100 * ((skill - lev) - (141 - 1)) / ((lev - skill) - (100 - 10))`.
/// The divisor is 0 when `lev - skill == 90` (C bug 20: a division by
/// zero, a crash in C and a panic here).
fn device_fail(skill: i32, lev: i32) -> i32 {
    100 * ((skill - lev) - (141 - 1)) / ((lev - skill) - (100 - 10))
}

/// Index of the last item in the pack that is not empty, has the given
/// tval test true and is not aware (the `*_unknown` scans), or -1.
fn last_unaware(items: &crate::borg_item::ItemState, tval_ok: impl Fn(u32) -> bool) -> i32 {
    let mut n = -1;

    /* Scan the pack */
    for i in 0..i32::from(crate::knowledge::z_info().pack_size) {
        let item = &items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Require correct tval */
        if !tval_ok(u32::from(item.tval)) {
            continue;
        }

        /* Skip aware items */
        if item.aware {
            continue;
        }

        /* Save this item */
        n = i;
    }
    n
}

/// Quaff a potion of cure critical wounds. This is a special case
/// for several reasons.
///   1) it is usually the only healing potion we have on us
///   2) we should try to conserve a couple for when we really need them
///   3) if we are burning through them fast we should probably teleport out
///      of the fight.
///   4) When it is the only/best way out of danger, drink away
pub fn borg_quaff_crit(st: &BorgState, no_check: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    if no_check {
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
            borg_record(&st.cmds, Record::LastQuaff(st.borg.time.now));
            return true;
        }
        return false;
    }

    /* Avoid drinking CCW twice in a row. */
    let last = st.item_use.when_last_quaff;
    let elapsed = st.borg.time.now - last;
    let ration = if cfg!(feature = "vanilla-angband") {
        elapsed > 4
    } else {
        last != 0 && (1..=4).contains(&elapsed)
    };
    if ration && rng.randint0(100) + 1 < 75 {
        return false;
    }

    /* Save the last two for when we really need them */
    if st.borg.tr(BI_ACCW) < 2 {
        return false;
    }

    if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
        borg_record(&st.cmds, Record::LastQuaff(st.borg.time.now));
        return true;
    }
    false
}

/// Attempt to quaff the given potion (by sval).
pub fn borg_quaff_potion(st: &BorgState, sval: i32) -> bool {
    /* Look for that potion */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_POTION as i32, sval) else {
        return false;
    };

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Quaffing ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "quaff", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Quaff(Slot(i)));

    /* Clear "shop" goals. Inventory changed so goals need to be redone. */
    borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

    /* Success */
    true
}

/// Attempt to quaff an unknown potion.
pub fn borg_quaff_unknown(st: &BorgState) -> bool {
    let n = last_unaware(&st.items, |t| t == TV_POTION);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Quaffing unknown potion ", crate::borg_types::Slot(n), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "quaff", &st.items.items[n as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Quaff(Slot(n)));

    /* Clear "shop" goals. Inventory changed so goals need to be redone. */
    borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

    borg_record(&st.cmds, Record::TryingUnknown);

    /* Success */
    true
}

/// Attempt to read the given scroll (by sval).
pub fn borg_read_scroll(st: &BorgState, sval: i32) -> bool {
    /* Dark */
    if st.game.no_light() {
        return false;
    }

    /* Blind or Confused or Amnesia*/
    if st.borg.tr(BI_ISBLIND) != 0
        || st.borg.tr(BI_ISCONFUSED) != 0
        || st.borg.tr(BI_ISFORGET) != 0
    {
        return false;
    }

    /* Look for that scroll */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_SCROLL as i32, sval) else {
        return false;
    };

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Reading ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "read", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Escape);
    borg_execute(&st.cmds, Command::Escape);
    borg_execute(&st.cmds, Command::Read(Slot(i)));

    /* Clear "shop" goals */
    borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

    /* Success */
    true
}

/// Attempt to read an unknown scroll.
pub fn borg_read_unknown(st: &BorgState) -> bool {
    let n = last_unaware(&st.items, |t| t == TV_SCROLL);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Dark */
    if st.game.no_light() {
        return false;
    }

    /* Blind or Confused */
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Reading unknown scroll ", crate::borg_types::Slot(n), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "read", &st.items.items[n as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Read(Slot(n)));

    /* In case it is ID scroll, ESCAPE out. */
    borg_execute(&st.cmds, Command::Escape);

    /* Clear "shop" goals */
    borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

    borg_record(&st.cmds, Record::TryingUnknown);

    /* Success */
    true
}

/// Attempt to eat the given food or mushroom.
pub fn borg_eat(st: &BorgState, tval: i32, sval: i32) -> bool {
    /* Look for that food */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), tval, sval) else {
        return false;
    };

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Eating ", crate::borg_types::Slot(i), b".");

    /* Perform the action */
    borg_execute(&st.cmds, Command::Eat(Slot(i)));

    /* Clear "shop" goals */
    borg_record(&st.cmds, Record::Goal(GoalChange::ClearShop));

    /* Success */
    true
}

/// Attempt to eat an unknown food/mushroom. This is done in emergencies.
pub fn borg_eat_unknown(items: &crate::borg_item::ItemState, log: &crate::borg_io::NoteLog, cmds: &crate::borg_execute::CommandLog) -> bool {
    let n = last_unaware(items, |t| t == TV_FOOD || t == TV_MUSHROOM);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(items, log, b"# Eating unknown mushroom ", crate::borg_types::Slot(n), b".");

    /* Perform the action */
    borg_execute(cmds, Command::Eat(Slot(n)));

    /* Clear "shop" goals */
    borg_record(cmds, Record::Goal(GoalChange::ClearShop));

    borg_record(cmds, Record::TryingUnknown);

    /* Success */
    true
}

/// Prevent starvation by any means possible.
pub fn borg_eat_food_any(st: &BorgState) -> bool {
    let pack_size = usize::from(crate::knowledge::z_info().pack_size);

    /* Scan the inventory for "normal" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip unknown food */
        if !item.aware {
            continue;
        }

        /* Skip non-food */
        if u32::from(item.tval) != TV_FOOD {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /* Scan the inventory for "okay" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip unknown food */
        if !item.aware {
            continue;
        }

        /* Skip non-food */
        if u32::from(item.tval) != TV_FOOD && u32::from(item.tval) != TV_MUSHROOM {
            continue;
        }

        /* Skip non-food */
        if !borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 0)
            && !borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 2)
            && !borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 3)
        {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /*
     * Try potions that can provide nutrition.  First try ones that are
     * pure nutrition without additional effects.
     */
    if borg_quaff_potion(st, st.item_val.sv_potion_slime_mold) {
        return true;
    }
    /*
     * Then try those that, besides the nourishment, only have negative
     * effects.  But only try if there's protection against the negative effect.
     */
    if (st.borg.tr(BI_FRACT) != 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_sleep)
            || borg_quaff_potion(st, st.item_val.sv_potion_slowness)))
        || (st.borg.tr(BI_RBLIND) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_blindness))
        || (st.borg.tr(BI_RCONF) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_confusion))
    {
        return true;
    }
    /* Consume in order, when hurting */
    /* (the stock Borg also drinks at full hit points, #502) */
    if (st.borg.tr(BI_CURHP) < 4
        || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP)
        || (cfg!(feature = "vanilla-angband") && st.borg.tr(BI_CURHP) == st.borg.tr(BI_MAXHP)))
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing))
    {
        return true;
    }

    /* Nothing */
    false
}

/// Checks rod (by sval) and make a fail check on it.
pub fn borg_equips_rod(m: &Means, sval: i32) -> bool {
    /* Look for that staff */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(m, TV_ROD as i32, sval) else {
        return false;
    };

    /* No charges */
    if m.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(m.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(m);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage (at least 1/2 chance of success. */
    if fail > 500 {
        return false;
    }

    /* Yep we got one */
    true
}

/// Attempt to zap the given (charged) rod (by sval).
pub fn borg_zap_rod(st: &BorgState, sval: i32) -> bool {
    /* Look for that rod */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_ROD as i32, sval) else {
        return false;
    };

    /* Still charging */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(&Means::of(st));

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage */
    if sval != st.item_val.sv_rod_recall && fail > 500 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Zapping ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "zap", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Zap(Slot(i)));

    /* Success */
    true
}

/// Attempt to use the given (charged) staff (by sval).
pub fn borg_use_staff(st: &BorgState, sval: i32) -> bool {
    /* Look for that staff */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_STAFF as i32, sval) else {
        return false;
    };

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Using ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "use", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Use(Slot(i)));

    /* Success */
    true
}

/// Attempt to use an unknown staff. This is done in emergencies.
pub fn borg_use_unknown(st: &BorgState) -> bool {
    let n = last_unaware(&st.items, |t| t == TV_STAFF);

    /* None available */
    if n < 0 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Using unknown Staff ", crate::borg_types::Slot(n), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "use", &st.items.items[n as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Use(Slot(n)));

    /* In case it is ID staff, ESCAPE out. */
    borg_execute(&st.cmds, Command::Escape);

    borg_record(&st.cmds, Record::TryingUnknown);

    /* Success */
    true
}

/// Attempt to use the given (charged) staff (by sval) and make a fail
/// check on it.
pub fn borg_use_staff_fail(st: &BorgState, sval: i32) -> bool {
    /* Look for that staff */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_STAFF as i32, sval) else {
        return false;
    };

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(&Means::of(st));

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > 500 {
        if sval != st.item_val.sv_staff_teleportation {
            return false;
        }

        /* We need to give some "desperation attempt to teleport staff" */
        if st.borg.tr(BI_ISCONFUSED) == 0 && st.borg.tr(BI_ISBLIND) == 0 {
            /* We really have no chance, return false, attempt the scroll
             * (C tests `fail > 500` again here; it is true) */
            return false;
        }
        /* We might have a slight chance, or we cannot not read */
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Using ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "use", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Use(Slot(i)));

    /* Success */
    true
}

/// Checks staff (by sval) and make a fail check on it.
pub fn borg_equips_staff_fail(m: &Means, sval: i32) -> bool {
    /* Look for that staff */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(m, TV_STAFF as i32, sval) else {
        return false;
    };

    /* No charges */
    if m.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(m.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(m);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* If its a Destruction, we only use it in emergencies, attempt it */
    if sval == m.item_val.sv_staff_destruction {
        return true;
    }

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > 500 {
        /* No real chance of success on other types of staffs */
        if sval != m.item_val.sv_staff_teleportation {
            return false;
        }

        /* We need to give some "desperation attempt to teleport staff" */
        if sval == m.item_val.sv_staff_teleportation && m.borg.tr(BI_ISCONFUSED) == 0 {
            /* We really have no chance, return false, attempt the scroll */
            if fail < 650 {
                return false;
            }
        }

        /* We might have a slight chance (or its a Destruction), continue on */
    }

    /* Yep we got one */
    true
}

/// Attempt to aim the given (charged) wand (by sval).
pub fn borg_aim_wand(st: &BorgState, sval: i32) -> bool {
    /* Look for that wand */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot(&Means::of(st), TV_WAND as i32, sval) else {
        return false;
    };

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Aiming ", crate::borg_types::Slot(i), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "aim", &st.items.items[i as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Aim(Slot(i)));

    /* Success */
    true
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `INVEN_BODY`
fn inven_body() -> i32 {
    inven_wield() + 6
}

/// `INVEN_TOTAL`: `INVEN_WIELD + 12` (the c2rust constant).
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// Check and see if borg is wielding a ring and if he will pass a fail
/// check.
pub fn borg_equips_ring(m: &Means, ring_sval: i32) -> bool {
    borg_equips_ring_as( &m.me(), ring_sval)
}

/// `borg_equips_ring` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_equips_ring_as( me: &Me, ring_sval: i32) -> bool {
    /* (the stock Borg checks the right ring only, 0005, #502) */
    for i in inven_right()..inven_left() + i32::from(!cfg!(feature = "vanilla-angband")) {
        let item = &me.items[i as usize];

        if item.iqty == 0 || !item.aware {
            continue;
        }

        /* Skip incorrect armors */
        if u32::from(item.tval) != TV_RING {
            continue;
        }
        if i32::from(item.sval) != ring_sval {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /*  Make Sure is IDed */
        if !item.ident {
            continue;
        }

        /* check on fail rate */

        /* Extract the item level */
        let lev = i32::from(item.level);

        /* Base chance of success, confusion hurts skill */
        let skill = device_skill_as( me);

        /* High level objects are harder */
        let fail = device_fail(skill, lev);

        /* Roll for usage, but if its a Teleport be generous. */
        if fail > 500 {
            continue;
        }

        /* Success */
        return true;
    }

    false
}

/// Attempt to use the given ring.
pub fn borg_activate_ring(st: &BorgState, ring_sval: i32) -> bool {
    /* Check the equipment */
    /* (the stock Borg checks the right ring only, 0005, #502) */
    for i in inven_right()..inven_left() + i32::from(!cfg!(feature = "vanilla-angband")) {
        let item = &st.items.items[i as usize];

        /*  Make Sure item is IDed */
        if !item.aware {
            continue;
        }

        /* Skip incorrect mails */
        if u32::from(item.tval) != TV_RING {
            continue;
        }
        if i32::from(item.sval) != ring_sval {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /*  Make Sure item is IDed */
        if !item.ident {
            continue;
        }

        /* Log the message */
        note_desc(&st.items, &st.log, b"# Activating ring ", crate::borg_types::Slot(i), b".");

        /* The session object log: what the Borg uses. */
        crate::borg_object_log::log_use(&st.borg, "activate", &st.items.items[i as usize]);

        /* Perform the action */
        borg_execute(&st.cmds, Command::Activate(Slot(i)));

        /* Success */
        return true;
    }

    false
}

/// The checks shared by `borg_equips_dragon` and `borg_activate_dragon`:
/// is the body armour an aware, identified, charged dragon armour of
/// this sval?
fn dragon_ready(item: &borg_item, drag_sval: i32) -> bool {
    if item.iqty == 0 || !item.aware {
        return false;
    }

    /* Skip incorrect armours */
    if u32::from(item.tval) != TV_DRAG_ARMOR {
        return false;
    }
    if i32::from(item.sval) != drag_sval {
        return false;
    }

    /* Check charge */
    if item.timeout != 0 {
        return false;
    }

    /*  Make Sure Mail is IDed */
    if !item.ident {
        return false;
    }
    true
}

/// Check and see if borg is wielding a dragon armor and if he will pass a
/// fail check.
pub fn borg_equips_dragon(m: &Means, drag_sval: i32) -> bool {
    /* Check the equipment */
    let item = &m.items.items[inven_body() as usize];

    if !dragon_ready(item, drag_sval) {
        return false;
    }

    /* check on fail rate
     * The fail check is automatic for dragon armor.  It is an attack
     * item.  He should not sit around failing 5 or 6 times in a row.
     * he should attempt to activate it, and if he is likely to fail, then
     * eh should look at a different attack option.  We are assuming
     * that the fail rate is about 50%.  So He may still try to activate it
     * and fail.  But he will not even try if he has negative chance or
     * less than twice the USE_DEVICE variable
     */
    /* Extract the item level */
    let lev = i32::from(item.level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(m);

    /* High level objects are harder */
    let numerator = (skill - lev) - (141 - 1);
    let mut denominator = (lev - skill) - (100 - 10);

    /* Make sure that we don't divide by zero */
    if denominator == 0 {
        denominator = if numerator > 0 { 1 } else { -1 };
    }

    let fail = (100 * numerator) / denominator;

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > 500 {
        return false;
    }

    /* Success */
    true
}

/// Attempt to use the given dragon armour.
pub fn borg_activate_dragon(st: &BorgState, drag_sval: i32) -> bool {
    /* Check the equipment */
    let body = inven_body();
    if !dragon_ready(&st.items.items[body as usize], drag_sval) {
        return false;
    }

    /* Log the message */
    note_desc(&st.items, &st.log, b"# Activating dragon scale ", crate::borg_types::Slot(body), b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(&st.borg, "activate", &st.items.items[body as usize]);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Activate(Slot(body)));

    /* Success */
    true
}

/// Attempt to use the given artifact.
pub fn borg_activate_item(st: &BorgState, activation: crate::borg_types::ActIdx) -> bool {
    /* a quick check of the array */
    if st.borg.activation[activation.ix()] == 0 {
        return false;
    }

    /* Check the equipment */
    for i in inven_wield()..inven_total() {
        let item = &st.items.items[i as usize];

        if item.iqty == 0 {
            continue;
        }

        /* Skip wrong activation*/
        if item.activ_idx != activation {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /* Log the message */
        note_desc(&st.items, &st.log, b"# Activating item ", crate::borg_types::Slot(i), b".");

        /* The session object log: what the Borg uses. */
        crate::borg_object_log::log_use(&st.borg, "activate", &st.items.items[i as usize]);

        /* Perform the action */
        borg_execute(&st.cmds, Command::Activate(Slot(i)));

        /* Success */
        return true;
    }

    /* Oops */
    false
}

/// Check and see if borg is wielding an item with this activation.
pub fn borg_equips_item(m: &Means, activation: crate::borg_types::ActIdx, check_charge: bool) -> bool {
    borg_equips_item_as( &m.me(), activation, check_charge)
}

/// `borg_equips_item` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_equips_item_as( me: &Me, activation: crate::borg_types::ActIdx, check_charge: bool) -> bool {
    /* a quick check of the array */
    if me.borg.activation[activation.ix()] == 0 {
        return false;
    } else if !check_charge {
        return true;
    }

    /* Check the equipment */
    for i in inven_wield()..inven_total() {
        let item = &me.items[i as usize];

        if item.iqty == 0 {
            continue;
        }

        /* Skip wrong activation */
        if item.activ_idx != activation {
            continue;
        }

        /* Check charge.  */
        if check_charge && item.timeout >= 1 {
            continue;
        }

        /* Success */
        return true;
    }

    /* I do not have it or it is not charged */
    false
}

/// Return the relative chance for failure to activate an item.
/// The lower the number, the better the chance of success
/// 200 is 80% of success
/// 600 is 40% chance of success
pub fn borg_activate_failure(m: &Means, tval: i32, sval: i32) -> i32 {
    borg_activate_failure_as( &m.me(), tval, sval)
}

/// `borg_activate_failure` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_activate_failure_as( me: &Me, tval: i32, sval: i32) -> i32 {
    /* Look for that item */
    /* None available */
    let Some(crate::borg_types::Slot(i)) = borg_slot_as( me, tval, sval) else {
        return 100;
    };

    let item = &me.items[i as usize];

    /* No charges */
    if item.pval == 0 {
        return 100;
    }

    /* no known activation */
    if item.activ_idx == crate::borg_types::ActIdx::NONE {
        return 100;
    }

    /* Extract the item level */
    let lev = i32::from(item.level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill_as( me);

    /* High level objects are harder */
    device_fail(skill, lev)
}

/// Use things in a useful, but non-essential, manner.
pub fn borg_use_things(st: &BorgState) -> bool {
    /* Quaff experience restoration potion */
    if st.borg.tr(BI_ISFIXEXP) != 0
        && (borg_spell(st, REVITALIZE)
            || borg_spell(st, REMEMBRANCE)
            || (st.borg.tr(BI_CURHP) > 90 && borg_spell(st, UNHOLY_REPRIEVE))
            || borg_activate_item(st, st.act.restore_exp)
            || borg_activate_item(st, st.act.restore_st_lev)
            || borg_activate_item(st, st.act.restore_life)
            || borg_quaff_potion(st, st.item_val.sv_potion_restore_life))
    {
        return true;
    }

    /* just drink the stat gains, at this dlevel we won't need cash */
    if borg_quaff_potion(st, st.item_val.sv_potion_inc_str)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_int)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_wis)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_dex)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_con)
    {
        return true;
    }

    let mush = TV_MUSHROOM as i32;

    /* Quaff potions of "restore" stat if needed */
    if (st.borg.tr(BI_ISFIXSTR) != 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_inc_str)
            || borg_eat(st, mush, st.item_val.sv_mush_purging)
            || borg_activate_item(st, st.act.shroom_purging)
            || borg_activate_item(st, st.act.restore_str)
            || borg_activate_item(st, st.act.restore_all)
            || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXINT) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_int)
                || borg_activate_item(st, st.act.restore_int)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXWIS) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_wis)
                || borg_activate_item(st, st.act.restore_wis)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXDEX) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_dex)
                || borg_activate_item(st, st.act.restore_dex)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXCON) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_con)
                || borg_activate_item(st, st.act.restore_con)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_purging)
                || borg_activate_item(st, st.act.shroom_purging)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
    {
        return true;
    }

    /* Use some items right away */
    for i in 0..usize::from(crate::knowledge::z_info().pack_size) {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 || !item.aware {
            continue;
        }

        let sval = i32::from(item.sval);

        /* Process "force" items */
        match u32::from(item.tval) {
            TV_POTION => {
                /* Check the potion */
                if sval == st.item_val.sv_potion_enlightenment {
                    /* Never quaff these in town */
                    /* (the stock Borg never quaffs it here, 0040, #502) */
                    if !cfg!(feature = "vanilla-angband") && st.borg.tr(BI_CDEPTH) != 0 && borg_quaff_potion(st, sval) {
                        return true;
                    }
                } else if sval == st.item_val.sv_potion_inc_all {
                    /* Try quaffing the potion */
                    if borg_quaff_potion(st, sval) {
                        return true;
                    }
                }
            }
            TV_SCROLL => {
                /* Check Blind/Confused */
                if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
                    continue;
                }

                /* XXX XXX XXX Dark */

                /* Check the scroll */
                if sval == st.item_val.sv_scroll_mapping
                    || sval == st.item_val.sv_scroll_acquirement
                    || sval == st.item_val.sv_scroll_star_acquirement
                {
                    /* Never read these in town */
                    if st.borg.tr(BI_CDEPTH) == 0 {
                        continue;
                    }

                    /* Try reading the scroll */
                    if borg_read_scroll(st, sval) {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }

    /* Eat food */
    if st.borg.tr(BI_ISHUNGRY) != 0 {
        let food = TV_FOOD as i32;
        /* Attempt to satisfy hunger */
        if borg_spell(st, REMOVE_HUNGER)
            || borg_spell(st, HERBAL_CURING)
            || borg_quaff_potion(st, st.item_val.sv_potion_slime_mold)
            || borg_eat(st, food, st.item_val.sv_food_slime_mold)
            || borg_eat(st, food, st.item_val.sv_food_slice)
            || borg_eat(st, food, st.item_val.sv_food_apple)
            || borg_eat(st, food, st.item_val.sv_food_pint)
            || borg_eat(st, food, st.item_val.sv_food_handful)
            || borg_eat(st, food, st.item_val.sv_food_honey_cake)
            || borg_eat(st, food, st.item_val.sv_food_ration)
            || borg_eat(st, food, st.item_val.sv_food_waybread)
            || borg_eat(st, food, st.item_val.sv_food_draught)
            || borg_activate_item(st, st.act.food_waybread)
        {
            return true;
        }
    }

    /* Nothing to do */
    false
}

/// Recharge things.
///
/// XXX XXX XXX Prioritize available items
pub fn borg_recharging(st: &BorgState) -> bool {
    /* Forbid blind/confused */
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    /* XXX XXX XXX Dark */

    /* Look for an item to recharge */
    for i in 0..i32::from(crate::knowledge::z_info().pack_size) {
        let item = st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip non-identified items */
        if !item.ident || !item.aware {
            continue;
        }

        /* assume we can't charge it. */
        let mut charge = false;

        let tval = u32::from(item.tval);
        let sval = i32::from(item.sval);
        let pval = i32::from(item.pval);

        /* Wands with no charges can be charged */
        if tval == TV_WAND && pval <= 1 {
            charge = true;
        }

        /* recharge staves sometimes */
        if tval == TV_STAFF {
            /* Allow staves to be recharged at 2 charges if
             * the borg has the big recharge spell. And its not a *Dest*
             */
            if pval < 2
                && borg_spell_okay_fail(&Means::of(st), RECHARGING, 96)
                && sval < st.item_val.sv_staff_power
            {
                charge = true;
            }

            /* recharge any staff at 0 charges */
            if pval <= 1 {
                charge = true;
            }

            /* Staves of teleport get recharged at 2 charges in town */
            if sval == st.item_val.sv_staff_teleportation && pval < 3 && st.borg.tr(BI_CDEPTH) == 0
            {
                charge = true;
            }

            /* They stack.  If quantity is 4 and pval is 1, then there are 4
             * charges. */
            if i32::from(item.iqty) + pval >= 4 && pval >= 1 {
                charge = false;
            }
        }

        /* get the next item if we are not to charge this one */
        if !charge {
            continue;
        }

        /* Attempt to recharge */
        if borg_read_scroll(st, st.item_val.sv_scroll_recharging)
            || borg_spell_fail(st, RECHARGING, 96)
            || borg_activate_item(st, st.act.recharge)
        {
            /* Message (the item is unchanged by the calls above) */
            let mut note = b"Recharging ".to_vec();
            note.extend_from_slice(&desc(&st.items.items[i as usize]));
            note.extend_from_slice(
                format!(" with current charge of {}", st.items.items[i as usize].pval).as_bytes(),
            );
            borg_note_bytes(&st.log, &note);

            /* Recharge the item */
            borg_execute(&st.cmds, Command::ChoosePack(Slot(i)));

            /* Success */
            return true;
        } else {
            /* if we fail once, no need to try again. */
            break;
        }
    }

    /* Nope */
    false
}

#[cfg(test)]
mod engine_free_tests {
    //! Item use on the test state (Track O2, O15): what the Borg uses, and
    //! the command it records, from a pack the tests fill.
    use crate::borg_execute::Command;
    use crate::borg_headers::borg_trait_h::{BI_ACCW, BI_CURHP, BI_ISBLIND};
    use crate::borg_types::Slot;
    use crate::rng::QuickRng;
    use crate::state::BorgState;
    use crate::test_state::{carry, warrior_in_a_room};
    use crate::test_tables::{KIND_CCW, KIND_CLW, KIND_PHASE, KIND_RATION, SV_POTION_CCW, SV_POTION_CLW, SV_SCROLL_PHASE};

    /// The warrior with the potion svals the Borg reads from the game
    /// (borg_init_item_val) set to the game's.
    fn warrior() -> BorgState {
        let mut st = warrior_in_a_room();
        st.item_val.sv_potion_cure_light = i32::from(SV_POTION_CLW);
        st.item_val.sv_potion_cure_critical = i32::from(SV_POTION_CCW);
        st
    }

    #[test]
    fn a_potion_is_quaffed_from_the_smallest_pile() {
        let mut st = warrior();
        carry(&mut st, 0, KIND_CCW, 5, "5 Potions of Cure Critical Wounds");
        carry(&mut st, 1, KIND_CLW, 3, "3 Potions of Cure Light Wounds");
        carry(&mut st, 2, KIND_CCW, 2, "2 Potions of Cure Critical Wounds");
        assert!(super::borg_quaff_potion(&mut st, i32::from(SV_POTION_CCW)));
        assert_eq!(st.cmds.recorded(), vec![Command::Quaff(Slot(2))]);
        assert_eq!(st.log.pending(), vec!["# Quaffing 2 Potions of Cure Critical Wounds.".to_string()]);
    }

    /// Using an item clears the shop goals after the action (O18): the
    /// decision hands the change to the executor as a record, and the
    /// executor writes it after the check.
    #[test]
    fn a_quaff_clears_the_shop_goal_through_the_executor() {
        let mut st = warrior();
        carry(&mut st, 0, KIND_CCW, 2, "2 Potions of Cure Critical Wounds");
        st.borg.goal.buy_ware(crate::borg_types::ShopIdx(2), crate::borg_types::StockSlot(3));
        assert!(super::borg_quaff_potion(&st, i32::from(SV_POTION_CCW)));
        assert_eq!((st.borg.goal.shop_raw(), st.borg.goal.ware_raw()), (2, 3), "the decision itself does not write the goal");
        assert_eq!(st.cmds.records(), vec![crate::borg_execute::Record::Goal(crate::borg_goal::GoalChange::ClearShop)]);
        crate::borg_execute::apply_records(&mut st);
        assert_eq!(st.borg.goal.ware_raw(), -1);
        assert_eq!(st.borg.goal.shop_raw(), -1);
    }

    #[test]
    fn no_potion_of_that_kind_no_quaff() {
        let mut st = warrior();
        carry(&mut st, 0, KIND_CLW, 3, "3 Potions of Cure Light Wounds");
        assert!(!super::borg_quaff_potion(&mut st, i32::from(SV_POTION_CCW)));
        assert_eq!(st.cmds.recorded(), vec![]);
    }

    /// `borg_quaff_crit` with `ccw` potions of Cure Critical Wounds (the
    /// count the notice keeps), the last one drunk `ago` turns before, and
    /// the generator seeded with `seed`.
    fn quaff_crit(ccw: u8, ago: i32, seed: u32, no_check: bool) -> (bool, Vec<Command>, i32) {
        let mut st = warrior();
        carry(&mut st, 0, KIND_CCW, ccw, "Potions of Cure Critical Wounds");
        st.borg.trait_[BI_ACCW as usize] = i32::from(ccw);
        if ago > 0 {
            st.item_use.when_last_quaff = st.borg.time.now - ago;
        }
        let acted = super::borg_quaff_crit(&st, no_check, &mut QuickRng { value: seed });
        let keys = st.cmds.recorded();
        // the executor writes the turn of the quaff after the check (O19)
        crate::borg_execute::apply_records(&mut st);
        (acted, keys, st.item_use.when_last_quaff)
    }

    #[test]
    fn the_last_two_cure_critical_potions_are_kept() {
        // Fewer than two: kept; two or more: one is drunk, and the turn
        // recorded (the clock reads 1000). Seed 3 draws 77 (78), which
        // passes the vanilla rule's ration (a first quaff is 1000 turns
        // after turn 0).
        assert_eq!(quaff_crit(1, 0, 3, false), (false, vec![], 0));
        assert_eq!(quaff_crit(2, 0, 3, false), (true, vec![Command::Quaff(Slot(0))], 1000));
        // unless the check is waived
        assert_eq!(quaff_crit(1, 0, 1, true), (true, vec![Command::Quaff(Slot(0))], 1000));
    }

    #[test]
    fn the_vanilla_rule_rations_after_more_than_four_turns() {
        if !cfg!(feature = "vanilla-angband") {
            return; // the donor rations one to four turns after
        }
        // Five turns after: drunk only if `randint0(100) + 1` is 75 or
        // more (seed 1: 26, refused; seed 3: 78, drunk).
        assert_eq!(quaff_crit(5, 5, 1, false), (false, vec![], 995));
        assert_eq!(quaff_crit(5, 5, 3, false), (true, vec![Command::Quaff(Slot(0))], 1000));
        // Two turns after: no ration, drunk whatever the draw.
        assert_eq!(quaff_crit(5, 2, 1, false), (true, vec![Command::Quaff(Slot(0))], 1000));
    }

    #[test]
    fn a_second_cure_critical_soon_after_is_rationed() {
        // Drunk one to four turns before: the Borg drinks again only if
        // `randint0(100) + 1` is 75 or more. The generator seeded 1 draws 25
        // (26: refused); seeded 3, 77 (78: drunk).
        if cfg!(feature = "vanilla-angband") {
            return; // the vanilla rule rations after more than four turns
        }
        assert_eq!(quaff_crit(5, 2, 1, false), (false, vec![], 998));
        assert_eq!(quaff_crit(5, 2, 3, false), (true, vec![Command::Quaff(Slot(0))], 1000));
        // five turns after, no ration: drunk whatever the draw
        assert_eq!(quaff_crit(5, 5, 1, false), (true, vec![Command::Quaff(Slot(0))], 1000));
    }

    #[test]
    fn a_scroll_is_read_after_two_escapes_and_not_when_blind() {
        let mut st = warrior();
        carry(&mut st, 3, KIND_PHASE, 4, "4 Scrolls of Phase Door");
        assert!(super::borg_read_scroll(&mut st, i32::from(SV_SCROLL_PHASE)));
        assert_eq!(st.cmds.recorded(), vec![Command::Escape, Command::Escape, Command::Read(Slot(3))]);

        let mut st = warrior();
        carry(&mut st, 3, KIND_PHASE, 4, "4 Scrolls of Phase Door");
        st.borg.trait_[BI_ISBLIND as usize] = 1;
        assert!(!super::borg_read_scroll(&mut st, i32::from(SV_SCROLL_PHASE)));
        assert_eq!(st.cmds.recorded(), vec![]);
    }

    #[test]
    fn hunger_takes_food_first_then_healing_only_when_hurt() {
        // Food in the pack: the ration is eaten, the potion kept.
        let mut st = warrior();
        carry(&mut st, 0, KIND_CLW, 3, "3 Potions of Cure Light Wounds");
        carry(&mut st, 1, KIND_RATION, 2, "2 Rations of Food");
        assert!(super::borg_eat_food_any(&mut st));
        assert_eq!(st.cmds.recorded(), vec![Command::Eat(Slot(1))]);
        // No food, unhurt: a healing potion is not drunk for its food
        // (the stock Borg drinks it all the same, #502).
        let mut st = warrior();
        carry(&mut st, 0, KIND_CLW, 3, "3 Potions of Cure Light Wounds");
        if cfg!(feature = "vanilla-angband") {
            assert!(super::borg_eat_food_any(&mut st));
            assert_eq!(st.cmds.recorded(), vec![Command::Quaff(Slot(0))]);
            return;
        }
        assert!(!super::borg_eat_food_any(&mut st));
        assert_eq!(st.cmds.recorded(), vec![]);
        // No food, hurt: it is.
        st.borg.trait_[BI_CURHP as usize] -= 1;
        assert!(super::borg_eat_food_any(&mut st));
        assert_eq!(st.cmds.recorded(), vec![Command::Quaff(Slot(0))]);
    }
}
