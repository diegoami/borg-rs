#!/usr/bin/env python3
"""Count the Track O ratchet measures over borg-rs/src and compare them.

Every measure is a count of source positions in the Rust Borg, computed on
the source with comments, string literals and character literals blanked
out (so text in a note or a doc comment never counts). A count may not rise
above `baseline.json`; a change that lowers one updates the baseline in the
same change (`--update`). The exact definitions are in MEASURES below and
in docs/TRACK-O.md, section "Ratchet definitions".

Exceptions are named in `baseline.json` under "exceptions": a list of
{"file", "fn", "reason"} per measure. `fn` is the name of the enclosing
function (the innermost `fn` item that contains the position), a shell
pattern of such names (`dungeon_*`), one field of a struct outside any
function (`Struct.field`, #482), or "*" for the whole file. A struct field
is excepted only by a rule that names it: "*" does not cover fields (#509
review). Positions inside an exception do not count. Every exception has
a reason, and the list is printed so that a reviewer sees it grow; an exception
that excepts nothing fails the check (#437).
"""
import argparse
from fnmatch import fnmatchcase
from collections import Counter
from dataclasses import dataclass
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "borg-rs/src"
BASELINE = Path(__file__).resolve().with_name("baseline.json")


def blank(text):
    """Return text with comments, strings and char literals replaced by spaces.

    Newlines are kept, so offsets and line numbers are preserved.
    """
    out = list(text)
    i, n = 0, len(text)

    def wipe(start, end):
        for k in range(start, end):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = n if end < 0 else end
            wipe(i, end)
            i = end
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            wipe(i, j)
            i = j
        elif (c in "rb" and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_"))
              and re.match(r'(?:br|r)#*"', text[i:i + 260])):
            m = re.match(r'(?:br|r)(#*)"', text[i:])
            hashes = m.group(1)
            start = i + m.end()
            end = text.find('"' + hashes, start)
            end = n if end < 0 else end + 1 + len(hashes)
            wipe(i, end)
            i = end
        elif c == '"' or (c == "b" and text.startswith('b"', i)
                          and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_"))):
            j = i + (2 if c == "b" else 1)
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            wipe(i, j + 1)
            i = j + 1
        elif c == "'" or (c == "b" and text.startswith("b'", i)
                          and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_"))):
            j = i + (2 if c == "b" else 1)
            m = re.match(r"(?:\\u\{[0-9a-fA-F_]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'\n])'", text[j:j + 12])
            if m:
                wipe(i, j + m.end())
                i = j + m.end()
            else:
                i += 1  # a lifetime or a label
        else:
            i += 1
    return "".join(out)


@dataclass(frozen=True)
class Function:
    name: str
    start: int
    end: int
    signature: str
    owner: str = None
    trait: str = None

    @property
    def qualified(self):
        """The name qualified by the type of its `impl` block (`Kit::notice`)."""
        return f"{self.owner}::{self.name}" if self.owner else self.name

    @property
    def full(self):
        """The name qualified by its type and, in a trait's `impl` block, by
        the trait (`<A as One>::take`): one function of the file."""
        return f"<{self.owner} as {self.trait}>::{self.name}" if self.trait else self.qualified


FN = re.compile(r"\bfn\s+([A-Za-z_]\w*)")
IMPL = re.compile(r"\bimpl\b(?:\s*<[^>{]*>)?\s+(?:([\w:]+)(?:<[^>{]*>)?\s+for\s+)?([\w:]+)")


def impl_blocks(code):
    """(start, end, type, trait) of every `impl` block's body (trait `None`
    for an inherent block)."""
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
        trait = m.group(1).split("::")[-1] if m.group(1) else None
        spans.append((k, j, m.group(2).split("::")[-1], trait))
    return spans


def functions(code):
    """Every `fn` item with a body: its name, body span, signature and the
    type of the `impl` block it is defined in (innermost)."""
    found = []
    impls = impl_blocks(code)
    for m in FN.finditer(code):
        depth, j = 0, m.end()
        while j < len(code):
            ch = code[j]
            if ch in "(<[":
                depth += 1
            elif ch in ")>]":
                # `->` and `=>` are not closing angle brackets.
                if not (ch == ">" and code[j - 1] in "-="):
                    depth -= 1
                    # A bracket closed that the signature never opened, or
                    # a `}`, ends the token tree the `fn` sits in (a macro's
                    # matcher, `(fn marker) => ...`): it is not an item, and
                    # the next item's `{` is not its body (#509 fourth
                    # review).
                    if depth < 0:
                        break
            elif ch == "}":
                break
            elif ch == ";" and depth <= 0:
                break
            elif ch == "{" and depth <= 0:
                break
            j += 1
        if j >= len(code) or code[j] != "{":
            continue
        signature = code[m.start():j]
        level, k = 0, j
        while k < len(code):
            if code[k] == "{":
                level += 1
            elif code[k] == "}":
                level -= 1
                if level == 0:
                    break
            k += 1
        owner = [(t, tr) for (a, b, t, tr) in impls if a < m.start() < b]
        found.append(Function(m.group(1), j, k + 1, signature, *(owner[-1] if owner else (None, None))))
    return found


STRUCT = re.compile(r"\bstruct\s+(?:r#)?(\w+)")
TRAIT = re.compile(r"\btrait\s+(?:r#)?(\w+)")


class _Depth:
    """Bracket depth for the item scanners: `(`, `[` and `{` nest as
    usual; `<` and `>` count only outside them, where they can only be
    generics, so a comparison inside an expression (`{ 1 < 2 }`,
    `[u8; (1 < 2) as usize]`) cannot unbalance them. `->` and `=>` are not
    brackets (#509 re-review)."""

    def __init__(self):
        self.other = self.angle = 0

    def step(self, code, j):
        """Account for the character at `j`; return the next index."""
        c = code[j]
        if c in "-=" and code[j + 1:j + 2] == ">":
            return j + 2
        if c in "([{":
            self.other += 1
        elif c in ")]}":
            self.other -= 1
        elif self.other == 0 and c == "<":
            self.angle += 1
        elif self.other == 0 and c == ">":
            self.angle -= 1
        return j + 1

    @property
    def top(self):
        return self.other == 0 and self.angle == 0


def struct_body(code, j):
    """The `{` that opens a struct's named-field body, scanning from `j`
    (after the struct's name) at the outer bracket depth: generics and a
    where clause may hold `;`, `(`, `{` or `}` inside brackets, so only a
    `{` or `;` at depth 0 counts, and a `(` at depth 0 opens a tuple
    struct's fields only before a `where` (#509 re-review). None for a
    tuple or unit struct."""
    d, after_where = _Depth(), False
    while j < len(code):
        c = code[j]
        if d.top:
            if c == "{":
                return j
            if c == ";" or (c == "(" and not after_where):
                return None
            if re.match(r"where\b", code[j:]) and not re.match(r"\w", code[j - 1]):
                after_where = True
        j = d.step(code, j)
    return None


def struct_fields(code):
    """`{position: ("Struct.field", body offset)}` for every named field of
    every struct in `code`: a name followed by `:` (not `::`) at the top
    level of the struct's body, after the body's `{` or a `,`, its
    attributes and its visibility. A name inside a field's type (a
    callback's parameter, a path, a struct declared in a const block) is
    not one of this struct's fields; a struct declared inside another is its
    own owner. A raw identifier (`r#index`) is named without its `r#`
    (#509 re-review)."""
    fields = {}
    for m in STRUCT.finditer(code):
        body = struct_body(code, m.end())
        if body is None:
            continue
        d, j, expect = _Depth(), body + 1, True
        while j < len(code):
            c = code[j]
            if d.top and c == "}":
                break
            if d.top and c == ",":
                expect = True
                j += 1
                continue
            if d.top and expect:
                rest = code[j:]
                skip = re.match(r"\s+|#\s*\[|pub\s*\([^)]*\)|pub\b", rest)
                if skip and skip.group(0).lstrip().startswith("#"):
                    # an attribute: skip to its closing `]`
                    k, n = j + skip.end(), 1
                    while k < len(code) and n:
                        n += {"[": 1, "]": -1}.get(code[k], 0)
                        k += 1
                    j = k
                    continue
                if skip:
                    j += skip.end()
                    continue
                name = re.match(r"(r#)?(\w+)\s*:(?!:)", rest)
                if name:
                    # the measure's match is on the name, after any `r#`
                    at = j + (2 if name.group(1) else 0)
                    fields[at] = (f"{m.group(1)}.{name.group(2)}", body)
                expect = False
                continue
            j = d.step(code, j)
    return fields


_FIELDS = {}


def field_at(code, pos):
    """`Struct.field` for a position on the name of a named field of a
    struct definition, or None (#482, #509 review and re-review)."""
    found = _field_entry(code, pos)
    return found[0] if found else None


def _field_entry(code, pos):
    """`("Struct.field", body offset)` for a field name at `pos`, or None;
    the body offset tells two structs of the same name apart."""
    if code not in _FIELDS:
        _FIELDS.clear()
        _FIELDS[code] = struct_fields(code)
    return _FIELDS[code].get(pos)


def decl_at(code, pos):
    """`("Trait::method", body offset)` for a position in the signature of
    a trait method declared without a body (`fn name(...) -> T;`), which no
    function contains, or None (#509 re-review). The trait is the innermost
    one whose body holds `pos`, and the method is declared at the top level
    of that body, so a trait declared inside another's const block is its
    own owner; the body offset tells two traits of one name apart (#509
    fourth review)."""
    best = None
    for m in TRAIT.finditer(code, 0, pos):
        body = code.find("{", m.end())
        if body < 0 or body > pos:
            continue
        depth, j = 0, body
        while j < len(code):
            depth += {"{": 1, "}": -1}.get(code[j], 0)
            if depth == 0:
                break
            j += 1
        if body < pos < j and (best is None or body > best[1]):
            best = (m.group(1), body)
    if best is None:
        return None
    trait, body = best
    # the last `fn` at the top level of the trait's body before `pos`, with
    # no `;`, `{` or `}` at that level between it and `pos`
    d, j, last = _Depth(), body + 1, None
    while j < pos:
        if d.top:
            if code[j] in ";{}":
                last = None
            else:
                f = re.match(r"\bfn\s+(?:r#)?(\w+)", code[j:])
                if f and not re.match(r"\w", code[j - 1]):
                    last = f.group(1)
                    j += f.end()
                    continue
        j = d.step(code, j)
    if last is None:
        return None
    return (f"{trait}::{last}", body)


# Measures whose positions outside a function (a struct field, a trait
# method's declaration) are excepted only by a rule that names the item:
# `*` and other patterns cover their positions inside functions only, so a
# position the item scanners cannot name counts instead of being excepted
# unseen (fail closed, #509 re-review).
NAMED_OUTSIDE_FUNCTIONS = {"raw_ints"}


def enclosing(funcs, pos):
    """The innermost function item containing `pos`: its signature or its
    body (an item starts at its `fn`)."""
    best = None
    for f in funcs:
        item_start = f.start - len(f.signature)
        if item_start <= pos < f.end and (best is None or item_start > best.start - len(best.signature)):
            best = f
    return best


def is_definition(code, pos):
    return re.search(r"\bfn\s+$", code[max(0, pos - 16):pos]) is not None


def in_use_item(code, pos):
    line_start = code.rfind(";", 0, pos)
    brace = code.rfind("}", 0, pos)
    start = max(line_start, brace) + 1
    return re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?use\b", code[start:pos]) is not None


def calls(name_pattern):
    pattern = re.compile(r"\b(?:%s)\b" % name_pattern)

    def find(path, code):
        for m in pattern.finditer(code):
            if is_definition(code, m.start()) or in_use_item(code, m.start()):
                continue
            # A field or a method of the same name is not the function.
            if code[:m.start()].rstrip().endswith("."):
                continue
            yield m.start()
    return find


def regex(pattern, flags=0):
    compiled = re.compile(pattern, flags)

    def find(path, code):
        for m in compiled.finditer(code):
            yield m.start()
    return find


LONG_MODULE = 1500


def long_module(path, code):
    """The start of the line after the 1,500th, in a file longer than that,
    its test modules left out (a test module's lines are not counted)."""
    tested = blank(path.read_text())
    code = tested
    for a, b in reversed(test_spans(tested)):
        code = code[:a] + code[b:]
    k = -1
    for _ in range(LONG_MODULE):
        k = code.find("\n", k + 1)
        if k < 0:
            return
    if code[k + 1:].strip():
        yield k + 1


def is_borg_file(path):
    return path.name.startswith("borg_") and path.suffix == ".rs"


def engine_uses(path, code):
    """`engine::` paths and names imported from the engine in borg_*.rs."""
    if not is_borg_file(path):
        return
    for m in re.finditer(r"\bengine\s*::", code):
        yield m.start()
    # Close the import loophole: names imported from the engine module and
    # aliases of the module count at every use.
    names = set()
    for m in re.finditer(r"\buse\s+[\w:]*\bengine\s*::\s*(\{[^}]*\}|[\w]+(?:\s+as\s+\w+)?)\s*;", code):
        body = m.group(1).strip("{} ")
        for part in body.split(","):
            part = part.strip()
            if not part or part == "self":
                continue
            alias = re.match(r"(\w+)(?:\s+as\s+(\w+))?$", part)
            if alias:
                names.add(alias.group(2) or alias.group(1))
    for m in re.finditer(r"\buse\s+[\w:]*\bengine\s+as\s+(\w+)\s*;", code):
        names.add(m.group(1) + "::")
    for name in names:
        if name.endswith("::"):
            pat = r"\b%s" % re.escape(name)
        else:
            pat = r"(?<![\w:])%s\b" % re.escape(name)
        for m in re.finditer(pat, code):
            if not in_use_item(code, m.start()):
                yield m.start()


GOAL_WRITE = re.compile(
    r"\bgoal\s*\.\s*\w+(?:\s*\.\s*\w+|\s*\[[^\]\n]*\])*\s*(?:<<|>>|[-+*/%&|^])?=(?![=>])"
    r"|&\s*mut\s+[\w.\[\]]*\bgoal\b"
)
RAW_INT = re.compile(
    r"(?<![\w.:])(?:slot|\w+_slot|item|\w+_item|dir|\w+_dir|direction|book"
    r"|i_idx|item_idx|k_idx|kidx|m_idx|midx|r_idx|ridx|kill_idx|summoner_idx|stair_idx|t_idx|take_idx"
    # #468: the pack hole, a shop and its ware, an artifact and an ego type,
    # the first living unique (a race)
    r"|hole|shop|ware|art_idx|ego_idx|first_living_unique"
    # #482: any index by name (`*_idx`, `*_index`)
    r"|\w+_idx|\w+_index"
    # #488 review: the donor's own class, book and spell indices
    r"|sidx|bidx|cidx"
    # #503: a bare `index` or `idx`
    r"|index|idx)"
    r"\s*:\s*(?:i8|i16|i32|i64|i128|isize|u8|u16|u32|u64|u128|usize)\b(?!\s*::)"
    # #468: a function named as a slot or an index (`*_slot`, `*_idx`, and
    # their `_as` forms) that returns one as a bare integer, or an Option of one;
    # #482: also `*_index`, and a `*_raw` accessor that hands out an index's
    # raw integer
    r"|\bfn\s+(?:raw|\w*(?:_slot|_idx|_index|_raw))(?:_as)?\s*(?:<[^>{]*>)?\s*\([^{;]*?\)\s*->\s*(?:Option\s*<\s*)?"
    r"(?:i8|i16|i32|i64|i128|isize|u8|u16|u32|u64|u128|usize)\b"
)
MUT_STATE = re.compile(r"&\s*(?:'\w+\s+)?mut\s+(?:[\w]+::)*BorgState\b")
REF_STATE = re.compile(r"&\s*(?:'\w+\s+)?(?:[\w]+::)*BorgState\b")


GRID_INT = r"(?:i8|i16|i32|i64|i128|isize|u8|u16|u32|u64|u128|usize)"
# One pattern per order (`y, x` and `x, y`); a `mut` binding is still a
# parameter (#466 review).
GRID_PAIRS = [
    re.compile(r"(?<![\w.])(?:mut\s+)?(\w*?)%s(\w*)\s*:\s*%s\s*,\s*(?:mut\s+)?(\w*?)%s(\w*)\s*:\s*%s\b"
               % (a, GRID_INT, b, GRID_INT))
    for a, b in (("y", "x"), ("x", "y"))
]


def grid_pairs(path, code):
    """#433: a grid position passed as two integer parameters, `y: i32,
    x: i32` or `x: i32, y: i32` (or `y1`/`x1`, `q_y`/`q_x`, ...: the same
    name with `y` and `x`; either may be `mut`), one position per pair. An
    offset (`dy`, `dx`) is not a position."""
    for f in functions(code):
        base = f.start - len(f.signature)
        for pattern in GRID_PAIRS:
            for m in pattern.finditer(f.signature):
                if (m.group(1), m.group(2)) != (m.group(3), m.group(4)) or m.group(1).startswith("d"):
                    continue
                yield base + m.start()


def fn_signatures(pattern, unless=None):
    def find(path, code):
        for f in functions(code):
            if pattern.search(f.signature) and not (unless and unless.search(f.signature)):
                yield f.start - len(f.signature) + f.signature.find("fn")
    return find


MEASURES = {
    # O1: positions where decision code names borg_keypress or
    # borg_keypresses (a call or a function value), outside borg_io.rs and
    # the executor. Definitions and `use` items do not count.
    "keypress": (calls("borg_keypress|borg_keypresses"), ("borg_io.rs",)),
    # O3: calls of the `simulating` flag reader (definitions excluded).
    "simulating": (calls("simulating"), ()),
    # O4: calls of borg_notice (definitions excluded); real refreshes are
    # named exceptions.
    "notice": (calls("borg_notice"), ()),
    # O5: assignments (=, op=) to a path through a `goal.` field, and
    # mutable borrows of a goal path, outside the goal transitions.
    "goal_writes": (regex(GOAL_WRITE.pattern), ()),
    # O6: borg_note calls whose first argument is the state `st`.
    "note_with_state": (regex(r"\bborg_note\s*\(\s*(?:&\s*mut\s*\*?\s*)?st\s*[,)]"), ()),
    # O6: function items whose signature takes `&mut BorgState`.
    "fn_mut_state": (fn_signatures(MUT_STATE), ()),
    # O7: `engine::` paths (and names imported from the engine) in borg_*.rs.
    "engine_in_borg": (engine_uses, ()),
    # O8: calls through the engine's global generator (draws and swaps).
    "engine_rng": (regex(r"\bengine\s*::\s*(?:randint0|randint1|rand_state|set_rand_state|Rand_\w+|rand_\w+)\b"),
                   ("engine.rs",)),
    # O12: function items whose signature takes `&BorgState` (not `&mut`):
    # a decision reads the parts of the state it uses (Track O2). A function
    # that loses `&mut BorgState` goes to the views it reads, not to
    # `&BorgState`.
    # A signature that takes `&mut BorgState` is `fn_mut_state`'s, even if
    # it also names `&BorgState` (a callback's type: `fn(&BorgState) -> i32`).
    "fn_ref_state": (fn_signatures(re.compile(r"&\s*(?:'\w+\s+)?(?:[\w]+::)*BorgState\b(?<!mut BorgState)"),
                                   unless=MUT_STATE), ()),
    # O13: a parameter, field or binding named as a slot of the item list, a
    # direction, or an item or monster index, typed as a bare integer; since
    # #468 also the pack hole, a shop, a ware, an artifact or ego index and
    # the first living unique, and a function named `*_slot` or `*_idx` that
    # returns a bare integer. The
    # Borg's own types (borg_types.rs: Slot, Dir, ...) do not count; the
    # engine boundary (engine.rs) names the engine's integers.
    "raw_ints": (regex(RAW_INT.pattern), ("engine.rs",)),
    # O13b: writes of an action's records (the time without resting after a
    # preparation, the time the Borg sees invisible, a spell's count of
    # casts) and deletions of kill and take records, outside the executor, which writes them from the decision's
    # records. Writes that are not an action's record (the records' update
    # as time passes, the game's messages, set-up, trials) are named
    # exceptions.
    "action_records": (regex(r"\b(?:no_rest_prep|see_inv)\s*(?:[-+]?=)(?!=)|\.times\s*(?:\+?=)(?!=)"
                             r"|(?<!fn )\bborg_delete_(?:kill|take)\s*\("),
                       ("borg_execute.rs",)),
    # O14: modules over 1,500 lines (one position per such file, at its
    # 1,501st line). A long module is split into parts (`<stem>/<part>.rs`);
    # one that stays long is a named exception with its reason.
    "long_modules": (long_module, ()),
    # #433: grid positions passed as `y: i32, x: i32` parameter pairs, which
    # a `loc` would carry (engine.rs names the engine's own coordinates).
    "grid_pairs": (grid_pairs, ("engine.rs",)),
}
INFORMATION = {
}


def sources(root):
    return sorted(p for p in root.rglob("*.rs"))


# A test module: `#[cfg(test)]`, other attributes, then `mod name;` (its own
# file) or `mod name { ... }`.
TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*([;{])")


def _close(code, k):
    """The offset of the brace that closes the one at `k`."""
    depth = 0
    for j in range(k, len(code)):
        depth += {"{": 1, "}": -1}.get(code[j], 0)
        if depth == 0:
            return j
    return len(code)


def test_spans(code):
    """The (start, end) offsets of the inline test modules of blanked code."""
    return [(m.start(), _close(code, m.end() - 1) + 1) for m in TEST_MOD.finditer(code) if m.group(2) == "{"]


def without_tests(code):
    """Blanked code with its test modules blanked too (newlines kept)."""
    out = list(code)
    for a, b in test_spans(code):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "
    return "".join(out)


def test_files(root):
    """The files of the test modules declared as `#[cfg(test)] mod name;`:
    `name.rs` beside `lib.rs`, or in the declaring module's folder."""
    out = set()
    for path in sources(root):
        for m in TEST_MOD.finditer(blank(path.read_text())):
            if m.group(2) == ";":
                folder = path.parent if path.name in ("lib.rs", "main.rs", "mod.rs") else path.parent / path.stem
                out.add(folder / (m.group(1) + ".rs"))
    return out


def module_file(path):
    """The file of the module `path` belongs to: a part split out of a
    module (O14, `<stem>/<part>.rs` beside `<stem>.rs`) belongs to its
    parent's file; any other file is its own module."""
    parent = path.parent
    if (parent.parent / (parent.name + ".rs")).is_file():
        return parent.name + ".rs"
    return path.name


def shown(path):
    """A file as the records show it: a part with its module's folder."""
    return path.name if module_file(path) == path.name else f"{path.parent.name}/{path.name}"


def measure(root, exceptions=None, names=None, used=None):
    """Count each measure under `root`. With `used`, a set, add to it each
    exception rule (`(measure, file, fn)`) that excepts a position."""
    exceptions = exceptions or {}
    table = {**MEASURES, **INFORMATION}
    names = names or list(table)
    counts = {name: 0 for name in names}
    detail = {name: Counter() for name in names}
    excepted = {name: Counter() for name in names}
    seen = {}
    owners = {}
    # The measures count the code that plays: test modules are left out.
    tests = test_files(root)
    for path in sources(root):
        if path in tests:
            continue
        rel = path.relative_to(root).as_posix()
        code = without_tests(blank(path.read_text()))
        funcs = None
        for name in names:
            find, skipped = table[name]
            if path.name in skipped:
                continue
            rules = exceptions.get(name, ())
            for pos in find(path, code):
                if rules:
                    funcs = funcs if funcs is not None else functions(code)
                    # A signature measure names its own function.
                    fn = enclosing(funcs, pos)
                    entry = _field_entry(code, pos) if fn is None else None
                    if entry is None and fn is None:
                        entry = decl_at(code, pos)
                    item = entry[0] if entry else None
                    # A struct field is excepted only by a rule that names
                    # it (`Struct.field`): a whole-file rule does not cover
                    # a field (#509 review). In a measure of
                    # NAMED_OUTSIDE_FUNCTIONS, nothing outside a function is
                    # covered by a pattern: a position no scanner names
                    # counts (#509 re-review).
                    if item:
                        matched = [rule for rule in rules if rule["file"] == rel and rule["fn"] == item]
                    elif fn is None and name in NAMED_OUTSIDE_FUNCTIONS:
                        matched = []
                    else:
                        matched = [rule for rule in rules if rule["file"] == rel
                                   and rule_matches(rule["fn"], fn)]
                    if entry:
                        for rule in matched:
                            owners.setdefault((name, rel, rule["fn"]), set()).add(entry[1])
                    if matched:
                        if used is not None:
                            used.update((name, rule["file"], rule["fn"]) for rule in matched)
                        for rule in matched:
                            if fn is not None and not any(c in rule["fn"] for c in "*?[") and not rule["fn"].startswith("<"):
                                seen.setdefault((name, rel, rule["fn"]), set()).add(fn.full)
                        excepted[name][rel] += 1
                        continue
                counts[name] += 1
                detail[name][rel] += 1
    # A rule naming one function by its bare or type-qualified name must name
    # one function: where two impl blocks of the file define a method of that
    # name and both are counted, the rule says which (`Type::name`, or
    # `<Type as Trait>::name` for two traits implemented by one type).
    for (name, rel, fn), quals in sorted(seen.items()):
        if len(quals) > 1:
            raise ValueError(f"exception {name}: {rel}::{fn} names {len(quals)} functions "
                             f"({', '.join(sorted(quals))}); qualify it with its impl type and trait")
    # A `Struct.field` or `Trait::method` rule must name one struct's field
    # or one trait's method: two structs or traits of the same name in one
    # file (in two modules) need a rule each, which the form cannot tell
    # apart, so the rule is refused (#509 re-review and fourth review).
    for (name, rel, fn), bodies in sorted(owners.items()):
        if len(bodies) > 1:
            kind = "methods of" if "::" in fn else "fields of"
            raise ValueError(f"exception {name}: {rel}::{fn} names {kind} {len(bodies)} items; "
                             f"rename one of them or type the position")
    return counts, detail, excepted


def unused_exceptions(exceptions, used):
    """The exception rules that excepted nothing (#437): a dead rule is a
    silent allowance, which a later change could fill without the count
    rising."""
    return [f"exception {name}: {rule['file']}::{rule['fn']} matches nothing; remove it"
            for name, rules in sorted(exceptions.items())
            for rule in rules if (name, rule["file"], rule["fn"]) not in used]


def rule_matches(pattern, fn):
    """Whether an exception's function pattern names `fn`: the whole file
    (`*`), its name qualified by type and trait (`<A as One>::take`), by type
    (`Kit::notice`, `Kit::*`), or its bare name (`notice`, `dungeon_*`)."""
    if pattern == "*":
        return True
    if fn is None:
        return False
    if pattern.startswith("<"):
        return fnmatchcase(fn.full, pattern)
    if "::" in pattern:
        return fnmatchcase(fn.qualified, pattern)
    return fnmatchcase(fn.name, pattern)


def load_baseline(path, older=False):
    """Read a baseline. An older baseline (`--against`) may lack a measure
    added since: the measure is new, and its first value is the one this
    change records."""
    data = json.loads(Path(path).read_text())
    for name in MEASURES:
        if older and name not in data["measures"]:
            continue
        if not isinstance(data["measures"].get(name), int):
            raise ValueError(f"{path}: missing measure {name}")
    for name, rules in data.get("exceptions", {}).items():
        if name not in MEASURES:
            raise ValueError(f"{path}: exception for unknown measure {name}")
        for rule in rules:
            if set(rule) != {"file", "fn", "reason"} or not rule["reason"].strip():
                raise ValueError(f"{path}: exception {rule} needs file, fn and a reason")
    return data


# O13b: a function that stops writing moves from `fn_mut_state` to
# `fn_ref_state` when what it reads is a whole-state helper; the second may
# rise by as much as the first falls in the same change.
TRADES = {"fn_ref_state": "fn_mut_state"}


def ceiling(name, counts, baseline):
    """The most `name` may count: its baseline, plus what the measure it
    trades with fell by."""
    was = baseline["measures"][name]
    other = TRADES.get(name)
    if other is None or other not in baseline["measures"]:
        return was
    return was + max(0, baseline["measures"][other] - counts[other])


def compare(counts, baseline):
    """Return (problems, lowered) for counts against the baseline."""
    problems, lowered = [], []
    for name in MEASURES:
        was, now = baseline["measures"][name], counts[name]
        if now > ceiling(name, counts, baseline):
            problems.append(f"{name} rose from {was} to {now}")
        elif now < was:
            lowered.append(f"{name} fell from {was} to {now}")
        elif now > was:
            lowered.append(f"{name} rose from {was} to {now}, as {TRADES[name]} fell")
    return problems, lowered


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", type=Path, default=SOURCE)
    parser.add_argument("--baseline", type=Path, default=BASELINE)
    parser.add_argument("--update", action="store_true",
                        help="write lowered counts to the baseline (never a raised one)")
    parser.add_argument("--against", type=Path,
                        help="an older baseline.json the baseline may not exceed")
    parser.add_argument("--detail", action="append", default=[],
                        help="print the per-file counts of a measure")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    baseline = load_baseline(args.baseline)
    used = set()
    counts, detail, excepted = measure(args.root, baseline.get("exceptions", {}), used=used)
    if args.json:
        print(json.dumps({"counts": counts,
                          "files": {k: len(v) for k, v in detail.items()}}, indent=2, sort_keys=True))
    else:
        for name in [*MEASURES, *INFORMATION]:
            was = baseline["measures"].get(name, "-")
            print(f"{name:16} {counts[name]:5} in {len(detail[name]):3} files"
                  f"  (baseline {was}, excepted {sum(excepted[name].values())})")
    for name in args.detail:
        for rel, n in sorted(detail[name].items(), key=lambda kv: (-kv[1], kv[0])):
            print(f"  {name} {n:5} {rel}")
    for name, rules in sorted(baseline.get("exceptions", {}).items()):
        for rule in rules:
            print(f"exception {name}: {rule['file']}::{rule['fn']} - {rule['reason']}")
    problems, lowered = compare(counts, baseline)
    problems += unused_exceptions(baseline.get("exceptions", {}), used)
    if args.against:
        older = load_baseline(args.against, older=True)
        for name in MEASURES:
            if name not in older["measures"]:
                print(f"ratchet: {name} is a new measure (baseline {baseline['measures'][name]})")
            elif baseline["measures"][name] > ceiling(name, baseline["measures"], older):
                problems.append(f"baseline {name} rose from {older['measures'][name]} "
                                f"to {baseline['measures'][name]}")
    if args.update and not problems:
        for name in MEASURES:
            baseline["measures"][name] = counts[name]
        for name in INFORMATION:
            baseline["measures"][name] = counts[name]
        args.baseline.write_text(json.dumps(baseline, indent=2, sort_keys=True) + "\n")
        lowered = []
    for line in problems:
        print(f"ratchet: {line}", file=sys.stderr)
    for line in lowered:
        print(f"ratchet: {line}; update baseline.json in this change (--update)", file=sys.stderr)
    return 1 if problems or lowered else 0


if __name__ == "__main__":
    raise SystemExit(main())
