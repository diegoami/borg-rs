//! Port of `borg-light.c`: handle light and lighting.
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

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use crate::borg_types::{Dir, Slot};
use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::BORG_LIGHT;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_inventory::borg_slot;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_io::{borg_note, borg_note_bytes};
use crate::borg_item::inven_wield;
use crate::borg_item_use::{
    borg_activate_item, borg_aim_wand, borg_equips_rod, borg_read_scroll, borg_use_staff,
    borg_zap_rod,
};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::borg_messages_react::react_after_check;
use crate::borg_execute::{borg_record, Record, Stamp};
use crate::borg_update::Detect;
use crate::borg_headers::borg_magic_h::{
    CALL_LIGHT, CLAIRVOYANCE, CREATE_DARKNESS, DETECTION, DETECT_EVIL, DETECT_MONSTERS,
    DETECT_STAIRS, FIND_TRAPS_DOORS_STAIRS, FUME_OF_MORDOR, LIGHT_ROOM, OBJECT_DETECTION,
    READ_MINDS, SEEK_BATTLE, SENSE_SURROUNDINGS, SPEAR_OF_LIGHT,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLASS, BI_ESP, BI_ISBLIND, BI_ISCONFUSED, BI_ISCUT, BI_ISIMAGE, BI_ISPOISONED,
    BI_ISWEAK, BI_LIGHT, BI_MAXCLEVEL,
};
use crate::headers::list_object_flags_h::OF_NO_FUEL;
use crate::headers::list_terrain_h::{FEAT_NONE, FEAT_PASS_RUBBLE};
use crate::headers::list_tvals_h::{TV_FLASK, TV_LIGHT, TV_WAND};
use crate::state::BorgState;

/// `CLASS_NECROMANCER` (list-classes.h order).
const CLASS_NECROMANCER: i32 = 4;

/// Grid info flag: ignore the game map for this grid (`BORG_IGNORE_MAP`).
const BORG_IGNORE_MAP: u16 = 0x100;

/// The result of `borg_maintain_light` (`enum borg_need`, same values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
#[allow(clippy::enum_variant_names)] // C's BORG_NO_NEED / BORG_MET_NEED / BORG_UNMET_NEED
pub enum BorgNeed {
    /// `BORG_NO_NEED`
    NoNeed = 0,
    /// `BORG_MET_NEED`
    MetNeed = 1,
    /// `BORG_UNMET_NEED`
    UnmetNeed = 2,
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(borg: &crate::borg::Borg, t: BorgTime) -> BorgTime {
    borg.time.now.wrapping_sub(t)
}

/// `!t || borg_timer(t) >= n`: never done, or at least `n` turns ago.
fn due(borg: &crate::borg::Borg, t: BorgTime, n: BorgTime) -> bool {
    t == 0 || borg_timer(&borg, t) >= n
}

/// `INVEN_LIGHT`: the light source slot.
fn inven_light() -> i32 {
    inven_wield() + 5
}

/// True if one of the four panels around (q_x, q_y) is not yet marked in
/// the given detection array (the four `if (!borg_detect_x[..][..])`
/// tests; all four are read, as in C).
fn undetected(update: &crate::borg_update::UpdateState, what: Detect, q_at: loc) -> bool {
    let (q_y, q_x) = (q_at.y, q_at.x);
    let a = update.detect(what, loc { y: q_y, x: q_x });
    let b = update.detect(what, loc { y: q_y, x: q_x + 1 });
    let c = update.detect(what, loc { y: q_y + 1, x: q_x });
    let d = update.detect(what, loc { y: q_y + 1, x: q_x + 1 });
    !a || !b || !c || !d
}

/// Check to see if the surrounding dungeon should be darkened
/// (`borg_check_dark_only`). This is only done for necromancers.
fn borg_check_dark_only(st: &BorgState) -> bool {
    /* Only necromancers like the dark */
    if st.borg.tr(BI_CLASS) != CLASS_NECROMANCER {
        return false;
    }

    /* Don't bother because we only just did it */
    /* necromancers borrow the call light counter for darkness */
    if st.borg.time.call_light != 0 && borg_timer(&st.borg, st.borg.time.call_light) < 7 {
        return false;
    }
    let mut floors = 0;

    /* Scan the surrounding 5x5 area for lit tiles. */
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    for y in cy - 2..=cy + 2 {
        for x in cx - 2..=cx + 2 {
            /* Bounds check */
            if !st.game.in_bounds_fully(loc { x: x, y: y }) {
                continue;
            }

            /* Must be a glowing floor grid */
            if borg_cave_floor_grid(st.cave.grid(loc { x: x, y: y })) && st.game.square(loc { x: x, y: y }).glow {
                floors += 1;
            }
        }
    }

    /* Don't bother unless there are enough unlit floors */
    /* 11 is the empirical cutoff point for sensible behaviour here */
    if floors < 11 {
        return false;
    }

    if borg_spell_fail(st, CREATE_DARKNESS, 40) {
        borg_note(&st.log, "# Calling Darkness in the dungeon");
        borg_record(&st.cmds, Record::Stamp(Stamp::CallLight, st.borg.time.now));
        return true;
    }

    false
}

/// Check to see if the surrounding dungeon should be illuminated, and if
/// it should, do it (`borg_check_light_only`).
///
/// This is when resting to heal.  I don't want him teleporting into a room,
/// resting to heal while there is a dragon sitting in a dark corner waiting
/// to breathe on him.
///
/// Returns true if it did something, false otherwise.
pub fn borg_check_light_only(st: &BorgState) -> bool {
    /* Never in town, when blind or when hallucinating */
    if st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISIMAGE) != 0 {
        return false;
    }

