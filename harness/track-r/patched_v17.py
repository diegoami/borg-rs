#!/usr/bin/env python3
"""Verify the patched-v17 build identities, run configuration and receipts."""

import argparse
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
import os
from pathlib import Path
import subprocess

from check import Build, ROOT, STREAMS, ZOO_SUITES, effect_receipt, git, read_id, receipt, sha, zoo


# These policies cover the adapters changed in 0152–0154. Branch-specific
# behavior is also checked separately, since receipts only count calls.
REQUIRED_FIXED_ENTRIES = frozenset({
    "activation_match", "device_failure", "melee_damage", "reactive_speed_projection",
    "swap_value", "threat_speed", "weapon_power",
})
REQUIRED_ZOO_ENTRIES = REQUIRED_FIXED_ENTRIES - {"device_failure"}


def require_entries(label, observed, required):
    missing = required - observed
    if missing:
        raise ValueError(f"{label} did not reach typed policies: {', '.join(sorted(missing))}")
    print(f"{label}: reached all {len(required)} required typed policies")


def manifest(directory):
    return dict(
        line.split("=", 1)
        for line in (directory / "manifest").read_text().splitlines()
    )


def load_diff():
    loader = SourceFileLoader("borg_diff", str(ROOT / "harness/diff"))
    diff = module_from_spec(spec_from_loader(loader.name, loader))
    loader.exec_module(diff)
    return diff


def verify_failed_repeat(run):
    keys = [int(row.split()[2], 16) for row in (run / "keys.log").read_text().splitlines()]
    failures = set()
    cancellations = set()
    for line in (run / "messages.log").read_bytes().splitlines():
        count, _turn, _type, message = line.split(b" ", 3)
        if message == b"# Normal failure.":
            failures.add(int(count))
        elif message == b"Cancelled.":
            cancellations.add(int(count))
    if not any(count + 1 in cancellations and keys[count:count + 2] == [0xE000, ord(" ")]
               for count in failures):
        raise ValueError(f"{run}: no parsed repeat failure followed by Escape, Cancelled, and Space")


def verify_sprint_expiry(run):
    def timed_effects(row):
        return {int(effect.split(":", 1)[0]) for effect in row.split()[9][1:].split(",")
                if ":" in effect}

    # Indices in angband/src/list-player-timed.h.
    sprint, slow = 29, 1
    relevant = {sprint, slow}
    states = (timed_effects(row) & relevant for row in (run / "state.log").read_text().splitlines())
    for expected, label in [({sprint}, "sprint"), ({slow}, "sprint penalty"), (set(), "penalty expiry")]:
        if not any(flags == expected for flags in states):
            raise ValueError(f"{run}: did not observe {label}")
    messages = (run / "messages.log").read_bytes()
    sprint_end = messages.find(b"You suddenly stop sprinting.")
    slow_start = messages.find(b"You feel yourself moving slower!")
    slow_end = messages.find(b"You feel yourself speed up.")
    if not 0 <= sprint_end < slow_start < slow_end:
        raise ValueError(f"{run}: missing the ordered sprint expiry and slowness messages")


def verify(output, donor_commit, candidate_commit, profile="patched-v17"):
    reached = set()
    for suite, expected_count in [("smoke", 3), ("full", 45), ("options", 24)]:
        root = output / suite
        native = manifest(root / "rust")
        for role, impl, commit in [
            ("c", "c", donor_commit),
            ("rust", "rust", donor_commit),
            ("candidate", "rust", candidate_commit),
        ]:
            data = manifest(root / role)
            for key, expected in {
                "suite": suite,
                "binary_impl": impl,
                "build_check": "ok",
                "build_id_git_rev": commit,
                "build_id_inputs_dirty": "no",
                "git_rev": commit,
                "git_dirty": "no",
                "overrides": "none",
            }.items():
                if data[key] != expected:
                    raise ValueError(f"{suite}/{role} has {key}={data[key]!r}, expected {expected!r}")
            config = {
                key: value for key, value in data.items() if key.startswith("run_config.")
            }
            if len(config) != expected_count or "missing" in config.values():
                raise ValueError(f"{suite}/{role} has incomplete run configuration")
            for key in ("suite_sha256", "borg_txt_sha256", *config):
                if data[key] != native[key]:
                    raise ValueError(f"{suite}/{role} differs from the Rust donor at {key}")
            if role == "candidate" and data["build_id_rust_profile"] != profile:
                raise ValueError(f"{suite}/{role} was built with the wrong profile")

        observed = 0
        for key in config:
            case = key.removeprefix("run_config.")
            run = root / "candidate" / case
            audit = run / "track-r.json"
            if suite == "options" and case == "opt-scum-done-mage":
                summary = json.loads((run / "summary.json").read_text())
                messages = (run / "messages.log").read_bytes()
                if (summary["stop_reason"] != "borg_stopped"
                        or summary["borg_decisions"] != 0
                        or summary["player_turns"] != 0
                        or messages.count(b"# Aborting (Money Scum complete.).") != 1):
                    raise ValueError(f"{suite}/{case} did not stop before the first decision")
                if audit.exists():
                    calls = receipt(audit, "full")
                    if any(calls.values()):
                        raise ValueError(f"{suite}/{case} recorded policy calls before its stop")
                    if (run / "track-r-effects.jsonl").exists():
                        effect_receipt(run / "track-r-effects.jsonl", calls)
                continue
            calls = receipt(audit, "full")
            if not any(calls.values()):
                raise ValueError(f"{suite}/{case} did not reach typed policy")
            effect_receipt(run / "track-r-effects.jsonl", calls)
            reached.update(entry for entry, count in calls.items() if count)
            observed += 1
        print(f"{suite}: verified {expected_count} configurations and {observed} typed receipts")
    require_entries(f"{profile} fixed suites", reached, REQUIRED_FIXED_ENTRIES)
    verify_failed_repeat(output / "smoke/candidate/smoke-warrior-1")
    print("smoke-warrior-1: verified repeat cancellation and dismissal")


