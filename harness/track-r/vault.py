#!/usr/bin/env python3
"""Gate a successful vault excavation on matched, instrumented vanilla stages."""

from dataclasses import replace
import json
import os
import re
import subprocess

from attack_profiles import compare_attack_profiles
from check import ARMS, Build, GLYPH_COVERAGE, TWITCHY_COVERAGE, comparison, git, read_id, sha


def install_fixture(root):
    # The donor and candidate receive the same test-only setup and one-shot
    # entry into borg_excavate_vault. Both execute their own spell and key path.
    p = root / "angband/src/main-borgh.c"
    s = p.read_text()
    if '#include "cave.h"' not in s:
        s = s.replace('#include "angband.h"', '#include "angband.h"\n#include "cave.h"', 1)
    artifact_lookup = "streq(a_info[j].name, arts[i])"
    if s.count(artifact_lookup) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture artifact lookup")
    s = s.replace(artifact_lookup, '''streq(a_info[j].name,
                getenv("BORG_TRACK_R_RECOVERY_CONTROL") &&
                streq(getenv("BORG_TRACK_R_RECOVERY_CONTROL"), "heavy-stun") &&
                streq(arts[i], "of Thorin") ? "of Eärendil" : arts[i])''')
    anchor = '\t/* Sauron must be dead for the depth-100 quest to be reachable. */'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, '''    if (getenv("BORG_TRACK_R_BLEEDING_FIXTURE")) {
        struct object *potion = object_new();
        int sval = lookup_sval(TV_POTION, "Cure Serious Wounds");
        object_prep(potion, lookup_kind(TV_POTION, sval), 1, MINIMISE);
        fixture_carry(potion, false);
    }
    if (getenv("BORG_TRACK_R_BAILOUT_FIXTURE")) {
        struct object *scroll = object_new();
        int sval = lookup_sval(TV_SCROLL, "Teleport Level");
        object_prep(scroll, lookup_kind(TV_SCROLL, sval), 1, MINIMISE);
        fixture_carry(scroll, false);
    }
    if (getenv("BORG_TRACK_R_RING_FIXTURE")) {
        const char *fingers[] = { "right hand", "left hand" };
        struct object *ring = object_new();
        int sval = lookup_sval(TV_RING, "Speed");
        size_t finger;
        for (finger = 0; finger < N_ELEMENTS(fingers); ++finger) {
            bool none_left = false;
            struct object *old = equipped_item_by_slot_name(player, fingers[finger]);
            if (old) {
                old = gear_object_for_use(player, old, old->number, false, &none_left);
                object_delete(NULL, NULL, &old->known);
                object_delete(NULL, NULL, &old);
            }
        }
        object_prep(ring, lookup_kind(TV_RING, sval), 65, MINIMISE);
        ring->modifiers[OBJ_MOD_SPEED] = 8;
        fixture_carry(ring, false);
    }
    const char *light_fixture = getenv("BORG_TRACK_R_LIGHT_FIXTURE");
    if (light_fixture) {
        bool refuel = streq(light_fixture, "refuel");
        bool none_left = false;
        struct object *old = equipped_item_by_slot_name(player, "light");
        struct object *lamp = object_new();
        int lantern_sval = lookup_sval(TV_LIGHT, "Lantern");
        if (old) {
            old = gear_object_for_use(player, old, old->number, false, &none_left);
            object_delete(NULL, NULL, &old->known);
            object_delete(NULL, NULL, &old);
        }
        object_prep(lamp, lookup_kind(TV_LIGHT, lantern_sval), 1, MINIMISE);
        lamp->timeout = refuel ? 999 : 1500;
        fixture_carry(lamp, refuel);
        if (refuel) {
            struct object *oil = object_new();
            int oil_sval = lookup_sval(TV_FLASK, "Flask of Oil");
            object_prep(oil, lookup_kind(TV_FLASK, oil_sval), 1, MINIMISE);
            fixture_carry(oil, false);
        }
    }
    if (getenv("BORG_TRACK_R_GLYPH_FIXTURE")) {
        struct object *scroll = object_new();
        int sval = lookup_sval(TV_SCROLL, "Rune of Protection");
        object_prep(scroll, lookup_kind(TV_SCROLL, sval), 1, MINIMISE);
        fixture_carry(scroll, false);
    }
    if (getenv("BORG_TRACK_R_MORGOTH_DEFENCE_FIXTURE")) {
        struct object *glyphs = object_new();
        int sval = lookup_sval(TV_SCROLL, "Rune of Protection");
        object_prep(glyphs, lookup_kind(TV_SCROLL, sval), 1, MINIMISE);
        glyphs->number = 12;
        fixture_carry(glyphs, false);
        player->stat_cur[STAT_INT] = player->stat_max[STAT_INT] = 18 + 100;
    }
    if (getenv("BORG_TRACK_R_DESTRUCTION_FIXTURE")) {
        player->stat_cur[STAT_WIS] = player->stat_max[STAT_WIS] = 18 + 100;
    }
    const char *fixture_spell = getenv("BORG_TRACK_R_VAULT_FIXTURE") ? "Turn Stone to Mud"
        : getenv("BORG_TRACK_R_TARGETED_ESCAPE_FIXTURE") ? "Dimension Door"
        : getenv("BORG_TRACK_R_AREA_SPELL_FIXTURE") ? "Trance"
        : getenv("BORG_TRACK_R_DESTRUCTION_FIXTURE") ? "Word of Destruction"
        : getenv("BORG_TRACK_R_MORGOTH_DEFENCE_FIXTURE") ? "Teleport Other" : NULL;
    if (fixture_spell) {
        int book_index, spell_index;
        bool learned = false;
        bool learned_mass = false;
        bool learned_door = false;
        bool learned_evil = false;
        bool destruction = getenv("BORG_TRACK_R_DESTRUCTION_FIXTURE") != NULL;
        bool morgoth_defence = getenv("BORG_TRACK_R_MORGOTH_DEFENCE_FIXTURE") != NULL;
        for (book_index = 0; book_index < player->class->magic.num_books; ++book_index) {
            const struct class_book *book = &player->class->magic.books[book_index];
            for (spell_index = 0; spell_index < book->num_spells; ++spell_index) {
                const struct class_spell *spell = &book->spells[spell_index];
                bool primary = streq(spell->name, fixture_spell);
                bool mass = morgoth_defence && streq(spell->name, "Mass Banishment");
                bool evil = destruction && streq(spell->name, "Banish Evil");
                bool door = morgoth_defence && streq(spell->name, "Door Creation");
                if (primary || mass || evil || door) {
                    struct object *book_object = object_new();
                    object_prep(book_object, lookup_kind(book->tval, book->sval), 1, MINIMISE);
                    fixture_carry(book_object, false);
                    player->spell_flags[spell->sidx] |= PY_SPELL_LEARNED;
                    learned |= primary;
                    learned_mass |= mass;
                    learned_door |= door;
                    learned_evil |= evil;
                }
            }
        }
        if (!learned) quit_fmt("fixture class does not learn %s", fixture_spell);
        if (morgoth_defence && !learned_mass) quit("fixture class does not learn Mass Banishment");
        if (morgoth_defence && !learned_door) quit("fixture class does not learn Door Creation");
        if (destruction && !learned_evil) quit("fixture class does not learn Banish Evil");
    }
''' + anchor)
    anchor = '\ton_new_level();\n\tif (opt_near_morgoth) {'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, '''\ton_new_level();
    if (getenv("BORG_TRACK_R_HUNGER_FIXTURE")) {
        player_set_timed(player, TMD_FOOD, PY_FOOD_WEAK - 1, false, false);
    }
    if (getenv("BORG_TRACK_R_VAULT_FIXTURE")) {
        struct loc wall = player->grid;
        struct loc boundary;
        wall.x += wall.x < cave->width - 2 ? 1 : -1;
        boundary = wall;
        boundary.y += boundary.y < cave->height - 2 ? 1 : -1;
        square_set_feat(cave, wall, FEAT_GRANITE);
        square_set_feat(cave, boundary, FEAT_PERM);
    }
\tif (opt_near_morgoth) {''')
    anchor = "\tplayer->chp = player->mhp;\n\tplayer->csp = player->msp;"
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture health initialization")
    s = s.replace(anchor, '''    const char *recovery_control = getenv("BORG_TRACK_R_RECOVERY_CONTROL");
    if (recovery_control && streq(recovery_control, "experience")) {
        player_exp_lose(player, player->exp - 100000, false);
        update_stuff(player);
    }
    player->chp = getenv("BORG_TRACK_R_QUESTOR_FIXTURE") ? 550 : player->mhp;
    if (recovery_control && streq(recovery_control, "heavy-stun")) {
        player_set_timed(player, TMD_STUN, 65, false, false);
    }
    if (getenv("BORG_TRACK_R_CHEAP_HEAL_FIXTURE")) {
        player->chp = player->mhp / 5;
    }
    if (getenv("BORG_TRACK_R_BLEEDING_FIXTURE")) {
        player->chp = player->mhp - 1;
        player_set_timed(player, TMD_CUT, 20, false, false);
    }
    player->csp = player->msp;''')
    p.write_text(s)

    p = root / "borg-rs/src/borg_caution.rs"
    s = p.read_text()
    anchor = "fn borg_heal(st: &mut BorgState, danger: i32) -> bool {"
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture healing entry")
    s = s.replace(anchor, "pub(crate) " + anchor, 1)
    p.write_text(s)

    p = root / "borg-rs/src/borg_fight_attack.rs"
    s = p.read_text()
    anchor = "fn borg_best_mult("
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture missile affinity entry")
    p.write_text(s.replace(anchor, "pub(crate) " + anchor, 1))

    p = root / "borg-rs/src/borg_fight_defend.rs"
    s = p.read_text()
    for name in ("destruction", "banishment", "tele_away_morgoth", "banishment_morgoth", "create_door"):
        anchor = f"fn borg_defend_aux_{name}("
        if s.count(anchor) != 1:
            raise ValueError(f"{p}: missing or ambiguous fixture defence entry {name}")
        s = s.replace(anchor, "pub(crate) " + anchor, 1)
    p.write_text(s)

    p = root / "borg-rs/src/borg_think_dungeon.rs"
    s = p.read_text()
    anchor = 'pub fn borg_think_dungeon(st: &mut BorgState) -> bool {'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, anchor + '''
    if std::env::var_os("BORG_TRACK_R_MORGOTH_DEFENCE_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static MORGOTH_DEFENCE_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) == 100 && !MORGOTH_DEFENCE_ATTEMPTED.swap(true, Ordering::Relaxed) {
            crate::borg_magic::borg_cheat_spells(st);
            let simulation = st.traits.simulate;
            let near = st.borg.near.morgoth;
            let position = st.borg.morgoth_position;
            let flow = (st.flow.temp_n, st.flow.temp_x.clone(), st.flow.temp_y.clone());
            let teleported = (st.fight_attack.tp_other_n, st.fight_attack.tp_other_x,
                              st.fight_attack.tp_other_y, st.fight_attack.tp_other_index);
            st.traits.simulate = true;
            st.borg.near.morgoth = true;
            st.borg.morgoth_position = false;
            let teleport = crate::borg_fight_defend::borg_defend_aux_tele_away_morgoth(st);
            let banishment = crate::borg_fight_defend::borg_defend_aux_banishment_morgoth(st);
            let summoner = st.borg.near.summoner;
            let create_door = st.traits.create_door;
            st.borg.near.summoner = true;
            let door = crate::borg_fight_defend::borg_defend_aux_create_door(st, 1000);
            st.borg.near.summoner = summoner;
            st.traits.create_door = create_door;
            st.traits.simulate = simulation;
            st.borg.near.morgoth = near;
            st.borg.morgoth_position = position;
            (st.flow.temp_n, st.flow.temp_x, st.flow.temp_y) = flow;
            (st.fight_attack.tp_other_n, st.fight_attack.tp_other_x,
             st.fight_attack.tp_other_y, st.fight_attack.tp_other_index) = teleported;
            eprintln!("morgoth-defence-control-result: {teleport} {banishment} {door}");
            use crate::engine;
            let z = engine::z_info();
            let mut scores = None;
            for race in 1..z.r_max.saturating_sub(1) {
                let flags = &engine::race(usize::from(race)).flags;
                let brand = (1..usize::from(z.brand_max)).find(|&index| {
                    let (resist, _, multiplier) = engine::brand_resist_vuln_multiplier(index);
                    multiplier > 1 && !engine::flag_has(flags, resist)
                });
                let slay = (1..usize::from(z.slay_max)).find(|&index| {
                    let (race_flag, multiplier) = engine::slay_race_flag_multiplier(index);
                    multiplier > 1 && engine::flag_has(flags, race_flag)
                });
                if let (Some(brand), Some(slay)) = (brand, slay) {
                    let mut ammo = crate::borg_item::blank_item();
                    ammo.iqty = 1;
                    ammo.brands[brand] = true;
                    let branded = crate::borg_fight_attack::borg_best_mult(&ammo, race);
                    ammo.brands[brand] = false;
                    ammo.slays[slay] = 1;
                    let slaying = crate::borg_fight_attack::borg_best_mult(&ammo, race);
                    scores = Some((branded, slaying));
                    break;
                }
            }
            let (branded, slaying) = scores.expect("no applicable fixture brand and slay");
            eprintln!("missile-affinity-control-result: {branded} {slaying}");
        }
    }
    if std::env::var_os("BORG_TRACK_R_DESTRUCTION_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static DESTRUCTION_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !DESTRUCTION_ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::borg_headers::borg_trait_h::BI_CURHP;
            crate::borg_magic::borg_cheat_spells(st);
            let hp = st.borg.tr(BI_CURHP);
            let avoidance = st.borg.avoidance;
            let simulation = st.traits.simulate;
            st.borg.trait_[BI_CURHP as usize] = hp.min(250);
            st.borg.avoidance = 100;
            st.traits.simulate = true;
            let banishment = crate::borg_fight_defend::borg_defend_aux_banishment(st, 300);
            let score = crate::borg_fight_defend::borg_defend_aux_destruction(st, 3000);
            st.traits.simulate = false;
            let result = crate::borg_fight_defend::borg_defend_aux_destruction(st, 3000);
            st.traits.simulate = simulation;
            st.borg.avoidance = avoidance;
            st.borg.trait_[BI_CURHP as usize] = hp;
            eprintln!("evil-banishment-control-score: {banishment}");
            eprintln!("destruction-control-result: {score} {result}");
            return true;
        }
    }
    if std::env::var_os("BORG_TRACK_R_AREA_SPELL_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static AREA_SPELL_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !AREA_SPELL_ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::borg_headers::borg_fight_attack_h::BF_SPELL_TRANCE;
            crate::borg_magic::borg_cheat_spells(st);
            let result = crate::borg_fight_attack::borg_calculate_attack_effectiveness(st, BF_SPELL_TRANCE as i32);
            eprintln!("area-spell-control-result: {result}");
            return true;
        }
    }
    let recovery_control = std::env::var("BORG_TRACK_R_RECOVERY_CONTROL").ok();
    if recovery_control.is_some() || std::env::var_os("BORG_TRACK_R_CHEAP_HEAL_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static CHEAP_HEAL_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !CHEAP_HEAL_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let result = crate::borg_recover::borg_recover(st);
            if let Some(recovery) = recovery_control {
                eprintln!("{recovery}-control-result: {result}");
            } else {
                eprintln!("cheap-heal-control-result: {result}");
            }
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_BLEEDING_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static BLEEDING_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !BLEEDING_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let result = crate::borg_caution::borg_heal(st, 0);
            eprintln!("bleeding-control-result: {result}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_QUESTOR_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static QUESTOR_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) == 100 && !QUESTOR_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let ready = st.borg.ready_morgoth;
            let near_unique = st.borg.near.unique;
            st.borg.ready_morgoth = 1;
            st.borg.near.unique = 10;
            let result = crate::borg_caution::borg_caution(st);
            st.borg.ready_morgoth = ready;
            st.borg.near.unique = near_unique;
            eprintln!("questor-control-result: {result}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_HUNGER_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static HUNGER_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !HUNGER_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let result = crate::borg_caution::borg_caution(st);
            eprintln!("hunger-control-result: {result}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_BAILOUT_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static BAILOUT_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) == 100 && !BAILOUT_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let original_entry = st.borg.time.level;
            let original_ready = st.borg.ready_morgoth;
            let original_position = st.borg.morgoth_position;
            st.borg.time.level = st.borg.time.now;
            st.borg.ready_morgoth = 0;
            st.borg.morgoth_position = false;
            let result = crate::borg_caution::borg_caution(st);
            st.borg.time.level = original_entry;
            st.borg.ready_morgoth = original_ready;
            st.borg.morgoth_position = original_position;
            eprintln!("bailout-control-result: {result}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_TARGETED_ESCAPE_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static ESCAPE_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !ESCAPE_ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_NONE};
            let origin = st.borg.c;
            let region = |x: i32, y: i32| ((x / 11) as usize, (y / 11) as usize);
            let (rx, ry) = region(origin.x, origin.y);
            let (target_x, target_y) = (origin.x - 14..=origin.x + 14)
                .flat_map(|x| (origin.y - 14..=origin.y + 14).map(move |y| (x, y)))
                .find(|&(x, y)| {
                    engine::square_in_bounds_fully(x, y)
                        && region(x, y) != (rx, ry)
                        && u32::from(engine::square_feat(x, y)) == FEAT_FLOOR
                        && !engine::square_isno_teleport(x, y)
                        && engine::square_monster_midx(x, y).is_none()
                })
                .expect("targeted escape control requires a nearby unoccupied floor in another region");
            let mut cells = Vec::new();
            for x in origin.x - 50..origin.x + 50 {
                for y in origin.y - 50..origin.y + 50 {
                    if engine::square_in_bounds_fully(x, y) {
                        let cell = st.cave.grid_mut(x, y);
                        if u32::from(cell.feat) != FEAT_NONE || (x, y) == (target_x, target_y) {
                            cells.push((x, y, *cell));
                            cell.feat = FEAT_NONE as u8;
                        }
                    }
                }
            }
            let target = st.cave.grid_mut(target_x, target_y);
            target.feat = FEAT_FLOOR as u8;
            target.kill = 0;
            let fear = st.danger.fear_region[ry][rx];
            st.danger.fear_region[ry][rx] = 10000;
            crate::borg_magic::borg_cheat_spells(st);
            let result = crate::borg_escape::borg_dimension_door(st, 100);
            st.danger.fear_region[ry][rx] = fear;
            for (x, y, original) in cells {
                *st.cave.grid_mut(x, y) = original;
            }
            eprintln!("targeted-escape-control: {result} {target_x},{target_y}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_RING_FIXTURE").is_some() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static RING_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !RING_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let level_time = st.borg.time.level;
            st.borg.time.level = st.borg.time.now;
            let result = crate::borg_item_wear::borg_wear_rings(st);
            st.borg.time.level = level_time;
            eprintln!("ring-control-result: {result}");
            if result { return true; }
        }
    }
    if let Ok(light) = std::env::var("BORG_TRACK_R_LIGHT_FIXTURE") {
        use std::sync::atomic::{AtomicBool, Ordering};
        static LIGHT_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !LIGHT_ATTEMPTED.swap(true, Ordering::Relaxed) {
            let result = borg_maintain_light(st);
            eprintln!("light-control-result: {light} {result:?}");
            if result == BorgNeed::MetNeed { return true; }
        }
    }
    if let Ok(glyph) = std::env::var("BORG_TRACK_R_GLYPH_FIXTURE") {
        use std::sync::atomic::{AtomicBool, Ordering};
        static GLYPH_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !GLYPH_ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::headers::list_terrain_h::FEAT_FLOOR;
            let player = st.borg.c;
            let mut cells = Vec::new();
            for dy in -3..=3 {
                for dx in -3..=3 {
                    let (x, y) = (player.x + dx, player.y + dy);
                    if engine::square_in_bounds_fully(x, y) {
                        let cell = st.cave.grid_mut(x, y);
                        cells.push((x, y, *cell));
                        cell.feat = FEAT_FLOOR as u8;
                        cell.kill = 0;
                        cell.glyph = false;
                    }
                }
            }
            st.glyph.glyph_x = if glyph == "create" { player.x as u8 } else { 0 };
            st.glyph.glyph_y = if glyph == "create" { player.y as u8 } else { 0 };
            st.glyph.center_x = if glyph == "rim" { player.x as u8 } else { 0 };
            st.glyph.center_y = if glyph == "rim" { player.y as u8 } else { 0 };
            st.glyph.needs_new_sea = false;
            let result = borg_flow_glyph(st);
            for (x, y, original) in cells {
                *st.cave.grid_mut(x, y) = original;
            }
            eprintln!("glyph-control-result: {glyph} {result}");
            if result { return true; }
        }
    }
    if let Ok(twitchy) = std::env::var("BORG_TRACK_R_TWITCHY_FIXTURE") {
        use std::sync::atomic::{AtomicBool, Ordering};
        static TWITCHY_ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if st.borg.tr(BI_CDEPTH) != 0 && !TWITCHY_ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::borg_headers::borg_trait_h::{BI_CRSNOTEL, BI_ISAFRAID};
            use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_PERM};
            let no_teleport = st.borg.trait_[BI_CRSNOTEL as usize];
            let afraid = st.borg.trait_[BI_ISAFRAID as usize];
            st.borg.trait_[BI_CRSNOTEL as usize] = 1;
            st.borg.trait_[BI_ISAFRAID as usize] = 0;

            let mut cells = Vec::new();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (x, y) = (st.borg.c.x + dx, st.borg.c.y + dy);
                    if (dx != 0 || dy != 0) && engine::square_in_bounds_fully(x, y) {
                        let cell = st.cave.grid_mut(x, y);
                        cells.push((x, y, *cell));
                        cell.feat = if twitchy == "rest" { FEAT_PERM as u8 } else { FEAT_FLOOR as u8 };
                        cell.kill = 0;
                    }
                }
            }
            let result = crate::borg_flow_misc::borg_twitchy(st);
            for (x, y, original) in cells {
                *st.cave.grid_mut(x, y) = original;
            }
            st.borg.trait_[BI_CRSNOTEL as usize] = no_teleport;
            st.borg.trait_[BI_ISAFRAID as usize] = afraid;
            eprintln!("twitchy-control-result: {twitchy} {result}");
            if result { return true; }
        }
    }
    if std::env::var_os("BORG_TRACK_R_VAULT_FIXTURE").is_some() && st.borg.tr(BI_CDEPTH) != 0 {
        use std::sync::atomic::{AtomicBool, Ordering};
        static ATTEMPTED: AtomicBool = AtomicBool::new(false);
        if !ATTEMPTED.swap(true, Ordering::Relaxed) {
            use crate::headers::list_terrain_h::{FEAT_GRANITE, FEAT_PERM};
            let (width, height) = engine::cave_size();
            let origin = st.borg.c;
            let x = origin.x + if origin.x < width - 2 { 1 } else { -1 };
            let y = origin.y + if origin.y < height - 2 { 1 } else { -1 };
            st.cave.grid_mut(x, origin.y).feat = FEAT_GRANITE as u8;
            st.cave.grid_mut(x, y).feat = FEAT_PERM as u8;
            st.borg.status.vault = true;
            crate::borg_magic::borg_cheat_spells(st);
            let result = borg_excavate_vault(st, 1);
            eprintln!("vault-control-result: {result}");
            if result { return true; }
        }
    }
''')
    p.write_text(s)