    /* Use wizard light sometimes */
    if due(&st.borg, st.borg.time.wizard_light, 1000)
        && (borg_activate_item(st, st.act.clairvoyance)
            || borg_activate_item(st, st.act.enlightenment)
            || borg_spell_fail(st, FUME_OF_MORDOR, 40)
            || borg_spell_fail(st, CLAIRVOYANCE, 40))
    {
        borg_note(&st.log, "# Wizard lighting the dungeon");
        borg_record(&st.cmds, Record::Stamp(Stamp::WizardLight, st.borg.time.now));
        return true;
    }

    /* necromancers like the dark */
    if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return borg_check_dark_only(st);
    }

    /* Work out if there's any reason to light */

    /* Don't bother because we only just did it */
    if st.borg.time.call_light != 0 && borg_timer(&st.borg, st.borg.time.call_light) < 7 {
        return false;
    }

    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    // Strength two lights a radius of one. Stronger lights use the 5x5 scan.
    let light = st.borg.tr(BI_LIGHT);
    let small_radius = if cfg!(feature = "vanilla-angband") { 1 } else { 2 };
    if light <= small_radius && (!cfg!(feature = "vanilla-angband") || light == 1) {
        let mut corners = 0;

        /* Scan diagonal neighbors.
         *
         * 4 corners   3 corners    2 corners    1 corner    0 corners
         * ###         ##.  #..     ##.  #..     .#.         .#.  ... .#.
         * .@.         .@.  .@.     .@.  .@.     .@.         #@#  .@. .@.
         * ###         ###  ###     ##.  #..     ##.         .#.  ... .#.
         *
         * There's actually no way to tell which are rooms and which are
         * corridors from diagonals except 4 (always a corridor) and
         * 0 (always a room).  This is why we only use it for radius 1 light.
         */
        for i in 4..8 {
            /* Get location */
            let x = cx + i32::from(crate::knowledge::ddx_ddd(i));
            let y = cy + i32::from(crate::knowledge::ddy_ddd(i));

            /* Bounds check */
            if !st.game.in_bounds_fully(loc { x: x, y: y }) {
                continue;
            }

            let ag = st.cave.grid(loc { x: x, y: y });

            /* Location must be known */
            if u32::from(ag.feat) == FEAT_NONE {
                corners += 1;
            }

            /* Location must be a wall/door */
            if !borg_cave_floor_grid(ag) {
                corners += 1;
            }
        }

        /* This is quite an arbitrary cutoff */
        if corners > 2 {
            return false;
        }
        if !cfg!(feature = "vanilla-angband") && st.game.square(st.borg.c).glow {
            let dark_neighbor = (0..8).any(|i| {
                let at = loc {
                    x: cx + i32::from(crate::knowledge::ddx_ddd(i)),
                    y: cy + i32::from(crate::knowledge::ddy_ddd(i)),
                };
                st.game.in_bounds_fully(at)
                    && borg_cave_floor_grid(st.cave.grid(at))
                    && !st.game.square(at).glow
            });
            if !dark_neighbor {
                return false;
            }
        }
    } else if light > small_radius {
        let mut floors = 0;

        /* Scan the surrounding 5x5 area for unlit tiles.
         *
         * Radius two light misses out the four corners but otherwise
         * illuminates a 5x5 grid, which is 21 grids illuminated incl player.
         */
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                /* Bounds check */
                if !st.game.in_bounds_fully(loc { x: x, y: y }) {
                    continue;
                }

                let ag = st.cave.grid(loc { x: x, y: y });

                /* Must be a floor grid lit by torchlight, not by magic */
                if borg_cave_floor_grid(ag)
                    && (ag.info & BORG_LIGHT) != 0
                    && !st.game.square(loc { x: x, y: y }).glow
                {
                    floors += 1;
                }
            }
        }

        /* Don't bother unless there are enough unlit floors */
        /* 11 is the empirical cutoff point for sensible behaviour here */
        if floors < 11 {
            return false;
        }
    }

    /* Light it up! */
    if borg_activate_item(st, st.act.illumination)
        || borg_activate_item(st, st.act.light)
        || borg_zap_rod(st, st.item_val.sv_rod_illumination)
        || borg_use_staff(st, st.item_val.sv_staff_light)
        || borg_read_scroll(st, st.item_val.sv_scroll_light)
        || borg_spell_fail(st, LIGHT_ROOM, 40)
        || borg_spell_fail(st, CALL_LIGHT, 40)
    {
        borg_note(&st.log, "# Illuminating the dungeon");
        react_after_check(st, b"SELF:lite", b"SELF:lite");
        borg_record(&st.cmds, Record::Stamp(Stamp::CallLight, st.borg.time.now));
        return true;
    }

    false
}

