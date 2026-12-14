#!/usr/bin/env python3
"""The named list of functions that take `&mut BorgState` (Track O, O6).

For every function item whose signature takes `&mut BorgState` (the
ratchet's `fn_mut_state` measure), the list gives its phase and why it
needs the state mutably, computed from its body:

* `writes`: the state paths it assigns or borrows mutably (`st.borg.goal`,
  `st.flow`, ...), first two components;
* `lends`: engine calls that lend the state (`engine::f(st, ...)`): the
  engine may run the game or enter the Borg again;
* `calls`: the functions it calls with the state that take it mutably.

The phase comes from where the function lives: the update phase
(`borg_update.rs`, the notice and power in `borg_trait.rs`/`borg_power.rs`,
the message parse), the executor and key queue (`borg_execute.rs`,
`borg_io.rs`), the engine boundary (`engine.rs`, `borg.rs`), set-up
(`borg_init.rs`, `*init*`/`*free*` functions), the `^Z` commands
(`borg_commands.rs`), and the decisions (everything else, which decide and
act in one step as the donor's code does).

    mutlist.py            write docs/track-o/mut-functions.md
    mutlist.py --check    fail if the committed list is not the source's
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import kitcheck  # noqa: E402
import ratchet  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/track-o/mut-functions.md"
MUT = re.compile(r"&\s*(?:'\w+\s+)?mut\s+(?:crate::state::)?BorgState\b")
WRITE = re.compile(
    r"(?<!&)\bst\.(\w+)(?:\.(\w+))?(?:[\w.]|\[[^\]]*\])*\s*(?:[-+*/|&^]|<<|>>)?=(?!=)"
    r"|&mut\s+st\.(\w+)(?:\.(\w+))?"
)
# A transition of the goal record, or a mutating method on a state part.
MUTATE = re.compile(r"\bst\.(borg)\.(goal)\.\w+\(|\bst\.(\w+)\.(\w+)\.(?:push\w*|pop\w*|clear|fill|insert|remove|temp_push|set_\w+|init|free)\(")
LEND = re.compile(r"\bengine::(\w+)\s*\(\s*(?:&\s*mut\s*\*?\s*)?st\s*[,)]")

UPDATE_FILES = {"borg_update.rs", "borg_messages.rs", "borg_messages_react.rs", "borg_cave.rs",
                "borg_inventory_update.rs", "borg_item_update.rs", "borg_store_update.rs"}


def phase(path, name):
    f = ratchet.module_file(path)
    if f in ("borg_execute.rs", "borg_io.rs"):
        return "executor and key queue"
    if f in ("engine.rs", "borg.rs"):
        return "engine boundary"
    if f == "borg_init.rs" or re.search(r"(^|_)(init|free|prepare|reset)(_|$)", name):
        return "set-up"
    if f == "borg_commands.rs":
        return "^Z commands"
    if f in UPDATE_FILES or name.startswith(("borg_update", "borg_notice", "borg_cheat", "update_")) \
            or (f in ("borg_trait.rs", "borg_power.rs", "borg_home_notice.rs") and "trial" not in name):
        return "update"
    return "decision (decides and acts in one step)"


IMPL = re.compile(r"\bimpl\b(?:\s*<[^>{]*>)?\s+(?:[\w:]+(?:<[^>{]*>)?\s+for\s+)?([\w:]+)")
STATE_ARG = re.compile(r"^\s*(?:&\s*mut\s*\*\s*|&\s*\*\s*)?st\s*$")


def owners(code):
    """(start, end, owner) of every `impl` block."""
    spans = []
    for m in IMPL.finditer(code):
        k = code.find("{", m.end())
        if k < 0:
            continue
        depth, j = 0, k
        while j < len(code):
            depth += {"{": 1, "}": -1}.get(code[j], 0)
            if depth == 0:
                break
            j += 1
        spans.append((k, j, m.group(1).split("::")[-1]))
    return spans


def state_calls(body):
    """The callees (bare names) of every call with the state as one of its
    arguments, and whether the body runs a check table (`(check.run)(st)`,
    `check.run.call(st, rng)`, or `Run::call`'s `f(st)`/`f(st, rng)`)."""
    names = set()
    for m in re.finditer(r"(\w+)!?\s*\(", body):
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
        if any(STATE_ARG.match(x) for x in args):
            names.add(m.group(1))
    table = bool(re.search(r"\)\s*\(\s*st\s*\)|\.run\.call\(\s*st\b|Run::\w+\(f\)\s*=>\s*f\(st\b", body))
    return names, table


def load(src):
    """Every function (with test modules and the test-only files left out),
    keyed by module and its name qualified by the type of its `impl`
    block."""
    out = {}
    test_only = ratchet.test_files(src)
    for path in ratchet.sources(src):
        if path in test_only:
            continue
        raw = path.read_text()
        code = ratchet.blank(raw)
        spans = owners(code)
        tests = [m.start() for m in re.finditer(r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+", code)]
        for f in ratchet.functions(raw, code):
            sig_start = f.start - len(f.signature)
            if any(t < sig_start for t in tests) and any(t < sig_start and _block_end(code, t) > sig_start for t in tests):
                continue
            owner = [o for (k, j, o) in spans if k < sig_start < j]
            name = f"{owner[-1]}::{f.name}" if owner else f.name
            line_start = code.rfind("\n", 0, sig_start)
            attrs = re.findall(r"#\[cfg\(([^\]]*)\)\]", raw[code.rfind("\n\n", 0, line_start) + 1:line_start])
            if attrs:
                name += f" [cfg({attrs[-1]})]"
            out[(ratchet.module_file(path), name)] = (path, f, code[f.start:f.end])
    return out


def _block_end(code, t):
    k = code.find("{", t)
    depth, j = 0, k
    while j < len(code):
        depth += {"{": 1, "}": -1}.get(code[j], 0)
        if depth == 0:
            return j
        j += 1
    return len(code)


def collect(src=ratchet.SOURCE):
    fns = load(src)
    by_name = defaultdict(list)
    for key in fns:
        by_name[key[1].split("::")[-1]].append(key)
    mut = {k: v for k, v in fns.items() if MUT.search(v[1].signature)}
    # the methods that take `&mut self`
    mut_methods = {f.name for (path, f, body) in fns.values() if re.search(r"&\s*(?:'\w+\s+)?mut\s+self\b", f.signature)}
    # the functions named in the check tables (`Check { name, run: f }`)
    checks = set()
    for path in ratchet.sources(src):
        checks |= set(re.findall(r"\b(?:run|function):\s*(?:Run::\w+\()?(\w+)", path.read_text()))
    rows = []
    for key, (path, f, body) in sorted(mut.items()):
        writes = set()
        for m in WRITE.finditer(body):
            a, b = (m.group(1), m.group(2)) if m.group(1) else (m.group(3), m.group(4))
            writes.add(f"st.{a}.{b}" if b else f"st.{a}")
        for m in MUTATE.finditer(body):
            a, b = (m.group(1), m.group(2)) if m.group(1) else (m.group(3), m.group(4))
            writes.add(f"st.{a}.{b}")
        lends = sorted({m.group(1) for m in LEND.finditer(body)})
        names, table = state_calls(body)
        calls = set()
        for n in names:
            # this file's definition, else any file's
            cands = [k for k in by_name.get(n, []) if k[0] == ratchet.module_file(path)] or by_name.get(n, [])
            for c in cands:
                if c in mut and c != key:
                    calls.add(c[1])
        for m in re.finditer(r"\bst\.(\w+)(?:\.(\w+))?(?:[\w.]|\[[^\]]*\])*\.(\w+)\s*\(", body):
            if m.group(3) in mut_methods:
                writes.add(f"st.{m.group(1)}.{m.group(2)}" if m.group(2) else f"st.{m.group(1)}")
        for m in re.finditer(r"let\s+BorgState\s*\{([^}]*)\}\s*=\s*(?:&\s*mut\s*\*?\s*)?st\b", body):
            for part in re.findall(r"\b(\w+)\b(?!\s*:)", m.group(1)):
                if part != "..":
                    writes.add(f"st.{part}")
        if re.search(r"\b[A-Z]\w*\s*\{(?:\s*st\s*[,}]|[^}]*(?:,\s*st\s*[,}]|:\s*st\s*[,}]))|\b[A-Z]\w*\(\s*st\s*\)", body):
            calls.add("(an environment holding the state)")
        if table:
            calls.add("(a check table)")
        if re.search(r"\|\s*\w+\s*:\s*&\s*mut\s+BorgState", body):
            calls.add("(a closure taking the state mutably)")
        if f.name in checks:
            writes.add("(in a check or command table: the table's signature)")
        if re.search(r"->\s*&\s*mut\s+BorgState", f.signature):
            writes.add("(hands out the state mutably)")
        rows.append((phase(path, f.name), ratchet.shown(path), key[1], sorted(writes), lends, sorted(calls)))
    return rows


def render(rows):
    by = defaultdict(list)
    for r in rows:
        by[r[0]].append(r)
    out = ["# Functions that take `&mut BorgState`", "",
           "Generated by `harness/track-o/mutlist.py` (Track O, O6); CI checks it",
           "is current. For each function: the state it writes (first two path",
           "components), the engine calls that lend it the state, and the",
           "functions it calls that take the state mutably (a method call is",
           "resolved by name, so it lists every owner of that method name).",
           "A row's reasons are what its body shows; a function in a check",
           "or command table takes the state mutably because the table's",
           "signature does.", ""]
    out.append(f"{len(rows)} functions (the ratchet's raw `fn_mut_state`: test modules and test-only files are left out). " + ", ".join(f"{k}: {len(v)}" for k, v in sorted(by.items())) + ".")
    for ph in sorted(by):
        out += ["", f"## {ph}", "", "| file | function | writes | lends | calls |", "|---|---|---|---|---|"]
        for _, file, name, w, l, c in by[ph]:
            cell = lambda xs: ", ".join(f"`{x}`" for x in xs) if xs else ""
            out.append(f"| {file} | `{name}` | {cell(w)} | {cell(l)} | {cell(c)} |")
    return "\n".join(out) + "\n"


def main(argv):
    rows = collect()
    text = render(rows)
    unexplained = [f"{r[1]}::{r[2]}" for r in rows if not (r[3] or r[4] or r[5])]
    if unexplained:
        print("mutlist: no reason found for " + ", ".join(unexplained))
        return 1
    if "--check" in argv:
        if not OUT.is_file() or OUT.read_text() != text:
            print("mutlist: docs/track-o/mut-functions.md is not current (run harness/track-o/mutlist.py)")
            return 1
        print("mutlist: the list is current")
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text)
    print(f"mutlist: wrote {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
