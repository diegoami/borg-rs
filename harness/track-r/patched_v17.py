#!/usr/bin/env python3
"""Verify the patched-v17 build identities, run configuration and receipts."""

import argparse
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
from pathlib import Path

from check import Build, ROOT, STREAMS, ZOO_SUITES, effect_receipt, git, read_id, receipt, sha, zoo


def manifest(directory):
    return dict(
        line.split("=", 1)
        for line in (directory / "manifest").read_text().splitlines()
    )


def verify(output, donor_commit, candidate_commit):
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
            if role == "candidate" and data["build_id_rust_profile"] != "patched-v17":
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
                if not audit.exists():
                    continue
            calls = receipt(audit, "full")
            if not any(calls.values()):
                raise ValueError(f"{suite}/{case} did not reach typed policy")
            effect_receipt(run / "track-r-effects.jsonl", calls)
            observed += 1
        print(f"{suite}: verified {expected_count} configurations and {observed} typed receipts")


def verify_zoo(output, donor_source, checkout, donor_commit, candidate_commit):
    config = donor_source / "harness/borg.txt"
    builds = {}
    for role, source, directory, commit in [
        ("native", donor_source, "rust", donor_commit),
        ("full", ROOT, "rust-v17", candidate_commit),
    ]:
        build_dir = source / "build" / directory
        build_id = read_id(build_dir / "BUILD_ID")
        binary = build_dir / "game/angband"
        if (git(source, "rev-parse", "HEAD") != commit
                or build_id["git_rev"] != commit
                or build_id["binary_sha256"] != sha(binary)):
            raise ValueError(f"{role}: Zoo binary does not match the selected source")
        builds[role] = Build(source, binary, config, {"port_commit": commit}, build_id)

    loader = SourceFileLoader("borg_diff", str(ROOT / "harness/diff"))
    diff = module_from_spec(spec_from_loader(loader.name, loader))
    loader.exec_module(diff)
    failures = []
    for suite in ZOO_SUITES:
        paths, outcomes, planned = zoo(builds, output / suite, 3, checkout, suite)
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
        print(f"{suite}: {sum(row['matches'] for row in report.values())}/18 patched-v17 Zoo pairs matched")
    if failures:
        raise ValueError(f"{len(failures)} patched-v17 Zoo pairs differed: {failures}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("donor")
    parser.add_argument("candidate")
    parser.add_argument("--zoo-checkout", type=Path)
    parser.add_argument("--donor-source", type=Path)
    args = parser.parse_args()
    if args.zoo_checkout:
        if args.donor_source is None:
            parser.error("--zoo-checkout requires --donor-source")
        verify_zoo(args.output, args.donor_source, args.zoo_checkout, args.donor, args.candidate)
    else:
        verify(args.output, args.donor, args.candidate)
