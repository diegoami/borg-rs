#!/usr/bin/env python3
"""Run the native Track R recall, stair, entity tracking, and spell fixtures."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    build = args.build.resolve()
    output = args.output.resolve()
    output.mkdir(parents=True)

    engine = root / "angband/src"
    probe = output / "probe"
    objects = [
        str(obj)
        for target in ("OurCoreLib", "OurUnitTestLib")
        for obj in sorted((build / f"CMakeFiles/{target}.dir").rglob("*.o"))
    ]
    link = subprocess.run(
        ["cc", "-std=gnu99", "-DNDEBUG", "-DBORG_HARNESS", f"-I{engine}",
         f"-I{engine / 'tests'}", str(Path(__file__).with_name("probe.c")), *objects,
         str(build / "fixture-cargo/release/libborg_rs.a"), "-lm", "-ldl", "-lpthread", "-o", str(probe)],
    )
    if link.returncode:
        return link.returncode
    shutil.copytree(root / "angband/lib", output / "lib")
    profile = output / "profile"
    profile.mkdir()
    shutil.copyfile(root / "harness/borg-patched-v17.txt", profile / "borg.txt")
    result = subprocess.run(
        [str(probe), "-v"], cwd=output, env=dict(os.environ, BORG_RECALL_STAIR_PROFILE=str(profile)),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=30,
    )
    (output / "probe.log").write_text(result.stdout)
    print(result.stdout, end="")
    if result.returncode != 0 or "finished: 12/12 passed" not in result.stdout:
        return 1
    caster = subprocess.run(
        [str(probe), "-v"], cwd=output,
        env=dict(os.environ, BORG_RECALL_STAIR_PROFILE=str(profile), BORG_SPELL_FIXTURE="1"),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=30,
    )
    (output / "spell.log").write_text(caster.stdout)
    print(caster.stdout, end="")
    return caster.returncode != 0 or "finished: 1/1 passed" not in caster.stdout


if __name__ == "__main__":
    raise SystemExit(main())
