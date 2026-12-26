#!/usr/bin/env python3
"""The patched-build lane of the Track O gate (O10, #418).

The other lanes build both arms with harness/vanilla/check.sh, which plays the
vanilla build (`--features vanilla-angband`, pristine upstream Angband). This
lane builds them the way releases are built, with `BORG_IMPL=rust
harness/build.sh` on the vendored engine, so it plays the default (patched)
Borg. It runs one of the patched suites in each arm and requires harness/diff
to find every run identical on keys, messages, state, and summary fields
including the Borg and game RNGs.

    patched.py DONOR_SRC CANDIDATE_SRC OUTPUT --suite smoke|full|options
    patched.py DONOR_SRC CANDIDATE_SRC OUTPUT --negative-control

DONOR_SRC is a clean checkout of the frozen patched donor (PATCHED_DONOR), and
CANDIDATE_SRC a clean checkout of the candidate. The negative control changes
one key the candidate hands the game (check.inject_key_change), rebuilds it,
and passes only if the comparison on smoke fails with a run that differs.
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check import inject_key_change  # noqa: E402

PATCHED_DONOR = "2505941e18a5b1fe0079eb5567d1682ac78f8000"
SUITES = ("smoke", "full", "options")
IDENTICAL = re.compile(r"^(\d+)/(\d+) runs identical", re.M)


def git(cwd, *args):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def env():
    return {**os.environ, "BORG_IMPL": "rust"}


def build(src, log):
    """Build src's default Rust harness binary; return its BUILD_ID fields."""
    with open(log, "w") as out:
        subprocess.run([src / "harness/build.sh"], cwd=src, env=env(), stdout=out,
                       stderr=subprocess.STDOUT, check=True)
    fields = dict(line.split("=", 1) for line in (src / "build/rust/BUILD_ID").read_text().splitlines()
                  if "=" in line)
    if fields.get("impl") != "rust":
        raise ValueError(f"{src}: the build is not the Rust Borg")
    return fields


def run_suite(src, suite, out, log):
    with open(log, "w") as stream:
        result = subprocess.run([src / "harness/suite.sh", suite, out], cwd=src, env=env(),
                                stdout=stream, stderr=subprocess.STDOUT)
    if result.returncode != 0:
        raise ValueError(f"{src}: suite {suite} did not complete (exit {result.returncode}); see {log}")


def compare(candidate, suite, donor_out, candidate_out, report):
    """harness/diff of the two arms; (passed, identical, total)."""
    result = subprocess.run([candidate / "harness/diff", "--suite", suite, "--expect-impl", "rust",
                             donor_out, candidate_out], cwd=candidate, env=env(),
                            capture_output=True, text=True)
    report.write_text(result.stdout + result.stderr)
    m = IDENTICAL.search(result.stdout + result.stderr)
    identical, total = (int(m.group(1)), int(m.group(2))) if m else (None, None)
    return result.returncode == 0, identical, total


def arms(donor, candidate, output, suite):
    """Build both arms, run the suite in each, compare; the receipt."""
    if git(donor, "rev-parse", "HEAD") != PATCHED_DONOR:
        raise ValueError(f"{donor}: expected the frozen patched donor {PATCHED_DONOR}")
    builds = {}
    for name, src in (("donor", donor), ("candidate", candidate)):
        builds[name] = build(src, output / f"build-{name}.log")
        run_suite(src, suite, output / f"{name}-{suite}", output / f"suite-{name}-{suite}.log")
    passed, identical, total = compare(candidate, suite, output / f"donor-{suite}",
                                       output / f"candidate-{suite}", output / f"diff-{suite}.txt")
    return {"suite": suite, "passed": passed, "identical": identical, "total": total,
            "donor": builds["donor"], "candidate": builds["candidate"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("donor", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("output", type=Path)
    lane = parser.add_mutually_exclusive_group(required=True)
    lane.add_argument("--suite", choices=SUITES)
    lane.add_argument("--negative-control", action="store_true")
    args = parser.parse_args()
    donor, candidate, output = args.donor.resolve(), args.candidate.resolve(), args.output.resolve()
    output.mkdir(parents=True)
    for src in (donor, candidate):
        if git(src, "status", "--porcelain"):
            raise ValueError(f"{src}: expected a clean checkout")

    if args.negative_control:
        inject_key_change(candidate)
        (output / "fixture.patch").write_text(git(candidate, "diff", "--binary", "HEAD") + "\n")
        receipt = arms(donor, candidate, output, "smoke")
        caught = not receipt["passed"] and receipt["identical"] is not None \
            and receipt["identical"] < receipt["total"]
        receipt["negative_control"] = {"gate_passed": receipt["passed"], "caught": caught}
        (output / "patched-negative.json").write_text(json.dumps(receipt, indent=2) + "\n")
        print(f"patched negative control: gate {'failed (right)' if caught else 'PASSED or broke (wrong)'}; "
              f"{receipt['identical']}/{receipt['total']} runs identical")
        return 0 if caught else 1

    receipt = arms(donor, candidate, output, args.suite)
    (output / f"patched-{args.suite}.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"patched {args.suite}: {receipt['identical']}/{receipt['total']} runs identical; "
          f"gate {'passed' if receipt['passed'] else 'FAILED'}")
    return 0 if receipt["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
