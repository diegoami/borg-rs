"""Negative controls for the three-arm Track R receipt and gameplay gate."""
import contextlib
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

from check import ARMS, STREAMS, Build, comparison


class GateTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.output = Path(scratch.name)
        self.dirs = {arm: self.output / arm for arm in ARMS}
        self.builds = {arm: SimpleNamespace(build_id={}) for arm in ARMS}
        self.outcomes = {"1": {arm: "turn_cap" for arm in ARMS}}
        for directory in self.dirs.values():
            (directory / "user").mkdir(parents=True)
            (directory / "user/borg.txt").write_text("stock")
            for stream in STREAMS:
                (directory / stream).write_text("stream")
        for arm in ARMS[1:]:
            self.write_receipt(arm, 42)

    def write_receipt(self, arm, calls, mismatches=0):
        first = {"feature": 21, "native": True, "candidate": False} if mismatches else None
        row = {"schema": "borg-rs/track-r-r1@1", "mode": arm,
               "wall_like": {"calls": calls, "mismatches": mismatches, "first": first}}
        (self.dirs[arm] / "track-r.json").write_text(json.dumps(row))

    def gate(self, same=True):
        diff = SimpleNamespace(compare_run=lambda *_: same)
        with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            return comparison({"1": self.dirs}, self.builds, diff, self.output, self.outcomes)

    def test_valid(self):
        self.assertTrue(self.gate())

    def test_actual_gameplay_difference(self):
        self.assertFalse(self.gate(same=False))

    def test_injected_policy_mismatch(self):
        self.write_receipt("switch", 42, mismatches=1)
        self.assertFalse(self.gate())

    def test_zero_coverage(self):
        self.write_receipt("check", 0)
        self.write_receipt("switch", 0)
        self.assertFalse(self.gate())

    def test_different_coverage(self):
        self.write_receipt("check", 41)
        self.assertFalse(self.gate())

    def test_wrong_mode(self):
        (self.dirs["switch"] / "track-r.json").write_bytes((self.dirs["check"] / "track-r.json").read_bytes())
        self.assertFalse(self.gate())

    def test_missing_state_log(self):
        (self.dirs["check"] / "state.log").unlink()
        self.assertFalse(self.gate())

    def test_config_difference(self):
        (self.dirs["switch"] / "user/borg.txt").write_text("changed")
        self.assertFalse(self.gate())

    def test_wrong_donor_identity(self):
        (self.output / "identity").write_text("parity_target=vanilla\nport_commit=wrong\n")
        with self.assertRaisesRegex(ValueError, "expected vanilla build at fixed"):
            Build.load(self.output, "fixed")


if __name__ == "__main__":
    unittest.main()