/// Clear `BORG_IGNORE_MAP` on every grid: after a wall detection the Borg
/// uses the game's map rather than what it remembers (`Record::MapTrusted`).
pub(crate) fn trust_map(cave: &mut crate::borg_cave::CaveState) {
    for y in 0..AUTO_MAX_Y {
        for g in cave.row_mut(y) {
            g.info &= !BORG_IGNORE_MAP;
        }
    }
}

/// Refuel, call lite, detect traps/doors/walls/evil, etc
/// (`borg_check_light`).
///
/// Note that we refuel whenever our lite starts to get low.
///
/// Note that we detect traps/doors/walls/evil at least once in each
/// panel, as soon as possible after entering a new panel.
///
/// We use the special "SELF" messages to "borg_react()" to delay the
/// processing of DETECTION and "call lite" until we know if it has
/// worked or not.
pub fn borg_check_light(st: &BorgState) -> bool {
    /* Never in town when mature (scary guy) */
    if st.borg.tr(BI_MAXCLEVEL) > 10 && st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }

    /* Never when compromised, save your mana */
    if st.borg.tr(BI_ISBLIND) != 0
        || st.borg.tr(BI_ISCONFUSED) != 0
        || st.borg.tr(BI_ISIMAGE) != 0
        || st.borg.tr(BI_ISPOISONED) != 0
        || st.borg.tr(BI_ISCUT) != 0
        || st.borg.tr(BI_ISWEAK) != 0
    {
        return false;
    }

    /* Extract the panel */
    let q_x = st.core.w_x / borg_panel_wid(&st.game);
    let q_y = st.core.w_y / borg_panel_hgt(&st.game);

    /* Determine if we need to detect traps, doors, walls, evil, objects */
    let mut do_trap = undetected(&st.update, Detect::Trap, loc { y: q_y, x: q_x });
    let mut do_door = undetected(&st.update, Detect::Door, loc { y: q_y, x: q_x });
    let mut do_wall = undetected(&st.update, Detect::Wall, loc { y: q_y, x: q_x });
    let mut do_evil = undetected(&st.update, Detect::Evil, loc { y: q_y, x: q_x });
    let do_obj = undetected(&st.update, Detect::Obj, loc { y: q_y, x: q_x });

    /* Dont bother if I have ESP */
    if st.borg.tr(BI_ESP) != 0 {
        do_evil = false;
    }

    /* Only look for monsters in town, not walls, etc (scary guy) */
    if st.borg.tr(BI_CDEPTH) == 0 {
        do_trap = false;
        do_door = false;
        do_wall = false;
    }

    /*** Do Things ***/
    let t = st.borg.time;

    /* Find traps and doors and evil */
    if (do_trap || do_door || do_evil)
        && (due(&st.borg, t.detect_traps, 5) || due(&st.borg, t.detect_evil, 5) || due(&st.borg, t.detect_doors, 5))
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_zap_rod(st, st.item_val.sv_rod_detection)
            || borg_spell_fail(st, SENSE_SURROUNDINGS, 40))
    {
        borg_note(&st.log, "# Checking for traps, doors, and evil.");

        react_after_check(st, b"SELF:TDE", b"SELF:TDE");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectTraps, st.borg.time.now));
        borg_record(&st.cmds, Record::Stamp(Stamp::DetectDoors, st.borg.time.now));
        borg_record(&st.cmds, Record::Stamp(Stamp::DetectEvil, st.borg.time.now));
        borg_record(&st.cmds, Record::Stamp(Stamp::DetectObj, st.borg.time.now));

        return true;
    }

    /* Find evil */
    if do_evil
        && due(&st.borg, st.borg.time.detect_evil, 20)
        && (borg_spell_fail(st, DETECT_EVIL, 40)
            || borg_spell_fail(st, DETECT_MONSTERS, 40)
            || borg_spell_fail(st, READ_MINDS, 40)
            || borg_spell_fail(st, SEEK_BATTLE, 40))
    {
        borg_note(&st.log, "# Checking for monsters.");

        react_after_check(st, b"SELF:evil", b"SELF:evil");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectEvil, st.borg.time.now));

        return true;
    }

    /* Find traps and doors (and stairs) */
    if (do_trap || do_door)
        && (due(&st.borg, st.borg.time.detect_traps, 5) || due(&st.borg, st.borg.time.detect_doors, 5))
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_spell_fail(st, DETECTION, 40)
            || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40)
            || borg_spell_fail(st, DETECT_STAIRS, 40))
    {
        borg_note(&st.log, "# Checking for traps, doors & stairs.");

        react_after_check(st, b"SELF:both", b"SELF:both");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectTraps, st.borg.time.now));
        borg_record(&st.cmds, Record::Stamp(Stamp::DetectDoors, st.borg.time.now));

        return true;
    }

    /* Find traps */
    if do_trap
        && due(&st.borg, st.borg.time.detect_traps, 7)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_spell_fail(st, DETECTION, 40) || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40))
    {
        borg_note(&st.log, "# Checking for traps.");

        react_after_check(st, b"SELF:trap", b"SELF:trap");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectTraps, st.borg.time.now));

        return true;
    }

    /* Find doors */
    if do_door
        && due(&st.borg, st.borg.time.detect_doors, 9)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_spell_fail(st, DETECTION, 40)
            || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40))
    {
        borg_note(&st.log, "# Checking for doors.");

        react_after_check(st, b"SELF:door", b"SELF:door");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectDoors, st.borg.time.now));

        return true;
    }

    /* Find walls */
    if do_wall
        && due(&st.borg, st.borg.time.detect_walls, 15)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.mapping)
            || borg_read_scroll(st, st.item_val.sv_scroll_mapping)
            || borg_use_staff(st, st.item_val.sv_staff_mapping)
            || borg_zap_rod(st, st.item_val.sv_rod_mapping)
            || borg_spell(st, SENSE_SURROUNDINGS))
    {
        borg_note(&st.log, "# Checking for walls.");

        react_after_check(st, b"SELF:wall", b"SELF:wall");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectWalls, st.borg.time.now));

        /* Clear the BORG_IGNORE_MAP flag:  immediately after detection
         * want to use the map's information rather than what the borg
         * remembers. */
        borg_record(&st.cmds, Record::MapTrusted);
        return true;
    }

    /* Find objects */
    if do_obj
        && due(&st.borg, st.borg.time.detect_obj, 20)
        && (borg_activate_item(st, st.act.detect_objects)
            || borg_spell_fail(st, OBJECT_DETECTION, 40))
    {
        borg_note(&st.log, "# Checking for objects.");

        react_after_check(st, b"SELF:obj", b"SELF:obj");

        borg_record(&st.cmds, Record::Stamp(Stamp::DetectObj, st.borg.time.now));

        return true;
    }

    /* Do the actual illumination bit */
    borg_check_light_only(st)
}

