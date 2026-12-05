#!/usr/bin/env python3
"""Generate borg-rs/src/test_tables.rs: game facts for the engine-free tests.

The tests (Track O, O9) run the Borg's decisions on a knowledge table that
they install themselves, with no engine. This script records in that table
what the game itself would load, read from the engine's sources at the
build's commit:

- the constant tables `extract_energy` (game-world.c) and `adj_dex_safe`,
  `adj_str_hold`, `adj_str_blow`, `adj_con_mhp` (player-calcs.c);
- a Human Warrior's hit die and stat adjustments (p_race.txt, class.txt);
- the food levels `PY_FOOD_WEAK`, `PY_FOOD_HUNGRY`, `PY_FOOD_FULL` and
  `PY_FOOD_MAX`, as player-timed.c sets them: the FOOD grades of
  player_timed.txt times `food-value` (constants.txt);
- the svals of the light sources, the Potions of Cure Light and Critical
  Wounds, Phase Door and the Ration of Food (object.txt, in the order of their kind: a tval's svals
  count from 1);
- a few object kinds (object.txt): the Wooden Torch, the Ration of Food,
  the Potions of Cure Light, Serious and Critical Wounds and the Scroll of
  Phase Door, with their tval, sval, cost and effects (the effect's index
  in list-effects.h after `EF_NONE`, its subtype as effects.c's
  `effect_subtype` reads it: a timed effect's index in
  list-player-timed.h, a nourishment's mode), at the test table's own
  indices (1 on; 0 is a blank kind), with object_base.txt's default stack;
- `z_info->store_max`, as init.c counts it (the terrain with the SHOP flag
  in terrain.txt), and `z_info->store_inven_max` (constants.txt);
- `z_info->mon_blows_max`, as mon-init.c computes it: the most blows of any
  race in monster.txt;
- a few monster races, as mon-init.c parses them from monster.txt and
  monster_base.txt: the base's flags joined to the race's, `innate-freq` and
  `spell-freq` as `100 / freq`, the spell power defaulting to the depth, the
  blows in order with `NONE` for a blow with no effect.

Usage: test_tables.py [--check]   (--check: fail if the file is stale)
"""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = ROOT / "angband" / "src"
DATA = ROOT / "angband" / "lib" / "gamedata"
OUT = ROOT / "borg-rs" / "src" / "test_tables.rs"

# The races the tests use, at these indices of the test table. Index 0 is
# the game's blank race; the table ends with a blank race, as the Borg reads
# the last index as a player ghost.
RACES = [
    "Grip, Farmer Maggot's Dog",
    "cave spider",
    "floating eye",
    "Bullroarer the Hobbit",
]


def c_array(path, name):
    """The integer values of `const ... name[...] = { ... };` in a C file."""
    text = (SRC / path).read_text()
    m = re.search(r"\b" + re.escape(name) + r"\s*\[[^\]]*\]\s*=\s*\{(.*?)\};", text, re.S)
    if not m:
        sys.exit(f"{name} not found in {path}")
    body = re.sub(r"/\*.*?\*/", "", m.group(1), flags=re.S)
    return [int(v) for v in re.findall(r"-?\d+", body)]


def flag_list(path, macro):
    """The flag names of a list-*.h file in order (index 0 is NONE)."""
    names = re.findall(r"^" + macro + r"\((\w+)", (SRC / path).read_text(), re.M)
    assert names[0] == "NONE", path
    return names


def records(path):
    """The records of a gamedata file: a list of (key, value) lists."""
    recs, cur = [], None
    for line in (DATA / path).read_text().splitlines():
        if not line or line.startswith("#") or ":" not in line:
            continue
        key, value = line.split(":", 1)
        if key == "name":
            cur = []
            recs.append(cur)
        if cur is not None:
            cur.append((key, value))
    return recs