def install_native_fallback_fixture(source):
    module = source / "borg-rs/src/track_r/mod.rs"
    code = module.read_text()
    anchor = "    if mode.uses_typed_policy_only() {\n        let value = candidate(input());"
    if code.count(anchor) != 1:
        raise ValueError(f"{module}: expected one full policy dispatch")
    hook = '''    if mode.uses_typed_policy_only() && matches!(entry, Entry::WallLike)
        && std::env::var_os("BORG_TRACK_R_FORCE_NATIVE_CALLBACK").is_some()
    {
        return invoke_native(mode, entry, || {
            eprintln!("Track R negative control reached the legacy body");
            native()
        });
    }
'''
    module.write_text(code.replace(anchor, hook + anchor))


def instrument(build, output, *, native_fallback=False):
    # Run after the ordinary lanes. Keep their original identities and retain
    # the complete test-only diff and the rebuilt executable's identity here.
    output.mkdir()
    if git(build.source, "status", "--porcelain"):
        raise ValueError(f"{build.source}: expected a clean vanilla stage")
    install_fixture(build.source)
    if native_fallback:
        install_native_fallback_fixture(build.source)
    patch = git(build.source, "diff", "--binary", "HEAD")
    (output / "fixture.patch").write_text(patch + "\n")
    (output / "baseline.json").write_text(json.dumps(build.build_id, indent=2) + "\n")
    env = {**os.environ, "BORG_IMPL": "rust", "BORG_RECORDING": "0"}
    if "vanilla_caution" in build.build_id:
        env["BORG_TRACK_R_CAUTION"] = build.build_id["vanilla_caution"]
    subprocess.run([build.source / "harness/build.sh"], env=env, check=True)
    identity = read_id(build.source / "build/rust/BUILD_ID")
    if (identity["impl"] != "rust"
            or identity["git_rev"] != build.build_id["git_rev"]
            or identity.get("vanilla_caution") != build.build_id.get("vanilla_caution")
            or identity["binary_sha256"] != sha(build.binary)):
        raise ValueError(f"{build.source}: rebuilt fixture identity is wrong")
    identity.update(build.identity, fixture_sha256=sha(output / "fixture.patch"))
    (output / "build.json").write_text(json.dumps(identity, indent=2) + "\n")
    return replace(build, build_id=identity)


