#!/usr/bin/env python3
"""Split a large Borg module into child modules (Track O2, O14).

    split.py MODULE PLAN [--dry]

MODULE is a file of borg-rs/src (`borg_fight_attack.rs`). PLAN is a JSON
file: a list of {"part": NAME, "doc": TEXT, "fns": [NAME, ...]}. Each part
becomes `borg-rs/src/<stem>/<stem>_<NAME>.rs`, a child module of MODULE,
holding the named top-level free functions with their doc comments and
attributes, moved as they are (no body changes). The child starts with
`use super::*;`, so it sees everything the parent declares and imports; the
parent declares the child and re-exports it (`pub use child::*`), so every
path that named a function of MODULE still names it. A moved function that
was private becomes `pub(super)` (visible to the parent and, through the
parent's re-export, to its siblings).

A path in a moved function that starts with `super::` (the crate root, from
MODULE) becomes `crate::`, and one that starts with `self::` becomes
`super::`. The ratchet's exceptions that name a moved function's file are
copied to the child's file. The compiler is the check.
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "borg-rs/src"
COMMENT = re.compile(r"^\s*(?://|#\[|#!\[|/\*|\*)")


def depth_at(code, pos):
    depth = 0
    for ch in code[:pos]:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
    return depth


def top_level(raw, code):
    """name -> Function for the free functions at the top of the file."""
    out = {}
    for f in ratchet.functions(raw, code):
        if f.owner:
            continue
        sig = f.start - len(f.signature)
        if depth_at(code, sig) != 0:
            continue
        if f.name in out:
            raise ValueError(f"{f.name} is defined twice at the top of the file")
        out[f.name] = f
    return out


def item_lines(raw, code, f):
    """(first, last) line indexes of a function item: its doc comments and
    attributes, its signature, its body."""
    lines = raw.split("\n")
    sig = f.start - len(f.signature)
    first = code.count("\n", 0, sig)
    last = code.count("\n", 0, f.end - 1)
    eol = code.find("\n", f.end)
    if code[f.end:eol if eol >= 0 else len(code)].strip():
        raise ValueError(f"{f.name}: code after the closing brace on its line")
    while first > 0 and lines[first - 1].strip() and COMMENT.match(lines[first - 1]):
        first -= 1
    return first, last


def public(text, name):
    """Make a private function item visible to the parent module."""
    m = re.search(r"^[ \t]*(pub(?:\([^)]*\))?\s+)?((?:const\s+|unsafe\s+|async\s+|extern\s+\"C\"\s+)*fn\s+%s\b)" % re.escape(name), text, re.M)
    if not m:
        raise ValueError(f"{name}: no signature found")
    if m.group(1):
        return text
    return text[:m.start(2)] + "pub(super) " + text[m.start(2):]


def relative_paths(text):
    """`super::` (the crate root, from a top-level module) becomes `crate::`;
    `self::` becomes `super::`."""
    text = re.sub(r"(?<![\w:])super::", "crate::", text)
    return re.sub(r"(?<![\w:])self::", "super::", text)


def main(argv):
    dry = "--dry" in argv
    args = [a for a in argv if not a.startswith("--")]
    module = SRC / args[0]
    plan = json.loads(Path(args[1]).read_text())
    stem = module.stem
    raw = module.read_text()
    code = ratchet.blank(raw)
    fns = top_level(raw, code)
    lines = raw.split("\n")
    taken = {}
    parts = []
    for part in plan:
        spans = []
        for name in part["fns"]:
            if name not in fns:
                raise ValueError(f"{name}: not a top-level free function of {module.name}")
            if name in taken:
                raise ValueError(f"{name}: in two parts")
            taken[name] = part["part"]
            spans.append((*item_lines(raw, code, fns[name]), name))
        parts.append((part, sorted(spans)))
    # the moved items, in the parent's order within each part
    remove = set()
    children = {}
    for part, spans in parts:
        items = []
        for first, last, name in spans:
            text = "\n".join(lines[first:last + 1])
            items.append(relative_paths(public(text, name)))
            remove.update(range(first, last + 1))
        doc = "\n".join(f"//! {line}".rstrip() for line in part["doc"].split("\n"))
        children[f"{stem}_{part['part']}"] = (
            f"{doc}\n//!\n//! Moved from `{module.name}` (Track O2, O14), no body changed.\n\n"
            "use super::*;\n\n" + "\n\n".join(items) + "\n")
    # drop the moved lines, and the blank lines they leave doubled
    kept = []
    for i, line in enumerate(lines):
        if i in remove:
            continue
        if not line.strip() and kept and not kept[-1].strip():
            continue
        kept.append(line)
    # declare the children at the end of the file, after every
    # `macro_rules!` of the parent (a macro is in scope in a child module
    # declared after it)
    out = "\n".join(kept).rstrip("\n")
    decl = "\n\n// The parts of this module (Track O2, O14).\n" + "".join(
        f"mod {name};\n#[allow(unused_imports)]\npub use {name}::*;\n" for name in children)
    out = out + decl
    for name, text in children.items():
        print(f"split: {module.name} -> {stem}/{name}.rs ({text.count(chr(10))} lines)")
    print(f"split: {module.name} keeps {out.count(chr(10))} lines")
    if dry:
        return 0
    (SRC / stem).mkdir(exist_ok=True)
    for name, text in children.items():
        (SRC / stem / f"{name}.rs").write_text(text)
    module.write_text(out)
    # the ratchet's exceptions follow the functions they name
    base = json.loads(ratchet.BASELINE.read_text())
    for measure, rules in base.get("exceptions", {}).items():
        extra = []
        for rule in rules:
            if rule["file"] != module.name:
                continue
            for name in children:
                moved = [f for f, p in taken.items() if f"{stem}_{p}" == name and ratchet.rule_matches(rule["fn"], ratchet.Function(f, 0, 0, ""))]
                if moved:
                    extra.append({**rule, "file": f"{stem}/{name}.rs"})
        rules.extend(extra)
    ratchet.BASELINE.write_text(json.dumps(base, indent=2, sort_keys=True) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
