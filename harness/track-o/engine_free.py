#!/usr/bin/env python3
"""Write borg-rs/src/engine_free.rs (Track O, O7): the engine's symbols for
the engine-free test binary.

The unit tests link no engine. A test that runs a decision proves it makes
no engine call on its path: every engine function the test binary
references is defined here as a stub that aborts the test, naming itself,
and every engine global as zero bytes: null for a pointer, so a read
through it fails, but zero for a value (the turn, the map's place on the
terminal), which a read does not reveal. The set is the
symbols the linker reports undefined when linking the debug and release
tests. When a change introduces a new engine reference, the link fails
and names the symbol, and this script is run again.

    engine_free.py    link the tests, collect the undefined symbols, write
"""
import re
import subprocess
from pathlib import Path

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


def undefined(profile_args):
    env = dict(**__import__("os").environ, RUSTFLAGS="-C link-arg=-Wl,--error-limit=0")
    r = subprocess.run(["cargo", "test", "--no-run", *profile_args], cwd=ROOT, env=env,
                       capture_output=True, text=True)
    return set(re.findall(r"undefined symbol: (\w+)", r.stderr)), r.returncode


def write(symbols):
    headers = "".join(p.read_text() for p in (SRC / "headers").glob("*.rs"))
    out = [HEAD]
    for s in sorted(symbols):
        if re.search(r"pub static (?:mut )?%s\b" % re.escape(s), headers):
            out.append(f"#[no_mangle]\nstatic mut {s}: [u64; 8] = [0; 8];")
        else:
            out.append(f'#[no_mangle]\nextern "C" fn {s}() -> ! {{\n    engine_called("{s}")\n}}')
    OUT.write_text("\n".join(out) + "\n")


def main():
    known = set(re.findall(r"(?:static mut|fn) (\w+)", OUT.read_text())) - {"engine_called"} if OUT.exists() else set()
    for profile, args in (("debug", []), ("release", ["--release"])):
        while True:
            missing, rc = undefined(args)
            if not missing:
                if rc != 0:
                    raise SystemExit(f"engine_free: the {profile} tests do not build for another reason")
                break
            known |= missing
            write(known)
            print(f"engine_free: {len(known)} symbols after linking {profile} tests")


if __name__ == "__main__":
    main()