/// Refuel a lantern (`borg_refuel_lantern`).
fn borg_refuel_lantern(st: &BorgState) -> bool {
    let pack_size = i32::from(crate::knowledge::z_info().pack_size);
    let lantern = st.item_val.sv_light_lantern;

    /* Look for a flask of oil */
    /* (the scan below counts with the donor's -1 for none) */
    let mut i = borg_slot(&Means::of(st), TV_FLASK as i32, st.item_val.sv_flask_oil).map_or(-1, |s| s.0);

    /* None available check for lantern */
    if i < 0 {
        /* get first lantern */
        i = if cfg!(feature = "vanilla-angband") {
            /* the stock Borg's `borg_slot`: an aware lantern, the smallest
             * pile (#502) */
            crate::borg_inventory::borg_slot(&Means::of(st), TV_LIGHT as i32, lantern).map_or(-1, |s| s.ix() as i32)
        } else {
            (0..pack_size)
                .find(|&k| {
                    let item = &st.items.items[k as usize];
                    item.iqty != 0 && u32::from(item.tval) == TV_LIGHT && i32::from(item.sval) == lantern
                })
                .unwrap_or(-1)
        };

        if i >= 0 {
            /* loop through lanterns (they should be next to each other) */
            while i < pack_size {
                let item = &st.items.items[i as usize];
                if u32::from(item.tval) != TV_LIGHT || i32::from(item.sval) != lantern {
                    i = -1;
                    break;
                }

                /* if this lantern is "Everburning" skip it, and it better
                 * have some oil left */
                if !crate::knowledge::flag_has(&item.flags, OF_NO_FUEL as i32) && item.timeout > 0 {
                    break;
                }
                i += 1;
            }

            if i >= pack_size {
                i = -1;
            }
        }
    }

    /* Still none */
    if i < 0 {
        return false;
    }

    /* Cant refuel a torch with oil */
    if i32::from(st.items.items[inven_light() as usize].sval) != lantern {
        return false;
    }

    /* Log the message */
    let item = &st.items.items[i as usize];
    let mut note = b"# Refueling with ".to_vec();
    note.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
    note.push(b'.');
    borg_note_bytes(&st.log, &note);

    /* Perform the action */
    borg_execute(&st.cmds, Command::Refuel(Slot(i)));

    /* Clear "shop" goals */
    crate::borg_execute::borg_record(&st.cmds, crate::borg_execute::Record::Goal(crate::borg_goal::GoalChange::ClearShop));

    /* Success */
    true
}