def run_fixture(build, output, mode, turns, flags, *options, save_root=None, twitchy=None, glyph=None, light=None, ring=False, targeted_escape=False, bailout=False, hunger=False, questor=False, bleeding=False, area_spell=False, destruction=False, morgoth_defence=False, cheap_heal=False, recovery=None, seed=721):
    env = {
        "PATH": os.environ["PATH"], "BORG_IMPL": "rust", "BORG_SHADOW": mode,
        "BORG_TRACK_R_VAULT_FIXTURE": "1", "RUN_TIMEOUT_SECONDS": "120",
        "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
    }
    if twitchy:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_TWITCHY_FIXTURE"] = twitchy
    if glyph:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_GLYPH_FIXTURE"] = glyph
    if light:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_LIGHT_FIXTURE"] = light
    if ring:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_RING_FIXTURE"] = "1"
    if targeted_escape:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_TARGETED_ESCAPE_FIXTURE"] = "1"
    if bailout:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_BAILOUT_FIXTURE"] = "1"
    if hunger:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_HUNGER_FIXTURE"] = "1"
    if questor:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_QUESTOR_FIXTURE"] = "1"
    if bleeding:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_BLEEDING_FIXTURE"] = "1"
    if area_spell:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_AREA_SPELL_FIXTURE"] = "1"
    if destruction:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_DESTRUCTION_FIXTURE"] = "1"
    if morgoth_defence:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_MORGOTH_DEFENCE_FIXTURE"] = "1"
    if cheap_heal:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_CHEAP_HEAL_FIXTURE"] = "1"
    if recovery:
        del env["BORG_TRACK_R_VAULT_FIXTURE"]
        env["BORG_TRACK_R_RECOVERY_CONTROL"] = recovery
    if save_root:
        env["SAVE_ROOT"] = str(save_root)
    cls = "0" if bailout or hunger or questor or bleeding else "1" if targeted_escape or morgoth_defence else "3" if destruction or cheap_heal or recovery else "2"
    subprocess.run([build.source / "harness/run.sh", output, str(seed), "0", cls,
                    str(turns), flags, "--", *options], env=env, check=True)
    process = json.loads((output / "process.json").read_text())
    binary_sha = build.build_id["binary_sha256"]
    if (process["exit_code"] != 0
            or process["executable_sha256_before"] != binary_sha
            or process["executable_sha256_after"] != binary_sha):
        raise ValueError(f"{output}: replay did not use the verified fixture executable")
    return json.loads((output / "summary.json").read_text())


