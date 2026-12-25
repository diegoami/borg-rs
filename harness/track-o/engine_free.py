#!/usr/bin/env python3
"""Write borg-rs/src/engine_free.rs (Track O, O7): the engine's symbols for
the engine-free test binary.

The unit tests link no engine. A test that runs a decision proves it makes
no engine call on its path: every engine function the test binary
references is defined here as a stub that aborts the test, naming itself,
and every engine global as zero bytes: null for a pointer, so a read
through it fails, but zero for a value (the turn, the map's place on the
terminal), which a read does not reveal. The set is the
symbols the linker reports undefined when linking debug and release tests
with default features and the Track O read diagnostic. When a change introduces a new engine reference, the link fails
and names the symbol, and this script is run again.

    engine_free.py          regenerate the stub list from the test links
    engine_free.py --check  fail if the committed list differs
"""
import argparse
import re
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "borg-rs/src"
OUT = SRC / "engine_free.rs"

HEAD = '''//! The engine's symbols for the engine-free tests (Track O, O7), written
//! by `harness/track-o/engine_free.py`: the unit tests link no engine. A
//! test that runs a decision proves it makes no engine call on its path:
//! every engine function here aborts the test, naming itself. Every engine
//! global is zero bytes: a global that holds a pointer is null, so a read
//! through it fails at once; a global that holds a value (the game turn,
//! the map's place on the terminal, the tile size, a hook) reads as zero or
//! none and does not fail, so the stubs do not show that a path leaves those
//! alone. The stubs are untyped (no arguments, a block of bytes): they only
//! need to link and to abort when called.
#![allow(non_upper_case_globals, dead_code)]

fn engine_called(name: &str) -> ! {
    eprintln!("engine-free test: the engine was called: {name}");
    std::process::abort()
}
'''


def undefined(workspace, profile, feature_args):
    # Apply the linker flag only to the unit-test binary, so Cargo can reuse
    # dependency builds across the discovery passes.
    r = subprocess.run(
        ["cargo", "rustc", "-p", "borg-rs", "--tests", "--profile", profile,
         "--target-dir", str(workspace / "target"), *feature_args, "--",
         "-C", "link-arg=-Wl,--error-limit=0"],
        cwd=workspace, capture_output=True, text=True,
    )
    return set(re.findall(r"undefined symbol: (\w+)", r.stderr)), r


def write(path, symbols):
    headers = "".join(p.read_text() for p in (SRC / "headers").glob("*.rs"))
    out = [HEAD]
    for s in sorted(symbols):
        if s == "savefile":
            out.append("#[no_mangle]\nstatic mut savefile: [u8; crate::borg_think::SAVEFILE_LEN] = [0; crate::borg_think::SAVEFILE_LEN];")
        elif re.search(r"pub static (?:mut )?%s\b" % re.escape(s), headers):
            out.append(f"#[no_mangle]\nstatic mut {s}: [u64; 8] = [0; 8];")
        else:
            out.append(f'#[no_mangle]\nextern "C" fn {s}() -> ! {{\n    engine_called("{s}")\n}}')
    path.write_text("\n".join(out) + "\n")


def discover(workspace):
    out = workspace / OUT.relative_to(ROOT)
    known = set()
    write(out, known)
    for profile in ("test", "release"):
        for features in ("", "track-o-read-check", "vanilla-angband,track-o-read-check"):
            feature_args = ["--features", features] if features else []
            while True:
                missing, result = undefined(workspace, profile, feature_args)
                if result.returncode == 0:
                    break
                if not missing - known:
                    raise SystemExit(
                        f"engine_free: cannot link {profile} tests ({features or 'default'})\n{result.stderr}"
                    )
                known.update(missing)
                write(out, known)
    return out.read_bytes()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare regenerated stubs with the current file")
    args = parser.parse_args()
    original = OUT.read_bytes()
    with TemporaryDirectory(prefix="borg-engine-free-") as directory:
        workspace = Path(directory)
        shutil.copytree(ROOT / "borg-rs", workspace / "borg-rs",
                        ignore=shutil.ignore_patterns("target"))
        for name in ("Cargo.toml", "Cargo.lock", "recorder-pin.json"):
            shutil.copy2(ROOT / name, workspace / name)
        for name in ("angband", "harness", "vendor"):
            (workspace / name).symlink_to(ROOT / name, target_is_directory=True)
        generated = discover(workspace)

    if args.check:
        if generated != original:
            raise SystemExit("engine_free: stubs are out of date; run harness/track-o/engine_free.py")
    elif generated != original:
        OUT.write_bytes(generated)
        print(f"engine_free: regenerated {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