/// A carried light that can be used or refuelled now.
fn pack_light(means: &Means, kind: &crate::borg_item_val::ItemValState) -> Option<crate::borg_types::Slot> {
    let lantern = kind.sv_light_lantern;
    let torch = kind.sv_light_torch;
    if cfg!(feature = "vanilla-angband") {
        return borg_slot(means, TV_LIGHT as i32, lantern)
            .or_else(|| borg_slot(means, TV_LIGHT as i32, torch));
    }

    let pack = &means.items.items[..usize::from(crate::knowledge::z_info().pack_size)];
    if let Some(slot) = pack.iter().position(|item| {
        item.iqty != 0 && item.aware && u32::from(item.tval) == TV_LIGHT
            && i32::from(item.sval) == lantern
            && (item.timeout > 0 || crate::knowledge::flag_has(&item.flags, OF_NO_FUEL as i32))
    }) {
        return Some(crate::borg_types::Slot(slot as i32));
    }
    borg_slot(means, TV_LIGHT as i32, torch).or_else(|| {
        borg_slot(means, TV_FLASK as i32, kind.sv_flask_oil)?;
        borg_slot(means, TV_LIGHT as i32, lantern)
    })
}

/// Refuel the light if it is needed (`borg_maintain_light`).
pub fn borg_maintain_light(st: &BorgState) -> BorgNeed {
    let light = &st.items.items[inven_light() as usize];

    if crate::knowledge::flag_has(&light.flags, OF_NO_FUEL as i32) {
        return BorgNeed::NoNeed;
    }

    /* necromancers like the dark */
    if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return BorgNeed::NoNeed;
    }

    /* current torch */
    if u32::from(light.tval) == TV_LIGHT {
        if i32::from(light.sval) == st.item_val.sv_light_torch {
            if light.timeout > 250 {
                return BorgNeed::NoNeed;
            }
            /* Look for another torch */
            if borg_slot(&Means::of(st), TV_LIGHT as i32, st.item_val.sv_light_torch).is_none() {
                return BorgNeed::UnmetNeed;
            }

            /* Torches automatically disappear when they get to 0 turns
             * so we don't need to actively swap them out */
            return BorgNeed::NoNeed;
        }

        /* Refuel current lantern if needed */
        if i32::from(light.sval) == st.item_val.sv_light_lantern && light.timeout < 1000 {
            if borg_refuel_lantern(st) {
                return BorgNeed::MetNeed;
            }

            return BorgNeed::UnmetNeed;
        }
        BorgNeed::NoNeed
    } else {
        let i = pack_light(&Means::of(st), &st.item_val);

        match i {
            None => BorgNeed::UnmetNeed,
            Some(i) => {
                borg_execute(&st.cmds, Command::Wear(i));
                BorgNeed::MetNeed
            }
        }
    }
}

