#!/usr/bin/env python3
"""Move the Borg's means checks from `&BorgState` to `&Means` (Track O2, #432).

`Means` (borg_danger.rs) holds the records a spell, item or slot check
reads: the player record, the traits, the items, the swaps, the home
counts, the game view, the spells, the item values and the activations.
For each function named in NAMES the tool

* changes the parameter `st: &BorgState` to `m: &Means`;
* rewrites its body: `Me::of(st)` becomes `m.me()`, `st.X` becomes `m.X`,
  and the state handed to another function of NAMES becomes `m`;
* rewrites every call of it elsewhere: the state argument `E` becomes
  `&Means::of(E)`.

The compiler checks the result: a body that reads a part `Means` does not
hold, or hands the state to a function outside NAMES, does not compile.

    means.py SRC_DIR
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet  # noqa: E402
from views import split_args, params  # noqa: E402

NAMES = """
low_on_food borg_defend_aux_berserk_score borg_defend_aux_hero_score
borg_defend_aux_regen_score borg_perma_aux_berserk_potion_score
borg_perma_aux_berserk_score borg_perma_aux_bless_score
borg_perma_aux_fastcast_score borg_perma_aux_hero_score
borg_perma_aux_prot_evil_score borg_perma_aux_regen_score
borg_perma_aux_resist_colluin_score borg_perma_aux_resist_p_score
borg_perma_aux_resist_score borg_perma_aux_smite_evil_score
borg_perma_aux_speed_score borg_perma_aux_venom_score borg_can_dig
borg_power_home borg_first_empty_inventory_slot borg_slot can_decurse
enchanted borg_activate_failure borg_equips_dragon borg_equips_item
borg_equips_ring borg_equips_rod borg_equips_staff_fail device_skill
borg_heroism_level borg_spell_fail_rate borg_spell_legal
borg_spell_legal_fail borg_spell_okay borg_spell_okay_fail rod_charging
borg_inventory_full borg_min_item_quantity id_spell
""".split()
REF = re.compile(r"(\w+)\s*:\s*&\s*(?:'\w+\s+)?(?:crate::state::|state::)?BorgState\b")


def main():
    src = Path(sys.argv[1])
    paths = sorted(src.rglob("*.rs"))
    files = {p: p.read_text() for p in paths}
    blanks = {p: ratchet.blank(t) for p, t in files.items()}
    defs = {}
    for p, code in blanks.items():
        for f in ratchet.functions(files[p], code):
            if f.name in NAMES and not f.owner:
                assert f.name not in defs, f"{f.name} defined twice"
                defs[f.name] = (p, f)
    missing = set(NAMES) - set(defs)
    assert not missing, missing
    edits = {}
    spans = {}  # file -> [(start, end)] of rewritten bodies
    idx_of = {}
    for name, (p, f) in defs.items():
        sig_start = f.start - len(f.signature)
        sig = files[p][sig_start:f.start]
        m = REF.search(sig)
        assert m, name
        var = m.group(1)
        ps = params(sig)
        idx_of[name] = [k for k, x in enumerate(ps) if re.match(r"%s\s*:" % re.escape(var), x)][0]
        edits.setdefault(p, []).append((sig_start + m.start(), sig_start + m.end(), "m: &Means"))
        spans.setdefault(p, []).append((f.start, f.end))
        body, bcode = files[p][f.start:f.end], blanks[p][f.start:f.end]
        v = re.escape(var)
        for u in re.finditer(r"\bMe::of\s*\(\s*&?\s*\*?\s*%s\s*\)" % v, bcode):
            edits[p].append((f.start + u.start(), f.start + u.end(), "m.me()"))
        for u in re.finditer(r"(?<![\w.])%s\s*\.\s*(\w+)" % v, bcode):
            edits[p].append((f.start + u.start(), f.start + u.start() + len(var), "m"))
        # the state handed on: only to functions of NAMES
        for u in re.finditer(r"(?<![\w.])(?:&\s*\*?\s*)?%s\b(?!\s*\.)" % v, bcode):
            pre = bcode[:u.start()]
            if re.search(r"Me::of\s*\(\s*$", pre):
                continue
            edits[p].append((f.start + u.start(), f.start + u.end(), "m"))
    # call sites outside the rewritten bodies
    for p, code in blanks.items():
        inside = spans.get(p, [])
        for mm in re.finditer(r"(?<![\w.])(%s)\s*\(" % "|".join(map(re.escape, NAMES)), code):
            if code[max(0, mm.start() - 3):mm.start()] == "fn ":
                continue
            if any(a <= mm.start() < b for a, b in inside):
                continue
            if re.search(r"\b[A-Z]\w*\s*::\s*$", code[:mm.start()][-80:]):
                continue  # a method of a type: not one of NAMES
            paren = mm.end() - 1
            args, _ = split_args(code, paren)
            a, b = args[idx_of[mm.group(1)]]
            arg = files[p][a:b]
            lead = arg[: len(arg) - len(arg.lstrip())]
            core = re.sub(r"^&\s*(?:mut\s+)?\*?\s*", "", arg.strip())
            edits.setdefault(p, []).append((a, b, f"{lead}&Means::of({core})"))
    for p, es in edits.items():
        text = files[p]
        es.sort(key=lambda e: e[0], reverse=True)
        last = len(text) + 1
        for a, b, t in es:
            assert b <= last, f"overlapping edits in {p}"
            text = text[:a] + t + text[b:]
            last = a
        if "Means" in text and not re.search(r"\buse\s+crate::borg_danger::(?:\{[^}]*\bMeans\b|Means\b)", text) \
                and p.name != "borg_danger.rs":
            text = re.sub(r"(?m)^(use )", r"use crate::borg_danger::Means;\n\1", text, count=1)
        p.write_text(text)
    print(f"means: {len(defs)} functions")


if __name__ == "__main__":
    main()
