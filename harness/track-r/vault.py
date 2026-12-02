#!/usr/bin/env python3
"""Gate a successful vault excavation on matched, instrumented vanilla stages."""

from dataclasses import replace
import json
import os
import subprocess

from check import ARMS, Build, comparison, git, read_id, sha


def install_fixture(root):
    # The donor and candidate receive the same test-only setup and one-shot
    # entry into borg_excavate_vault. Both execute their own spell and key path.
    p = root / "angband/src/main-borgh.c"
    s = p.read_text()
    if '#include "cave.h"' not in s:
        s = s.replace('#include "angband.h"', '#include "angband.h"\n#include "cave.h"', 1)
    anchor = '\t/* Sauron must be dead for the depth-100 quest to be reachable. */'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, '''    if (getenv("BORG_TRACK_R_VAULT_FIXTURE")) {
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
    p.write_text(s)

    p = root / "borg-rs/src/borg_think_dungeon.rs"
    s = p.read_text()
    anchor = 'pub fn borg_think_dungeon(st: &mut BorgState) -> bool {'
    if s.count(anchor) != 1:
        raise ValueError(f"{p}: missing or ambiguous fixture insertion point")
    s = s.replace(anchor, anchor + '''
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


def instrument(build, output):
    # Run after the ordinary lanes. Keep their original identities and retain
    # the complete test-only diff and the rebuilt executable's identity here.
    output.mkdir()
    if git(build.source, "status", "--porcelain"):
        raise ValueError(f"{build.source}: expected a clean vanilla stage")
    install_fixture(build.source)
    patch = git(build.source, "diff", "--binary", "HEAD")
    (output / "fixture.patch").write_text(patch + "\n")
    (output / "baseline.json").write_text(json.dumps(build.build_id, indent=2) + "\n")
    env = {**os.environ, "BORG_IMPL": "rust", "BORG_RECORDING": "0"}
    subprocess.run([build.source / "harness/build.sh"], env=env, check=True)
    identity = read_id(build.source / "build/rust/BUILD_ID")
    if (identity["impl"] != "rust"
            or identity["git_rev"] != build.build_id["git_rev"]
            or identity["binary_sha256"] != sha(build.binary)):
        raise ValueError(f"{build.source}: rebuilt fixture identity is wrong")
    identity.update(build.identity, fixture_sha256=sha(output / "fixture.patch"))
    (output / "build.json").write_text(json.dumps(identity, indent=2) + "\n")
    return replace(build, build_id=identity)


def run_fixture(build, output, mode, turns, flags, *options, save_root=None):
    env = {
        "PATH": os.environ["PATH"], "BORG_IMPL": "rust", "BORG_SHADOW": mode,
        "BORG_TRACK_R_VAULT_FIXTURE": "1", "RUN_TIMEOUT_SECONDS": "120",
        "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
    }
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
    native = instrument(builds["native"], output / "donor-build")
    candidate = instrument(builds["check"], output / "candidate-build")
    builds = {"native": native, "check": candidate, "switch": candidate}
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
    return comparison(paths, builds, diff, output, outcomes, len(ARMS), ("excavation_plan",))
