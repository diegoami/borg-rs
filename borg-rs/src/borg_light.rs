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

use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::BORG_LIGHT;
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes};
use crate::borg_item::inven_wield;
use crate::borg_item_use::{
    borg_activate_item, borg_aim_wand, borg_equips_rod, borg_read_scroll, borg_use_staff,
    borg_zap_rod,
};
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::borg_messages_react::borg_react;
use crate::borg_update::Detect;
use crate::engine;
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
use crate::headers::list_terrain_h::FEAT_NONE;
use crate::headers::list_tvals_h::{TV_FLASK, TV_LIGHT, TV_WAND};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::light_detection::{Cooldowns, Detection, Eligibility, Order, Panel, Source, Sources};
use crate::track_r::room_lighting::{
    Action as RoomAction, Check as RoomCheck, Scan, Source as RoomSource, Sources as RoomSources,
};
use crate::track_r::light_equipment::{BeamSource, BeamSources, Light, Ray, Rays, Upkeep};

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
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `!t || borg_timer(t) >= n`: never done, or at least `n` turns ago.
fn due(st: &BorgState, t: BorgTime, n: BorgTime) -> bool {
    t == 0 || borg_timer(st, t) >= n
}

/// `INVEN_LIGHT`: the light source slot.
fn inven_light() -> i32 {
    inven_wield() + 5
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// True if one of the four panels around (q_x, q_y) is not yet marked in
/// the given detection array (the four `if (!borg_detect_x[..][..])`
/// tests; all four are read, as in C).
fn undetected(st: &mut BorgState, what: Detect, q_y: i32, q_x: i32) -> bool {
    let a = st.update.detect(what, q_y, q_x);
    let b = st.update.detect(what, q_y, q_x + 1);
    let c = st.update.detect(what, q_y + 1, q_x);
    let d = st.update.detect(what, q_y + 1, q_x + 1);
    !a || !b || !c || !d
}

/// Check to see if the surrounding dungeon should be darkened
/// (`borg_check_dark_only`). This is only done for necromancers.
fn borg_check_dark_only(st: &mut BorgState) -> bool {
    let necromancer = st.borg.tr(BI_CLASS) == CLASS_NECROMANCER;
    if !track_r::room_light_check(RoomCheck::Darkness { necromancer }, || necromancer)
        || !room_light_due(st)
    {
        return false;
    }
    let mut floors = 0;

    /* Scan the surrounding 5x5 area for lit tiles. */
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    for y in cy - 2..=cy + 2 {
        for x in cx - 2..=cx + 2 {
            /* Bounds check */
            if !engine::square_in_bounds_fully(x, y) {
                continue;
            }

            /* Must be a glowing floor grid */
            if borg_cave_floor_grid(st.cave.grid(x, y)) && engine::square_isglow(x, y) {
                floors += 1;
            }
        }
    }

    let scan = Scan::Glowing;
    track_r::room_light_check(RoomCheck::Qualified { scan, count: floors }, || floors >= 11)
        && apply_room_lighting(st, RoomAction::Darkness)

}

/// Check to see if the surrounding dungeon should be illuminated, and if
/// it should, do it (`borg_check_light_only`).
///
/// This is when resting to heal.  I don't want him teleporting into a room,
/// resting to heal while there is a dragon sitting in a dark corner waiting
/// to breathe on him.
///
/// Returns true if it did something, false otherwise.
pub fn borg_check_light_only(st: &mut BorgState) -> bool {
    let depth = st.borg.tr(BI_CDEPTH);
    let blind = st.borg.tr(BI_ISBLIND) != 0;
    let hallucinating = st.borg.tr(BI_ISIMAGE) != 0;
    if !track_r::room_light_check(
        RoomCheck::Visible { depth, blind, hallucinating },
        || depth != 0 && !blind && !hallucinating,
    ) {
        return false;
    }

    let now = st.borg.time.now;
    let last = st.borg.time.wizard_light;
    if track_r::room_light_check(RoomCheck::WizardLight { now, last }, || due(st, last, 1000))
        && apply_room_lighting(st, RoomAction::WizardLight)
    {
        return true;
    }

    if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return borg_check_dark_only(st);
    }
    if !room_light_due(st) {
        return false;
    }

    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    let light = st.borg.tr(BI_LIGHT);
    let vanilla = cfg!(feature = "vanilla-angband");
    let native = || {
        let small_radius = if vanilla { 1 } else { 2 };
        if light <= small_radius && (!vanilla || light == 1) {
            Scan::Corners
        } else if light > small_radius {
            Scan::Torchlit
        } else {
            Scan::None
        }
    };
    let scan = track_r::room_light_scan(light, vanilla, native);
    if scan == Scan::Corners {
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
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));

            /* Bounds check */
            if !engine::square_in_bounds_fully(x, y) {
                continue;
            }

            let ag = st.cave.grid(x, y);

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
        if !track_r::room_light_check(RoomCheck::Qualified { scan, count: corners }, || corners <= 2) {
            return false;
        }
    } else if scan == Scan::Torchlit {
        let mut floors = 0;

        /* Scan the surrounding 5x5 area for unlit tiles.
         *
         * Radius two light misses out the four corners but otherwise
         * illuminates a 5x5 grid, which is 21 grids illuminated incl player.
         */
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                /* Bounds check */
                if !engine::square_in_bounds_fully(x, y) {
                    continue;
                }

                let ag = st.cave.grid(x, y);

                /* Must be a floor grid lit by torchlight, not by magic */
                if borg_cave_floor_grid(ag)
                    && (ag.info & BORG_LIGHT) != 0
                    && !engine::square_isglow(x, y)
                {
                    floors += 1;
                }
            }
        }

        /* Don't bother unless there are enough unlit floors */
        /* 11 is the empirical cutoff point for sensible behaviour here */
        if !track_r::room_light_check(RoomCheck::Qualified { scan, count: floors }, || floors >= 11) {
            return false;
        }
    }

    apply_room_lighting(st, RoomAction::Light)
}