def reject_native_callback(build, directory, mode=None):
    env = {
        "PATH": os.environ["PATH"], "BORG_IMPL": "rust",
        "BORG_TRACK_R_FORCE_NATIVE_CALLBACK": "1", "RUN_TIMEOUT_SECONDS": "120",
        "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
    }
    if mode is not None:
        env["BORG_SHADOW"] = mode
    run = subprocess.run(
        [build.source / "harness/run.sh", directory, "602", "0", "0", "22000", "menu,key-limit=4500",
         "--", "-exact-turns"], env=env, check=False,
    )
    process = json.loads((directory / "process.json").read_text())
    stderr = (directory / "stderr.log").read_bytes()
    expected = b"Track R full route rejected legacy policy callback: wall_like"
    if (run.returncode != 1 or process["exit_code"] != 2
            or process["executable_sha256_before"] != build.build_id["binary_sha256"]
            or process["executable_sha256_after"] != build.build_id["binary_sha256"]
            or stderr.count(expected) != 1 or b"Track R negative control reached the legacy body" in stderr
            or (directory / "track-r.json").exists()):
        raise ValueError(f"{directory}: full route failed to reject the injected legacy callback")
    if mode is None:
        print("Default launch rejected the forced wall_like callback.", flush=True)
    else:
        print(expected.decode(), flush=True)


