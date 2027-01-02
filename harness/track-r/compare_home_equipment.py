#!/usr/bin/env python3
"""Compare the home equipment rules against the pinned Rust adapter."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BASE = "89667c2aa8275bc8debf1256b51f5c8d2a857c8a"
source = subprocess.check_output(
    ["git", "show", f"{BASE}:borg-rs/src/borg_home_notice.rs"], cwd=ROOT, text=True
)


def block(start, end):
    first = source.index(start)
    return source[first:source.index(end, first)]


state = block("#[allow(non_snake_case)]", "/// C's `n += x`")
counter = block("fn add(", "/// `of_has(item")
res_level = block("fn res_level(", "/// `z_info->store_inven_max`").replace("borg_item", "BorgItem")
properties = block("        if of_has(item, OF_SLOW_DIGEST)", "        // count egos")
duplicates = block("    let mut dupe_count: i32", "    // Add this items count")
equipment = (
    block("            TV_SOFT_ARMOR | TV_HARD_ARMOR =>", "            TV_FLASK =>")
    + block("            TV_BOOTS =>", "            TV_SWORD | TV_POLEARM | TV_HAFTED")
    + block("            TV_BOW =>", "            // Books")
).replace("st.home.", "home.")
equipment = re.sub(
    r"borg_notice_home_dupe\(st, &scan, item, (true|false), i\);",
    r"check_sval = Some(\1);",
    equipment,
)
weapon = block("                let dice =", "                // see if this item is a duplicate")
weapon = weapon.replace("st.borg.tr(BI_CLEVEL)", "level").replace("st.borg.tr(BI_TODAM)", "to_d")
weapon = weapon.replace("add(&mut st.home.home_damage, x);", "x")

headers = []
for name in ("list_elements_h", "list_object_flags_h", "list_object_modifiers_h", "list_stats_h", "list_tvals_h"):
    text = (ROOT / f"borg-rs/src/headers/{name}.rs").read_text()
    constants = "\n".join(
        f"pub const {key}: u32 = {value};" for key, value in
        re.findall(r"^pub const (\w+): \w+ = (\d+);$", text, re.M)
    )
    headers.append(f"pub mod {name} {{\n{constants}\n}}\n")

driver = r'''
use borg_home_notice::HomeState;
use borg_item::BorgItem;
use headers::{list_elements_h::*, list_object_flags_h::*, list_object_modifiers_h::OBJ_MOD_SPEED,
    list_stats_h::*, list_tvals_h::*};
use home_equipment::{duplicate_count, record_equipment, record_properties, weapon_damage};

mod borg_item {
    #[derive(Copy, Clone, Default)]
    pub struct Element { pub res_level: i16 }
    #[derive(Copy, Clone, Default)]
    pub struct BorgItem {
        pub flags: u64,
        pub el_info: [Element; 25],
        pub modifiers: [i16; 16],
        pub tval: u8,
        pub sval: u8,
        pub art_idx: u8,
        pub ego_idx: u8,
        pub iqty: u8,
        pub aware: bool,
        pub to_d: i16,
        pub dd: u8,
        pub ds: u8,
    }
}

fn of_has(item: &BorgItem, flag: u32) -> bool {
    item.flags & (1_u64 << flag) != 0
}

fn old_properties(h: &mut HomeState, item: &BorgItem) {
    let iqty = i32::from(item.iqty);
    PROPERTIES
}

fn old_duplicates(scan: &[BorgItem], item: &BorgItem, check_sval: bool) -> i32 {
    let i = scan.len() as i32;
    DUPLICATES
    dupe_count
}

fn old_equipment(home: &mut HomeState, item: &BorgItem) -> Option<bool> {
    let iqty = i32::from(item.iqty);
    let mut check_sval = None;
    match u32::from(item.tval) {
        EQUIPMENT
        _ => {}
    }
    check_sval
}

fn old_damage(item: &BorgItem, num_blow: i16, level: i32, to_d: i32) -> i32 {
    WEAPON
}

fn main() {
    let mut count = 0;
    for tval in 0..=u8::MAX {
        for iqty in [1, 2, 5, 255] {
            for bonus in [-10, 0, 3, 4, 8, 9] {
                for mask in [0_u64, 0x5555_5555, 0xAAAA_AAAA, u64::MAX] {
                    let mut item = BorgItem {
                        tval, iqty, art_idx: u8::from(mask != 0), to_d: bonus,
                        dd: 2, ds: 6, flags: mask, modifiers: [bonus; 16],
                        ..BorgItem::default()
                    };
                    for (i, element) in item.el_info.iter_mut().enumerate() {
                        element.res_level = [-1, 0, 1, 2, 3][(i + usize::from(iqty)) % 5];
                    }
                    let mut expected = HomeState { num_speed: i16::MAX, ..HomeState::default() };
                    let mut actual = expected.clone();
                    old_properties(&mut expected, &item);
                    record_properties(&mut actual, &item, |flag| of_has(&item, flag));
                    assert_eq!(expected, actual, "properties for type {tval}");
                    assert_eq!(old_equipment(&mut expected, &item), record_equipment(&mut actual, &item));
                    assert_eq!(expected, actual, "equipment for type {tval}");

                    let matching = BorgItem { aware: true, ..item };
                    let earlier = [
                        matching,
                        BorgItem { sval: 1, ..matching },
                        BorgItem { ego_idx: 1, ..matching },
                        BorgItem { iqty: 0, ..matching },
                        BorgItem { aware: false, ..matching },
                    ];
                    for check_sval in [false, true] {
                        assert_eq!(old_duplicates(&earlier, &item, check_sval),
                            duplicate_count(&earlier, &item, check_sval));
                    }
                    for level in [14, 15, 50] {
                        assert_eq!(old_damage(&item, 3, level, 4), weapon_damage(&item, 3, || level, || 4));
                    }
                    count += 1;
                }
            }
        }
    }
    println!("{count} home equipment cases matched the pinned adapter");
}
'''
driver = (driver.replace("PROPERTIES", properties).replace("DUPLICATES", duplicates)
          .replace("EQUIPMENT", equipment).replace("WEAPON", weapon))
module = ROOT / "borg-rs/src/track_r/home_equipment.rs"
with TemporaryDirectory(prefix="track-r-home-equipment-") as directory:
    path = Path(directory) / "compare.rs"
    binary = Path(directory) / "compare"
    path.write_text(
        f'#[path = "{module}"]\nmod home_equipment;\n'
        + "mod headers {\n" + "".join(headers) + "}\n"
        + "mod borg_home_notice {\nconst STAT_MAX: usize = 5;\n" + state + "}\n"
        + counter + res_level + driver
    )
    subprocess.run(["rustc", "--edition", "2021", "-Awarnings", "-O", path, "-o", binary], check=True)
    subprocess.run([binary], check=True)