def load_builds(donor_source, donor_commit, candidate_commit, profile="patched-v17"):
    builds = {}
    for role, source, directory, commit in [
        ("native", donor_source, "rust", donor_commit),
        ("full", ROOT, "rust", candidate_commit),
    ]:
        build_dir = source / "build" / directory
        build_id = read_id(build_dir / "BUILD_ID")
        binary = build_dir / "game/angband"
        if (git(source, "rev-parse", "HEAD") != commit
                or build_id["git_rev"] != commit
                or build_id["binary_sha256"] != sha(binary)):
            raise ValueError(f"{role}: binary does not match the selected source")
        config = source / "harness" / ("borg.txt" if role == "native" else "borg-patched-v17.txt")
        builds[role] = Build(source, binary, config, {"port_commit": commit}, build_id)
    if builds["full"].build_id["rust_profile"] != profile:
        raise ValueError(f"candidate is missing the {profile} build profile")
    return builds


def verify_zoo(output, donor_source, checkout, donor_commit, candidate_commit, profile="patched-v17"):
    builds = load_builds(donor_source, donor_commit, candidate_commit, profile)
    diff = load_diff()
    failures = []
    reached = set()
    for suite in ZOO_SUITES:
        paths, outcomes, planned = zoo(builds, output / suite, 3, checkout, suite, arms=("native", "full"))
        if len(paths) != 18 or planned != 36:
            raise ValueError(f"{suite}: expected 18 paired starts, got {len(paths)}")
        report = {}
        for case, dirs in sorted(paths.items()):
            native, full = dirs["native"], dirs["full"]
            matching_streams = diff.compare_run(case, str(native), str(full))
            matching_config = sha(native / "user/borg.txt") == sha(full / "user/borg.txt")
            result = outcomes[case]
            valid_outcome = result.get("native") in ("turn_cap", "death", "completion")
            valid_outcome = valid_outcome and result.get("native") == result.get("full")
            calls = receipt(full / "track-r.json", "full")
            effects = effect_receipt(full / "track-r-effects.jsonl", calls)
            reached.update(entry for entry, count in calls.items() if count)
            report[case] = {
                "matches": matching_streams and matching_config and valid_outcome and any(calls.values()),
                "outcomes": outcomes[case],
                "configuration_sha256": sha(full / "user/borg.txt"),
                "streams": {arm: {file: sha(path / file) for file in STREAMS} for arm, path in dirs.items()},
                "effects_sha256": sha(full / "track-r-effects.jsonl"),
                "effects": effects["counts"],
                "policy_calls": calls,
            }
            if not report[case]["matches"]:
                failures.append(case)
        (output / suite / "comparison.json").write_text(json.dumps(report, indent=2) + "\n")
        print(f"{suite}: {sum(row['matches'] for row in report.values())}/18 {profile} Zoo pairs matched")
    if failures:
        raise ValueError(f"{len(failures)} {profile} Zoo pairs differed: {failures}")
    require_entries(f"{profile} Zoo suites", reached, REQUIRED_ZOO_ENTRIES)