def reject_retired_policy_mode(build, directory):
    env = {
        "PATH": os.environ["PATH"], "BORG_IMPL": "rust", "BORG_SHADOW": "off",
        "RUN_TIMEOUT_SECONDS": "120", "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
    }
    run = subprocess.run(
        [build.source / "harness/run.sh", directory, "602", "0", "0", "22000", "menu,key-limit=4500",
         "--", "-exact-turns"], env=env, check=False,
    )
    process = json.loads((directory / "process.json").read_text())
    binary = build.build_id["binary_sha256"]
    if (run.returncode != 1 or process["exit_code"] != 2
            or process["executable_sha256_before"] != binary
            or process["executable_sha256_after"] != binary
            or (directory / "stderr.log").read_bytes().count(b"BORG_SHADOW expects full") != 1
            or (directory / "track-r.json").exists()):
        raise ValueError(f"{directory}: the typed build failed to reject the retired policy mode")
    print("The typed build rejected the retired off route.", flush=True)


def vault_control(builds, output, diff):
    profiles = compare_attack_profiles(builds["native"].source, builds["full"].source)
    (output / "attack-profiles.json").write_text(json.dumps({
        "donor": builds["native"].identity["port_commit"],
        "candidate": builds["full"].identity["port_commit"],
        "matched": profiles,
    }, indent=2) + "\n")
    print(f"Fixed attack profiles match the staged donor: {profiles}", flush=True)

    native = instrument(builds["native"], output / "donor-build")
    shadow = instrument(builds["check"], output / "shadow-build", native_fallback=True)
    candidate = instrument(builds["full"], output / "candidate-build")
    builds = {"native": native, "check": shadow, "switch": shadow, "full": candidate}
    reject_native_callback(shadow, output / "reject-native-callback", "full")
    reject_native_callback(shadow, output / "default-reject-native-callback")
    reject_retired_policy_mode(candidate, output / "reject-retired-policy-mode")
    origin = output / "origin"
    start = run_fixture(native, origin, "off", 1000, "menu,living-save", "-make-fixture", "65")
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
        raise ValueError("vault control did not create its living depth-65 fixture")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    label = "vault-druid-721"
    paths = {label: {arm: output / arm for arm in ARMS}}
    outcomes = {label: {}}
    for arm, directory in paths[label].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=40", "-exact-turns",
            save_root=origin,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 40
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"vault-control-result: true\n") != 1
                or messages.count(b"# Excavation of vault") != 1
                or messages.count(b"The wall turns into mud!") != 1):
            raise ValueError(f"{arm}: expected one successful vault excavation from the common save")
        outcomes[label][arm] = "completion"
    vault = comparison(paths, builds, diff, output, outcomes, len(ARMS), ("excavation_plan",))
    twitchy = twitchy_controls(builds, output / "twitchy", diff, origin, start, save_hash)
    glyph = glyph_controls(builds, output / "glyph", diff)
    light = light_controls(builds, output / "light", diff)
    ring = ring_control(builds, output / "ring", diff)
    escape = targeted_escape_control(builds, output / "targeted-escape", diff)
    bailout = bailout_control(builds, output / "bailout", diff)
    hunger = hunger_control(builds, output / "hunger", diff)
    questor = questor_control(builds, output / "questor", diff)
    bleeding = bleeding_control(builds, output / "bleeding", diff)
    cheap_heal = cheap_heal_control(builds, output / "cheap-heal", diff)
    recovery = additional_recovery_controls(builds, output / "recovery", diff)
    area_spell = area_spell_control(builds, output / "area-spell", diff)
    destruction = destruction_control(builds, output / "destruction", diff)
    morgoth_defence = morgoth_defence_control(builds, output / "morgoth-defence", diff)
    return morgoth_defence and destruction and area_spell and recovery and cheap_heal and bleeding and questor and hunger and bailout and escape and ring and light and glyph and twitchy and vault


