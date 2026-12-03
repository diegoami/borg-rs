"""Compare the fixed Track R attack tables with the staged Rust donor."""

import re


def compact(value):
    return re.sub(r",(?=[)}\]]|$)", "", re.sub(r"\s+", "", value))


def typed_profiles(section):
    profiles = {}
    for entry in re.finditer(r"(BF_\w+)\s*=>\s*(?:\{\s*)?profile\(", section):
        depth = 1
        for offset in range(entry.end(), len(section)):
            depth += (section[offset] == "(") - (section[offset] == ")")
            if depth == 0:
                break
        else:
            raise ValueError(f"{entry[1]}: unterminated typed profile")
        if entry[1] in profiles:
            raise ValueError(f"{entry[1]}: duplicate typed profile")
        profiles[entry[1]] = compact(section[entry.end():offset])
    return profiles


def compare_family(name, expected, actual, count):
    if len(expected) != count:
        raise ValueError(f"{name}: expected {count} donor profiles, found {len(expected)}")
    if expected.keys() != actual.keys():
        raise ValueError(
            f"{name}: missing {sorted(expected.keys() - actual.keys())}, "
            f"extra {sorted(actual.keys() - expected.keys())}"
        )
    for attack, value in expected.items():
        if actual[attack] != compact(value):
            raise ValueError(f"{attack}: {actual[attack]} differs from donor profile {value}")
    return len(expected)


def compare_attack_profiles(donor, candidate):
    old = (donor / "borg-rs/src/borg_fight_attack.rs").read_text()
    old = old.split("pub fn borg_calculate_attack_effectiveness(", 1)[1]
    old = old.split("pub fn borg_attack(", 1)[0]
    new = (candidate / "borg-rs/src/track_r/attack_profiles.rs").read_text()
    devices, spells, breaths = {}, {}, {}
    sources = {"wand": "Wand", "rod": "Rod", "dragon": "DragonArmour"}
    for attack, route, args in re.findall(
        r"^        (BF_\w+) => (wand|staff|rod|ring|dragon|activation|bolt|dispel)\(st, (.+)\),$",
        old, re.M,
    ):
        if re.search(r"\bcl\b", args):
            continue
        args = args.split(", ")
        if route == "bolt":
            spell, radius, damage, effect, limit = args
            if limit != "mr":
                raise ValueError(f"{attack}: expected the donor's maximum spell range")
            spells[attack] = f"{spell},Aimed{{radius:{radius}}},{damage},{effect}"
        elif route == "dispel":
            spell, damage, effect = args
            spells[attack] = f"{spell},Dispel,{damage},{effect}"
        elif route == "activation":
            source, radius, damage, effect, aimed = args
            devices[attack] = f"Activation{{id:{source},aimed:{aimed}}},{radius},{damage},{effect}"
        elif route in ("staff", "ring"):
            source, damage, effect = args
            radius = 10 if route == "staff" else 2
            devices[attack] = f"{route.title()}({source}),{radius},{damage},{effect}"
        else:
            source, radius, damage, effect = args
            devices[attack] = f"{sources[route]}({source}),{radius},{damage},{effect}"

    fixed_device, rest = new.split("pub(crate) fn fixed_spell(", 1)
    fixed_spell, selectable_breath = rest.split("pub(crate) fn selectable_breath(", 1)
    effects = dict(re.findall(r"let (\w+):[^=]+?=\s*&\[(.*?)\];", selectable_breath, re.S))
    actual_breaths = {}
    for attack, value in typed_profiles(selectable_breath).items():
        prefix, effect_list = value.rsplit(",", 1)
        actual_breaths[attack] = f"{prefix},[{compact(effects[effect_list])}]"
    for attack, effect_list, source, args in re.findall(
        r"(BF_\w+)\s*=>\s*best_of\(\s*st,\s*&\[(.*?)\],\s*"
        r"\|st, t, x\|\s*\{?\s*borg_attack_aux_(activation|dragon)\(st, ([^\n]+?)\)",
        old, re.S,
    ):
        identity, radius, damage, effect, *aim = args.split(", ")
        expected_tail = ["true", "x"] if source == "activation" else ["x"]
        if effect != "t" or aim != expected_tail:
            raise ValueError(f"{attack}: unexpected donor breath targeting arguments")
        source = "Activation" if source == "activation" else "DragonArmour"
        breaths[attack] = f"{source}({identity}),{radius},{damage},[{effect_list}]"

    return {
        "fixed_device": compare_family("devices", devices, typed_profiles(fixed_device), 100),
        "fixed_spell": compare_family("spells", spells, typed_profiles(fixed_spell), 7),
        "selectable_breath": compare_family("breaths", breaths, actual_breaths, 10),
    }
