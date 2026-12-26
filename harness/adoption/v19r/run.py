#!/usr/bin/env python3
"""Run engine-linked Rust carry scenarios against an isolated CMake build."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess


CASES = (
    "spider", "lizard", "orc", "bear", "ogre", "troll", "wolf", "quake",
    "speed-fast", "speed-sprint", "speed-terror", "speed-stone", "speed-slow",
    "speed-lasting", "speed-message",
)
CAVE_DEFECTS = set(CASES[:6])
SPEED_DEFECTS = set(CASES[8:13])
PHASE_CASES = ("phase-poor", "phase-rich", "phase-low", "phase-grown")
MORE_CASES = (
    "crush-ranged-band", "crush-melee-band", "crush-melee-late", "crush-melee-below",
    "crush-ranged-below", "crush-ranged-full", "crush-melee-full",
    "own-under", "own-elsewhere", "own-visible",
)
MORE_DEFECTS = {"crush-ranged-band", "crush-melee-band", "crush-melee-late", "own-under"}
MONSTER_CASES = ("monster-hasted-new", "monster-hasted-refresh", "monster-slowed",
                 "monster-offscreen", "monster-plain", "monster-expired")
MONSTER_DEFECTS = set(MONSTER_CASES[:4])
LIGHT_CASES = (
    "beam-rubble", "beam-open", "beam-wall", "room-lit", "room-dark", "room-corridor",
    "lantern-torchpref", "lantern-no-oil", "lantern-fueled", "lantern-oil", "lantern-torchonly",
)
LIGHT_DEFECTS = {"beam-rubble", "room-lit", "room-dark", "lantern-torchpref", "lantern-no-oil"}
RUBBLE_CASES = (
    "rubble-view", "rubble-project", "rubble-view-floor", "rubble-view-wall",
    "rubble-project-floor", "rubble-project-wall", "rubble-danger", "rubble-dangerat",
)
RUBBLE_DEFECTS = {"rubble-view", "rubble-project", "rubble-danger"}
REACTION_CASES = (
    "rest-adjacent", "rest-distant", "rest-asleep", "group-die", "group-dark",
    "group-derived", "group-stun", "group-unseen", "group-one",
)
REACTION_DEFECTS = {"rest-adjacent", "group-die", "group-dark", "group-derived", "group-stun", "group-unseen"}
VEIN_CASES = ("vein-mixed", "vein-magma", "vein-capable")
SIGHT_CASES = (
    "sight-sweep", "sight-gone", "sight-gone-torch", "sight-fail-dark", "sight-fail-lit", "sight-fail-off",
    "sight-torch", "sight-frontier", "sight-known",
)
CURSE_CASES = ("curse-weak", "curse-weak-clumsy", "curse-sickly", "curse-dull", "curse-plain")
WALK_CASES = ("walk-uneasy", "walk-refuge", "walk-safe", "walk-rod", "walk-hurt")
DIVE_CASES = ("dive-low-food", "dive-hungry", "dive-unprepared", "dive-fit", "dive-no-up", "dive-flee", "dive-scary", "dive-danger")
DESPERATE_CASES = ("desperate-up", "desperate-down", "desperate-later", "desperate-calm")
DARK_CASES = ("dark-vein", "dark-clean", "dark-rubble", "dark-mine", "dark-vault", "dark-vault-magma")
SALE_CASES = ("sale-sweep", "sale-inertia", "sale-dagger", "sale-spear")
SWAP_CASES = ("swap-loaded", "swap-stack", "swap-light")
SUITES = {
    "messages-speed": (CASES, CAVE_DEFECTS | SPEED_DEFECTS),
    "phase-door": (PHASE_CASES, {"phase-poor", "phase-low"}),
    "crush-own-grid": (MORE_CASES, MORE_DEFECTS),
    "monster-speed": (MONSTER_CASES, MONSTER_DEFECTS),
    "light": (LIGHT_CASES, LIGHT_DEFECTS),
    "rubble": (RUBBLE_CASES, RUBBLE_DEFECTS),
    "reactions": (REACTION_CASES, REACTION_DEFECTS),
    "veins": (VEIN_CASES, {"vein-mixed"}),
    "sight": (SIGHT_CASES, {"sight-sweep", "sight-gone", "sight-frontier"}),
    "curses": (CURSE_CASES, set(CURSE_CASES[:-1])),
    "rest-walk": (WALK_CASES, {"walk-uneasy", "walk-hurt"}),
    "stale-dive": (DIVE_CASES, set(DIVE_CASES[:3])),
    "desperate-stairs": (DESPERATE_CASES, set(DESPERATE_CASES[:2])),
    "dark-vein": (DARK_CASES, {"dark-vein", "dark-vault-magma"}),
    "sales": (SALE_CASES, {"sale-sweep"}),
    "swaps": (SWAP_CASES, set(SWAP_CASES[:2])),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--phase", choices=("before", "after"), required=True)
    parser.add_argument("--suite", choices=["all", *SUITES], default="all")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    build = args.build.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True)

    source = Path(__file__).with_name("probe.c")
    engine = root / "angband/src"
    objects = [
        str(obj)
        for library in ("OurCoreLib", "OurUnitTestLib")
        for obj in sorted((build / f"CMakeFiles/{library}.dir").rglob("*.o"))
    ]
    binary = output / "probe"
    selected = list(SUITES.values()) if args.suite == "all" else [SUITES[args.suite]]
    link = subprocess.run(
        ["cc", "-std=gnu99", "-DNDEBUG", "-DBORG_HARNESS",
         f"-I{engine}", f"-I{engine / 'tests'}", str(source),
         *objects, str(build / "cargo/release/libborg_rs.a"),
         "-lm", "-ldl", "-lpthread", "-o", str(binary)],
    )
    if link.returncode:
        return link.returncode
    shutil.copytree(root / "angband/lib", output / "lib")
    profile = output / "profile"
    profile.mkdir()
    shutil.copyfile(root / "harness/borg.txt", profile / "borg.txt")

    cases = [case for group, _ in selected for case in group]
    defects = set().union(*(expected for _, expected in selected))
    unexpected = []
    for case in cases:
        # The probe sets the engine's seeded harness calendar before birth.
        result = subprocess.run(
            [str(binary), "-v"], cwd=output,
            env=dict(os.environ, CARRY_CASE=case, CARRY_PROFILE=str(profile)),
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120,
        )
        (output / f"{case}.log").write_text(result.stdout)
        should_fail = args.phase == "before" and case in defects
        passed = result.returncode == 0 and "finished: 1/1 passed" in result.stdout
        failed_assertion = (
            result.returncode in (0, 1)
            and "finished: 0/1 passed" in result.stdout
            and "requirement '" in result.stdout
            and "SETUPFAIL" not in result.stdout
        )
        expected = failed_assertion if should_fail else passed
        print(f"{case}: {'PASS' if passed else 'FAIL'}{' (expected)' if expected else ' (unexpected)'}")
        if not expected:
            unexpected.append(case)

    print(f"{args.phase}: {len(cases)} cases, {len(unexpected)} unexpected")
    return bool(unexpected)


if __name__ == "__main__":
    raise SystemExit(main())
