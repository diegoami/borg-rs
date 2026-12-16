#!/usr/bin/env python3
"""The module records (Track O, O9): what each module reads and writes.

For every module of borg-rs/src (test modules and the test-only files
left out), computed from
its source:

* `owns`: the parts of `BorgState` whose type the module defines;
* `writes`: the state it assigns, borrows mutably or changes through a
  `&mut self` method, through `st` (first two path components; the
  functions that take `&mut BorgState`, as `mut-functions.md` lists them);
* `reads`: the parts of the state it reads through `st` (a part it
  writes whole is not repeated; one it writes in places is);
* `views`: whether it computes on the Borg's records through a loadout
  (`Kit`, `Me`, `HomeState`), the O4 views that read the records without
  the live state, or through the means view (`Means`, #432), whose fields
  (`m.borg`) count as reads of the same parts;
* `lends the state to`: the modules whose mutating functions it calls
  with the state;
* `game`: what it reads of the game: the game view (`st.game`, the live
  values the update reads at the boundary), the knowledge table (static
  game data), and the engine directly (`engine::`, the boundary and the
  ratchet's named exceptions);
* `records`: what it appends to through a shared reference: the command
  log (`st.cmds`, through `borg_execute`) and the note log (`st.log`,
  through `borg_note`), and any part it changes through a cell on a state
  path (`st.x.borrow_mut()`, `.set(`, `.replace(`), and (O16, #413) the
  writes hidden behind a method or function: a `&self` method of a
  state part's type that changes a cell of its own, called on that part
  (`st.log.suspend()`), and a function that writes a value whose cell the
  state shares (`SHARED`: the flow map, whose data is the flow work's
  `latest`, `st.work`), called anywhere in the module, and (O17) the flow
  work (`st.work`), which a function changes through a `&mut FlowWork`
  parameter or lends with `with_work`. The game view's
  caches (its `&self` reads remember the engine's answers) are not
  listed: they hold what the engine answered, not the Borg's state;
* `draws` and `screen`: whether its functions take the generator (O8) or
  the screen (O7).

    modules.py            write docs/track-o/modules.md
    modules.py --check    fail if the committed records are not the source's
"""
import re
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mutlist  # noqa: E402
import ratchet  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "docs/track-o/modules.md"
SRC = ratchet.SOURCE
TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*(?:;|\{)")
CELL_WRITE = re.compile(r"(?<![\w.])st\.(\w+)(?:\.\w+|\.0)*\.(?:borrow_mut|set|replace)\s*\(")
# a cell-holding type whose cell the state shares, and the part it is shared
# with (the flow map's data is the flow work's `latest`, borg_flow.rs)
SHARED = {"FlowMap": "st.work"}
# O17: a function that changes the flow work beside a shared borrow of the
# state, or a function that lends it (borg_flow.rs, `FlowWork`, `with_work`)
WORK = re.compile(r"\b\w+\s*:\s*&\s*mut\s+(?:crate::borg_flow::)?FlowWork\b|\bwith_work\s*\(")
# the game view's own caches: `&self` reads that remember the engine's answers
CACHES = {"LiveGame", "GameView", "Lazy", "Objects", "Squares"}
IMPL = re.compile(r"\bimpl\b[^{;]*?\b(\w+)\s*(?:<[^{;]*>)?\s*\{")
FN = re.compile(r"\bfn\s+(\w+)\s*(?:<[^>(]*>)?\s*\(([^)]*)\)")
SELF_CELL = re.compile(r"\bself\.[\w.]*\.(?:borrow_mut|set|replace|take)\s*\(")
ANY_CELL = re.compile(r"\.(?:borrow_mut|set|replace|take)\s*\(")
STATE_PATH = re.compile(r"(?<![\w.])st\.(\w+)(?:\.([a-z_]\w*)\b(?!\s*\())?")

# the parts the means view holds (borg_danger.rs, `Means`)
MEANS = {"borg", "traits", "items", "trait_swap", "home", "game", "magic", "item_val", "act"}


def without_tests(code):
    """The code with test modules (and `#[cfg(test)]` items) blanked."""
    out = list(code)
    for m in TEST_MOD.finditer(code):
        if code[m.end() - 1] == ";":
            continue
        end = mutlist._block_end(code, m.start())
        for k in range(m.start(), end + 1):
            if out[k] != "\n":
                out[k] = " "
    return "".join(out)


def hidden_writers(codes, fields):
    """The methods and functions that write the state behind a shared
    reference (O16, #413): (methods: name -> part, functions: name -> part).

    A method is a `&self` method of a state part's type that changes a cell
    of its own (it is counted where it is called on that part); a function
    is a method of a `SHARED` type that changes its cell, or a function
    taking a `SHARED` type whose body changes a cell (counted wherever it is
    called; its name is defined once in the crate)."""
    part_of = {t: f"st.{f}" for f, t in fields.items() if t not in CACHES}
    defined = defaultdict(int)
    methods, functions = {}, {}
    for code in codes.values():
        impls = [(m.start(), m.group(1)) for m in IMPL.finditer(code)]
        for f in FN.finditer(code):
            name, params = f.group(1), f.group(2)
            defined[name] += 1
            body = code[f.end():mutlist._block_end(code, f.start())]
            owner = next((t for start, t in reversed(impls) if start < f.start()), None)
            is_self = re.match(r"\s*&\s*(?:'\w+\s+)?(?:mut\s+)?self\b", params)
            if is_self and owner in part_of and SELF_CELL.search(body) and not params.lstrip().startswith("&mut"):
                methods[name] = part_of[owner]
            elif is_self and owner in SHARED and SELF_CELL.search(body):
                functions[name] = SHARED[owner]
            elif not is_self:
                for t, part in SHARED.items():
                    if re.search(r"\b" + t + r"\b", params) and ANY_CELL.search(body):
                        functions[name] = part
    return methods, {n: p for n, p in functions.items() if defined[n] == 1}


def _module(shown):
    """The module file of a file as the records show it (`stem/part.rs`)."""
    return shown.split("/")[0] + ".rs" if "/" in shown else shown


def state_fields():
    """BorgState's fields: name -> type name."""
    code = ratchet.blank((SRC / "state.rs").read_text())
    m = re.search(r"pub struct BorgState\s*\{", code)
    body = code[m.end():mutlist._block_end(code, m.start())]
    return {f: t.split("::")[-1] for f, t in re.findall(r"pub\s+(\w+)\s*:\s*([\w:]+)", body)}


def main(argv):
    fields = state_fields()
    # a module with its parts (O14) is one module
    files = defaultdict(list)
    tests = ratchet.test_files(SRC)
    for p in ratchet.sources(SRC):
        if p not in tests:
            files[ratchet.module_file(p)].append(p)
    codes = {name: "\n".join(without_tests(ratchet.blank(p.read_text())) for p in ps) for name, ps in files.items()}
    # where each type is defined
    defined = {}
    for name, code in codes.items():
        for t in re.findall(r"\bpub(?:\([^)]*\))?\s+struct\s+(\w+)", code):
            defined.setdefault(t, name)
    owns = defaultdict(list)
    for f, t in fields.items():
        if t in defined:
            owns[defined[t]].append(f"st.{f}")

    hidden_methods, hidden_functions = hidden_writers(codes, fields)

    rows = mutlist.collect()
    writes = defaultdict(set)
    calls = defaultdict(set)
    mut_fns = defaultdict(list)
    fn_file = defaultdict(set)
    rows = [(ph, _module(file), name, w, l, c) for ph, file, name, w, l, c in rows]
    for _, file, name, w, _, c in rows:
        fn_file[name.split(" [")[0].split("::")[-1]].add(file)
    for _, file, name, w, _, c in rows:
        mut_fns[file].append(name)
        writes[file] |= {x for x in w if x.startswith("st.")}
        for callee in c:
            for other in fn_file.get(callee.split(" [")[0].split("::")[-1], ()):
                if other != file:
                    calls[file].add(other)

    out = ["# Module records", "",
           "Generated by `harness/track-o/modules.py` (Track O, O9); CI checks it",
           "is current. For each module (its test modules left out): the state it",
           "owns, writes (first two path components) and reads (by part) through",
           "`st`, whether it computes on the Borg's",
           "records through a loadout view (`Kit`, `Me`: O4) or the means view",
           "(`Means`, whose fields it counts as reads of the same parts: #432), the modules it lends",
           "the state to mutably, what it reads of the game (the game view, the",
           "knowledge table, the engine directly), and whether it draws from the",
           "generator (O8) or acts on the screen (O7). `writes` and the mutating",
           "functions come from [mut-functions.md](mut-functions.md); `records` are",
           "the appends through a shared reference (the command log `st.cmds`, the",
           "note log `st.log`, a cell on a state path, and a write hidden behind",
           "a `&self` method or behind the flow map, which shares its cell with",
           "the flow work's `latest`, named after the method or function: O16, and",
           "the flow work `st.work`, changed through `&mut FlowWork` or lent with",
           "`with_work`: O17); the game",
           "view's caches of the engine's answers are not listed; a write made",
           "through a local name for a part (`let b = &mut st.borg`) shows as the",
           "part's mutable borrow.", ""]
    head = len(out)
    summary = []
    for name in sorted(files):
        code = codes[name]
        refs = set()
        for m in STATE_PATH.finditer(code):
            a, b = m.group(1), m.group(2)
            if a not in fields:
                continue
            refs.add(f"st.{a}.{b}" if b else f"st.{a}")
        w = sorted(writes[name])
        # reads by part: the parts it uses other than through its writes
        r = sorted({"st." + x.split(".")[1] for x in refs} - {x for x in w if x.count(".") == 1}
                   - {"st." + x.split(".")[1] for x in refs if x in w and x.count(".") == 1})
        # reads through the means view (#432): `m.borg` in a function that
        # takes `m: &Means` reads `st.borg`
        for var in set(re.findall(r"(\w+)\s*:\s*&\s*(?:'\w+\s+)?Means\b", code)):
            for m in re.finditer(r"(?<![\w.])%s\s*\.\s*(\w+)" % re.escape(var), code):
                if m.group(1) in MEANS:
                    r.append("st." + m.group(1))
        r = sorted(set(r))
        views = sorted({v for v in ("Kit", "Me", "Means", "HomeState") if re.search(r"\b" + v + r"\b", code)})
        game = []
        if re.search(r"\bst\.game\b|\bGameView\b|\bgame_view::", code) or "st.game" in r:
            game.append("game view")
        if re.search(r"\bknowledge::", code):
            game.append("knowledge table")
        n_engine = len(re.findall(r"\bengine::", code))
        if n_engine:
            game.append(f"engine ({n_engine} uses)")
        records = set()
        if re.search(r"\bborg_execute\s*\(", code) or name == "borg_execute.rs" and "st.cmds" in code:
            records.add("st.cmds")
        if re.search(r"\bborg_note(?:_bytes)?\s*\(", code):
            records.add("st.log")
        records |= {f"st.{m.group(1)}" for m in CELL_WRITE.finditer(code) if m.group(1) in fields}
        for method, part in hidden_methods.items():
            if re.search(r"(?<![\w.])" + re.escape(part) + r"\." + method + r"\s*\(", code):
                records.add(f"{part} ({method})")
        for function, part in hidden_functions.items():
            if re.search(r"(?<!fn )\b" + function + r"\s*\(", code):
                records.add(f"{part} ({function})")
        if WORK.search(code):
            records.add("st.work (the flow work)")
        draws = bool(re.search(r"\brng\s*:\s*&\s*mut\s+dyn\s+(?:crate::rng::)?Draw\b", code))
        screen = bool(re.search(r"\bscreen\s*:\s*&\s*mut\s+dyn\s+(?:crate::screen::)?Screen\b", code))
        if not (owns[name] or w or r or views or game or mut_fns[name] or draws or screen or records):
            continue
        cell = lambda xs: ", ".join(f"`{x}`" for x in xs) if xs else "nothing"
        out += [f"## {name}", ""]
        out.append(f"- owns: {cell(owns[name])}")
        out.append(f"- writes: {cell(w)}" + (f" ({len(mut_fns[name])} functions take the state mutably)" if mut_fns[name] else ""))
        out.append(f"- reads: {cell(r)}")
        if records:
            out.append(f"- records: {cell(sorted(records))}")
        if views:
            out.append(f"- views: {cell(views)}")
        if calls[name]:
            out.append(f"- lends the state to: {cell(sorted(calls[name]))}")
        out.append(f"- game: {', '.join(game) if game else 'nothing'}")
        if draws or screen:
            out.append("- takes: " + ", ".join(x for x, y in (("the generator", draws), ("the screen", screen)) if y))
        out.append("")
        summary.append(name)
    out.insert(head, f"{len(summary)} modules.\n")
    text = "\n".join(out).rstrip("\n") + "\n"

    if "--check" in argv:
        if not OUT.is_file() or OUT.read_text() != text:
            print("modules: docs/track-o/modules.md is not current (run harness/track-o/modules.py)")
            return 1
        print("modules: the records are current")
        return 0
    OUT.write_text(text)
    print(f"modules: wrote {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
