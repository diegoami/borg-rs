#!/usr/bin/env python3
"""Compare R10.5 item prices with the pinned pre-extraction Rust code."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BASE = "c2d36993894737d1963602543e56a5937b9d3484"
reference = subprocess.check_output(
    ["git", "show", f"{BASE}:borg-rs/src/borg_item_analyze.rs"], cwd=ROOT, text=True
)
start = reference.index('fn borg_object_value_known(')
end = reference.index('/// Convert from the object slays', start)
oracle = reference[start:end]
start = reference.index('    /* Notice values */')
end = reference.index('\n}', start)
selection = reference[start:end]
for before, after in [
    ('borg_object_value_known(iv, item)', 'known()'),
    ('o.kind_cost()', 'aware()'),
]:
    selection = selection.replace(before, after)
oracle += (
    'fn original_selection(item: &mut borg_item, known: impl FnOnce() -> i32, '
    'aware: impl FnOnce() -> i32) {\n' + selection + '\n}\n'
)
headers = ROOT / 'borg-rs/src/headers'
constants = ''
for name, prefix in [
    ('list_object_modifiers_h', 'OBJ_MOD_'),
    ('list_stats_h', 'OBJ_MOD_'),
    ('list_tvals_h', 'TV_'),
    ('obj_properties_h', 'OBJ_MOD_MAX'),
]:
    lines = re.findall(rf'^pub const ({prefix}\w*): [\w]+ = (\d+);$', (headers / (name + '.rs')).read_text(), re.M)
    assert lines, name
    constants += f'pub mod {name} {{\n' + '\n'.join(f'pub const {key}: u32 = {value};' for key, value in lines) + '}\n'

driver = r'''
use std::cell::{Cell, RefCell};
use headers::{list_object_modifiers_h::*, list_stats_h::*, list_tvals_h::*, obj_properties_h::OBJ_MOD_MAX};
use borg_headers::borg_item_h::borg_item;
use item_price::{analyzed_value, guessed_value, known_value, KindPrice};

const MAX_BLOWS: i32 = 5;

mod borg_headers {
    pub mod borg_item_h {
        pub struct borg_item {
            pub ident: bool,
            pub aware: bool,
            pub cursed: bool,
            pub one_ring: bool,
            pub kind: u32,
            pub value: i32,
            pub tval: u8,
            pub sval: u8,
            pub pval: i16,
            pub art_idx: u8,
            pub ego_idx: u8,
            pub to_h: i16,
            pub to_d: i16,
            pub to_a: i16,
            pub dd: u8,
            pub ds: u8,
            pub modifiers: [i16; 16],
        }
    }
}

struct ItemValState { sv_ring_dog: i32 }

#[derive(Clone, Copy)]
struct Price { cost: i32, dd: i32, ds: i32 }

thread_local! {
    static COSTS: Cell<[Price; 3]> = const { Cell::new([Price { cost: 0, dd: 0, ds: 0 }; 3]) };
    static READS: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

mod engine {
    use super::*;
    fn read(category: usize, idx: usize) -> Price {
        READS.with(|reads| reads.borrow_mut().push((category, idx)));
        COSTS.with(|costs| costs.get()[category])
    }
    pub fn kind(idx: usize) -> Price { read(0, idx) }
    pub fn artifact(idx: usize) -> Price { read(1, idx) }
    pub fn ego(idx: usize) -> Price { read(2, idx) }
}

fn next(random: &mut u32) -> u32 {
    *random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *random >> 8
}

fn main() {
    let values = [0, 1, 49, 200, 30_000, -1, i32::MAX, i32::MIN + 1];
    let mut random = 7;
    let iv = ItemValState { sv_ring_dog: 7 };
    for trial in 0..250_000 {
        COSTS.with(|costs| costs.set(std::array::from_fn(|_| Price {
            cost: values[(next(&mut random) as usize) % values.len()],
            dd: 1 + (next(&mut random) % 4) as i32,
            ds: 1 + (next(&mut random) % 8) as i32,
        })));
        let mut item = borg_item {
            ident: trial & 1 != 0,
            aware: trial & 2 != 0,
            cursed: trial & 4 != 0,
            one_ring: trial & 8 != 0,
            kind: trial % 101,
            value: 0,
            tval: (trial % 95) as u8,
            sval: (next(&mut random) % 12) as u8,
            pval: (next(&mut random) % 30) as i16 - 4,
            art_idx: (next(&mut random) % 4) as u8,
            ego_idx: (next(&mut random) % 5) as u8,
            to_h: (next(&mut random) % 19) as i16 - 8,
            to_d: (next(&mut random) % 22) as i16 - 8,
            to_a: (next(&mut random) % 23) as i16 - 6,
            dd: 1 + (next(&mut random) % 7) as u8,
            ds: 1 + (next(&mut random) % 8) as u8,
            modifiers: std::array::from_fn(|_| (next(&mut random) % 22) as i16 - 5),
        };
        let expected = borg_object_value_known(&iv, &item);
        let expected_reads = READS.with(|reads| std::mem::take(&mut *reads.borrow_mut()));
        let kind = engine::kind(item.kind as usize);
        let actual = known_value(&item, KindPrice { cost: kind.cost, dd: kind.dd, ds: kind.ds },
            iv.sv_ring_dog, |idx| engine::artifact(idx).cost, |idx| engine::ego(idx).cost);
        assert_eq!(expected, actual);
        assert_eq!(READS.with(|reads| std::mem::take(&mut *reads.borrow_mut())), expected_reads);
        let guess = borg_object_value_guess(&item);
        assert_eq!(guess, guessed_value(&item));

        let observed_kind_cost = kind.cost.wrapping_add(17);
        let source = Cell::new(None);
        original_selection(&mut item,
            || { source.set(Some("known")); expected },
            || { source.set(Some("aware")); observed_kind_cost });
        let expected_source = source.replace(None);
        assert_eq!(analyzed_value(&item,
            || { source.set(Some("known")); actual },
            || { source.set(Some("aware")); observed_kind_cost }), item.value);
        assert_eq!(source.get(), expected_source);
    }
    println!("500000 price comparisons matched, including ordered lookup traces for known items");
    println!("250000 price selections matched, including the selected lookup source");
}
'''
module = ROOT / "borg-rs/src/track_r/item_price.rs"
with TemporaryDirectory(prefix="track-r-item-price-") as directory:
    source = Path(directory) / "compare.rs"
    binary = Path(directory) / "compare"
    source.write_text(
        f'#[path = "{module}"]\nmod item_price;\n'
        + "mod headers {\n" + constants + "}\n" + oracle + driver
    )
    subprocess.run(["rustc", "--edition", "2021", "-Awarnings", "-O", source, "-o", binary], check=True)
    subprocess.run([binary], check=True)
