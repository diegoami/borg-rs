"""Unit tests for the two-arm Track O gate and the ratchet. No engine needed."""
import contextlib
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

from check import ARMS, STREAMS, comparison, dump_contains, inject_key_change, load_diff, saved_outcome, zoo_paths
import ratchet

KEYS = "".join(f"{100 + i} 1 {0x61 + i % 3:x} 0\n" for i in range(5))
STATE = "".join(f"{100 + i} p0 e0 r0\n" for i in range(5))
MESSAGES = "5 104 0 You hit the kobold.\n"


class GateTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.output = Path(scratch.name)
        self.dirs = {arm: self.output / arm for arm in ARMS}
        self.builds = {arm: SimpleNamespace(build_id={"arm": arm}) for arm in ARMS}
        self.outcomes = {"1": {arm: "turn_cap" for arm in ARMS}}
        self.diff = load_diff()
        for directory in self.dirs.values():
            (directory / "user").mkdir(parents=True)
            (directory / "user/borg.txt").write_text("stock")
            (directory / "keys.log").write_text(KEYS)
            (directory / "state.log").write_text(STATE)
            (directory / "messages.log").write_text(MESSAGES)
            self.summary(directory)

    def summary(self, directory, **extra):
        row = {"seed": 1, "keys": 5, "game_turns": 104, "stop_reason": "turns",
               "exact_turns": True, "depth": 1, **extra}
        (directory / "summary.json").write_text(json.dumps(row))

    def gate(self, planned=2):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            ok = comparison({"1": self.dirs}, self.builds, self.diff, self.output, self.outcomes, planned)
        return ok, json.loads((self.output / "comparison.json").read_text())

    def test_identical_arms_pass(self):
        ok, report = self.gate()
        self.assertTrue(ok, report["failures"])
        self.assertEqual(report["examined_cells"], 2)

    def test_one_changed_key_fails(self):
        keys = KEYS.splitlines(keepends=True)
        keys[2] = "102 1 64 0\n"
        self.assertNotEqual("".join(keys), KEYS)
        (self.dirs["candidate"] / "keys.log").write_text("".join(keys))
        ok, report = self.gate()
        self.assertFalse(ok)
        self.assertFalse(report["pairs"][0]["same_play"])

    def test_changed_message_fails(self):
        (self.dirs["candidate"] / "messages.log").write_text("5 104 0 You miss the kobold.\n")
        self.assertFalse(self.gate()[0])

    def test_changed_state_fails(self):
        (self.dirs["candidate"] / "state.log").write_text(STATE.replace("e0", "e1", 1))
        self.assertFalse(self.gate()[0])

    def test_changed_summary_field_fails(self):
        self.summary(self.dirs["candidate"], depth=2)
        self.assertFalse(self.gate()[0])

    def test_wall_clock_is_ignored(self):
        self.summary(self.dirs["candidate"], wall_seconds=9.5)
        self.assertTrue(self.gate()[0])

    def test_different_final_save_fails(self):
        (self.dirs["donor"] / "final.save").write_bytes(b"save-a")
        (self.dirs["candidate"] / "final.save").write_bytes(b"save-b")
        self.assertFalse(self.gate()[0])

    def test_different_configuration_fails(self):
        (self.dirs["candidate"] / "user/borg.txt").write_text("changed")
        self.assertFalse(self.gate()[0])

    def test_different_outcome_fails(self):
        self.outcomes["1"]["candidate"] = "death"
        self.assertFalse(self.gate()[0])

    def test_harness_failure_fails(self):
        self.outcomes["1"]["candidate"] = "harness_failure"
        self.assertFalse(self.gate()[0])

    def test_missing_stream_fails(self):
        (self.dirs["candidate"] / "state.log").unlink()
        self.assertFalse(self.gate()[0])

    def test_missing_arm_fails(self):
        del self.dirs["candidate"]
        self.assertFalse(self.gate(planned=1)[0])

    def test_cell_count_is_enforced(self):
        self.assertFalse(self.gate(planned=4)[0])

    def test_saved_outcome_requires_the_loaded_save(self):
        attempt = self.dirs["donor"]
        (attempt / "config.txt").write_text("save_sha256=abc\n")
        (attempt / "process.json").write_text(json.dumps(
            {"exit_code": 0, "executable_sha256_before": "b", "executable_sha256_after": "b"}))
        self.summary(attempt, loaded=True, loaded_turn=50)
        self.assertEqual(saved_outcome(attempt, "abc", 50, "b"), "turn_cap")
        self.assertEqual(saved_outcome(attempt, "abd", 50, "b"), "harness_failure")
        self.assertEqual(saved_outcome(attempt, "abc", 51, "b"), "harness_failure")
        self.assertEqual(saved_outcome(attempt, "abc", 50, "c"), "harness_failure")

    def test_map_dump_must_exist_and_hold_the_note(self):
        directory = self.dirs["donor"]
        self.assertFalse(dump_contains(directory, b"# Cheating death..."))
        (directory / "archive").mkdir()
        (directory / "archive/Borg.map").write_bytes(b"")
        self.assertFalse(dump_contains(directory, b"# Cheating death..."))
        (directory / "archive/Borg.map").write_bytes(b"map\n# Cheating death...\n")
        self.assertTrue(dump_contains(directory, b"# Cheating death..."))

    def test_different_map_dumps_fail(self):
        for arm, text in (("donor", b"a"), ("candidate", b"b")):
            (self.dirs[arm] / "archive").mkdir()
            (self.dirs[arm] / "archive/Borg.map").write_bytes(text)
        ok, report = self.gate()
        self.assertFalse(ok)

    def test_zoo_paths_pair_arms_by_start(self):
        cells = [{"suite": "s", "profile": "p", "seed": 1, "specimen": arm} for arm in ARMS]
        paths = zoo_paths(cells, self.output, lambda c: f"{c['specimen']}-{c['seed']}")
        self.assertEqual(set(paths["s/p/1"]), set(ARMS))
        with self.assertRaises(ValueError):
            zoo_paths(cells + cells[:1], self.output, lambda c: f"{c['specimen']}-{c['seed']}")

    def test_negative_control_injection_applies_to_the_donor_source(self):
        source = self.output / "stage"
        target = source / "borg-rs/src/borg_io.rs"
        target.parent.mkdir(parents=True)
        donor_io = Path(__file__).resolve().parents[2] / "borg-rs/src/borg_io.rs"
        target.write_text(donor_io.read_text())
        inject_key_change(source, 7)
        text = target.read_text()
        self.assertIn("+ 1 == 7", text)
        with self.assertRaises(ValueError):
            inject_key_change(source, 7)


