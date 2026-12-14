#!/usr/bin/env python3
"""Check that the Track O loadout computations read the Borg's records only
from their loadout (O4).

Two kinds of roots:

* a function that takes a loadout (`kit: &Kit` / `kit: &mut Kit`), or
  that a live refresh (a function calling `Kit::take`) calls with the
  state, runs inside the live refresh, while the Borg's records have been moved out of
  the state. It, and every function it calls with the state, may not read
  `st.borg`, `st.items`, `st.traits`, `st.trait_swap` or `st.home` at all (nor
  destructure them out of `BorgState`, nor call `Me::of(st)`, `Means::of(st)`, `Kit::take`
  or `Kit::copy_of`);
* a function that takes a view of the records (`me: &Me`), or a sequence
  of trials (`tr: &mut Trials`, which it reads through `tr.view`), runs on a
  candidate loadout. It, and every function it
  calls with the state, may not read the loadout's own fields live: the
  traits (`st.borg.tr`, `trait_`, `has`, `activation`, `need_statgain`,
  `amt_statgain`, `amt_book`), `st.items`, `st.traits`, `st.trait_swap`,
  `st.home` (the home counts, which the notice computes from the traits).
  The rest of the Borg record (position, timers, ...) is the same in the
  copy and may be read live.

Allowed everywhere: `st.borg.ready_morgoth`, which the power computation
reads and writes in the live state as the donor did.

This is a lint for direct reads, not a proof. The call graph is
approximated from the source: a call is `name(st, ...)` (also `&*st`,
`&mut *st`, `path::name(st`); a name resolves to the named module's
function, else this file's, else every file's. It does not see reads
through an alias of the state (`let s = st`), through a closure's own
parameter, a read inside a compound assignment (`st.x[0] += 1`), renamed
imports, method dispatch or calls with the state in another argument
position; macros are followed only for the repository's `$st`
convention. The check prints every finding with its call chain and exits 1
if there is any.
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet  # noqa: E402

# Inside the live refresh the whole Borg record is moved out: no read of it.
STRICT = re.compile(
    r"\bst\.(?:borg\b(?!\.ready_morgoth)|items\b(?!\.safe_items)|traits\b|trait_swap\b|home\b)"
    r"|\bBorgState\s*\{[^}]*\b(?:borg|items|traits|trait_swap)\b"
    r"|\bMe::of\s*\(|\bMeans::of\s*\(|\bKit::(?:take|copy_of)\s*\("
)
# On a candidate loadout the rest of the Borg record is the live one (the
# loadout is a copy); only the loadout's own fields may not be read live.
# (A write is not a read: `st.x.f = ...` and `&mut st.x` write the live
# record, as the donor's code did; only reads must come from the loadout.)
LOADOUT = re.compile(
    r"(?<!&mut )\bst\.borg\.(?:tr\b|trait_\b|has\b|activation\b|need_statgain\b|amt_statgain\b|amt_book\b)"
    r"(?!(?:\[[^]]*\])?(?:\.\w+)?\s*[-+|]?=[^=])"
    r"|(?<!&mut )\bst\.(?:items\b(?!\.safe_items)|traits\b|trait_swap\b|home\b)(?!(?:\.\w+)*\s*[-+|]?=[^=])"
    # a borrow of the whole Borg record, read through the alias
    r"|(?<!mut )&st\.borg\b(?!\.)"
    r"|\bBorgState\s*\{[^}]*\b(?:borg|items|traits|trait_swap)\b"
    r"|\bMe::of\s*\(|\bMeans::of\s*\(|\bKit::(?:take|copy_of)\s*\("
)
CALL = re.compile(r"(?<![\w.:])((?:(?:crate|super|[a-z_]\w*)::)*)(\w+!?)\s*\(\s*(?:&\s*mut\s*\*|&\s*\*)?st\b")
MACRO = re.compile(r"\bmacro_rules!\s*(\w+)\s*\{")
# A call `name(...)` and an argument that hands it the state or a part of it
# (O12 narrows a function to the part it reads: `f(&st.borg)`).
CALL_NAME = re.compile(r"(?<![\w.:])((?:(?:crate|super|[a-z_]\w*)::)*)(\w+!?)\s*\(")
WHOLE_ARG = re.compile(r"\s*(?:&\s*mut\s*\*|&\s*\*|&\s*)?st\s*")
PART_ARG = re.compile(r"\s*(?:&\s*(?:mut\s+)?)?st\.(\w+)\s*")


def split_args(text, i):
    """The argument spans of the call whose `(` is at text[i]."""
    depth, j, start, out = 0, i, i + 1, []
    while j < len(text):
        ch = text[j]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                out.append((start, j))
                return out
        elif ch == "," and depth == 1:
            out.append((start, j))
            start = j + 1
        j += 1
    return out


def param_names(signature):
    """The parameter names of a signature, in order (`_` for a pattern)."""
    if "(" not in signature:
        return []
    i = signature.index("(")
    names = []
    for a, b in split_args(signature, i):
        m = re.match(r"\s*(?:mut\s+)?(\w+)\s*:", signature[a:b])
        names.append(m.group(1) if m else "_")
    return names


def state_calls(body):
    """Every call in body that hands the callee the state: (prefix, name,
    {argument index: "st" or "st.<part>"}, spans of the part arguments)."""
    for m in CALL_NAME.finditer(body):
        args = split_args(body, m.end() - 1)
        given, spans = {}, []
        for k, (a, b) in enumerate(args):
            arg = body[a:b]
            if WHOLE_ARG.fullmatch(arg):
                given[k] = "st"
            else:
                part = PART_ARG.fullmatch(arg)
                if part:
                    given[k] = "st." + part.group(1)
                    spans.append((a, b))
        if given:
            yield m.group(1), m.group(2), given, spans


def blank_spans(body, spans):
    for a, b in spans:
        body = body[:a] + " " * (b - a) + body[b:]
    return body


def substitute(body, names):
    """The body with each parameter that holds a part of the state written as
    that part (`borg.tr(..)` as `st.borg.tr(..)`), so the checks read it."""
    for name, part in names:
        body = re.sub(r"(?<![\w.])%s\b(?!\s*:)" % re.escape(name), part, body)
    return body


def callee_parts(defs, given):
    """The substitutions for a callee: its parameters that hold a part."""
    out = []
    for path, f, body, code in defs:
        params = param_names(f.signature)
        for k, part in given.items():
            if part != "st" and k < len(params) and params[k] not in ("_", "st"):
                out.append((params[k], part))
    return tuple(sorted(set(out)))
TRAITS = re.compile(
    r"(?<!&mut )\bst\.borg\.(?:tr\b|trait_\b|has\b|activation\b|need_statgain\b|amt_statgain\b|amt_book\b)"
    r"(?!(?:\[[^]]*\])?(?:\.\w+)?\s*[-+|]?=[^=])"
    r"|(?<!&mut )\bst\.(?:traits\b|trait_swap\b|home\b)(?!(?:\.\w+)*\s*[-+|]?=[^=])"
    r"|(?<!mut )&st\.borg\b(?!\.)"
)
SHADOW_ONLY = re.compile(r'#\[cfg\(feature = "track-o-shadow"\)\]\s*$')
LAST_DECL = re.compile(r"\blet\s+mut\s+last\s*:\s*Option<Kit>")
KIT_SIG = re.compile(r"\bkit\s*:\s*&(?:mut\s+)?Kit\b")
# The methods that run on a candidate loadout, `self`: `Kit::notice` and
# `Kit::power` (#466 review). `Trials::notice` and `Trials::power` only
# build that candidate (from the live records before the first trial
# notice, as the donor's live records were) and dispatch to these.
TRIAL_ROOTS = (("borg_trait.rs", "Kit", "notice"), ("borg_trait.rs", "Kit", "power"))
IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+(\w+)", re.M)
ME_SIG = re.compile(r"\bme\s*:\s*&Me\b|\btr\s*:\s*&(?:mut\s+)?(?:crate::borg_trait::)?Trials\b")


def resolve(fns, path, prefix, name):
    """The definitions a call can reach: the named module's, else this
    file's, else every file's (an imported function)."""
    mods = [p for p in prefix.split("::") if p and p not in ("crate", "super", "self")]
    if mods:
        key = (mods[-1] + ".rs", name)
        return [key] if key in fns else []
    if (ratchet.module_file(path), name) in fns:
        return [(ratchet.module_file(path), name)]
    return [k for k in fns if k[1] == name]


def load(src):
    fns = {}
    for path in ratchet.sources(src):
        text = path.read_text()
        code = ratchet.blank(text)
        for f in ratchet.functions(text, code):
            body = code[f.start:f.end]
            # Leave out nested test modules' helpers: they never run in play.
            fns.setdefault((ratchet.module_file(path), f.name), []).append((path, f, body, code))
        # A macro is followed like a function named `name!`, with its
        # metavariables read as the names they stand for (`$st` as `st`).
        for m in MACRO.finditer(code):
            depth, k = 0, m.end() - 1
            while k < len(code):
                depth += {"{": 1, "}": -1}.get(code[k], 0)
                if depth == 0:
                    break
                k += 1
            body = re.sub(r"\$(\w+)", r"\1", code[m.end():k])
            f = ratchet.Function(m.group(1) + "!", m.end(), k, "")
            fns.setdefault((ratchet.module_file(path), f.name), []).append((path, f, body, code))
    return fns


def check(src):
    """Return (kit roots, view roots, refresh functions, findings)."""
    fns = load(src)
    findings = []
    kit_roots = {k for k, defs in fns.items() for (_, f, _, _) in defs if KIT_SIG.search(f.signature)}
    kit_parts = {(k, ()) for k in kit_roots}
    # What a live refresh (`Kit::take` ... `put`) calls runs with the
    # records moved out, whatever it takes.
    for k, defs in fns.items():
        for path, f, body, code in defs:
            if re.search(r"\bKit::take\s*\(", body):
                for prefix, name, given, _ in state_calls(body):
                    for callee in resolve(fns, path, prefix, name):
                        kit_parts.add((callee, callee_parts(fns[callee], given)))
    me_roots = {k for k, defs in fns.items() for (_, f, _, _) in defs if ME_SIG.search(f.signature)}
    # The trial methods take the loadout as `&mut self` and are reached by
    # method dispatch, which the call graph does not follow: they are named.
    for file, ty, name in TRIAL_ROOTS:
        if not any(k[0] == file for k in fns):
            continue  # a tree without the trial module (the unit tests' fixtures)
        defs = [d for d in fns.get((file, name), [])
                if [m.group(1) for m in IMPL.finditer(d[3], 0, d[1].start)][-1:] == [ty]]
        if len(defs) != 1:
            findings.append(f"{file}: no single {ty}::{name} to check")
            continue
        fns[(file, f"{ty}::{name}")] = defs
        me_roots.add((file, f"{ty}::{name}"))
    # A function that keeps the last trial's loadout (`last: Option<Kit>`)
    # reads the traits through `Kit::view(st, &last)` throughout (its own
    # body only: the live inventory carries the donor's marks, and the
    # helpers it calls during the trials take the view).
    for k, defs in fns.items():
        for path, f, body, code in defs:
            if LAST_DECL.search(body):
                # its own body only: a part handed to a helper is the helper's
                own = blank_spans(body, [sp for *_, spans in state_calls(body) for sp in spans])
                for m in TRAITS.finditer(own):
                    line = code.count("\n", 0, f.start + m.start()) + 1
                    findings.append(f"{ratchet.shown(path)}:{line}: {m.group(0)!r} in {f.name} (trial function)")
    kit_roots = {k for k, _ in kit_parts}
    strict = walk(fns, sorted(kit_parts), STRICT, findings, set())
    walk(fns, [(k, ()) for k in sorted(me_roots)], LOADOUT, findings, set(strict))
    return kit_roots, me_roots, strict, findings


def main():
    src = Path(sys.argv[1]) if len(sys.argv) > 1 else ratchet.SOURCE
    kit_roots, me_roots, strict, findings = check(src)
    print(f"kitcheck: {len(kit_roots)} loadout and {len(me_roots)} view roots, {len(strict)} functions in the refresh")
    for x in findings:
        print(x)
    return 1 if findings else 0


def walk(fns, roots, live, findings, seen):
    """Follow the state from roots ((key, parts) pairs) through every call
    that hands it on, whole or in part; return the functions reached."""
    stack = [(key, parts, (key[1],)) for key, parts in roots]
    before, visited = set(seen), set()
    while stack:
        key, parts, chain = stack.pop()
        # a function the stricter walk checked already, or this function
        # with the same parts handed to it
        if key in before or (key, parts) in visited:
            continue
        visited.add((key, parts))
        seen.add(key)
        for path, f, body, code in fns.get(key, []):
            if path.name == "borg_shadow.rs" or SHADOW_ONLY.search(code[max(0, f.start - len(f.signature) - 80): f.start - len(f.signature)]):
                continue
            if "#[cfg(test)]" in code[: f.start] and "mod tests" in code[code.rfind("#[cfg(test)]", 0, f.start): f.start]:
                continue
            body = substitute(body, parts)
            calls = list(state_calls(body))
            # a part handed on is checked in the callee that reads it
            own = blank_spans(body, [sp for *_, spans in calls for sp in spans])
            first = code.count("\n", 0, f.start)
            for m in live.finditer(own):
                line = first + own.count("\n", 0, m.start()) + 1
                findings.append(f"{ratchet.shown(path)}:{line}: {m.group(0)!r} in {' -> '.join(chain)}")
            for prefix, name, given, _ in calls:
                for callee in resolve(fns, path, prefix, name):
                    sub = callee_parts(fns[callee], given)
                    if (callee, sub) not in visited:
                        stack.append((callee, sub, chain + (callee[1],)))
    return seen


if __name__ == "__main__":
    sys.exit(main())
