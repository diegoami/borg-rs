"""Tests of the O4 loadout checker."""
import tempfile
import unittest
from pathlib import Path

import kitcheck

SOURCE = """
fn notice_into(st: &mut BorgState, kit: &mut Kit) {
    helper(st, 1);
    kit.borg.trait_[0] = st.core.x;
}
fn helper(st: &BorgState, n: i32) -> i32 {
    st.borg.tr(n)
}
fn view_as(st: &BorgState, me: &Me) -> i32 {
    crate::other::far(st) + st.borg.c.x + me.borg.tr(1)
}
fn power_as(st: &mut BorgState, me: &Me) {
    st.borg.ready_morgoth = me.borg.tr(2);
}
"""
OTHER = """
pub fn far(st: &BorgState) -> i32 {
    st.items.items.len() as i32
}
fn helper(st: &BorgState) -> i32 {
    st.borg.c.y
}
"""


class KitCheckTest(unittest.TestCase):
    def run_check(self, files):
        with tempfile.TemporaryDirectory() as d:
            for name, text in files.items():
                Path(d, name).write_text(text)
            return kitcheck.check(Path(d))

    def test_findings_follow_the_calls(self):
        _, _, strict, findings = self.run_check({"a.rs": SOURCE, "other.rs": OTHER})
        # The refresh reaches helper in its own file (not other.rs's helper).
        self.assertIn(("a.rs", "helper"), strict)
        self.assertNotIn(("other.rs", "helper"), strict)
        text = "\n".join(findings)
        # A live trait read inside the refresh.
        self.assertIn("a.rs:7: 'st.borg' in notice_into -> helper", text)
        # A view may read the live position, not the live items.
        self.assertIn("other.rs:3: 'st.items' in view_as -> far", text)
        self.assertNotIn("st.borg.c", text)
        # ready_morgoth stays in the live state.
        self.assertNotIn("ready_morgoth", text)
        self.assertEqual(len(findings), 2)

    def test_the_source_is_clean(self):
        self.assertEqual(kitcheck.check(kitcheck.ratchet.SOURCE)[3], [])


if __name__ == "__main__":
    unittest.main()