fn room_light_due(st: &BorgState) -> bool {
    let now = st.borg.time.now;
    let last = st.borg.time.call_light;
    track_r::room_light_check(RoomCheck::Room { now, last }, || due(st, last, 7))
}

fn apply_room_lighting(st: &mut BorgState, action: RoomAction) -> bool {
    use RoomSource::*;
    let native = || RoomSources(match action {
        RoomAction::WizardLight => &[
            ActivateClairvoyance, ActivateEnlightenment, Spell(FUME_OF_MORDOR), Spell(CLAIRVOYANCE),
        ],
        RoomAction::Light => &[
            ActivateIllumination, ActivateLight, RodIllumination, StaffLight, ScrollLight,
            Spell(LIGHT_ROOM), Spell(CALL_LIGHT),
        ],
        RoomAction::Darkness => &[Spell(CREATE_DARKNESS)],
    });
    let sources = track_r::room_light_sources(action, native);
    if !sources.0.iter().any(|&source| match source {
        ActivateClairvoyance => borg_activate_item(st, st.act.clairvoyance),
        ActivateEnlightenment => borg_activate_item(st, st.act.enlightenment),
        ActivateIllumination => borg_activate_item(st, st.act.illumination),
        ActivateLight => borg_activate_item(st, st.act.light),
        RodIllumination => borg_zap_rod(st, st.item_val.sv_rod_illumination),
        StaffLight => borg_use_staff(st, st.item_val.sv_staff_light),
        ScrollLight => borg_read_scroll(st, st.item_val.sv_scroll_light),
        Spell(spell) => borg_spell_fail(st, spell, 40),
    }) {
        return false;
    }

    match action {
        RoomAction::WizardLight => {
            borg_note(st, "# Wizard lighting the dungeon");
            st.borg.time.wizard_light = st.borg.time.now;
        }
        RoomAction::Light => {
            borg_note(st, "# Illuminating the dungeon");
            borg_react(st, b"SELF:lite", b"SELF:lite");
            st.borg.time.call_light = st.borg.time.now;
        }
        RoomAction::Darkness => {
            borg_note(st, "# Calling Darkness in the dungeon");
            st.borg.time.call_light = st.borg.time.now;
        }
    }
    track_r::observe(Effect::RoomLighting { action });
    true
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
pub fn borg_check_light(st: &mut BorgState) -> bool {
    let eligibility = Eligibility {
        max_level: st.borg.tr(BI_MAXCLEVEL),
        depth: st.borg.tr(BI_CDEPTH),
        impaired: st.borg.tr(BI_ISBLIND) != 0
            || st.borg.tr(BI_ISCONFUSED) != 0
            || st.borg.tr(BI_ISIMAGE) != 0
            || st.borg.tr(BI_ISPOISONED) != 0
            || st.borg.tr(BI_ISCUT) != 0
            || st.borg.tr(BI_ISWEAK) != 0,
    };
    let eligible = || !(eligibility.max_level > 10 && eligibility.depth == 0) && !eligibility.impaired;
    if !track_r::detection_eligibility(eligibility, eligible) {
        return false;
    }

    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();
    let panel = Panel {
        traps: undetected(st, Detect::Trap, q_y, q_x),
        doors: undetected(st, Detect::Door, q_y, q_x),
        walls: undetected(st, Detect::Wall, q_y, q_x),
        monsters: undetected(st, Detect::Evil, q_y, q_x),
        objects: undetected(st, Detect::Obj, q_y, q_x),
        dungeon: st.borg.tr(BI_CDEPTH) != 0,
        telepathy: st.borg.tr(BI_ESP) != 0,
    };
    use Detection::*;
    let order = track_r::detection_order(|| Order([General, Monsters, TrapsDoorsStairs, Traps, Doors, Walls, Objects]));
    for detection in order.0 {
        let time = st.borg.time;
        let cooldowns = Cooldowns {
            now: time.now,
            traps: time.detect_traps,
            doors: time.detect_doors,
            walls: time.detect_walls,
            monsters: time.detect_evil,
            objects: time.detect_obj,
        };
        let native = || {
            let traps = panel.traps && panel.dungeon;
            let doors = panel.doors && panel.dungeon;
            let walls = panel.walls && panel.dungeon;
            let monsters = panel.monsters && !panel.telepathy;
            match detection {
                General => {
                    (traps || doors || monsters)
                        && (due(st, time.detect_traps, 5) || due(st, time.detect_evil, 5) || due(st, time.detect_doors, 5))
                        && panel.dungeon
                }
                Monsters => monsters && due(st, time.detect_evil, 20),
                TrapsDoorsStairs => {
                    (traps || doors) && (due(st, time.detect_traps, 5) || due(st, time.detect_doors, 5))
                        && panel.dungeon
                }
                Traps => traps && due(st, time.detect_traps, 7) && panel.dungeon,
                Doors => doors && due(st, time.detect_doors, 9) && panel.dungeon,
                Walls => walls && due(st, time.detect_walls, 15) && panel.dungeon,
                Objects => panel.objects && due(st, time.detect_obj, 20),
            }
        };
        if track_r::detection_needed(detection, panel, cooldowns, native) && detect_panel(st, detection) {
            return true;
        }
    }
    borg_check_light_only(st)
}

fn detect_panel(st: &mut BorgState, detection: Detection) -> bool {
    use Detection::*;
    use Source::*;
    let native = || Sources(match detection {
        General => &[ActivateAll, ActivateMapping, RodDetection, Spell(SENSE_SURROUNDINGS)],
        Monsters => &[Spell(DETECT_EVIL), Spell(DETECT_MONSTERS), Spell(READ_MINDS), Spell(SEEK_BATTLE)],
        TrapsDoorsStairs => &[
            ActivateAll, ActivateMapping, Spell(DETECTION), Spell(FIND_TRAPS_DOORS_STAIRS), Spell(DETECT_STAIRS),
        ],
        Traps => &[Spell(DETECTION), Spell(FIND_TRAPS_DOORS_STAIRS)],
        Doors => &[ActivateAll, ActivateMapping, Spell(DETECTION), Spell(FIND_TRAPS_DOORS_STAIRS)],
        Walls => &[ActivateMapping, ScrollMapping, StaffMapping, RodMapping, SpellWithoutFailureLimit(SENSE_SURROUNDINGS)],
        Objects => &[ActivateObjects, Spell(OBJECT_DETECTION)],
    });
    let sources = track_r::detection_sources(detection, native);
    let used = sources.0.iter().any(|&source| match source {
        ActivateAll => borg_activate_item(st, st.act.detect_all),
        ActivateMapping => borg_activate_item(st, st.act.mapping),
        ActivateObjects => borg_activate_item(st, st.act.detect_objects),
        RodDetection => borg_zap_rod(st, st.item_val.sv_rod_detection),
        ScrollMapping => borg_read_scroll(st, st.item_val.sv_scroll_mapping),
        StaffMapping => borg_use_staff(st, st.item_val.sv_staff_mapping),
        RodMapping => borg_zap_rod(st, st.item_val.sv_rod_mapping),
        Spell(spell) => borg_spell_fail(st, spell, 40),
        SpellWithoutFailureLimit(spell) => borg_spell(st, spell),
    });
    if !used {
        return false;
    }

    let (note, message): (&str, &[u8]) = match detection {
        General => ("# Checking for traps, doors, and evil.", b"SELF:TDE"),
        Monsters => ("# Checking for monsters.", b"SELF:evil"),
        TrapsDoorsStairs => ("# Checking for traps, doors & stairs.", b"SELF:both"),
        Traps => ("# Checking for traps.", b"SELF:trap"),
        Doors => ("# Checking for doors.", b"SELF:door"),
        Walls => ("# Checking for walls.", b"SELF:wall"),
        Objects => ("# Checking for objects.", b"SELF:obj"),
    };
    borg_note(st, note);
    borg_react(st, message, message);

    let time = &mut st.borg.time;
    match detection {
        General => {
            time.detect_traps = time.now;
            time.detect_doors = time.now;
            time.detect_evil = time.now;
            time.detect_obj = time.now;
        }
        Monsters => time.detect_evil = time.now,
        TrapsDoorsStairs => {
            time.detect_traps = time.now;
            time.detect_doors = time.now;
        }
        Traps => time.detect_traps = time.now,
        Doors => time.detect_doors = time.now,
        Walls => {
            time.detect_walls = time.now;
            // Immediately use the game map after detecting walls.
            for y in 0..AUTO_MAX_Y {
                for grid in st.cave.row_mut(y) {
                    grid.info &= !BORG_IGNORE_MAP;
                }
            }
        }
        Objects => time.detect_obj = time.now,
    }
    track_r::observe(Effect::PanelDetection { detection });
    true
}

/// Refuel a lantern (`borg_refuel_lantern`).
fn borg_refuel_lantern(st: &mut BorgState) -> bool {
    let pack_size = i32::from(engine::z_info().pack_size);
    let lantern = st.item_val.sv_light_lantern;

    /* Look for a flask of oil */
    let mut i = borg_slot(st, TV_FLASK as i32, st.item_val.sv_flask_oil);

    /* None available check for lantern */
    if i < 0 {
        /* get first lantern */
        i = (0..pack_size)
            .find(|&k| {
                let item = &st.items.items[k as usize];
                item.iqty != 0 && u32::from(item.tval) == TV_LIGHT && i32::from(item.sval) == lantern
            })
            .unwrap_or(-1);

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
                if !engine::flag_has(&item.flags, OF_NO_FUEL as i32) && item.timeout > 0 {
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
    borg_note_bytes(st, &note);

    /* Perform the action */
    queue_light_item(st, b'F', i);

    /* Clear "shop" goals */
    st.borg.goal.item = -1;
    st.borg.goal.ware = st.borg.goal.item;
    st.borg.goal.shop = st.borg.goal.ware;

    /* Success */
    true
}

fn queue_light_item(st: &mut BorgState, command: u8, slot: i32) {
    let position = track_r::observing().then(|| st.io.queued_position());
    let command_key = key(command);
    borg_keypress(st, command_key);
    let slot_key = letter(slot);
    borg_keypress(st, slot_key);
    if let Some(position) = position {
        let queue_matches = st.io.queued_since(position).eq([command_key, slot_key]);
        track_r::observe(Effect::LightItem { command, queue_matches });
    }
}

/// Refuel the light if it is needed (`borg_maintain_light`).
pub fn borg_maintain_light(st: &mut BorgState) -> BorgNeed {
    let light = &st.items.items[inven_light() as usize];
    let input = Light {
        no_fuel: engine::flag_has(&light.flags, OF_NO_FUEL as i32),
        necromancer: st.borg.tr(BI_CLASS) == CLASS_NECROMANCER,
        equipped: u32::from(light.tval) == TV_LIGHT,
        torch: i32::from(light.sval) == st.item_val.sv_light_torch,
        lantern: i32::from(light.sval) == st.item_val.sv_light_lantern,
        timeout: i32::from(light.timeout),
    };
    let native = || if input.no_fuel || input.necromancer {
        Upkeep::Keep
    } else if input.equipped {
        if input.torch && input.timeout <= 250 {
            Upkeep::CheckSpareTorch
        } else if !input.torch && input.lantern && input.timeout < 1000 {
            Upkeep::Refuel
        } else {
            Upkeep::Keep
        }
    } else {
        Upkeep::Equip
    };
    match track_r::light_upkeep(input, native) {
        Upkeep::Keep => BorgNeed::NoNeed,
        Upkeep::CheckSpareTorch => {
            if borg_slot(st, TV_LIGHT as i32, st.item_val.sv_light_torch) < 0 {
                BorgNeed::UnmetNeed
            } else {
                // A spent torch disappears on its own.
                BorgNeed::NoNeed
            }
        }
        Upkeep::Refuel => {
            if borg_refuel_lantern(st) {
                BorgNeed::MetNeed
            } else {
                BorgNeed::UnmetNeed
            }
        }
        Upkeep::Equip => {
            let mut i = borg_slot(st, TV_LIGHT as i32, st.item_val.sv_light_lantern);
            if i < 0 {
                i = borg_slot(st, TV_LIGHT as i32, st.item_val.sv_light_torch);
            }
            if i < 0 {
                return BorgNeed::UnmetNeed;
            }
            queue_light_item(st, b'w', i);
            BorgNeed::MetNeed
        }
    }

}

/// One direction test of `borg_light_beam`: are the grids `0..=light`
/// steps (`first..=light`) from the Borg along `(dx, dy)` all floor or
/// unknown, with the grid `light + 1` steps away (`beyond`) unknown?
/// Returns `None` if the test does not apply (off the map or the panel),
/// else whether it is blocked. C bug 22: the west test starts at step 1.
fn beam_blocked(st: &BorgState, dx: i32, dy: i32, first: i32, light: i32) -> Option<bool> {
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    let (bx, by) = (cx + dx * (light + 1), cy + dy * (light + 1));

    /* Look just beyond my light */
    let beyond_unknown = u32::from(st.cave.grid(bx, by).feat) == FEAT_NONE;

    /* Must be on the panel */
    if !engine::panel_contains(by, bx) {
        return None;
    }

    /* Check each grid in our light radius along the course */
    for i in first..=light {
        let (x, y) = (cx + dx * i, cy + dy * i);
        if !((borg_cave_floor_bold(st, y, x) || u32::from(st.cave.grid(x, y).feat) == FEAT_NONE)
            && beyond_unknown)
        {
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
pub fn borg_light_beam(st: &mut BorgState, simulation: bool) -> bool {
    let mut dir = 5;
    let mut spell_ok = false;
    let mut blocked = false;

    /* Weak/dark is very unhappy */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Require the ability */
    if borg_spell_okay_fail(st, SPEAR_OF_LIGHT, 20)
        || (-1 != borg_slot(st, TV_WAND as i32, st.item_val.sv_wand_light) && {
            /* C calls borg_slot() again for the index */
            let w = borg_slot(st, TV_WAND as i32, st.item_val.sv_wand_light);
            st.items.items[w as usize].pval != 0
        })
        || borg_equips_rod(st, st.item_val.sv_rod_light)
    {
        spell_ok = true;
    }

    let light = st.borg.tr(BI_LIGHT);
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);

    /* The four directions in C's order: north, south, east, west. Each
     * later test runs only while no direction was found (`dir == 5`) and
     * resets `blocked`; a test that applies sets `dir` (or 5 and
     * `blocked` when the way is blocked). */
    let rays = track_r::beam_rays(|| Rays([
        Ray { dx: 0, dy: -1, first: 0, key: 8 },
        Ray { dx: 0, dy: 1, first: 0, key: 2 },
        Ray { dx: 1, dy: 0, first: 0, key: 6 },
        Ray { dx: -1, dy: 0, first: 1, key: 4 },
    ]));
    for (k, ray) in rays.0.into_iter().enumerate() {
        let in_map = || match ray.key {
            8 => cy - light - 1 > 0,
            2 => cy + light + 1 < AUTO_MAX_Y,
            6 => cx + light + 1 < AUTO_MAX_X,
            4 => cx - light - 1 > 0,
            _ => unreachable!("light beams use the four cardinal directions"),
        };
        if !track_r::beam_bounds(ray, cx, cy, light, AUTO_MAX_X, AUTO_MAX_Y, in_map)
            || (k > 0 && dir != 5)
        {
            continue;
        }
        if k > 0 {
            blocked = false;
        }
        match beam_blocked(st, ray.dx, ray.dy, ray.first, light) {
            None => {}
            Some(true) => {
                dir = 5;
                blocked = true;
            }
            /* a loop that ran at least once notes the direction */
            Some(false) if light >= ray.first => dir = ray.key,
            Some(false) => {}
        }
    }

    /* Don't do it if on the edge of shifting the panel. */
    let otherwise_allowed = dir != 5 && spell_ok && !blocked;
    let near_panel_edge = otherwise_allowed && (dir == 2 || dir == 8)
        && cy - engine::term_geometry().offset_y > borg_panel_hgt() - 2;
    if !track_r::beam_allowed(dir, spell_ok, blocked, near_panel_edge, || otherwise_allowed && !near_panel_edge) {
        return false;
    }

    /* simulation */
    if simulation {
        return true;
    }

    let sources = track_r::beam_sources(|| BeamSources([BeamSource::Spell, BeamSource::Rod, BeamSource::Wand]));
    for source in sources.0 {
        let used = match source {
            BeamSource::Spell => borg_spell_fail(st, SPEAR_OF_LIGHT, 20),
            BeamSource::Rod => borg_zap_rod(st, st.item_val.sv_rod_light),
            BeamSource::Wand => borg_aim_wand(st, st.item_val.sv_wand_light),
        };
        if used {
            let position = track_r::observing().then(|| st.io.queued_position());
            let direction = (dir + i32::from(b'0')) as keycode_t;
            borg_keypress(st, direction);
            if let Some(position) = position {
                let queue_matches = st.io.queued_since(position).eq([direction]);
                track_r::observe(Effect::LightBeam { direction: dir, queue_matches });
            }
            borg_note(st, "# Illuminating this hallway");
            return true;
        }
    }

    /* cant do it */
    false
}
