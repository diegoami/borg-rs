#!/usr/bin/env python3
"""The named list of functions that take `&BorgState` (Track O2, O12).

For every function item whose signature takes `&BorgState` (the ratchet's
`fn_ref_state` measure), the list gives why it takes the whole state rather
than the parts it reads, computed from its body:

* `parts`: the parts of the state it reads itself (`st.borg`, `st.cave`, ...);
* `hands on`: the functions it gives the whole state to, which take
  `&BorgState` or `&mut BorgState` themselves (or a view built from it:
  `Me::of(st)`, `Means::of(st)`, `Kit::view(st, ..)`);
* `table`: it is a check of a think table (`Run::Reads`, `Run::Decides`, ...)
  or a command table, whose signature takes the state.

A function that reads at most three parts and does none of the other
things could take its parts (harness/track-o/views.py); the list puts it in
a section of its own, with what keeps the tool from narrowing it.

    reflist.py            write docs/track-o/ref-functions.md
    reflist.py --check    fail if the committed list is not the source's
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mutlist  # noqa: E402
import ratchet  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/track-o/ref-functions.md"
REF = re.compile(r"(\w+)\s*:\s*&\s*(?:'\w+\s+)?(?:crate::state::)?BorgState\b")
MUT = re.compile(r"&\s*(?:'\w+\s+)?mut\s+(?:crate::state::)?BorgState\b")
VIEW = re.compile(r"\b(?:Me::of|Means::of|Kit::(?:view|copy_of|kit_of)|kit_of|Trials::new)\s*\(\s*(?:&\s*\*?\s*)?st\b")
PARTS = 3


def qualified_state_calls(body):
    """(type or None, name) of every call with the state as one of its
    arguments; `Type::name(..)` keeps its type (`Facts::of`)."""
    out = set()
    for m in re.finditer(r"(?:\b([A-Z]\w*)\s*::\s*)?(\w+)!?\s*\(", body):
        depth, j, start, args = 1, m.end(), m.end(), []
        while j < len(body) and depth:
            c = body[j]
            if c in "([{":
                depth += 1
            elif c in ")]}":
                depth -= 1
                if depth == 0:
                    args.append(body[start:j])
            elif c == "," and depth == 1:
                args.append(body[start:j])
                start = j + 1
            j += 1
        if any(mutlist.STATE_ARG.match(x) for x in args):
            out.add((m.group(1), m.group(2)))
    return sorted(out, key=lambda x: (x[0] or "", x[1]))


def collect(src=ratchet.SOURCE):
    fns = mutlist.load(src)
    by_name = defaultdict(list)
    for key in fns:
        by_name[key[1].split(" [")[0].split("::")[-1]].append(key)
    state_fns = {k for k, (p, f, b) in fns.items() if REF.search(f.signature) or MUT.search(f.signature)}
    checks = set()
    for path in ratchet.sources(src):
        checks |= set(re.findall(r"\b(?:run|function):\s*(?:Run::\w+\()?(\w+)", path.read_text()))
    methods = {f.name for (p, f, b) in fns.values() if f.owner}
    rows = []
    for key, (path, f, body) in sorted(fns.items()):
        m = REF.search(f.signature)
        if not m or MUT.search(f.signature):
            continue
        var = m.group(1)
        parts = sorted(set(re.findall(r"(?<!\w)(?<![\w)\]]\.)%s\s*\.\s*(\w+)" % re.escape(var), body)))
        body_st = body if var == "st" else re.sub(r"(?<![\w.])%s\b" % re.escape(var), "st", body)
        _, table = mutlist.state_calls(body_st)
        hands = set()
        for owner, n in qualified_state_calls(body_st):
            cands = [k for k in by_name.get(n, []) if k[0] == ratchet.module_file(path)] or by_name.get(n, [])
            if owner:
                # `Type::name(st)`: that type's function only
                cands = [k for k in by_name.get(n, []) if k[1].split(" [")[0] == f"{owner}::{n}"]
            for c in cands:
                if c in state_fns and c != key:
                    hands.add(c[1])
            if not cands:
                hands.add(n)
        if VIEW.search(body_st):
            hands.add("(a view: Me::of, Means::of, Kit)")
        if table:
            hands.add("(a check table)")
        if re.search(r"\b[A-Z]\w*\s*\{(?:\s*st\s*[,}]|[^}]*(?:,\s*st\s*[,}]|:\s*st\s*[,}]))|\b[A-Z]\w*\(\s*st\s*\)", body_st):
            hands.add("(an environment holding the state)")
        if re.search(r"\|[^|]*\|\s*[^;]*\bst\b", body_st) and not hands and not parts:
            hands.add("(a closure)")
        why = []
        if f.name in checks:
            why.append("table")
        if f.owner:
            why.append("method")
        if re.search(r"->\s*(?:Option<\s*)?&", f.signature):
            why.append("returns a borrow")
        if re.match(r"_", var):
            why.append("unused")
        if len(by_name.get(f.name, [])) > 1 or f.name in methods:
            why.append("name shared with another function or method")
        rows.append((ratchet.shown(path), key[1], parts, sorted(hands), why))
    return rows


def section(row):
    file, name, parts, hands, why = row
    if "table" in why:
        return "checks of a table"
    if hands:
        return "hands on the whole state"
    if len(parts) > PARTS:
        return f"reads more than {PARTS} parts"
    return "could take its parts"


def render(rows):
    by = defaultdict(list)
    for r in rows:
        by[section(r)].append(r)
    out = ["# Functions that take `&BorgState`", "",
           "Generated by `harness/track-o/reflist.py` (Track O2, O12); CI checks it",
           "is current. For each function: the parts of the state it reads itself,",
           "the functions it hands the whole state to, and what else keeps it on",
           "the whole state. A function that reads at most three parts and hands",
           "the state to nothing could take its parts (`harness/track-o/views.py`);",
           "its row says what the tool does not narrow (a method, a returned",
           "borrow, a name defined in several places or called another way).", ""]
    out.append(f"{len(rows)} functions (the ratchet's raw `fn_ref_state`, before its named exceptions). "
               + ", ".join(f"{k}: {len(v)}" for k, v in sorted(by.items())) + ".")
    cell = lambda xs: ", ".join(f"`{x}`" for x in xs) if xs else ""
    for sec in sorted(by):
        out += ["", f"## {sec}", "", "| file | function | reads | hands the state to | notes |", "|---|---|---|---|---|"]
        for file, name, parts, hands, why in by[sec]:
            out.append(f"| {file} | `{name}` | {cell('st.' + p for p in parts)} | {cell(hands)} | {', '.join(why)} |")
    return "\n".join(out) + "\n"


def main(argv):
    rows = collect()
    text = render(rows)
    bare = [f"{r[0]}::{r[1]}" for r in rows if section(r) == "could take its parts" and not r[4]]
    if bare:
        print("reflist: could take its parts, with no reason given: " + ", ".join(bare)
              + " (run harness/track-o/views.py)")
        return 1
    if "--check" in argv:
        if not OUT.is_file() or OUT.read_text() != text:
            print("reflist: docs/track-o/ref-functions.md is not current (run harness/track-o/reflist.py)")
            return 1
        print("reflist: the list is current")
        return 0
    OUT.write_text(text)
    print(f"reflist: wrote {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
