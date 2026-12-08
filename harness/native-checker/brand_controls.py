#!/usr/bin/env python3
"""Fault controls for the melee brand multiplier (patched carry 0153).

Each control removes one clause of the Rust `borg_thrust_damage_one` brand
test from a copy of borg-rs/src/borg_fight_attack.rs, runs the `spatial`
checker against it with BORG_XCHECK_COMBAT_SOURCE and --fault-control, and
requires a MISMATCH against the actual C body (exit status 1). A control that
the checker does not detect fails this script.

    python3 harness/native-checker/brand_controls.py [out-dir] [cases] [seed]
"""
import os, subprocess, sys, tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[2]
out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="brand-controls."))
cases = sys.argv[2] if len(sys.argv) > 2 else "3000"
seed = sys.argv[3] if len(sys.argv) > 3 else "1832132646"
out.mkdir(parents=True, exist_ok=True)
source = (root / "borg-rs/src/borg_fight_attack.rs").read_text()
controls = {
    "x2-poison": ("                || weak(BI_WB_POIS2, RF_IM_POIS)\n                || weak(BI_WB_ELEC2, RF_IM_ELEC)))\n    {\n        mult = 2;",
                  "                || weak(BI_WB_ELEC2, RF_IM_ELEC)))\n    {\n        mult = 2;"),
    "x3-poison": ("        || weak(BI_WB_POIS3, RF_IM_POIS)\n", ""),
    "x3-all": ("        || weak(BI_WB_ACID3, RF_IM_ACID)\n        || weak(BI_WB_FIRE3, RF_IM_FIRE)\n        || weak(BI_WB_COLD3, RF_IM_COLD)\n        || weak(BI_WB_POIS3, RF_IM_POIS)\n        || weak(BI_WB_ELEC3, RF_IM_ELEC)\n", ""),
}
failed = 0
for name, (old, new) in controls.items():
    if source.count(old) != 1:
        print(f"{name}: the clause is not in the source exactly once"); failed += 1; continue
    fault = out / f"fault-{name}.rs"
    fault.write_text(source.replace(old, new))
    env = dict(os.environ, BORG_XCHECK_COMBAT_SOURCE=str(fault), CARGO_TARGET_DIR=str(out / "target"))
    r = subprocess.run(["cargo", "run", "--release", "--manifest-path", str(root / "harness/native-checker/Cargo.toml"),
                        "--bin", "spatial", "--", cases, seed, "--fault-control"], env=env, capture_output=True, text=True)
    log = (r.stdout + r.stderr).strip().splitlines()
    detected = r.returncode == 1 and any(l.startswith("MISMATCH") for l in log)
    print(f"{name}: {'detected' if detected else 'NOT DETECTED'} ({log[-1][:70] if log else ''})")
    failed += not detected
sys.exit(1 if failed else 0)