/// One direction test of `borg_light_beam`: are the grids `0..=light`
/// steps (`first..=light`) from the Borg along `(dx, dy)` all floor or
/// unknown, with the grid `light + 1` steps away (`beyond`) unknown?
/// Returns `None` if the test does not apply (off the map or the panel),
/// else whether it is blocked. C bug 22: the west test starts at step 1.
fn beam_blocked(borg: &crate::borg::Borg, cave: &crate::borg_cave::CaveState, game: &crate::game_view::LiveGame, dx: i32, dy: i32, first: i32, light: i32) -> Option<bool> {
    let (cx, cy) = (borg.c.x, borg.c.y);
    let (bx, by) = (cx + dx * (light + 1), cy + dy * (light + 1));

    /* Look just beyond my light */
    let beyond_unknown = u32::from(cave.grid(loc { x: bx, y: by }).feat) == FEAT_NONE;

    /* Must be on the panel */
    if !game.panel_contains(loc { y: by, x: bx }) {
        return None;
    }

    /* Check each grid in our light radius along the course */
    for i in first..=light {
        let (x, y) = (cx + dx * i, cy + dy * i);
        let at = loc { x, y };
        let feat = u32::from(cave.grid(at).feat);
        let passes = if !cfg!(feature = "vanilla-angband") && feat == FEAT_PASS_RUBBLE {
            at == borg.c
        } else {
            borg_cave_floor_bold(&cave, &game, at) || feat == FEAT_NONE
        };
        if !passes || !beyond_unknown {
            return Some(true);
        }
    }
    Some(false)
}