class RatchetTests(unittest.TestCase):
    def count(self, code, name, exceptions=None, filename="borg_x.rs"):
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            (root / filename).write_text(code)
            counts, _, _ = ratchet.measure(root, exceptions or {}, [name])
        return counts[name]

    def test_comments_and_strings_do_not_count(self):
        code = '''
        // borg_keypress(st, 1);
        /* borg_keypress(st, 1); /* nested */ borg_keypress(st, 2); */
        fn f(st: &mut BorgState) { let s = "borg_keypress(st, 1)"; let r = r#"borg_keypress("#; let c = '"'; borg_keypress(st, b'x'); }
        '''
        self.assertEqual(self.count(code, "keypress"), 1)

    def test_definitions_and_uses_do_not_count(self):
        code = "use crate::borg_io::{borg_keypress, borg_keypresses};\n" \
               "pub fn borg_keypress(st: &mut BorgState, k: i32) -> i32 { 0 }\n" \
               "fn g(st: &mut BorgState) { borg_keypresses(st, b\"ab\"); let f = borg_keypress; }\n"
        self.assertEqual(self.count(code, "keypress"), 2)

    def test_a_callback_type_does_not_make_a_shared_state_function(self):
        # `&mut BorgState` with a callback typed `fn(&BorgState)`: fn_mut_state's, not fn_ref_state's
        code = "fn swap(st: &mut BorgState, f: fn(&BorgState) -> i32) -> bool { true }\n" \
               "fn read(st: &BorgState) -> i32 { 0 }\n"
        self.assertEqual(self.count(code, "fn_mut_state"), 1)
        self.assertEqual(self.count(code, "fn_ref_state"), 1)

    def test_an_exception_that_matches_nothing_is_reported(self):
        rules = {"fn_mut_state": [{"file": "borg_x.rs", "fn": "used", "reason": "r"},
                                  {"file": "borg_x.rs", "fn": "gone", "reason": "r"},
                                  {"file": "borg_y.rs", "fn": "*", "reason": "r"}]}
        with TemporaryDirectory() as scratch:
            root = Path(scratch)
            (root / "borg_x.rs").write_text("fn used(st: &mut BorgState) {}\nfn other(st: &BorgState) {}\n")
            used = set()
            counts, _, _ = ratchet.measure(root, rules, ["fn_mut_state"], used=used)
        self.assertEqual(counts["fn_mut_state"], 0)
        self.assertEqual(ratchet.unused_exceptions(rules, used),
                         ["exception fn_mut_state: borg_x.rs::gone matches nothing; remove it",
                          "exception fn_mut_state: borg_y.rs::* matches nothing; remove it"])

    def test_the_committed_exceptions_all_match(self):
        baseline = ratchet.load_baseline(ratchet.BASELINE)
        used = set()
        ratchet.measure(ratchet.SOURCE, baseline.get("exceptions", {}), list(ratchet.MEASURES), used=used)
        self.assertEqual(ratchet.unused_exceptions(baseline.get("exceptions", {}), used), [])

    def test_executor_file_is_exempt(self):
        self.assertEqual(self.count("fn g(st: &mut S) { borg_keypress(st, 1); }", "keypress",
                                    filename="borg_io.rs"), 0)

    def test_exception_by_function(self):
        code = "fn prompt(st: &mut S) { borg_keypress(st, 1); }\nfn other(st: &mut S) { borg_keypress(st, 1); }\n"
        rules = {"keypress": [{"file": "borg_x.rs", "fn": "prompt", "reason": "r"}]}
        self.assertEqual(self.count(code, "keypress", rules), 1)

    def test_exception_covers_the_signature(self):
        # A function item is its signature and its body: an engine type in
        # an excepted function's parameters is excepted with it.
        code = "fn take(st: &mut S, k: &engine::ObjectKind) { engine::f(); }\nfn other(k: &engine::ObjectKind) {}\n"
        rules = {"engine_in_borg": [{"file": "borg_x.rs", "fn": "take", "reason": "r"}]}
        self.assertEqual(self.count(code, "engine_in_borg", rules), 1)

    def test_exception_by_qualified_method(self):
        # Two impl blocks define a method of the same name: an exception
        # names one of them by its impl type and leaves the other counted.
        code = ("struct A; struct B;\n"
                "impl A { fn take(k: &engine::ObjectKind) {} }\n"
                "impl B { fn take(k: &engine::ObjectKind) {} }\n")
        rules = {"engine_in_borg": [{"file": "borg_x.rs", "fn": "A::take", "reason": "r"}]}
        self.assertEqual(self.count(code, "engine_in_borg", rules), 1)

    def test_bare_name_naming_two_methods_is_refused(self):
        code = ("struct A; struct B;\n"
                "impl A { fn take(k: &engine::ObjectKind) {} }\n"
                "impl B { fn take(k: &engine::ObjectKind) {} }\n")
        rules = {"engine_in_borg": [{"file": "borg_x.rs", "fn": "take", "reason": "r"}]}
        with self.assertRaisesRegex(ValueError, "A::take, B::take"):
            self.count(code, "engine_in_borg", rules)

    def test_type_name_naming_two_trait_methods_is_refused(self):
        # One type implements two traits with a method of the same name: the
        # type-qualified rule names both and is refused; the trait says which.
        code = ("struct A; trait One { fn take(); } trait Two { fn take(); }\n"
                "impl One for A { fn take() { let k: engine::ObjectKind; } }\n"
                "impl Two for A { fn take() { let k: engine::ObjectKind; } }\n")
        rules = {"engine_in_borg": [{"file": "borg_x.rs", "fn": "A::take", "reason": "r"}]}
        with self.assertRaisesRegex(ValueError, "<A as One>::take, <A as Two>::take"):
            self.count(code, "engine_in_borg", rules)
        rules = {"engine_in_borg": [{"file": "borg_x.rs", "fn": "<A as One>::take", "reason": "r"}]}
        self.assertEqual(self.count(code, "engine_in_borg", rules), 1)

    def test_exception_by_function_pattern(self):
        code = "fn dungeon_a(st: &mut BorgState) {}\nfn dungeon_b(st: &mut BorgState) {}\nfn other(st: &mut BorgState) {}\n"
        rules = {"fn_mut_state": [{"file": "borg_x.rs", "fn": "dungeon_*", "reason": "r"}]}
        self.assertEqual(self.count(code, "fn_mut_state", rules), 1)

    def test_goal_writes(self):
        code = '''fn f(st: &mut S) {
            st.borg.goal.type_0 = 1;
            b.goal.item -= 1;
            st.borg.goal.best_item[k] = 3;
            let g = &mut st.borg.goal;
            if st.borg.goal.type_0 == 1 || st.borg.goal.item <= 2 || st.borg.goal.item >= 2 {}
            let x = st.borg.goal.ware != 0;
        }'''
        self.assertEqual(self.count(code, "goal_writes"), 4)

    def test_note_with_state(self):
        code = 'fn f(st: &mut S) { borg_note(st, "a"); borg_note( st,"b"); borg_note(&st.log, "c"); borg_note(stx, "d"); }'
        self.assertEqual(self.count(code, "note_with_state"), 2)

    def test_mut_state_signatures(self):
        code = '''fn a(st: &mut BorgState) {}
        pub(crate) fn b<'a>(x: i32, st: &'a mut crate::state::BorgState) -> i32 { 0 }
        fn c(st: &BorgState) -> bool { true }
        fn d(f: impl Fn(&mut BorgState)) {}'''
        self.assertEqual(self.count(code, "fn_mut_state"), 3)
        self.assertEqual(self.count(code, "fn_ref_state"), 1)

    def test_engine_paths_and_imports(self):
        code = '''use crate::engine;
        use crate::engine::{self, randint1};
        fn f() { engine::cave_size(); randint1(3); crate::engine::turn(); }'''
        # `engine::` in the import list and two paths, and one imported name.
        self.assertEqual(self.count(code, "engine_in_borg"), 4)
        self.assertEqual(self.count(code, "engine_in_borg", filename="state.rs"), 0)

    def test_engine_rng(self):
        code = "fn f() { engine::randint0(3); engine::set_rand_state(true, 1); engine::rand_state(); engine::turn(); }"
        self.assertEqual(self.count(code, "engine_rng"), 3)

    def test_raw_ints(self):
        code = ("struct A { slot: u8, eq_slot: u8, r_idx: u16, count: i32 }\n"
                "fn f(dir: i32, item: i16, s: Slot, d: Dir, n: usize) { let x = slot: i32::from(1); }\n"
                "fn g(kidx: usize, book: i32, b_slot: i32, y: i32, x: i32) {}")
        # slot, eq_slot, r_idx, dir, item, kidx, book, b_slot; not count, n,
        # the typed slot and direction, a call `i32::from`, nor y and x
        self.assertEqual(self.count(code, "raw_ints"), 8)
        self.assertEqual(self.count(code, "raw_ints", filename="engine.rs"), 0)
        # #468: the new names, and index functions' return types
        code = ("struct G { shop: i16, ware: i16, art_idx: u8, first_living_unique: u32, numb_live_unique: i32 }\n"
                "fn t(hole: i32, ego_idx: usize) {}\n"
                "fn borg_slot(m: &Means, tval: i32) -> i32 { 0 }\n"
                "fn borg_slot_as(me: &Me) -> Option<i32> { None }\n"
                "fn find_idx(n: i32) -> Option<RaceIdx> { None }\n"
                "fn borg_wield_slot(item: &Item) -> Option<Slot> { None }\n"
                "fn count(n: i32) -> i32 { n }")
        # shop, ware, art_idx, first_living_unique, hole, ego_idx and the two
        # index functions; not the count, a typed return, nor a function
        # whose name is not an index
        self.assertEqual(self.count(code, "raw_ints"), 8)
        # #482: any `*_idx`/`*_index` name, and the `*_raw`/`raw` accessors
        # and `*_index` functions that hand out an index's raw integer
        code = ("struct S { activ_idx: i32, effect_index: u16, n_idx: Option<i32> }\n"
                "impl G { fn shop_raw(&self) -> i16 { 0 } fn raw(self) -> i32 { 0 } }\n"
                "fn f(shop_idx: u8, range_index: i32) {}\n"
                "fn line_index(n: usize) -> usize { n }\n"
                "fn raw_count() -> i32 { 0 }")
        # activ_idx, effect_index, shop_raw, raw, shop_idx, range_index and
        # line_index; not an Option field, nor a function whose name only
        # starts with raw
        self.assertEqual(self.count(code, "raw_ints"), 7)
        # #488 review: the donor's own class, book and spell indices
        code = ("struct C { cidx: u32, sidx: i32, bidx: i32, ridx_x: SpellIdx }\n"
                "fn class(cidx: u32) {} fn flags(sidx: i32) {} fn f(c: ClassIdx, s: SpellIdx) {}")
        # cidx, sidx, bidx and the two parameters; not a typed one
        self.assertEqual(self.count(code, "raw_ints"), 5)
        # #503: a bare `index` or `idx`, as a field, a parameter or a
        # closure's parameter; not a typed one, an untyped binding, a field
        # read, nor a name that only ends in `index` or `idx`
        code = ("struct E { index: u16, n: SpellIdx }\n"
                "fn timed(&self, idx: u32) {} fn s(index: SpellIdx) { let index = s.0; let v = e.index; }\n"
                "fn c() { let get = |index: u32| 0; }\n"
                "fn r(reindex: i32, rawidx: usize) {}")
        # index, idx and the closure's index
        self.assertEqual(self.count(code, "raw_ints"), 3)

    def test_field_exception(self):
        """#482: an exception can name one field of a struct."""
        code = ("struct S { activ_idx: i32, other_idx: i32 }\n"
                "struct T { activ_idx: i32 }\n"
                "fn f(activ_idx: i32) {}")
        rules = {"raw_ints": [{"file": "borg_x.rs", "fn": "S.activ_idx", "reason": "r"}]}
        # only S's field; not S's other field, T's field of the same name, nor
        # a parameter of that name
        self.assertEqual(self.count(code, "raw_ints", rules), 3)
        used = set()
        with TemporaryDirectory() as scratch:
            (Path(scratch) / "borg_x.rs").write_text(code)
            ratchet.measure(Path(scratch), rules, ["raw_ints"], used=used)
        self.assertEqual(ratchet.unused_exceptions(rules, used), [])
        # #509 review: a whole-file rule does not cover a field; only a rule
        # that names the field does. A position in a field's type is not a
        # field, so the whole-file rule still covers it.
        code = ("struct V { index: i32, n: i32 }\n"
                "fn f(index: i32) {}")
        star = {"raw_ints": [{"file": "borg_x.rs", "fn": "*", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", star), 1)
        named = {"raw_ints": star["raw_ints"] + [{"file": "borg_x.rs", "fn": "V.index", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", named), 0)
        self.assertEqual(ratchet.field_at("struct W { fp: Option<engine::F> }", 22), None)
        self.assertEqual(ratchet.field_at("struct W { fp: Option<engine::F> }", 11), "W.fp")
        # #509 re-review: a generic struct whose where clause holds a `;`
        # (`[u8; 4]`) still has its fields found, so `*` does not cover them
        # and a named rule does
        code = "struct G<T> where T: AsRef<[u8; 4]> { value: T, index: usize }\n"
        self.assertEqual(self.count(code, "raw_ints", star), 1)
        named = {"raw_ints": [{"file": "borg_x.rs", "fn": "G.index", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", named), 0)
        # a callback's parameter in a field's type is not the field: the
        # named rule excepts the field only. Outside a function nothing is
        # covered by `*` (#509 re-review), so under `*` both count
        code = "struct V { index: usize, callback: fn(index: usize) }\n"
        named = {"raw_ints": [{"file": "borg_x.rs", "fn": "V.index", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", named), 1)
        self.assertEqual(self.count(code, "raw_ints", star), 2)
        # a struct declared inside another's type owns its own fields
        code = "struct Outer { data: [u8; { struct Inner { index: usize } 1 }] }\n"
        self.assertEqual(ratchet.field_at(code, code.index("index")), "Inner.index")
        named = {"raw_ints": [{"file": "borg_x.rs", "fn": "Inner.index", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", named), 0)
        # attributes, visibility and a `->` in the generics; a tuple struct
        # has no named fields
        code = ("pub struct X<F: Fn() -> u8> {\n    #[doc(hidden)]\n    pub(crate) index: Vec<Option<(u8, u8)>>,\n"
                "    pub n: i32,\n}\nstruct T(u8, fn(index: usize));\n")
        self.assertEqual(sorted(v[0] for v in ratchet.struct_fields(code).values()), ["X.index", "X.n"])
        # #509 re-review: raw_ints fails closed outside functions. Each case
        # below is counted under `*` alone and excepted by its named rule
        # alone (which is then used): a tuple in a where clause, a `<` in a
        # const default and in an array length, raw identifiers.
        for code, item in (
                ("struct W<T> where (T,): Sized { value: T, index: usize }\n", "W.index"),
                ("struct C<const N: usize = { if 1 < 2 { 3 } else { 4 } }> { index: usize }\n", "C.index"),
                ("struct F { buf: [u8; (1 < 2) as usize], index: usize }\n", "F.index"),
                ("struct R { r#index: usize }\n", "R.index"),
                ("struct r#type { index: usize }\n", "type.index")):
            self.assertEqual(self.count(code, "raw_ints", star), 1, code)
            rule = {"raw_ints": [{"file": "borg_x.rs", "fn": item, "reason": "r"}]}
            self.assertEqual(self.count(code, "raw_ints", rule), 0, code)
            used = set()
            with TemporaryDirectory() as scratch:
                (Path(scratch) / "borg_x.rs").write_text(code)
                ratchet.measure(Path(scratch), rule, ["raw_ints"], used=used)
            self.assertEqual(ratchet.unused_exceptions(rule, used), [], code)
        # a position outside functions that no scanner names (an enum
        # variant's field, a union's field) counts even under `*`
        code = "enum E { A { index: usize } }\nunion N { index: usize, f: f32 }\n"
        self.assertEqual(self.count(code, "raw_ints", star), 2)
        # `*` still covers positions inside functions
        self.assertEqual(self.count("fn f(index: usize) {}\n", "raw_ints", star), 0)
        # a trait method declared without a body is named `Trait::method`
        code = "trait T { fn f(&self, index: i32) -> i32; }\n"
        self.assertEqual(self.count(code, "raw_ints", star), 1)
        rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "T::f", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", rule), 0)
        # a field rule that names two structs of the same name is refused
        code = "mod a { struct V { index: usize } }\nmod b { struct V { index: usize } }\n"
        rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "V.index", "reason": "r"}]}
        with self.assertRaises(ValueError):
            self.count(code, "raw_ints", rule)
        # #509 fourth review: a `fn` in a macro's matcher is not a function,
        # and the next item's `{` is not its body, so `*` does not cover
        # the field or the variant's field after it
        for tree in ("(fn marker) => ()", "($x:ident) => { fn marker }", "[fn marker] => []"):
            code = f"macro_rules! m {{ {tree} }}\nstruct S {{ index: usize }}\nenum E {{ A {{ index: usize }} }}\n"
            self.assertEqual(self.count(code, "raw_ints", star), 2, code)
            rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "S.index", "reason": "r"}]}
            self.assertEqual(self.count(code, "raw_ints", rule), 1, code)
        # a macro's body is not parsed (#514): a function its transcriber
        # defines is not one, so its parameter counts even under `*`
        code = "macro_rules! m { () => { fn g(index: usize) {} } }\n"
        self.assertEqual(self.count(code, "raw_ints", star), 1)
        # a trait declared in another's const block owns its own methods
        code = "trait Outer { const N: usize = { trait Inner { fn f(index: usize); } 1 }; }\n"
        for fn, n in (("Outer::f", 1), ("Inner::f", 0)):
            rule = {"raw_ints": [{"file": "borg_x.rs", "fn": fn, "reason": "r"}]}
            self.assertEqual(self.count(code, "raw_ints", rule), n, fn)
        # a method declared after a default body is still the trait's
        code = "trait T { fn g(&self) -> u8 { 1 } fn f(&self, index: usize); }\n"
        rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "T::f", "reason": "r"}]}
        self.assertEqual(self.count(code, "raw_ints", rule), 0)
        # a method rule that names two traits of the same name is refused
        code = ("mod a { trait T { fn f(&self, index: usize); } }\n"
                "mod b { trait T { fn f(&self, index: usize); } }\n")
        rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "T::f", "reason": "r"}]}
        with self.assertRaises(ValueError):
            self.count(code, "raw_ints", rule)

    def test_parser_items(self):
        # #514: the items come from a Rust parser; a text that does not
        # parse is an error, not a silent count
        with self.assertRaises(ValueError):
            ratchet.parse("fn f( {")
        text = ("impl<'a> From<A<'a>> for B<'a> { fn from(a: A<'a>) -> Self { todo!() } }\n"
                "struct r#S { r#type: u8 }\n"
                "trait T { fn f(&self, index: usize); fn g(&self) {} }\n")
        fns = {f.name: f for f in ratchet.functions(text)}
        # the impl block's type and trait, generics and all
        self.assertEqual((fns["from"].owner, fns["from"].trait), ("B", "From"))
        # a trait's default method is in no impl block
        self.assertEqual((fns["g"].owner, fns["g"].trait), (None, None))
        self.assertEqual([v[0] for v in ratchet.struct_fields(text).values()], ["S.type"])
        at = text.index("index")
        self.assertEqual(ratchet.decl_at(text, at)[0], "T::f")
        # a function in a test module is left out where the code blanks it
        text = "fn a() {}\n#[cfg(test)]\nmod tests { fn b() {} }\n"
        code = ratchet.without_tests(ratchet.blank(text))
        self.assertEqual([f.name for f in ratchet.functions(text, code)], ["a"])
        self.assertEqual([f.name for f in ratchet.functions(text)], ["a", "b"])

    def test_parser_review_521(self):
        # a byte order mark does not shift the offsets
        text = "﻿fn f(st: &mut BorgState) {}\n"
        fns = ratchet.functions(text)
        self.assertEqual([(f.name, text[f.start], f.signature[:4]) for f in fns], [("f", "{", "fn f")])
        self.assertEqual(self.count(text, "fn_mut_state"), 1)
        # the innermost declaration owns a parameter: a trait declared in
        # an array length inside another trait's method
        text = ("trait A { fn outer(&self, x: [u8; { trait B { fn inner(&self, index: usize); } 1 }]); }\n")
        self.assertEqual(ratchet.decl_at(text, text.index("index"))[0], "B::inner")
        # a macro_rules! body inside a function is not that function's code:
        # a rule naming the function does not cover it
        text = "fn outer() { macro_rules! m { () => { let index: usize = 0; } } }\n"
        rule = {"raw_ints": [{"file": "borg_x.rs", "fn": "outer", "reason": "r"}]}
        self.assertEqual(self.count(text, "raw_ints", rule), 1)
        # a trait's default method has no owner, but a function nested in an
        # impl method, inside a trait in a const, keeps the impl's owner
        text = ("struct A;\nimpl A { fn m(&self) { trait T { fn d(&self) {} "
                "const C: () = { fn local() {} }; } } }\n")
        fns = {f.name: f for f in ratchet.functions(text)}
        self.assertEqual(fns["d"].owner, None)
        self.assertEqual(fns["m"].owner, "A")
        self.assertEqual(fns["local"].owner, "A")

    def test_action_records(self):
        code = ("fn f() { st.borg.no_rest_prep = 3; b.see_inv -= 1; m.times += 1; if x.see_inv == 0 {} }\n"
                "fn g() { borg_delete_kill(st, 1); borg_flow_take::borg_delete_take(st, 2); }\n"
                "pub fn borg_delete_kill(st: &mut BorgState, i: i32) {}")
        # three writes and two deletions; not a comparison nor a definition
        self.assertEqual(self.count(code, "action_records"), 5)
        self.assertEqual(self.count(code, "action_records", filename="borg_execute.rs"), 0)

    def test_long_modules(self):
        # one position for a file over 1,500 lines, none at 1,500 or with
        # only blank lines after the 1,500th
        self.assertEqual(self.count("x\n" * 1501, "long_modules"), 1)
        self.assertEqual(self.count("x\n" * 1500, "long_modules"), 0)
        self.assertEqual(self.count("x\n" * 1500 + "\n\n", "long_modules"), 0)
        self.assertEqual(self.count("x\n" * 3000, "long_modules"), 1)

    def test_grid_pairs(self):
        # a `y`/`x` parameter pair of the same name, one position per pair;
        # an offset (`dy`, `dx`), a mismatched pair or a `loc` is not counted
        self.assertEqual(self.count("fn f(y: i32, x: i32) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(y1: i32, x1: i32, y2: i32, x2: i32) {}", "grid_pairs"), 2)
        self.assertEqual(self.count("fn f(q_y: i16, q_x: i16) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(dy: i32, dx: i32) {}", "grid_pairs"), 0)
        self.assertEqual(self.count("fn f(y1: i32, x2: i32) {}", "grid_pairs"), 0)
        self.assertEqual(self.count("fn f(grid: loc) {}", "grid_pairs"), 0)
        # either may be `mut`, and the `x, y` order counts too (#466 review)
        self.assertEqual(self.count("fn f(mut y: i32, mut x: i32) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(y: i32, mut x: i32) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(x: i32, y: i32) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(mut x: i32, y: i32) {}", "grid_pairs"), 1)
        self.assertEqual(self.count("fn f(dx: i32, dy: i32) {}", "grid_pairs"), 0)
        self.assertEqual(self.count("fn f(y1: i32, x1: i32, y2: i32, x2: i32) {}", "grid_pairs"), 2)

    def test_an_older_baseline_may_lack_a_new_measure(self):
        with TemporaryDirectory() as tmp:
            older = Path(tmp, "older.json")
            measures = {name: 5 for name in ratchet.MEASURES if name != "raw_ints"}
            older.write_text(json.dumps({"measures": measures}))
            self.assertNotIn("raw_ints", ratchet.load_baseline(older, older=True)["measures"])
            with self.assertRaises(ValueError):
                ratchet.load_baseline(older)

    def test_reading_may_rise_as_writing_falls(self):
        base = {"measures": {name: 5 for name in ratchet.MEASURES}}
        counts = {name: 5 for name in ratchet.MEASURES}
        counts["fn_mut_state"], counts["fn_ref_state"] = 3, 7
        problems, changed = ratchet.compare(counts, base)
        self.assertEqual(problems, [])
        self.assertEqual(len(changed), 2)
        counts["fn_ref_state"] = 8
        problems, _ = ratchet.compare(counts, base)
        self.assertEqual(problems, ["fn_ref_state rose from 5 to 8"])
        # no other measure trades
        counts["fn_ref_state"], counts["notice"] = 5, 6
        problems, _ = ratchet.compare(counts, base)
        self.assertEqual(problems, ["notice rose from 5 to 6"])

    def test_baseline_comparison(self):
        base = {"measures": {name: 5 for name in ratchet.MEASURES}}
        counts = {name: 5 for name in ratchet.MEASURES}
        self.assertEqual(ratchet.compare(counts, base), ([], []))
        counts["keypress"] = 6
        counts["notice"] = 4
        problems, lowered = ratchet.compare(counts, base)
        self.assertEqual(len(problems), 1)
        self.assertEqual(len(lowered), 1)

    def test_committed_baseline_matches_the_source(self):
        baseline = ratchet.load_baseline(ratchet.BASELINE)
        counts, _, _ = ratchet.measure(ratchet.SOURCE, baseline.get("exceptions", {}), list(ratchet.MEASURES))
        self.assertEqual(ratchet.compare(counts, baseline), ([], []))



class ModuleRecordTests(unittest.TestCase):
    """The writes the module records find behind a shared reference (#413)."""

    def test_self_methods_and_shared_cells(self):
        import modules
        codes = {"log.rs": """
pub struct NoteLog { pending: RefCell<Vec<u8>> }
impl NoteLog {
    fn suspend(&self) -> Vec<u8> { std::mem::take(&mut *self.pending.borrow_mut()) }
    fn count(&self) -> usize { self.pending.borrow().len() }
    fn clear(&mut self) { self.pending.borrow_mut().clear() }
}
""", "flow.rs": """
pub struct FlowMap { data: Rc<RefCell<Vec<u8>>> }
impl FlowMap {
    pub fn set_cost(&mut self, v: u8) { self.data.borrow_mut().push(v); }
    pub fn cost(&self) -> u8 { self.data.borrow()[0] }
}
pub fn spread(st: &mut BorgState, map: &mut FlowMap) { let d = map.data.clone(); d.borrow_mut().push(1); }
pub fn look(map: &FlowMap) -> u8 { map.cost() }
"""}
        methods, functions = modules.hidden_writers(codes, {"log": "NoteLog", "flow": "FlowState"})
        # a `&self` method that changes its cell; not a read, nor a `&mut self` method
        self.assertEqual(methods, {"suspend": "st.log"})
        # the flow map's writers, through its method or a function taking it;
        # the map's data is the flow work's latest map (O17)
        self.assertEqual(functions, {"set_cost": "st.work", "spread": "st.work"})

    def test_flow_work(self):
        """A module that changes the flow work beside a shared borrow, or lends
        it, records it (O17)."""
        import modules
        self.assertTrue(modules.WORK.search("fn f(st: &BorgState, w: &mut crate::borg_flow::FlowWork) {}"))
        self.assertTrue(modules.WORK.search("fn f(st: &BorgState, w: &mut FlowWork) {}"))
        self.assertTrue(modules.WORK.search("let m = crate::borg_flow::with_work(st, |st, w| g(st, w));"))
        self.assertFalse(modules.WORK.search("fn f(w: &FlowWork) -> (i32, i32) { w.first() }"))


if __name__ == "__main__":
    unittest.main()
