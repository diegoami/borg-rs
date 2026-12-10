#!/usr/bin/env python3
"""Gate a successful vault excavation on matched, instrumented vanilla stages.

Copied by hand from Track R's harness/track-r/vault.py and reduced to the
donor and candidate arms. The test-only Rust entry is inserted at the top of
borg_think_dungeon; RUST_FIXTURE[arm] may diverge for the candidate if Track
O changes the code the fixture calls, never for the donor."""

import json
import subprocess

from check import ARMS, comparison, rebuild, run_env, sha, read_id


RUST_ENTRY = '''
    if std::env::var_os("BORG_TRACK_O_VAULT_FIXTURE").is_some() && st.borg.tr(BI_CDEPTH) != 0 {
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
'''
# O7: the level size is one of the live game values (`st.game`).
# O8, O7: the dungeon think is given the generator and the screen.
TRACK_O_FIXTURE = ('pub fn borg_think_dungeon(st: &mut BorgState, rng: &mut dyn crate::rng::Draw, screen: &mut dyn crate::screen::Screen) -> bool {',
                   RUST_ENTRY.replace("engine::cave_size()", "st.game.cave_size()"))
# #466: the cave grid takes a `loc` (the grid pair measure).
LOC_FIXTURE = (TRACK_O_FIXTURE[0], TRACK_O_FIXTURE[1]
               .replace("grid_mut(x, origin.y)", "grid_mut(crate::headers::z_type_h::loc { x, y: origin.y })")
               .replace("grid_mut(x, y)", "grid_mut(crate::headers::z_type_h::loc { x, y })"))
# Track O2's donor since #489 (efb6a2d0, main after #488, #498, #500 and #505) holds #466, so both
# arms take the `loc` fixture. Its first donor (985f99a7, Track O's final
# code) took TRACK_O_FIXTURE; Track O's own donor (a4ccd0db) took
# ('pub fn borg_think_dungeon(st: &mut BorgState) -> bool {', RUST_ENTRY).
RUST_FIXTURE = {"donor": LOC_FIXTURE, "candidate": LOC_FIXTURE}


def install_fixture(root, arm):
    # The donor and candidate receive the same test-only setup and one-shot
    # entry into borg_excavate_vault. Both execute their own spell and key path.
    p = root / "angband/src/main-borgh.c"
    s = p.read_text()
    if '#include "cave.h"' not in s:
        s = s.replace('#include "angband.h"', '#include "angband.h"\n#include "cave.h"', 1)
    anchor = '\t/* Sauron must be dead for the depth-100 quest to be reachable. */'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, '''    if (getenv("BORG_TRACK_O_VAULT_FIXTURE")) {
        int book_index, spell_index;
        bool learned = false;
        for (book_index = 0; book_index < player->class->magic.num_books; ++book_index) {
            const struct class_book *book = &player->class->magic.books[book_index];
            for (spell_index = 0; spell_index < book->num_spells; ++spell_index) {
                const struct class_spell *spell = &book->spells[spell_index];
                if (streq(spell->name, "Turn Stone to Mud")) {
                    struct object *book_object = object_new();
                    object_prep(book_object, lookup_kind(book->tval, book->sval), 1, MINIMISE);
                    fixture_carry(book_object, false);
                    player->spell_flags[spell->sidx] |= PY_SPELL_LEARNED;
                    learned = true;
                }
            }
        }
        if (!learned) quit("vault control requires a class that learns Turn Stone to Mud");
    }
''' + anchor)
    anchor = '\ton_new_level();\n\tif (opt_near_morgoth) {'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, '''\ton_new_level();
    if (getenv("BORG_TRACK_O_VAULT_FIXTURE")) {
        struct loc wall = player->grid;
        struct loc boundary;
        wall.x += wall.x < cave->width - 2 ? 1 : -1;
        boundary = wall;
        boundary.y += boundary.y < cave->height - 2 ? 1 : -1;
        square_set_feat(cave, wall, FEAT_GRANITE);
        square_set_feat(cave, boundary, FEAT_PERM);
    }
\tif (opt_near_morgoth) {''')
    p.write_text(s)

    p = root / "borg-rs/src/borg_think_dungeon.rs"
    s = p.read_text()
    anchor, entry = RUST_FIXTURE[arm]
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, anchor + entry)
    p.write_text(s)


def run_fixture(build, output, turns, flags, *options, save_root=None):
    env = run_env(build, BORG_TRACK_O_VAULT_FIXTURE="1")
    if save_root:
        env["SAVE_ROOT"] = str(save_root)
    subprocess.run([build.source / "harness/run.sh", output, "721", "0", "2",
                    str(turns), flags, "--", *options], env=env, check=True)
    process = json.loads((output / "process.json").read_text())
    binary_sha = build.build_id["binary_sha256"]
    if (process["exit_code"] != 0
            or process["executable_sha256_before"] != binary_sha
            or process["executable_sha256_after"] != binary_sha):
        raise ValueError(f"{output}: replay did not use the verified fixture executable")
    return json.loads((output / "summary.json").read_text())


def vault_control(builds, output, diff):
    builds = {arm: rebuild(builds[arm], output / f"{arm}-build", lambda root, arm=arm: install_fixture(root, arm))
              for arm in ARMS}
    origin = output / "origin"
    start = run_fixture(builds["donor"], origin, 1000, "menu,living-save", "-make-fixture", "65")
    if start["stop_reason"] != "fixture" or start["dead"] or start["depth"] != 65:
        raise ValueError("vault control did not create its living depth-65 fixture")
    save_hash = sha(origin / "final.save")
    (origin / "save-sha256.txt").write_text(save_hash + "\n")

    label = "vault-druid-721"
    paths = {label: {arm: output / arm for arm in ARMS}}
    outcomes = {label: {}}
    for arm, directory in paths[label].items():
        result = run_fixture(
            builds[arm], directory, 5000,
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
    return comparison(paths, builds, diff, output, outcomes, len(ARMS))
