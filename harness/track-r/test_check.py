"""Negative controls for the three-arm Track R receipt and gameplay gate."""
import contextlib
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

from check import ARMS, STREAMS, Build, comparison, zoo_paths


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

    def gate(self, same=True, planned_cells=3):
        diff = SimpleNamespace(compare_run=lambda *_: same)
        with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            return comparison({"1": self.dirs}, self.builds, diff, self.output,
                              self.outcomes, planned_cells)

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

    def test_missing_observer_receipt(self):
        (self.dirs["check"] / "track-r.json").unlink()
        self.assertFalse(self.gate())

    def test_missing_planned_cells(self):
        self.assertFalse(self.gate(planned_cells=6))
        report = json.loads((self.output / "comparison.json").read_text())
        self.assertIn("examined 3 distinct cells, expected 6", report["failures"])

    def test_config_difference(self):
        (self.dirs["switch"] / "user/borg.txt").write_text("changed")
        self.assertFalse(self.gate())

    def test_wrong_donor_identity(self):
        (self.output / "identity").write_text("parity_target=vanilla\nport_commit=wrong\n")
        with self.assertRaisesRegex(ValueError, "expected vanilla build at fixed"):
            Build.load(self.output, "fixed")

    def test_zoo_keeps_both_profiles_with_the_same_seed(self):
        cells = [
            {"suite": "classes-18", "profile": profile, "seed": 101, "specimen": arm}
            for profile in ("stock", "alternate") for arm in ARMS
        ]

        def cell_key(cell):
            return "{suite}/{specimen}/{profile}/{seed}".format(**cell)

        paths = zoo_paths(cells, self.output, cell_key)
        self.assertEqual(set(paths), {"classes-18/stock/101", "classes-18/alternate/101"})
        self.assertEqual({path for pair in paths.values() for path in pair.values()},
                         {self.output / cell_key(cell) for cell in cells})
        with self.assertRaisesRegex(ValueError, "duplicate Zoo cell"):
            zoo_paths(cells + cells[:1], self.output, cell_key)


if __name__ == "__main__":
    unittest.main()
