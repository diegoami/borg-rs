"""Regression checks for the Track R adapter inventory."""

from pathlib import Path
from runpy import run_path
import unittest
from unittest.mock import patch


TRIAGE = run_path(str(Path(__file__).with_name("adapter-triage.py")))


class AdapterTriageTests(unittest.TestCase):
    def test_literals_comments_test_items_and_aliased_imports(self):
        source = """
            use crate::track_r::planning::{self, pick as choose};
            #[cfg(test)]
            mod tests { fn ignored() { panic!("}"); } }
            #[cfg(feature = "test-recall-stairs")]
            fn fixture() { panic!("}"); }
            #[test]
            fn top_level_test() { panic!("}"); }
            fn adapter() {
                /* outer comment /* nested comment */ still ignored } */
                let _ = r##"ignored } } type fn fake() {}"##;
                let _ = '}';
                if choice == 3 { choose() } else { planning::fallback() }
            }
        """
        rows = list(TRIAGE["functions"]("fixture.rs", source, lambda _: set()))
        self.assertEqual([(row["function"], row["direct_track_r_calls"]) for row in rows],
                         [("adapter", 2)])
        self.assertEqual(rows[0]["comparison_tokens"], 1)

    def test_glob_counts_only_visible_module_functions(self):
        module = """
            pub(crate) fn typed() {}
            pub async fn another() {}
            fn private() {}
            pub(super) fn hidden() {}
            impl Item { pub fn method() {} }
        """
        self.assertEqual(TRIAGE["public_functions"](module), {"typed", "another"})

        def resolve(parts):
            self.assertEqual(parts, ("town_supply",))
            return TRIAGE["public_functions"](module)

        source = """
            use crate::track_r::town_supply::*;
            fn adapter() {
                typed();
                another();
                private();
                hidden();
                method();
            }
        """
        row, = TRIAGE["functions"]("fixture.rs", source, resolve)
        self.assertEqual(row["direct_track_r_calls"], 2)

    def test_inventory_names_revision_and_file_on_parse_failure(self):
        measure = TRIAGE["measure"]
        path = "borg-rs/src/borg_bad.rs"
        with patch.dict(measure.__globals__, {"git": unittest.mock.Mock(
            side_effect=["commit\n", path + "\n", "fn missing_brace() {"]
        )}):
            with self.assertRaisesRegex(ValueError, r"broken:borg-rs/src/borg_bad\.rs: unclosed"):
                measure("broken", False)


if __name__ == "__main__":
    unittest.main()