/// Look down a hallway and possibly light it up using the Light Beam
/// spell, a rod or a wand (`borg_light_beam`). With `simulation`, only
/// tell whether it would.
///
/// This spell is mostly used when the borg is moving through the dungeon
/// under boosted bravery. This will allow him to "see" if anyone is there.
///
/// Borg has a problem when not on map centering mode and casting the beam
/// repeatedly, down or up when at the edge of a panel.
/// Cast a light beam down this hallway (`borg_light_beam` without
/// simulation; the simulation is [`borg_light_beam_dir`]).
pub fn borg_light_beam(st: &BorgState) -> bool {
    let Some(dir) = borg_light_beam_dir(st) else {
        return false;
    };

    /* cast the light beam */
    if borg_spell_fail(st, SPEAR_OF_LIGHT, 20)
        || borg_zap_rod(st, st.item_val.sv_rod_light)
        || borg_aim_wand(st, st.item_val.sv_wand_light)
    {
        /* apply the direction */
        borg_execute(&st.cmds, Command::Direction(Dir(dir)));
        borg_note(&st.log, "# Illuminating this hallway");
        return true;
    }

    /* cant do it */
    false
}

/// The direction of a light beam down this hallway, or `None` where the
/// donor's `borg_light_beam` returned false before casting (Track O, O3: its
/// simulation, which only reads the state).
pub fn borg_light_beam_dir(st: &BorgState) -> Option<i32> {
    let mut dir = 5;
    let mut spell_ok = false;
    let mut blocked = false;

    /* Weak/dark is very unhappy */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return None;
    }

    /* Require the ability */
    if borg_spell_okay_fail(&Means::of(st), SPEAR_OF_LIGHT, 20)
        || (borg_slot(&Means::of(st), TV_WAND as i32, st.item_val.sv_wand_light).is_some() && {
            /* C calls borg_slot() again for the index */
            let w = borg_slot(&Means::of(st), TV_WAND as i32, st.item_val.sv_wand_light).expect("found just above");
            st.items.items[w.ix()].pval != 0
        })
        || borg_equips_rod(&Means::of(st), st.item_val.sv_rod_light)
    {
        spell_ok = true;
    }

    let light = st.borg.tr(BI_LIGHT);
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);

    /* The four directions in C's order: north, south, east, west. Each
     * later test runs only while no direction was found (`dir == 5`) and
     * resets `blocked`; a test that applies sets `dir` (or 5 and
     * `blocked` when the way is blocked). */
    let tests = [
        (cy - light - 1 > 0, 0, -1, 0, 8),
        (cy + light + 1 < AUTO_MAX_Y, 0, 1, 0, 2),
        (cx + light + 1 < AUTO_MAX_X, 1, 0, 0, 6),
        (cx - light - 1 > 0, -1, 0, 1, 4),
    ];
    for (k, &(in_map, dx, dy, first, d)) in tests.iter().enumerate() {
        /* Quick Boundary check */
        if !in_map || (k > 0 && dir != 5) {
            continue;
        }
        if k > 0 {
            blocked = false;
        }
        match beam_blocked(&st.borg, &st.cave, &st.game, dx, dy, first, light) {
            None => {}
            Some(true) => {
                dir = 5;
                blocked = true;
            }
            /* a loop that ran at least once notes the direction */
            Some(false) if light >= first => dir = d,
            Some(false) => {}
        }
    }

    /* Don't do it if on the edge of shifting the panel; the stock Borg
     * compares the map row, not the row on the panel (#502) */
    let panel_top = if cfg!(feature = "vanilla-angband") { 0 } else { st.game.term().offset_y };
    if dir == 5
        || !spell_ok
        || blocked
        || (dir == 2 && cy - panel_top > borg_panel_hgt(&st.game) - 2)
        || (dir == 8 && cy - panel_top > borg_panel_hgt(&st.game) - 2)
    {
        return None;
    }

    Some(dir)
}
