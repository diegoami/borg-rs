#!/usr/bin/env python3
"""Narrow functions that read one part of the state to that part (Track O2, O12).

For a free function whose `X: &BorgState` parameter is used only as
`X.FIELD...` and never passed on whole, change the parameter to
`FIELD: &Type` and rewrite every call site's argument `A` to `&A.FIELD`.
Only functions whose name is defined once in the crate and appears only in
calls are rewritten. Prints what it did; the compiler is the check.

    views.py SRC_DIR [--only FIELD,...] [--parts N] [--unused] [--dry]

With --unused, a state parameter the function does not use is dropped.

With --parts N, a function that reads up to N parts takes each of them.

A private helper defined in several files is treated per file (each copy is
called only in its own file). Run it to a fixed point; after each pass,
build every configuration (harness/track-o/narrow.py, CONFIGS).
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet  # noqa: E402

TYPES = {
    "borg": "crate::borg::Borg",
    "cave": "crate::borg_cave::CaveState",
    "log": "crate::borg_io::NoteLog",
    "items": "crate::borg_item::ItemState",
    "item_val": "crate::borg_item_val::ItemValState",
    "store": "crate::borg_store::StoreState",
    "game": "crate::game_view::LiveGame",
    "core": "crate::borg::CoreState",
    "flow": "crate::borg_flow::FlowState",
    "kills": "crate::borg_flow_kill::KillState",
    "takes": "crate::borg_flow_take::TakeState",
    "formulas": "crate::borg_formulas::FormulasState",
    "update": "crate::borg_update::UpdateState",
    "think": "crate::borg_think::ThinkState",
    "msgs": "crate::borg_messages_react::MsgState",
    "stairs": "crate::borg_flow_stairs::StairsState",
    "home": "crate::borg_home_notice::HomeState",
    "magic": "crate::borg_magic::MagicState",
    "danger": "crate::borg_danger::DangerState",
    "traits": "crate::borg_trait::TraitState",
    "trait_swap": "crate::borg_trait_swap::TraitSwapState",
    "glyph": "crate::borg_flow_glyph::GlyphState",
    "act": "crate::borg_item_activation::ActivationIds",
    "trip": "crate::borg_trip::TripState",
    "inventory": "crate::borg_inventory::InventoryState",
    "prepared": "crate::borg_prepared::PreparedState",
    "buy": "crate::borg_store_buy::BuyState",
    "store_sell": "crate::borg_store_sell::StoreSellState",
    "light": "crate::borg_cave_light::LightState",
    "view": "crate::borg_cave_view::ViewState",
    "projection": "crate::borg_projection::ProjectionState",
    "wear": "crate::borg_item_wear::WearState",
    "item_use": "crate::borg_item_use::ItemUseState",
    "messages": "crate::borg_messages::MessagesState",
    "think_dungeon": "crate::borg_think_dungeon::ThinkDungeonState",
    "cmds": "crate::borg_execute::CommandLog",
    "io": "crate::borg_io::IoState",
    "fight_attack": "crate::borg_fight_attack::FightAttackState",
    "fight_defend": "crate::borg_fight_defend::FightDefendState",
    "flow_misc": "crate::borg_flow_misc::FlowMiscState",
    "formulas_calc": "crate::borg_formulas_calc::CalcState",
    "init": "crate::borg_init::InitState",
}
# `st.cfg(i)` reads `st.core.cfg[i]`: a function that reads it takes `core`
# and calls `core.cfg(i)` (CoreState::cfg).
ALIAS = {"cfg": "core"}
MAX_PARTS = int(sys.argv[sys.argv.index("--parts") + 1]) if "--parts" in sys.argv else 1
REF = re.compile(r"(\w+)\s*:\s*&\s*(?:'\w+\s+)?(?:crate::state::|state::)?BorgState\b")


def split_args(text, i):
    """Arguments of the call whose `(` is at text[i]: [(start, end)], close."""
    depth, j, start, out = 0, i, i + 1, []
    while j < len(text):
        ch = text[j]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                out.append((start, j))
                return out, j
        elif ch == "," and depth == 1:
            out.append((start, j))
            start = j + 1
        elif ch == "|" and depth >= 1:
            pass
        j += 1
    raise ValueError("unbalanced call")


def drop_span(args, idx):
    """The span to delete to drop argument idx with one of its commas."""
    a, b = args[idx]
    if idx + 1 < len(args):
        return a, args[idx + 1][0]
    if idx > 0:
        return args[idx - 1][1], b
    return a, b


def params(sig):
    i = sig.index("(")
    args, _ = split_args(sig, i)
    return [sig[a:b].strip() for a, b in args if sig[a:b].strip()]


WHY = {}


def why(name, reason):
    WHY.setdefault(name, reason)


def main():
    src = Path(sys.argv[1])
    only = None
    if "--only" in sys.argv:
        only = set(sys.argv[sys.argv.index("--only") + 1].split(","))
    dry = "--dry" in sys.argv
    files = {p: p.read_text() for p in sorted(src.glob("*.rs"))}
    blanks = {p: ratchet.blank(t) for p, t in files.items()}
    defs = {}
    for p, code in blanks.items():
        for f in ratchet.functions(files[p], code):
            defs.setdefault(f.name, []).append((p, f))
    plans = []
    # a check or command table names its functions as pointers of the table's type
    tables = set()
    for t in files.values():
        tables |= set(re.findall(r"\b(?:run|function):\s*(?:Run::\w+\()?(\w+)", t))
    cands = []
    for name, found in defs.items():
        if len(found) == 1:
            cands.append((name, found[0], None))
        else:
            # a private helper defined in several files: each copy is called only in its file
            perfile = {}
            for p, f in found:
                perfile.setdefault(p, []).append(f)
            for p, fs in perfile.items():
                sig_at = fs[0].start - len(fs[0].signature)
                line = blanks[p][blanks[p].rfind("\n", 0, sig_at) + 1:sig_at]
                if len(fs) == 1 and "pub" not in line:
                    cands.append((name, (p, fs[0]), p))
    for name, (p, f), local in cands:
        if name in tables:
            continue
        if len(defs.get(name, [])) > 1 and local is None:
            why(name, "defined in several files")
        if f.owner or "mut BorgState" in f.signature or "<" in f.signature.split("(")[0] \
                or re.search(r"->\s*(?:Option<\s*)?&", f.signature):
            # a returned borrow would need a lifetime once there are two parts
            continue
        m = REF.search(f.signature)
        if not m:
            continue
        var = m.group(1)
        ps = params(f.signature)
        idx = [k for k, x in enumerate(ps) if re.match(r"%s\s*:" % re.escape(var), x)]
        if len(idx) != 1:
            continue
        idx = idx[0]
        code = blanks[p]
        body = code[f.start:f.end]
        uses = list(re.finditer(r"(?<!\w)(?<![\w)\]]\.)%s\b" % re.escape(var), body))
        fields = set()
        ok = True
        if not uses:
            # the state is not used at all: drop the parameter (--unused)
            if "--unused" not in sys.argv:
                continue
        for u in uses:
            rest = body[u.end():]
            mm = re.match(r"\s*\.\s*(\w+)", rest)
            if not mm or (mm.group(1) not in TYPES and mm.group(1) not in ALIAS):
                ok = False
                break
            fields.add(ALIAS.get(mm.group(1), mm.group(1)))
        if not ok or len(fields) > MAX_PARTS or (fields and "--unused" in sys.argv):
            continue
        field = tuple(sorted(fields))
        if only and not set(field) <= only:
            continue
        if any(re.search(r"(?<!\w)(?<![\w)\]]\.)%s\b" % re.escape(x), body) or x == var for x in field):
            continue
        # every other mention of the name must be a call
        sites = []
        bad = False
        for q, qcode in blanks.items():
            if local is not None and q != local:
                continue
            for mm in re.finditer(r"\b%s\b" % re.escape(name), qcode):
                s = mm.start()
                before = qcode[max(0, s - 3):s]
                if before.endswith("fn "):
                    continue
                line = qcode[qcode.rfind("\n", 0, s) + 1:s]
                if re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?use\b", line):
                    continue  # an import names the function; it does not call it
                if before.endswith("."):
                    continue  # a method of another type: a free function is never called this way
                after = qcode[mm.end():]
                if not re.match(r"\s*\(", after):
                    # a field, a local, a module path or an import of the same
                    # name; were it the function itself (a pointer), its
                    # narrowed type would not compile
                    continue
                if before.endswith(".") :
                    bad = True
                    break
                sites.append((q, mm.end() + (len(after) - len(after.lstrip()))))
            if bad:
                break
        if not bad:
            for q, paren in sites:
                cargs, _ = split_args(blanks[q], paren)
                # slots, less a trailing comma's empty one (a blanked "" is an argument)
                n = len(cargs) - (1 if cargs and not files[q][cargs[-1][0]:cargs[-1][1]].strip() and len(cargs) > 1 else 0)
                if n != len(ps):
                    print(f"  skip {name}: a call in {q.name} has another arity")
                    bad = True
                    break
        if bad:
            continue
        plans.append((name, p, f, var, idx, field, sites))
    if "--why" in sys.argv:
        for k, v in sorted(WHY.items()):
            print(f"  why {k}: {v}")
    print(f"narrow: {len(plans)} functions")
    if dry:
        for name, p, f, var, idx, field, sites in plans:
            print(f"  {p.name}::{name} {var}.{'/'.join(field) or '(unused: dropped)'} ({len(sites)} calls)")
        return
    # edits: (file, start, end, text); apply from the end
    edits = {}
    for name, p, f, var, idx, field, sites in plans:
        code = blanks[p]
        sig_start = f.start - len(f.signature)
        sig = files[p][sig_start:f.start]
        ps_i = sig.index("(")
        args, _ = split_args(sig, ps_i)
        a, b = args[idx]
        raw = sig[a:b]
        lead = raw[: len(raw) - len(raw.lstrip())]
        if not field:
            a, b = drop_span(args, idx)
            edits.setdefault(p, []).append((sig_start + a, sig_start + b, ""))
        else:
            edits.setdefault(p, []).append((sig_start + a, sig_start + b, lead + ", ".join(f"{x}: &{TYPES[x]}" for x in field)))
        body = files[p][f.start:f.end]
        bcode = code[f.start:f.end]
        for u in reversed(list(re.finditer(r"(?<!\w)(?<![\w)\]]\.)%s\s*\.\s*(%s)\b" % (re.escape(var), "|".join(list(field) + [a for a, t in ALIAS.items() if t in field])), bcode))):
            g = u.group(1)
            edits[p].append((f.start + u.start(), f.start + u.end(), f"{ALIAS[g]}.{g}" if g in ALIAS else g))
        for q, paren in sites:
            args, _ = split_args(blanks[q], paren)
            if not field:
                a, b = drop_span(args, idx)
                edits.setdefault(q, []).append((a, b, ""))
                continue
            a, b = args[idx]
            arg = files[q][a:b]
            lead = arg[: len(arg) - len(arg.lstrip())]
            core = arg.strip()
            core = re.sub(r"^&\s*(?:mut\s+)?\*?\s*", "", core)
            if not re.fullmatch(r"[\w.]+", core):
                core = f"({core})"
            edits.setdefault(q, []).append((a, b, lead + ", ".join(f"&{core}.{x}" for x in field)))
    for p, es in edits.items():
        text = files[p]
        es.sort(key=lambda e: e[0], reverse=True)
        last = len(text) + 1
        for a, b, t in es:
            if b > last:
                raise ValueError(f"overlapping edits in {p}")
            text = text[:a] + t + text[b:]
            last = a
        p.write_text(text)
    for name, p, f, var, idx, field, sites in plans:
        print(f"  {p.name}::{name}: {var}.{'/'.join(field) or '(unused: dropped)'} ({len(sites)} calls)")


if __name__ == "__main__":
    main()