def flags_of(names, index, size):
    """A bitflag array of `size` bytes (z-bitflag.c, FLAG_START 1)."""
    out = [0] * size
    for n in names:
        if n not in index:
            sys.exit(f"unknown flag {n}")
        f = index[n] - 1
        out[f // 8] |= 1 << (f % 8)
    return out


def split_flags(value):
    return [s.strip() for s in value.split("|") if s.strip()]


def main():
    rf = flag_list("list-mon-race-flags.h", "RF")
    rsf = flag_list("list-mon-spells.h", "RSF")
    rf_index = {n: i for i, n in enumerate(rf)}
    rsf_index = {n: i for i, n in enumerate(rsf)}
    # RF_SIZE and RSF_SIZE: FLAG_SIZE(RF_MAX), FLAG_SIZE(RSF_MAX)
    rf_size = (len(rf) + 7) // 8
    rsf_size = (len(rsf) + 7) // 8

    bases = {}
    for rec in records("monster_base.txt"):
        d = dict(rec)
        fl = [f for k, v in rec if k == "flags" for f in split_flags(v)]
        bases[d["name"]] = (fl, d.get("glyph", " "))

    monsters = {}
    blows_max = 0
    for rec in records("monster.txt"):
        name = rec[0][1]
        blows = [v for k, v in rec if k == "blow"]
        blows_max = max(blows_max, len(blows))
        monsters[name] = rec

    races = []
    for name in RACES:
        rec = monsters[name]
        d = {}
        for k, v in rec:
            d.setdefault(k, v)
        base_flags, glyph = bases[d["base"]]
        fl = base_flags + [f for k, v in rec if k == "flags" for f in split_flags(v)]
        spells = [f for k, v in rec if k in ("spells", "innate") for f in split_flags(v)]
        level = int(d["depth"])
        blows = []
        for k, v in rec:
            if k != "blow":
                continue
            parts = v.split(":")
            effect = parts[1] if len(parts) > 1 and parts[1] else "NONE"
            dice, sides = 0, 0
            if len(parts) > 2:
                m = re.fullmatch(r"(\d+)d(\d+)", parts[2])
                dice, sides = int(m.group(1)), int(m.group(2))
            blows.append((effect, dice, sides))
        races.append(
            dict(
                name=name,
                base=d["base"],
                ac=int(d.get("armor-class", 0)),
                sleep=int(d.get("sleepiness", 0)),
                speed=int(d.get("speed", 0)),
                light=int(d.get("light", 0)),
                freq_innate=100 // int(d["innate-freq"]) if "innate-freq" in d else 0,
                freq_spell=100 // int(d["spell-freq"]) if "spell-freq" in d else 0,
                spell_power=int(d.get("spell-power", level)),
                flags=flags_of(fl, rf_index, rf_size),
                spell_flags=flags_of(spells, rsf_index, rsf_size),
                level=level,
                rarity=int(d.get("rarity", 0)),
                d_char=ord(d.get("glyph", glyph)[0]),
                has_friends=any(k in ("friends", "friends-base") for k, _ in rec),
                blows=blows,
            )
        )

    def arr(vals):
        return "[" + ", ".join(str(v) for v in vals) + "]"

    out = []
    w = out.append
    w("// Generated by harness/track-o/test_tables.py from angband/src and")
    w("// angband/lib/gamedata; do not edit. Regenerate after an engine change.")
    w("//! Game facts for the engine-free tests, as the game loads them.")
    w("")
    w("use crate::knowledge::{Race, RaceBlow};")
    w("")
    for path, name in [
        ("game-world.c", "extract_energy"),
        ("player-calcs.c", "adj_dex_safe"),
        ("player-calcs.c", "adj_str_hold"),
        ("player-calcs.c", "adj_str_blow"),
        ("player-calcs.c", "adj_con_mhp"),
        ("player.c", "player_exp"),
    ]:
        vals = c_array(path, name)
        ty = "u8" if name == "extract_energy" else "i32"
        w(f"/// `{name}` ({path})")
        w(f"pub(crate) const {name.upper()}: [{ty}; {len(vals)}] = {arr(vals)};")
        w("")
    food_value = int(re.search(r"^player:food-value:(\d+)", (DATA / "constants.txt").read_text(), re.M).group(1))
    grades = {}
    for rec in records("player_timed.txt"):
        if rec[0][1] == "FOOD":
            for k, v in rec:
                if k == "grade":
                    _, gmax, gname = v.split(":")[:3]
                    grades[gname] = int(gmax) * food_value
    race = dict(next(r for r in records("p_race.txt") if r[0][1] == "Human"))
    cls = dict(next(r for r in records("class.txt") if r[0][1] == "Warrior"))
    stats = [int(a) + int(b) for a, b in zip(race["stats"].split(":"), cls["stats"].split(":"))]
    w("/// A Human Warrior's hit die, `r_mhp + c_mhp` (player-birth.c; p_race.txt,")
    w("/// class.txt), and the race's and class's stat adjustments added (STR,")
    w("/// INT, WIS, DEX, CON)")
    w(f"pub(crate) const HUMAN_WARRIOR_HITDIE: i16 = {int(race['hitdie']) + int(cls['hitdie'])};")
    w(f"pub(crate) const HUMAN_WARRIOR_STAT_ADJ: [i32; 5] = {arr(stats)};")
    w("/// A Human Warrior's experience factor, `r_exp + c_exp` (player-birth.c;")
    w("/// p_race.txt, class.txt, where a missing `exp` is 0)")
    w(f"pub(crate) const HUMAN_WARRIOR_EXPFACT: i32 = {int(race.get('exp', 0)) + int(cls.get('exp', 0))};")
    w("")
    w("/// `(PY_FOOD_WEAK, PY_FOOD_HUNGRY, PY_FOOD_FULL, PY_FOOD_MAX)`: the FOOD")
    w("/// grades Weak, Hungry, Fed and Full (player_timed.txt) times `food-value`")
    w(f"pub(crate) const FOOD_LEVELS: (i32, i32, i32, i32) = ({grades['Weak']}, {grades['Hungry']}, {grades['Fed']}, {grades['Full']});")
    w("")
    def sval(kind, name):
        names = [re.sub(r"^& |~", "", dict(r)["name"]) for r in records("object.txt") if dict(r).get("type") == kind]
        return 1 + names.index(name)
    for kind, name, const in [("light", "Wooden Torch", "SV_TORCH"), ("light", "Lantern", "SV_LANTERN"),
                              ("potion", "Cure Light Wounds", "SV_POTION_CLW"),
                              ("potion", "Cure Critical Wounds", "SV_POTION_CCW"),
                              ("scroll", "Phase Door", "SV_SCROLL_PHASE"),
                              ("food", "Ration of Food", "SV_FOOD_RATION")]:
        w(f"/// The sval of the {kind} {name} (object.txt)")
        w(f"pub(crate) const {const}: u8 = {sval(kind, name)};")
    w("")
    shops = sum(1 for r in records("terrain.txt")
                if "SHOP" in " ".join(v for k, v in r if k == "flags").replace("|", " ").split())
    inven = int(re.search(r"^store:inven-max:(\d+)", (DATA / "constants.txt").read_text(), re.M).group(1))
    w("/// `z_info->store_max`: the terrain with the SHOP flag (terrain.txt; init.c)")
    w(f"pub(crate) const STORE_MAX: u16 = {shops};")
    w("/// `z_info->store_inven_max` (constants.txt `store:inven-max`)")
    w(f"pub(crate) const STORE_INVEN_MAX: u16 = {inven};")
    w("")
    effects = re.findall(r"^EFFECT\((\w+)", (SRC / "list-effects.h").read_text(), re.M)
    timed = re.findall(r"^TMD\((\w+)", (SRC / "list-player-timed.h").read_text(), re.M)
    nourish = ["INC_BY", "DEC_BY", "SET_TO", "INC_TO"]
    tvals = {"light": "TV_LIGHT", "food": "TV_FOOD", "potion": "TV_POTION", "scroll": "TV_SCROLL"}
    stack = int(re.search(r"^default:max-stack:(\d+)", (DATA / "object_base.txt").read_text(), re.M).group(1))
    kinds = []
    for kind, name, const in [("light", "Wooden Torch", "KIND_TORCH"), ("food", "Ration of Food", "KIND_RATION"),
                              ("potion", "Cure Light Wounds", "KIND_CLW"),
                              ("potion", "Cure Serious Wounds", "KIND_CSW"),
                              ("potion", "Cure Critical Wounds", "KIND_CCW"),
                              ("scroll", "Phase Door", "KIND_PHASE")]:
        rec = next(r for r in records("object.txt")
                   if dict(r).get("type") == kind and re.sub(r"^& |~", "", dict(r)["name"]) == name)
        effs = []
        for k, v in rec:
            if k != "effect":
                continue
            eff, _, sub = v.partition(":")
            if not sub:
                s = 0
            elif eff in ("CURE", "TIMED_SET", "TIMED_INC", "TIMED_INC_NO_RES", "TIMED_DEC"):
                s = timed.index(sub)
            elif eff == "NOURISH":
                s = nourish.index(sub)
            else:
                sys.exit(f"{name}: effect subtype {v} not read")
            effs.append((1 + effects.index(eff), s))
        kinds.append((const, kind, name, sval(kind, name), int(dict(rec)["cost"]), effs))
    w("/// The test table's object kinds; their indices:")
    for i, (const, *_rest) in enumerate(kinds, start=1):
        w(f"pub(crate) const {const}: u32 = {i};")
    w("")
    w("/// `k_info` for the tests: a blank kind 0 and the kinds above (object.txt:")
    w("/// tval, sval, cost, the effects as `(index, subtype)`), each of its base's")
    w(f"/// default stack ({stack}, object_base.txt).")
    w("pub(crate) fn kinds() -> Vec<crate::knowledge::Kind> {")
    w("    use crate::headers::list_tvals_h::*;")
    w("    let kind = |kidx: u16, tval: u32, sval: i32, cost: i32, name: &str, effects: Vec<(u16, i32)>| crate::knowledge::Kind {")
    w("        kidx: crate::borg_types::KindIdx(kidx),")
    w("        tval: tval as i32,")
    w("        sval,")
    w("        cost,")
    w("        name: Some(std::ffi::CString::new(name).unwrap()),")
    w(f"        base_max_stack: Some({stack}),")
    w("        effects,")
    w("        ..Default::default()")
    w("    };")
    w("    vec![")
    w("        crate::knowledge::Kind::default(),")
    for i, (const, kind, name, sv, cost, effs) in enumerate(kinds, start=1):
        e = ", ".join(f"({a}, {b})" for a, b in effs)
        w(f"        kind({i}, {tvals[kind]}, {sv}, {cost}, \"{name}\", vec![{e}]),")
    w("    ]")
    w("}")
    w("")
    w("/// `z_info->mon_blows_max`: the most blows of a race in monster.txt")
    w(f"pub(crate) const MON_BLOWS_MAX: u8 = {blows_max};")
    w("")
    w("/// The test table's monster races; their indices:")
    for i, r in enumerate(races, start=1):
        const = re.sub(r"\W+", "_", r["name"].split(",")[0]).strip("_").upper()
        w(f"pub(crate) const {const}: u16 = {i};")
    w("")
    w("/// `r_info` for the tests: the blank race 0, the races above (monster.txt,")
    w("/// their base's flags joined), and a blank last race.")
    w("pub(crate) fn races(mon_blows_max: usize) -> Vec<Race> {")
    w("    let blow = |effect: &str, dice: i32, sides: i32| RaceBlow {")
    w("        has_method: true,")
    w("        has_effect: true,")
    w("        effect_name: Some(std::ffi::CString::new(effect).unwrap()),")
    w("        dice,")
    w("        sides,")
    w("    };")
    w("    let blows = |list: Vec<RaceBlow>| {")
    w("        let mut list = list;")
    w("        list.resize_with(mon_blows_max, RaceBlow::default);")
    w("        Some(list)")
    w("    };")
    w("    let blank = |ridx: u16| Race { ridx: crate::borg_types::RaceIdx(ridx), blows: blows(Vec::new()), ..Race::default() };")
    w("    vec![")
    w("        blank(0),")
    for i, r in enumerate(races, start=1):
        w("        Race {")
        w(f"            ridx: crate::borg_types::RaceIdx({i}),")
        w(f"            name: Some(std::ffi::CString::new({json.dumps(r['name'])}).unwrap()),")
        w(f"            base_name: Some(b\"{r['base']}\".to_vec()),")
        for key in ["ac", "sleep", "speed", "light", "freq_innate", "freq_spell", "spell_power", "level", "rarity", "d_char"]:
            w(f"            {key}: {r[key]},")
        w(f"            flags: {arr(r['flags'])},")
        w(f"            spell_flags: {arr(r['spell_flags'])},")
        w(f"            has_friends: {'true' if r['has_friends'] else 'false'},")
        bl = ", ".join(f'blow("{e}", {a}, {b})' for e, a, b in r["blows"])
        w(f"            blows: blows(vec![{bl}]),")
        w("            ..Race::default()")
        w("        },")
    w(f"        blank({len(races) + 1}),")
    w("    ]")
    w("}")
    text = "\n".join(out) + "\n"

    if "--check" in sys.argv:
        if OUT.read_text() != text:
            sys.exit(f"{OUT.relative_to(ROOT)} is stale: run {pathlib.Path(__file__).relative_to(ROOT)}")
        print("test_tables.rs up to date")
    else:
        OUT.write_text(text)
        print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
