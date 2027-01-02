#!/usr/bin/env python3
"""Compare home stock and spell capabilities with the pinned Rust adapter."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BASE = "f367ee1b8c34d0c1c7d7f2d975fff20cdcdd5d66"
source = subprocess.check_output(
    ["git", "show", f"{BASE}:borg-rs/src/borg_home_notice.rs"], cwd=ROOT, text=True
)


def block(start, end):
    first = source.index(start)
    return source[first:source.index(end, first)]


home_state = block("#[allow(non_snake_case)]", "/// `of_has(item")
stock = block("            // Food", "            _ => {")
stock = stock.replace("let v = &st.item_val;", "").replace("let h = &mut st.home;", "")
stock = stock.replace("let real = in_item.is_none() && !no_items;", "")
stock = stock.replace("st.home.", "h.").replace("st.item_val.", "v.").replace("st.borg.tr(", "trait_value(")
subtypes = list(dict.fromkeys(re.findall(r"\bv\.(sv_\w+)", stock)))
# The light helper needs these fields even though the stock cases do not.
subtypes.extend(["sv_light_lantern", "sv_light_torch"])

spells = block('    // Handle "satisfy hunger"', "    // *** Process the Needs")
spells = re.sub(r"borg_spell_legal\(st, (\w+)\)", r"probe(HomeProbe::Spell(\1))", spells)
spells = re.sub(r"borg_spell_legal_fail\(st, (\w+), (\d+)\)", r"probe(HomeProbe::SpellFailure(\1, \2))", spells)
spells = spells.replace("    let act_glyph = st.act.glyph;\n", "")
spells = spells.replace("borg_equips_item(st, act_glyph, false)", "probe(HomeProbe::GlyphActivation)")
spells = spells.replace("st.home.", "home.")

mod_sources = {
    "headers": [
        "list_elements_h", "list_object_flags_h", "list_stats_h", "list_tvals_h",
    ],
    "borg_headers": ["borg_magic_h", "borg_trait_h"],
}


def modules(group, names):
    files = []
    for name in names:
        text = (ROOT / f"borg-rs/src/{group}/{name}.rs").read_text()
        constants = "\n".join(
            f"pub const {key}: u32 = {value};" for key, value in
            re.findall(r"^pub const (\w+): \w+ = (\d+);$", text, re.M)
        )
        alias = "pub type borg_spells = u32;\n" if name == "borg_magic_h" else ""
        files.append(f"pub mod {name} {{\n{alias}{constants}\n}}\n")
    return f"mod {group} {{\n" + "".join(files) + "}\n"


driver = r'''
use borg_headers::{borg_magic_h::*, borg_trait_h::*};
use borg_home_notice::HomeState;
use borg_item::BorgItem;
use borg_item_val::ItemValState;
use headers::{list_stats_h::*, list_tvals_h::*};
use home_capabilities::{HomeProbe, HOME_CAPABILITIES};
use home_supplies::record_stock;
use std::cell::RefCell;

mod borg_item {
    pub struct BorgItem {
        pub tval: u8,
        pub sval: u8,
        pub iqty: u8,
        pub pval: i16,
        pub value: i32,
        pub art_idx: u8,
    }
}

mod home_equipment {
    pub fn add(n: &mut i16, x: i32) { *n = i32::from(*n).wrapping_add(x) as i16; }
}
use home_equipment::add;

fn old_stock(h: &mut HomeState, item: &BorgItem, v: &ItemValState, real: bool,
             trait_value: impl Fn(u32) -> i32) {
    let iqty = i32::from(item.iqty);
    match u32::from(item.tval) {
        STOCK
        _ => {}
    }
}

fn old_spells(home: &mut HomeState, mut probe: impl FnMut(HomeProbe) -> bool) {
    SPELLS
}

fn main() {
    let mut cases = 0;
    for modulus in [1, 4, 256] {
        let v = ItemValState { SUBTYPES };
        for tval in [TV_FOOD, TV_POTION, TV_SCROLL, TV_ROD, TV_STAFF, TV_ARROW, TV_BOLT, TV_SHOT] {
            for sval in 0..=u8::MAX {
                for (pval, level) in [(3, 30), (3, 31), (4, 31)] {
                    for (ammo, value) in [(tval, 1), (tval, 0), (TV_WAND, 1)] {
                        for real in [false, true] {
                            let item = BorgItem { tval: tval as u8, sval, iqty: 3, pval, value, art_idx: 0 };
                            let mut a = HomeState { num_heal_true: 7, ..HomeState::default() };
                            let mut b = a.clone();
                            let reads = RefCell::new(Vec::new());
                            let read = |key| {
                                reads.borrow_mut().push(key);
                                if key == BI_CLEVEL { level } else {
                                    assert_eq!(key, BI_AMMO_TVAL);
                                    ammo as i32
                                }
                            };
                            old_stock(&mut a, &item, &v, real, &read);
                            let old_trace = reads.take();
                            assert!(record_stock(&mut b, &item, &v, real, &read));
                            assert_eq!(a, b, "stock for {tval}/{sval}, real={real}");
                            assert_eq!(old_trace, reads.into_inner());
                            cases += 1;
                        }
                    }
                }
            }
        }
    }

    use HomeProbe::*;
    let probes = [Spell(REMOVE_HUNGER), Spell(HERBAL_CURING), Spell(IDENTIFY_RUNE),
        SpellFailure(ENCHANT_WEAPON, 65), Spell(PROTECTION_FROM_EVIL),
        Spell(GLYPH_OF_WARDING), GlyphActivation, Spell(WORD_OF_RECALL),
        Spell(TELEPORT_LEVEL), Spell(RECHARGING)];
    for mask in 0..(1 << probes.len()) {
        let mut a = HomeState { num_recall: i16::MAX, ..HomeState::default() };
        let mut b = a.clone();
        let reads = RefCell::new(Vec::new());
        let probe = |value| {
            reads.borrow_mut().push(value);
            let bit = probes.iter().position(|&entry| entry == value).expect("known probe");
            mask & (1 << bit) != 0
        };
        old_spells(&mut a, &probe);
        let old_trace = reads.take();
        for rule in HOME_CAPABILITIES {
            if rule.any.iter().copied().any(&probe) {
                (rule.apply)(&mut b);
            }
        }
        assert_eq!(a, b, "spell availability mask {mask}");
        assert_eq!(old_trace, reads.into_inner());
    }
    println!("{cases} stock cases and {} capability cases matched the pinned adapter", 1 << probes.len());
}
'''
subtype_fields = ", ".join(f"pub {name}: i32" for name in subtypes)
subtype_values = ", ".join(f"{name}: {i} % modulus" for i, name in enumerate(subtypes))
driver = driver.replace("STOCK", stock).replace("SPELLS", spells).replace("SUBTYPES", subtype_values)
modules_text = "".join(modules(group, names) for group, names in mod_sources.items())
with TemporaryDirectory(prefix="track-r-home-supplies-") as directory:
    path = Path(directory) / "compare.rs"
    binary = Path(directory) / "compare"
    includes = "".join(
        f'#[path = "{ROOT}/borg-rs/src/track_r/{name}.rs"]\nmod {name};\n'
        for name in ("home_supplies", "home_capabilities")
    )
    path.write_text(
        includes + modules_text
        + "mod borg_home_notice {\nconst STAT_MAX: usize = 5;\n" + home_state + "}\n"
        + f"mod borg_item_val {{ pub struct ItemValState {{ {subtype_fields} }} }}\n"
        + driver
    )
    subprocess.run(["rustc", "--edition", "2021", "-Awarnings", "-O", path, "-o", binary], check=True)
    subprocess.run([binary], check=True)