def twitchy_controls(builds, output, diff, origin, start, save_hash):
    output.mkdir()
    paths, outcomes = {}, {}
    for action in ("move", "rest"):
        name = f"twitchy-{action}"
        paths[name], outcomes[name] = {}, {}
        for arm in ARMS:
            directory = output / name / arm
            paths[name][arm] = directory
            result = run_fixture(
                builds[arm], directory, "off" if arm == "native" else arm, 5000,
                "menu,keep-load-rng,save=final.save,key-limit=20", "-exact-turns",
                save_root=origin, twitchy=action,
            )
            if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                    or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                    or result["keys"] != 20
                    or read_id(directory / "config.txt").get("save_sha256") != save_hash
                    or (directory / "stderr.log").read_bytes().count(f"twitchy-control-result: {action} true\n".encode()) != 1):
                raise ValueError(f"{arm}: the {action} fixture did not finish from the common save")
            if arm != "native":
                with (directory / "track-r-effects.jsonl").open() as stream:
                    steps = [event for line in stream if (event := json.loads(line))["event"] == "twitchy_keys"]
                if len(steps) != 1 or steps[0]["rest"] is not (action == "rest"):
                    raise ValueError(f"{arm}: the last-resort fixture queued a different action")
            outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS) * 2, TWITCHY_COVERAGE,
                      required_effects=("twitchy_move", "twitchy_rest"))



def glyph_controls(builds, output, diff):
    output.mkdir()
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "65",
                        glyph="prepare")
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
        raise ValueError("glyph control did not create its living depth-65 fixture")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")
    paths, outcomes = {}, {}
    for stage in ("center", "rim", "create"):
        name = f"glyph-{stage}"
        paths[name], outcomes[name] = {}, {}
        for arm in ARMS:
            directory = output / name / arm
            paths[name][arm] = directory
            result = run_fixture(
                builds[arm], directory, "off" if arm == "native" else arm, 5000,
                "menu,keep-load-rng,save=final.save,key-limit=20", "-exact-turns",
                save_root=origin, glyph=stage,
            )
            if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                    or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                    or result["keys"] != 20
                    or read_id(directory / "config.txt").get("save_sha256") != save_hash
                    or (directory / "stderr.log").read_bytes().count(f"glyph-control-result: {stage} ".encode()) != 1):
                raise ValueError(f"{arm}: the {stage} glyph fixture did not finish from the common save")
            if arm != "native":
                effects = [json.loads(line) for line in (directory / "track-r-effects.jsonl").read_text().splitlines()]
                marker = "glyph_created" if stage == "create" else "glyph_flow"
                if not any(event["event"] == marker and event.get("tracked", event.get("committed")) is True
                           for event in effects):
                    raise ValueError(f"{arm}: the {stage} glyph fixture did not reach its selected effect")
            outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS) * 3, GLYPH_COVERAGE,
                      required_effects=("glyph_created", "glyph_flow_commit"))

def light_controls(builds, output, diff):
    paths, outcomes = {}, {}
    for action, message in (("wear", b"Your light source is"), ("refuel", b"You fuel your lamp.")):
        origin = output / f"{action}-origin"
        start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "65",
                            light=action)
        if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
            raise ValueError(f"light {action} control did not create a living depth-65 fixture")
        save_hash = sha(origin / "final.save")
        (origin / "save-sha256.txt").write_text(save_hash + "\n")
        name = f"light-{action}"
        paths[name] = {arm: output / name / arm for arm in ARMS}
        outcomes[name] = {}
        for arm, directory in paths[name].items():
            result = run_fixture(
                builds[arm], directory, "off" if arm == "native" else arm, 5000,
                "menu,keep-load-rng,save=final.save,key-limit=5", "-exact-turns",
                save_root=origin, light=action,
            )
            messages = (directory / "messages.log").read_bytes().splitlines()
            committed = sum(message in line for line in messages if not line.startswith(b"0 0 "))
            if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                    or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                    or result["keys"] != 5
                    or read_id(directory / "config.txt").get("save_sha256") != save_hash
                    or (directory / "stderr.log").read_bytes().count(f"light-control-result: {action} MetNeed\n".encode()) != 1
                    or committed != 1):
                raise ValueError(f"{arm}: expected one successful light {action} from the common save")
            outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, 2 * len(ARMS), ("light_upkeep",),
                      required_effects=("light_wear", "light_refuel"))

