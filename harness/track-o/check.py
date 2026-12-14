#!/usr/bin/env python3
"""Compare the frozen Track O Rust donor with a candidate: two arms, no shadow mode.

Reduced from Track R's driver (harness/track-r/check.py on feature/track-r,
copied by hand, never merged). The inputs are the same: smoke and the
targeted Mage start, the saved controls and deep fixtures, the opt-in
formula and money controls, the vault control and the Zoo classes-18 and
classes-18-300k suites at the pinned Zoo commit. Every cell must give the
donor and the candidate identical keys, messages, game state, final save
and deterministic summary fields, the same configuration and the same
outcome.

What was dropped from Track R's driver, because it reads the track_r
observer, which neither Track O arm has: the per-policy receipt
(track-r.json), the ordered effect log (track-r-effects.jsonl), the
per-entry coverage requirements, and the escape-stage requirements of the
targeted Mage start and seed 614 (their message requirements stay). The
`-borg-shadow` argument and BORG_SHADOW are not passed.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass, replace
import hashlib
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
# Track O2 (#425, #489): main after the promotion #488, which plays v17R
# (#467), #498, which keeps the vanilla build's dynamic formulas loading
# (#496), #500, which keeps the stock Borg's caution in the vanilla build
# (#497), and #505, which gates the remaining fixes the stock Borg lacks
# (#502). Track O2's first donor was 985f99a70ac2dcc9585912130bb2e4f35c0b9737,
# the promotion of Track O (#417); Track O's own was
# a4ccd0db06a35f680074a6a0218f1c5ab18285bf.
DONOR = "efb6a2d0c8d7839aada9dac740f1ae3fb820bae5"
ZOO = "207efe2eddf6ea6fb6bf487dd87f08333222d502"
ZOO_SUITES = ("classes-18", "classes-18-300k")
ARMS = ("donor", "candidate")
STREAMS = ("keys.log", "messages.log", "state.log", "summary.json")
PIN_FIELDS = ("parity_target", "upstream_commit", "upstream_borg_tree",
              "upstream_data_tree", "overlay_sha256")
OUTCOMES = ("turn_cap", "death", "completion")
# The negative control replaces the key the Borg hands the game at this
# position of the taken-key count with a different key, once.
NEGATIVE_KEY_INDEX = 200


def git(cwd, *args):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_id(path):
    return dict(line.split("=", 1) for line in path.read_text().splitlines() if "=" in line)


def run_env(build, **extra):
    return {"PATH": os.environ["PATH"], "BORG_IMPL": "rust",
            "BORGH_DATA_ROOT": str(build.source / "angband/lib"),
            "RUN_TIMEOUT_SECONDS": "120", **extra}


@dataclass(frozen=True)
class Build:
    source: Path
    binary: Path
    config: Path
    identity: dict
    build_id: dict

    @classmethod
    def load(cls, gate, commit):
        identity = read_id(gate / "identity")
        if identity.get("port_commit") != commit or identity.get("parity_target") != "vanilla":
            raise ValueError(f"{gate}: expected vanilla build at {commit}")
        source = gate / "source"
        binary = source / "build/rust/game/angband"
        build_id = read_id(source / "build/rust/BUILD_ID")
        config = source / "harness/borg.txt"
        if (build_id.get("impl") != "rust"
                or any(build_id.get(key) != value for key, value in identity.items())
                or build_id.get("binary_sha256") != sha(binary)):
            raise ValueError(f"{gate}: Rust binary does not match its build identity")
        source_hash = subprocess.check_output(
            [source / "harness/identity.sh", "source-hash", "rust"], text=True
        ).strip()
        if build_id.get("source_sha256") != source_hash:
            raise ValueError(f"{gate}: staged sources differ from the Rust build inputs")
        for tree, field in (("lib", "upstream_data_tree"), ("src/borg", "upstream_borg_tree")):
            if git(source, "rev-parse", f"HEAD:angband/{tree}") != identity[field]:
                raise ValueError(f"{gate}: staged {tree} does not match {field}")
        if sha(config) != sha(source / "angband/src/borg/borg.txt"):
            raise ValueError(f"{gate}: harness config differs from vanilla")
        return cls(source, binary, config, identity, build_id)


def ensure_comparable(donor, candidate):
    if any(donor.identity[key] != candidate.identity[key] for key in PIN_FIELDS):
        raise ValueError("the donor and candidate use different Angband inputs")
    if sha(donor.config) != sha(candidate.config):
        raise ValueError("the donor and candidate use different stock configuration")
    for tool in ("cc", "rustc"):
        if donor.build_id[tool] != candidate.build_id[tool]:
            raise ValueError(f"the donor and candidate use different {tool} versions")


def stop_outcome(summary):
    return {"turns": "turn_cap", "death": "death"}.get(summary.get("stop_reason"), "harness_failure")


def verified_process(directory, build):
    process = json.loads((directory / "process.json").read_text())
    binary = build.build_id["binary_sha256"]
    return (process.get("exit_code") == 0 and process.get("executable_sha256_before") == binary
            and process.get("executable_sha256_after") == binary)


def comparison(paths, builds, diff, output, outcomes, planned_cells, quiet=False):
    """Compare every start's two arms. Writes comparison.json; True if all match."""
    failures, pairs = [], []
    examined = set()
    for name, dirs in paths.items():
        row = {"start": name, "arms": {}, "match": False}
        if set(dirs) != set(ARMS):
            failures.append(f"{name}: expected both arms, got {', '.join(sorted(dirs))}")
        for arm, directory in dirs.items():
            examined.add(directory)
            try:
                outcome = outcomes[name][arm]
                if outcome not in OUTCOMES:
                    raise ValueError(f"unexpected outcome {outcome}")
                row["arms"][arm] = {
                    "outcome": outcome,
                    "sha256": {file: sha(directory / file) for file in STREAMS},
                    "config_sha256": sha(directory / "user/borg.txt"),
                }
            except (OSError, ValueError, KeyError, TypeError) as err:
                failures.append(f"{name} {arm}: {err}")
        base, candidate = row["arms"].get("donor"), row["arms"].get("candidate")
        if base and candidate:
            same_play = diff.compare_run(name, str(dirs["donor"]), str(dirs["candidate"]))
            row["same_play"] = same_play
            row["same_config"] = base["config_sha256"] == candidate["config_sha256"]
            row["same_outcome"] = base["outcome"] == candidate["outcome"]
            # The map the Borg dumps when it dies or cheats death
            dumps = [dirs[arm] / "archive/Borg.map" for arm in ARMS]
            present = [d.is_file() for d in dumps]
            row["same_map_dump"] = present[0] == present[1] and (
                not present[0] or dumps[0].read_bytes() == dumps[1].read_bytes())
            row["match"] = same_play and row["same_config"] and row["same_outcome"] and row["same_map_dump"]
            if not row["match"]:
                failures.append(f"{name}: gameplay, configuration or outcome differs")
        pairs.append(row)
    if len(examined) != planned_cells:
        failures.append(f"examined {len(examined)} distinct cells, expected {planned_cells}")
    report = {
        "schema": "borg-rs/track-o@1",
        "builds": {arm: builds[arm].build_id for arm in ARMS},
        "pairs": pairs, "failures": failures,
        "planned_cells": planned_cells, "examined_cells": len(examined),
    }
    (output / "comparison.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    if not quiet:
        for failure in failures:
            print(failure, file=sys.stderr)
    print(f"track-o: {sum(row['match'] for row in pairs)}/{len(pairs)} starts identical")
    return not failures


def mage_fallback_start(build, attempt, env, arm):
    result = subprocess.run([build.source / "harness/run.sh", attempt, "660", "0", "1", "85000",
                             "menu", "--", "-exact-turns"], env=env)
    if result.returncode != 0 or not verified_process(attempt, build):
        return "harness_failure"
    # The donor must reach the targeted escape; the candidate must match it.
    if arm == "donor" and b"# Danger Level 5.3" not in (attempt / "messages.log").read_bytes():
        raise ValueError("Human Mage seed 660 did not reach its danger-5.3 escape")
    return stop_outcome(json.loads((attempt / "summary.json").read_text()))


def smoke(builds, output, jobs):
    suite = builds["donor"].source / "harness/suites/smoke"
    names = [line.split()[0] for line in suite.read_text().splitlines()
             if line.strip() and not line.lstrip().startswith("#")]
    targeted = "targeted-mage-660"
    paths = {name: {arm: output / arm / name for arm in ARMS} for name in (*names, targeted)}
    outcomes = {name: {} for name in paths}
    for arm, build in builds.items():
        if sha(build.source / "harness/suites/smoke") != sha(suite):
            raise ValueError(f"{arm}: smoke suite differs from the donor's suite")
        env = run_env(build, JOBS=str(jobs))
        result = subprocess.run([build.source / "harness/suite.sh", "smoke", output / arm], env=env)
        manifest = output / arm / "manifest"
        verified = manifest.is_file() and read_id(manifest).get("binary_sha256") == build.build_id["binary_sha256"]
        for name in names:
            summary_path = paths[name][arm] / "summary.json"
            outcome = "harness_failure"
            if result.returncode == 0 and verified and summary_path.is_file():
                outcome = stop_outcome(json.loads(summary_path.read_text()))
            outcomes[name][arm] = outcome
        outcomes[targeted][arm] = mage_fallback_start(build, paths[targeted][arm], env, arm)
    return paths, outcomes, len(paths) * len(ARMS)


def saved_outcome(attempt, save_hash, origin_turn, binary_hash):
    summary = json.loads((attempt / "summary.json").read_text())
    process = json.loads((attempt / "process.json").read_text())
    if (read_id(attempt / "config.txt").get("save_sha256") != save_hash
            or process.get("exit_code") != 0
            or process.get("executable_sha256_before") != binary_hash
            or process.get("executable_sha256_after") != binary_hash
            or summary.get("loaded") is not True
            or summary.get("loaded_turn") != origin_turn
            or summary.get("exact_turns") is not True):
        return "harness_failure"
    return stop_outcome(summary)


def dump_contains(directory, needle):
    """Whether the run in `directory` dumped its map (`archive/Borg.map`)
    and the dump contains `needle`."""
    dump = directory / "archive/Borg.map"
    return dump.is_file() and needle in dump.read_bytes()


def configured_controls(builds, output, jobs, cases, flags, required_message=None, contrast_flags=None,
                        record_env=None, required_dump=None):
    """Fresh starts with opt-in settings. The donor must reach the opt-in path.

    The evidence is a message the opt-in path emits, or, where it emits none,
    a donor run of the same start without the setting that plays other keys.
    With `record_env`, that environment variable names a record file next to
    each run; the donor's must not be empty and the candidate's must be the
    same bytes. With `required_dump`, the donor's map dump
    (`archive/Borg.map`) must exist and contain it (the comparison then
    checks that the candidate's dump is the same bytes).
    """
    paths = {name: {arm: output / arm / name for arm in ARMS} for name in cases}
    outcomes = {name: {} for name in paths}

    def record(name, arm):
        return output / arm / f"{name}.record"

    def run(name, arm):
        build = builds[arm]
        directory = paths[name][arm]
        extra = {}
        if record_env is not None:
            directory.parent.mkdir(parents=True, exist_ok=True)
            extra[record_env] = str(record(name, arm))
        result = subprocess.run([build.source / "harness/run.sh", directory,
                                 *map(str, cases[name]), flags], env=run_env(build, **extra))
        if result.returncode or not verified_process(directory, build):
            return name, arm, "harness_failure"
        return name, arm, stop_outcome(json.loads((directory / "summary.json").read_text()))

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        futures = [pool.submit(run, name, arm) for name in paths for arm in ARMS]
        for future in as_completed(futures):
            name, arm, outcome = future.result()
            outcomes[name][arm] = outcome
    if contrast_flags is not None:
        donor = builds["donor"]
        differs = []
        for name in cases:
            directory = output / "contrast" / name
            subprocess.run([donor.source / "harness/run.sh", directory, *map(str, cases[name]),
                            contrast_flags], env=run_env(donor), check=True)
            if (directory / "keys.log").read_bytes() != (paths[name]["donor"] / "keys.log").read_bytes():
                differs.append(name)
        if not differs:
            raise ValueError(f"the opt-in setting ({flags}) changed no donor key: the control is empty")
    if record_env is not None:
        written = [name for name in cases if record(name, "donor").is_file() and record(name, "donor").stat().st_size]
        if not written:
            raise ValueError(f"no donor control wrote a {record_env} record")
        for name in cases:
            donor_bytes = record(name, "donor").read_bytes() if record(name, "donor").is_file() else b""
            candidate_bytes = record(name, "candidate").read_bytes() if record(name, "candidate").is_file() else b""
            if donor_bytes != candidate_bytes:
                print(f"== {name}: {record_env} record DIFFERS ({len(donor_bytes)} vs {len(candidate_bytes)} bytes)")
                outcomes[name]["candidate"] = "record_differs"
            else:
                print(f"{name}: {record_env} record identical ({len(donor_bytes)} bytes)")
    if required_message is not None:
        reached = [name for name in cases if outcomes[name]["donor"] != "harness_failure"
                   and required_message in (paths[name]["donor"] / "messages.log").read_bytes()]
        if not reached:
            raise ValueError(f"no donor control emitted {required_message!r}")
    if required_dump is not None:
        for name in cases:
            if not dump_contains(paths[name]["donor"], required_dump):
                raise ValueError(f"{name}: the donor's map dump is missing or lacks {required_dump!r}")
    return paths, outcomes, len(paths) * len(ARMS)


@dataclass(frozen=True)
class CapturedSave:
    path: Path
    sha256: str


@dataclass(frozen=True)
class SavedControl:
    seed: int
    race: int
    cls: int
    start_turns: int
    stop_turns: int
    depth: int | None = None
    fixture_options: tuple[str, ...] = ()
    required_message: bytes | None = None
    captured_save: CapturedSave | None = None


SAVED_CONTROLS = (
    SavedControl(101, 0, 0, 20000, 65000),
    SavedControl(102, 2, 1, 20000, 65000),
    SavedControl(602, 0, 0, 1000, 25000, depth=85,
                 required_message=b"# No Teleport. scary squares:"),
    SavedControl(603, 0, 0, 1000, 25000, depth=100, fixture_options=("-near-morgoth",),
                 required_message=b"You smite Morgoth, Lord of Darkness."),
    SavedControl(614, 5, 3, 1000, 45000, depth=65, required_message=b"# Dropping junk "),
    # Constructed casters (Track O, O3): deep enough with mana to perform
    # perma spells and the rarer defences the other starts do not reach.
    SavedControl(701, 0, 1, 1000, 30000, depth=40, required_message=b"# Performing perma-spell"),
    SavedControl(702, 0, 3, 1000, 30000, depth=30, required_message=b"# Performing perma-spell"),
    # 705 is the one control that casts Resist Poison (perma type 5, only
    # with a unique on the level). Since the donor moved to efb6a2d0 (#505),
    # whose vanilla build plays the stock Borg's exploration, its first cast
    # comes at game turn 45381, so it plays to 60000 (#502). The marker names
    # type 5, so that another perma-spell cannot stand in for it (#509 review).
    SavedControl(705, 0, 2, 1000, 60000, depth=30,
                 required_message=b"# Performing perma-spell type 5 with value "),
    SavedControl(
        4002, 1, 2, 1_000_029, 1_050_029, depth=11,
        required_message=b" power (slow)",
        captured_save=CapturedSave(
            ROOT / "harness/saves/captured-extended/ext-druid-checkpoint-000001-t0001000029.save",
            "de59e7da32131e85a7c6d2aa105bbe3acc7f5a9714158af9f9be83818c06ca2d",
        ),
    ),
    SavedControl(
        2007, 0, 0, 3_000_001, 3_010_001, depth=78,
        required_message=b"# Resting to recharge a rod...",
        captured_save=CapturedSave(
            ROOT / "harness/saves/captured-extended/ext-long-warrior-2007-checkpoint-000003-t0003000001.save",
            "004d869f8605b04729f15ad14bfa7e71278b244500709b82974cea741f1f702a",
        ),
    ),
)


def saved_controls(builds, output, jobs, cases=SAVED_CONTROLS):
    paths = {str(case.seed): {arm: output / arm / str(case.seed) for arm in ARMS} for case in cases}
    outcomes = {name: {} for name in paths}
    donor = builds["donor"]
    fixtures = {}
    for case in cases:
        name = str(case.seed)
        origin = output / "origins" / name
        if case.captured_save:
            capture = case.captured_save
            origin.mkdir(parents=True)
            saved = origin / "final.save"
            shutil.copyfile(capture.path, saved)
            if sha(saved) != capture.sha256:
                raise ValueError(f"{name}: captured save does not match its pin")
            fixtures[name] = {"sha256": capture.sha256, "turn": case.start_turns, "depth": case.depth,
                              "stop_turns": case.stop_turns, "capture": capture.path.relative_to(ROOT).as_posix()}
            continue
        command = [donor.source / "harness/run.sh", origin, name, str(case.race), str(case.cls),
                   str(case.start_turns), "menu,living-save"]
        expected_stop = "turns"
        if case.depth is not None:
            command.extend(("--", "-make-fixture", str(case.depth), *case.fixture_options))
            expected_stop = "fixture"
        subprocess.run(command, env=run_env(donor), check=True)
        summary = json.loads((origin / "summary.json").read_text())
        if summary.get("stop_reason") != expected_stop:
            raise ValueError(f"{name}: pinned donor did not finish the expected {expected_stop} start")
        if case.depth is not None and summary.get("depth") != case.depth:
            raise ValueError(f"{name}: pinned donor save is not at expected depth {case.depth}")
        fixtures[name] = {"sha256": sha(origin / "final.save"), "turn": summary["game_turns"],
                          "depth": summary["depth"], "stop_turns": case.stop_turns}
    (output / "saved-controls.json").write_text(json.dumps(fixtures, indent=2, sort_keys=True) + "\n")

    def play(case, arm):
        name = str(case.seed)
        build = builds[arm]
        attempt = paths[name][arm]
        env = run_env(build, SAVE_ROOT=str(output / "origins" / name))
        flags = "menu,cheat,save=final.save" if case.captured_save else "menu,keep-load-rng,save=final.save"
        result = subprocess.run([build.source / "harness/run.sh", attempt, name, str(case.race),
                                 str(case.cls), str(case.stop_turns), flags,
                                 "--", "-exact-turns"], env=env)
        outcome = "harness_failure"
        if result.returncode == 0:
            fixture = fixtures[name]
            outcome = saved_outcome(attempt, fixture["sha256"], fixture["turn"],
                                    build.build_id["binary_sha256"])
        return name, arm, outcome

    with ThreadPoolExecutor(max_workers=jobs) as workers:
        pending = [workers.submit(play, case, arm) for case in cases for arm in ARMS]
        for completed in as_completed(pending):
            name, arm, outcome = completed.result()
            outcomes[name][arm] = outcome

    for case in cases:
        name = str(case.seed)
        if case.required_message and outcomes[name]["donor"] != "harness_failure":
            messages = (paths[name]["donor"] / "messages.log").read_bytes()
            if case.required_message not in messages:
                raise ValueError(f"{name}: pinned donor replay did not emit {case.required_message!r}")
    return paths, outcomes, len(cases) * len(ARMS)


def zoo_start(cell):
    return f"{cell['suite']}/{cell['profile']}/{cell['seed']}"


def zoo_paths(cells, work, cell_key):
    paths = {}
    for cell in cells:
        start = zoo_start(cell)
        arm = cell["specimen"]
        arms = paths.setdefault(start, {})
        if arm in arms:
            raise ValueError(f"duplicate Zoo cell {cell_key(cell)}")
        arms[arm] = work / cell_key(cell)
    return paths


def zoo(builds, output, jobs, checkout, suite):
    if git(checkout, "rev-parse", "HEAD") != ZOO or git(checkout, "status", "--porcelain"):
        raise ValueError(f"Zoo checkout must be clean at {ZOO}")
    sys.path.insert(0, str(checkout))
    from zoo import borgrs, catalogue

    cat = catalogue.catalogue(checkout)
    profile = "track-o-stock"
    cat["profiles"][profile] = {"base": "shipped",
                                "settings": {"borg_cheat_death": False, "borg_respawn_winners": False}}
    build_dirs = {}
    for arm, build in builds.items():
        root = output / "builds" / arm
        root.mkdir(parents=True)
        (root / "game").symlink_to(build.binary.parent, target_is_directory=True)
        (root / "borg.txt").symlink_to(build.config)
        ref = build.identity["port_commit"]
        manifest = {"kind": "borg-rs", "impl": "rust", "source_commit": ref, "complete": True,
                    "binary_sha256": build.build_id["binary_sha256"], "build_id": build.build_id,
                    "compiler": build.build_id["cc"], "rustc": build.build_id["rustc"],
                    "platform": f"{platform.system()} {platform.machine()}"}
        (root / "build.json").write_text(json.dumps(manifest, indent=2) + "\n")
        build_dirs[arm] = root
        cat["specimens"]["specimens"][arm] = {
            "ref": ref, "kind": "borg-rs", "impl": "rust", "exact_turns": True,
            "depth_stream": True, "verify_effective_settings": True,
        }
    experiment = {"suites": [suite], "specimens": ARMS, "profiles": [profile]}
    cells = catalogue.cells(experiment, cat)
    work = output / "cells"
    paths = zoo_paths(cells, work, catalogue.cell_key)
    outcomes = {start: {} for start in paths}
    native_command = borgrs.command

    def command(game_bin, out, cell, race_i, cls_i, suite, spec, keep=False, data_root=None):
        # Supply each arm's staged upstream data at the adapter's command
        # boundary. Zoo strips ambient BORG_* variables.
        data = builds[cell["specimen"]].source / "angband/lib"
        return native_command(game_bin, out, cell, race_i, cls_i, suite, spec, keep=keep, data_root=data)

    def run(cell):
        try:
            return borgrs.run_cell(cell, build_dirs[cell["specimen"]], work, cat, keep=True)
        except (OSError, ValueError, KeyError, RuntimeError, TypeError) as err:
            return {**cell, "outcome": "harness_failure", "error": repr(err)}

    borgrs.command = command
    try:
        ordered = sorted(cells, key=zoo_start)
        with (output / "cells.jsonl").open("x") as stream, ThreadPoolExecutor(max_workers=jobs) as workers:
            for completed in as_completed(workers.submit(run, cell) for cell in ordered):
                record = completed.result()
                stream.write(json.dumps(record, sort_keys=True) + "\n")
                stream.flush()
                start, arm = zoo_start(record), record["specimen"]
                if arm not in paths.get(start, {}) or arm in outcomes[start]:
                    raise ValueError(f"unexpected or repeated Zoo result {catalogue.cell_key(record)}")
                outcomes[start][arm] = record["outcome"]
                print(f"{start} {arm}: {record['outcome']}", flush=True)
    finally:
        borgrs.command = native_command
    return paths, outcomes, len(cells)


def inject_key_change(source, index=NEGATIVE_KEY_INDEX):
    """Make the Borg hand the game one different key, once (negative control)."""
    path = source / "borg-rs/src/borg_io.rs"
    text = path.read_text()
    anchor = "pub fn borg_inkey(st: &mut BorgState, take: bool) -> keycode_t {"
    tail = "    io.key_tail += 1;\n    if io.key_tail as usize == KEY_SIZE {\n        io.key_tail = 0;\n    }\n    i\n}\n"
    if text.count(anchor) != 1 or text.count(tail) != 1:
        raise ValueError(f"{path}: missing or ambiguous negative-control insertion point")
    text = text.replace(tail, tail[:-len("    i\n}\n")] + f"""    static TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if TAKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 == {index} {{
        return if i == 27 {{ 32 }} else {{ 27 }};
    }}
    i
}}
""")
    path.write_text(text)


def rebuild(build, output, install):
    """Apply a test-only change to a clean stage, rebuild it and record the diff."""
    output.mkdir(parents=True)
    if git(build.source, "status", "--porcelain"):
        raise ValueError(f"{build.source}: expected a clean vanilla stage")
    install(build.source)
    (output / "fixture.patch").write_text(git(build.source, "diff", "--binary", "HEAD") + "\n")
    (output / "baseline.json").write_text(json.dumps(build.build_id, indent=2) + "\n")
    env = {**os.environ, "BORG_IMPL": "rust", "BORG_RECORDING": "0"}
    subprocess.run([build.source / "harness/build.sh"], env=env, check=True)
    identity = read_id(build.source / "build/rust/BUILD_ID")
    if (identity["impl"] != "rust" or identity["git_rev"] != build.build_id["git_rev"]
            or identity["binary_sha256"] != sha(build.binary)):
        raise ValueError(f"{build.source}: rebuilt fixture identity is wrong")
    identity.update(build.identity, fixture_sha256=sha(output / "fixture.patch"))
    (output / "build.json").write_text(json.dumps(identity, indent=2) + "\n")
    return replace(build, build_id=identity)


def negative_control(builds, output, diff, jobs):
    """The gate must reject a candidate that changes one key. True if it does."""
    injected = rebuild(builds["candidate"], output / "injected-build", inject_key_change)
    builds = {"donor": builds["donor"], "candidate": injected}
    paths, outcomes, planned = smoke(builds, output, jobs)
    if any(outcomes[name]["donor"] not in OUTCOMES for name in paths):
        raise ValueError("negative control: the donor arm did not complete")
    passed = comparison(paths, builds, diff, output, outcomes, planned, quiet=True)
    report = json.loads((output / "comparison.json").read_text())
    diverged = [row["start"] for row in report["pairs"] if row.get("same_play") is False]
    (output / "negative-control.json").write_text(json.dumps(
        {"gate_passed": passed, "diverged": diverged, "key_index": NEGATIVE_KEY_INDEX},
        indent=2) + "\n")
    print(f"negative control: gate {'PASSED (wrong)' if passed else 'failed (right)'}; "
          f"diverged starts: {', '.join(diverged) or 'none'}")
    return not passed and bool(diverged)


def load_diff():
    loader = SourceFileLoader("borg_diff", str(ROOT / "harness/diff"))
    spec = spec_from_loader(loader.name, loader)
    diff = module_from_spec(spec)
    loader.exec_module(diff)
    return diff


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("donor", type=Path, help="vanilla harness output for the frozen Rust donor")
    parser.add_argument("candidate", type=Path, help="vanilla harness output for the candidate")
    parser.add_argument("output", type=Path, help="fresh results directory")
    parser.add_argument("--candidate-commit", default=None, help="defaults to this checkout's HEAD")
    suite = parser.add_mutually_exclusive_group()
    suite.add_argument("--zoo-checkout", type=Path, help="run a pinned Zoo suite instead of smoke")
    suite.add_argument("--saved-controls", action="store_true", help="replay living saves and deep fixtures from the donor")
    suite.add_argument("--formula-controls", action="store_true", help="replay with opt-in formula power")
    suite.add_argument("--money-control", action="store_true", help="replay with opt-in town money scumming")
    suite.add_argument("--town-plan-control", action="store_true", help="replay with the opt-in live town planner")
    suite.add_argument("--death-control", action="store_true",
                       help="a start whose Borg cheats death (and dumps its map) twice")
    suite.add_argument("--vault-control", action="store_true", help="rebuild both stages for a positive vault excavation")
    suite.add_argument("--negative-control", action="store_true",
                       help="rebuild the candidate with one changed key; succeed only if the gate rejects it")
    parser.add_argument("--zoo-suite", choices=ZOO_SUITES, help=f"Zoo suite, default {ZOO_SUITES[0]}")
    parser.add_argument("--jobs", type=int, default=3)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.zoo_suite and not args.zoo_checkout:
        parser.error("--zoo-suite requires --zoo-checkout")
    try:
        donor = Build.load(args.donor.resolve(), DONOR)
        candidate = Build.load(args.candidate.resolve(), args.candidate_commit or git(ROOT, "rev-parse", "HEAD"))
        ensure_comparable(donor, candidate)
        builds = {"donor": donor, "candidate": candidate}
        output = args.output.resolve()
        output.mkdir()
        diff = load_diff()
        if args.vault_control:
            from vault import vault_control

            return 0 if vault_control(builds, output, diff) else 1
        if args.negative_control:
            return 0 if negative_control(builds, output, diff, args.jobs) else 1
        if args.zoo_checkout:
            paths, outcomes, planned = zoo(builds, output, args.jobs, args.zoo_checkout.resolve(),
                                           args.zoo_suite or ZOO_SUITES[0])
        elif args.saved_controls:
            paths, outcomes, planned = saved_controls(builds, output, args.jobs)
        elif args.formula_controls:
            cases = {"formula-warrior": (42, 0, 0, 20000), "formula-mage": (12345, 1, 1, 20000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, "menu,cheat,borg_uses_dynamic_calcs=TRUE",
                contrast_flags="menu,cheat")
        elif args.money_control:
            cases = {"money-warrior": (42, 0, 0, 100000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, "menu,cheat,borg_money_scum_amount=5000",
                required_message=b"# Waiting for towns people to breed.")
        elif args.town_plan_control:
            # The vanilla stage's borg.txt has no borg_town_plan line; the
            # plan record makes the town planner evaluate (try-on, try-off)
            # at every town decision while the historical chooser acts.
            cases = {"town-plan-warrior": (42, 0, 0, 20000), "town-plan-mage": (12345, 1, 1, 20000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, "menu,cheat", record_env="BORG_TOWN_PLAN_RECORD")
        elif args.death_control:
            # The cheat flag lets the Borg cheat death: at each "Die?" it
            # notes it and dumps its map (archive/Borg.map, compared below).
            cases = {"death-dump": (226104090, 0, 7, 30000)}
            paths, outcomes, planned = configured_controls(
                builds, output, args.jobs, cases, "menu,cheat", required_message=b"# Cheating death...",
                required_dump=b"# Cheating death...")
        else:
            paths, outcomes, planned = smoke(builds, output, args.jobs)
        return 0 if comparison(paths, builds, diff, output, outcomes, planned) else 1
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as err:
        print(f"Track O: {err}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
