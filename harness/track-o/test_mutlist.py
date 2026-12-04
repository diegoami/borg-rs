"""Tests of the named list of functions that take the state mutably."""
import tempfile
import unittest
from pathlib import Path

import mutlist

SOURCE = """
fn decide(st: &mut BorgState) -> bool {
    st.borg.goal.flow(3);
    st.borg.no_rest_prep = 3000;
    helper(st);
    engine::msg(st, b"x");
    engine::distance(st.borg.c, g) > 2
}
fn helper(st: &mut BorgState) {
    st.flow.temp_n = 0;
}
fn reads(st: &BorgState) -> i32 {
    st.borg.power
}
"""


class MutListTest(unittest.TestCase):
    def test_reasons(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, "borg_x.rs").write_text(SOURCE)
            rows = {r[2]: r for r in mutlist.collect(Path(d))}
        self.assertEqual(set(rows), {"decide", "helper"})
        _, _, _, writes, lends, calls = rows["decide"]
        self.assertEqual(writes, ["st.borg.goal", "st.borg.no_rest_prep"])
        self.assertEqual(lends, ["msg"])
        self.assertEqual(calls, ["helper"])
        self.assertEqual(rows["helper"][3], ["st.flow.temp_n"])

    def test_the_committed_list_is_current(self):
        self.assertEqual(mutlist.OUT.read_text(), mutlist.render(mutlist.collect()))


if __name__ == "__main__":
    unittest.main()


class ModulePartTest(unittest.TestCase):
    def test_a_part_belongs_to_its_module(self):
        """A function split into a part of a module (O14) keeps its
        module's phase, and is shown with the part's folder."""
        with tempfile.TemporaryDirectory() as d:
            Path(d, "borg_update.rs").write_text("mod borg_update_map;\n")
            Path(d, "borg_update").mkdir()
            Path(d, "borg_update", "borg_update_map.rs").write_text(
                "pub fn map_grid(st: &mut BorgState) { st.cave.n = 0; }\n")
            Path(d, "borg_x").mkdir()
            Path(d, "borg_x", "borg_y.rs").write_text(
                "pub fn decide(st: &mut BorgState) { st.cave.n = 0; }\n")
            rows = {r[2]: r for r in mutlist.collect(Path(d))}
        self.assertEqual(rows["map_grid"][0], "update")
        self.assertEqual(rows["map_grid"][1], "borg_update/borg_update_map.rs")
        # a folder with no module file beside it is not a part
        self.assertEqual(rows["decide"][1], "borg_y.rs")