def ring_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "65",
                        ring=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
        raise ValueError("ring control did not create a living depth-65 fixture")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")
    name = "tight-ring"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=5", "-exact-turns",
            save_root=origin, ring=True,
        )
        messages = (directory / "messages.log").read_bytes().splitlines()
        changes = [line for line in messages if not line.startswith(b"0 0 ")]
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 5
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or (directory / "stderr.log").read_bytes().count(b"ring-control-result: true\n") != 1
                or sum(b"# Putting on best tight ring." in line for line in changes) != 1
                or sum(b"You are wearing" in line and b"Speed" in line for line in changes) != 1):
            raise ValueError(f"{arm}: expected one successful initial ring wear from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS), ("ring_score",),
                      required_effects=("ring_trial", "ring_change_Wear"))

def targeted_escape_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "65",
                        targeted_escape=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
        raise ValueError("targeted escape control did not create a living depth-65 save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")
    name = "dimension-door"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=24", "-exact-turns",
            save_root=origin, targeted_escape=True,
        )
        steps = [line.split()[1] for line in (directory / "state.log").read_bytes().splitlines()]
        marker = b"targeted-escape-control: true "
        targets = [line.removeprefix(marker)
                   for line in (directory / "stderr.log").read_bytes().splitlines() if line.startswith(marker)]
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 24
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or (directory / "messages.log").read_bytes().count(b"# Casting Dimension Door ") != 1
                or len(targets) != 1 or targets[0] not in steps or steps[0] == targets[0]):
            raise ValueError(f"{arm}: expected one successful Dimension Door landing from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS), ("targeted_escape_check",),
                      required_effects=("targeted_escape",))


def bailout_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "100",
                        bailout=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 100:
        raise ValueError("bailout control did not create a living depth-100 save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "morgoth-bailout"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=12", "-exact-turns",
            save_root=origin, bailout=True,
        )
        messages = (directory / "messages.log").read_bytes()
        depths = {line.split()[2] for line in (directory / "state.log").read_bytes().splitlines()}
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 12
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"bailout-control-result: true\n") != 1
                or messages.count(b"# Rising one dlevel (Not ready for Morgoth)") != 1
                or result["depth"] != 99 or b"d99/100" not in depths):
            raise ValueError(f"{arm}: expected one successful Morgoth bailout to depth 99 from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("caution_lifecycle_check", "caution_bailout_order"),
                      required_effects=("caution_lifecycle_bailout",))


def hunger_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "5",
                        hunger=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 5:
        raise ValueError("hunger control did not create a living depth-5 save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "caution-hunger"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=6", "-exact-turns",
            save_root=origin, hunger=True,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 6
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"hunger-control-result: true\n") != 1
                or messages.count(b"# Eating ") != 1):
            raise ValueError(f"{arm}: expected one successful caution meal from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("caution_travel_check", "caution_food_order"))


def questor_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "100",
                        questor=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 100 or start["hp"] != 550:
        raise ValueError("questor control did not create a wounded depth-100 save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "questor-healing"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=8", "-exact-turns",
            save_root=origin, questor=True,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 8 or result["hp"] <= start["hp"]
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"questor-control-result: true\n") != 1
                or messages.count(b"# Healing in Questor Combat.") != 1
                or messages.count(b"# Quaffing ") != 1):
            raise ValueError(f"{arm}: expected one successful questor treatment from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("questor_stat_drains", "questor_healing_check", "questor_healing_order"))


def bleeding_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "5",
                        bleeding=True, seed=722)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 5 or start["hp"] != start["max_hp"] - 1:
        raise ValueError("bleeding control did not create the wounded depth-5 save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "bleeding-treatment"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=6", "-exact-turns",
            save_root=origin, bleeding=True, seed=722,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 6
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"bleeding-control-result: true\n") != 1
                or messages.count(b"# Quaffing ") != 1
                or b"# Quaffing Potion of Cure Serious Wounds." not in messages
                or messages.count(b"You are no longer bleeding.") != 1):
            raise ValueError(f"{arm}: expected one successful bleeding treatment from the common save")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("combat_injury_check", "combat_injury_recipe"),
                      required_effects=("bleeding_treatment_roll",))


def cheap_heal_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "1",
                        cheap_heal=True)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 1 or start["hp"] != start["max_hp"] // 5:
        raise ValueError("cheap-heal control did not create its wounded Priest save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "cheap-heal"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=4", "-exact-turns",
            save_root=origin, cheap_heal=True,
        )
        notes = [
            line.split(b" ", 3)[-1]
            for line in (directory / "messages.log").read_bytes().splitlines()
            if not line.startswith(b"0 0 ")
        ]
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 4
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"cheap-heal-control-result: true\n") != 1
                or notes.count(b"# heal damage (recovering)") != 1
                or sum(note.startswith(b"# Activating item Elfstone ") for note in notes) != 1
                or notes.count(b"You activate it.") != 1 or result["hp"] <= start["hp"]):
            raise ValueError(f"{arm}: expected one cheap healing activation and its exact donor note")
        outcomes[name][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("recovery_roll", "cheap_recovery", "recovery_cure_gate"))