def verify_recall(output, donor_source, donor_commit, candidate_commit, profile="patched-v17"):
    builds = load_builds(donor_source, donor_commit, candidate_commit, profile)
    diff = load_diff()
    fixtures = output / "saves"
    fixtures.mkdir(parents=True)
    env = {
        **os.environ,
        "BORGH_DATA_ROOT": str(ROOT / "angband/lib"),
        "BORG_CONFIG_FILE": str(builds["full"].config),
        "RUN_TIMEOUT_SECONDS": "120",
        "SAVE_ROOT": str(fixtures),
    }

    def run(out, binary, impl, turns, flags, extra=(), **override):
        executable = sha(binary)
        subprocess.run(
            [ROOT / "harness/run.sh", out, "721", "0", "0", str(turns), flags, "--", *extra],
            env=dict(env, ANGBAND_BIN=str(binary), BORG_IMPL=impl, **override), check=True,
        )
        process = json.loads((out / "process.json").read_text())
        if (process["exit_code"] != 0
                or process["executable_sha256_before"] != executable
                or process["executable_sha256_after"] != executable):
            raise ValueError(f"{out}: fixture used an unverified binary")
        return json.loads((out / "summary.json").read_text())

    for case, affliction in [("healthy", None), ("poisoned", 7), ("cut", 8), ("sprint", None)]:
        save = fixtures / f"{case}.save"
        fixture_settings = (
            {"BORGH_TRACK_R_V17_SPRINT_FIXTURE": "1"} if case == "sprint"
            else {"BORGH_TRACK_R_V17_RECALL_FIXTURE": case}
        )
        fixture = run(
            output / case / "generator", ROOT / "build/c/game/angband", "c", 1_000, "menu",
            ("-make-fixture", "5", "-save-on-stop", str(save)),
            **fixture_settings,
        )
        if fixture["stop_reason"] != "fixture" or not save.is_file():
            raise ValueError(f"{case}: recall fixture save was not created")
        native = output / case / "native"
        full = output / case / "full"
        turns = fixture["game_turns"] + (2_000 if case == "sprint" else 300)
        key_limit = 1_200 if case == "sprint" else 40
        flags = f"menu,save={save.name},key-limit={key_limit}"
        run(native, builds["native"].binary, "rust", turns, flags)
        run(full, builds["full"].binary, "rust", turns, flags, BORG_SHADOW="full")
        if not diff.compare_run(case, str(native), str(full)):
            raise ValueError(f"{case}: saved replay differs from the Rust donor")
        if sha(native / "config.txt") != sha(full / "config.txt"):
            raise ValueError(f"{case}: replay configuration differs from the Rust donor")
        calls = receipt(full / "track-r.json", "full")
        if case == "sprint":
            if calls["weapon_power"] == 0:
                raise ValueError("sprint: no weapon scoring with the equipped fixture")
            verify_sprint_expiry(full)
            print(f"Sprint fixture matched the donor, save sha256 {sha(save)}", flush=True)
            continue
        if calls["caution_lifecycle_check"] == 0:
            raise ValueError(f"{case}: no caution lifecycle decision")
        messages = (full / "messages.log").read_bytes().splitlines()
        rests = [int(row.split()[0]) for row in messages if b"# Resting for Recall." in row]
        key_codes = [
            int(row.split()[2], 16) for row in (full / "keys.log").read_text().splitlines()
        ]
        if affliction is None:
            if not rests:
                raise ValueError("healthy: the Borg never reached recall rest")
            start = rests[0]
            commands = key_codes[start:start + 5]
            if commands != [ord("R"), ord("5"), ord("0"), ord("0"), 0x9C]:
                raise ValueError(f"healthy: incorrect recall rest keys {commands}")
        else:
            state = (full / "state.log").read_text().splitlines()
            afflicted = [
                any(timed.startswith(f"{affliction}:") for timed in row.split()[9][1:].split(","))
                for row in state
            ]
            if not any(afflicted):
                raise ValueError(f"{case}: replay did not observe the timed affliction")
            if any(start >= len(afflicted) or afflicted[start] for start in rests):
                raise ValueError(f"{case}: the Borg attempted recall rest while afflicted")
        if case == "cut":
            prefix = [ord("0"), ord("1"), 0x9C, ord("A")]
            if not any(key_codes[i:i + 4] == prefix for i in range(len(key_codes) - 4)):
                raise ValueError("cut: the cure did not exercise the activation repeat prefix")
        print(f"Recall fixture {case} matched the donor, save sha256 {sha(save)}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("donor")
    parser.add_argument("candidate")
    parser.add_argument("--candidate-profile", choices=("patched-v17", "patched-v19"), default="patched-v17")
    parser.add_argument("--zoo-checkout", type=Path)
    parser.add_argument("--donor-source", type=Path)
    parser.add_argument("--recall-fixtures", action="store_true")
    args = parser.parse_args()
    if args.zoo_checkout:
        if args.donor_source is None:
            parser.error("--zoo-checkout requires --donor-source")
        verify_zoo(args.output, args.donor_source, args.zoo_checkout, args.donor, args.candidate, args.candidate_profile)
    elif args.recall_fixtures:
        if args.donor_source is None:
            parser.error("--recall-fixtures requires --donor-source")
        verify_recall(args.output, args.donor_source, args.donor, args.candidate, args.candidate_profile)
    else:
        verify(args.output, args.donor, args.candidate, args.candidate_profile)
