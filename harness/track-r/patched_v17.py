#!/usr/bin/env python3
"""Verify the patched-v17 build identities, run configuration and receipts."""

import json
from pathlib import Path
import sys

from check import receipt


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
            observed += 1
        print(f"{suite}: verified {expected_count} configurations and {observed} typed receipts")


if __name__ == "__main__":
    path, donor, candidate = sys.argv[1:]
    verify(Path(path), donor, candidate)