def additional_recovery_controls(builds, output, diff):
    output.mkdir()
    native = builds["native"]
    timed = (native.source / "angband/src/list-player-timed.h").read_text()
    stun = re.findall(r"^TMD\((\w+),", timed, re.MULTILINE).index("STUN")
    paths, outcomes = {}, {}
    for case in ("heavy-stun", "experience"):
        origin = output / case / "origin"
        start = run_fixture(native, origin, "off", 1000, "menu,living-save", "-make-fixture", "1",
                            recovery=case)
        if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 1:
            raise ValueError(f"{case}: failed to create the recovery save")
        save_hash = sha(origin / "final.save")
        (origin / "save-sha256.txt").write_text(save_hash + "\n")
        outcomes[case] = {}
        paths[case] = {arm: output / case / arm for arm in ARMS}
        for arm, directory in paths[case].items():
            result = run_fixture(
                builds[arm], directory, "off" if arm == "native" else arm, 5000,
                "menu,keep-load-rng,save=final.save,key-limit=4", "-exact-turns",
                save_root=origin, recovery=case,
            )
            text = (directory / "state.log").read_text()
            notes = [
                line.split(b" ", 3)[-1]
                for line in (directory / "messages.log").read_bytes().splitlines()
                if not line.startswith(b"0 0 ")
            ]
            stderr = (directory / "stderr.log").read_bytes()
            if case == "heavy-stun":
                timers = re.findall(r"\blv\d+ t(\S+)", text)
                values = [int(dict(field.split(":") for field in row.split(",") if ":" in field)
                              .get(str(stun), 0)) for row in timers]
                restored = len(values) >= 2 and values[0] > 50 and values[-1] == 0
                note = sum(line.startswith(b"# Cure Heavy Stun - danger ") for line in notes) == 1
            else:
                values = [int(exp) for exp in re.findall(r"\bxp(\d+)", text)]
                restored = len(values) >= 2 and values[0] == 100000 and values[-1] > values[0]
                note = any(b"life energies returning" in line for line in notes)
            if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                    or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                    or result["keys"] != 4
                    or read_id(directory / "config.txt").get("save_sha256") != save_hash
                    or stderr.count(f"{case}-control-result: true\n".encode()) != 1
                    or sum(line.startswith(b"# Activating item ") for line in notes) != 1
                    or notes.count(b"You activate it.") != 1 or not restored or not note):
                raise ValueError(f"{arm}/{case}: expected one recovery activation, got state {values} and notes {notes}")
            outcomes[case][arm] = "completion"
    return comparison(paths, builds, diff, output, outcomes, len(ARMS) * len(paths),
                      ("recovery_roll", "cheap_recovery", "recovery_cure_gate"))



def area_spell_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "5",
                        area_spell=True, seed=722)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 5:
        raise ValueError("area spell control did not create the depth-5 Druid save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "trance-cast"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    scores = {}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=6", "-exact-turns",
            save_root=origin, area_spell=True, seed=722,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes().splitlines()
        recorded = [line.split()[1] for line in stderr if line.startswith(b"area-spell-control-result: ")]
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 6
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or len(recorded) != 1
                or messages.count(b"# Casting Trance") != 1):
            raise ValueError(f"{arm}: expected one selected Trance cast from the common save")
        scores[arm] = int(recorded[0])
        outcomes[name][arm] = "completion"
    if len(set(scores.values())) != 1:
        raise ValueError(f"Trance score differed across arms: {scores}")
    (output / "trance-scores.json").write_text(json.dumps(scores, sort_keys=True) + "\n")
    return comparison(paths, builds, diff, output, outcomes, len(ARMS), ("area_spell_cost",))

def destruction_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "5",
                        destruction=True, seed=722)
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 5:
        raise ValueError("destruction control did not create the depth-5 Priest save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "word-of-destruction"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    scores = {}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=6", "-exact-turns",
            save_root=origin, destruction=True, seed=722,
        )
        messages = (directory / "messages.log").read_bytes()
        stderr = (directory / "stderr.log").read_bytes()
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 6
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or stderr.count(b"destruction-control-result: 3000 500\n") != 1
                or messages.count(b"# Casting Word of Destruction") != 1):
            raise ValueError(f"{arm}: expected one Destruction cast and scores 3000 and 500")
        banishment = [line.split()[1] for line in stderr.splitlines()
                      if line.startswith(b"evil-banishment-control-score: ")]
        if len(banishment) != 1:
            raise ValueError(f"{arm}: expected one simulated Banish Evil score")
        scores[arm] = int(banishment[0])
        outcomes[name][arm] = "completion"
    if len(set(scores.values())) != 1:
        raise ValueError(f"Banish Evil scores differ across arms: {scores}")
    (output / "banish-evil-scores.json").write_text(json.dumps(scores, sort_keys=True) + "\n")
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("emergency_defence_check", "emergency_defence_projection", "evil_banishment_projection"))

def morgoth_defence_control(builds, output, diff):
    origin = output / "origin"
    start = run_fixture(
        builds["native"], origin, "off", 1000, "menu,living-save", "-make-fixture", "100", "-near-morgoth",
        morgoth_defence=True,
    )
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 100:
        raise ValueError("Morgoth defence control did not create the depth-100 Mage save")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    name = "morgoth-displacement"
    paths = {name: {arm: output / arm for arm in ARMS}}
    outcomes = {name: {}}
    scores = {}
    for arm, directory in paths[name].items():
        result = run_fixture(
            builds[arm], directory, "off" if arm == "native" else arm, 5000,
            "menu,keep-load-rng,save=final.save,key-limit=8", "-exact-turns",
            save_root=origin, morgoth_defence=True,
        )
        stderr = (directory / "stderr.log").read_bytes().splitlines()
        recorded = [line.split()[1:] for line in stderr if line.startswith(b"morgoth-defence-control-result: ")]
        affinity = [line.split()[1:] for line in stderr if line.startswith(b"missile-affinity-control-result: ")]
        if (result.get("loaded") is not True or result["loaded_turn"] != start["game_turns"]
                or result.get("exact_turns") is not True or result["stop_reason"] != "keys"
                or result["keys"] != 8
                or read_id(directory / "config.txt").get("save_sha256") != save_hash
                or len(recorded) != 1 or len(recorded[0]) != 3):
            raise ValueError(f"{arm}: expected one simulation of each Morgoth defence and Door Creation")
        if len(affinity) != 1 or len(affinity[0]) != 2 or any(int(value) <= 1 for value in affinity[0]):
            raise ValueError(f"{arm}: expected one applicable brand and slay")
        scores[arm] = tuple(map(int, recorded[0] + affinity[0]))
        outcomes[name][arm] = "completion"
    if len(set(scores.values())) != 1:
        raise ValueError(f"Morgoth defence scores differ across arms: {scores}")
    (output / "morgoth-defence-scores.json").write_text(json.dumps(scores, sort_keys=True) + "\n")
    return comparison(paths, builds, diff, output, outcomes, len(ARMS),
                      ("morgoth_defence_check", "morgoth_teleport_score", "morgoth_banishment_weight",
                       "defensive_door_penalty", "missile_affinity"))
