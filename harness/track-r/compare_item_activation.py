#!/usr/bin/env python3
"""Compare item activation identification against the pinned Rust rule."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BASE = "a34a274e7990a0a6f31c1d1e70c2cba549401274"
source = subprocess.check_output(
    ["git", "show", f"{BASE}:borg-rs/src/borg_item_analyze.rs"], cwd=ROOT, text=True
)
start = source.index("    /* check if we know this is the one ring */")
end = source.index("    item.pval = resolve_pval(", start)
oracle = source[start:end].replace("o.activation_index()", "observed")
activations = list(dict.fromkeys(re.findall(r"\bact\.(\w+)", oracle)))
subtypes = list(dict.fromkeys(re.findall(r"\biv\.(\w+)", oracle)))
headers = (ROOT / "borg-rs/src/headers/list_tvals_h.rs").read_text()
constants = "\n".join(
    f"pub const {key}: u32 = {value};" for key, value in
    re.findall(r"^pub const (TV_(?:RING|DRAG_ARMOR)): \w+ = (\d+);$", headers, re.M)
)


def fields(names):
    return ", ".join(f"pub {name}: i32" for name in names)


def initializers(names, expression):
    return ", ".join(f"{name}: {expression(i)}" for i, name in enumerate(names))


driver = r'''
use borg_item::BorgItem;
use borg_item_activation::ActivationIds;
use borg_item_val::ItemValState;
use headers::list_tvals_h::*;
use item_activation::record_activation;

mod borg_item {
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct BorgItem {
        pub tval: u8,
        pub sval: u8,
        pub one_ring: bool,
        pub activ_idx: i32,
    }
}

fn original_activation(
    item: &mut BorgItem, observed: Option<i32>, act: &ActivationIds, iv: &ItemValState,
) {
    ORACLE
}

fn main() {
    let act = ActivationIds { ACTIVATION_VALUES };
    let mut cases = 0;
    // Small moduli create duplicate subtype IDs. 256 creates distinct IDs.
    for modulus in [1, 2, 4, 17, 256] {
        for offset in [0, 3, 251] {
            let iv = ItemValState { SUBTYPE_VALUES };
            for tval in [0, TV_RING as u8, TV_DRAG_ARMOR as u8, 255] {
                for sval in 0..=u8::MAX {
                    for observed in [None, Some(act.bizarre), Some(-1), Some(0), Some(99)] {
                        for one_ring in [false, true] {
                            let mut expected = BorgItem { tval, sval, one_ring, activ_idx: 511 };
                            let mut actual = expected;
                            original_activation(&mut expected, observed, &act, &iv);
                            record_activation(&mut actual, observed, &act, &iv);
                            assert_eq!(expected, actual, "observed={observed:?}, modulus={modulus}, offset={offset}");
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    println!("{cases} activation cases matched the pinned pre-extraction rule");
}
'''
driver = (
    driver.replace("ORACLE", oracle)
    .replace("ACTIVATION_VALUES", initializers(activations, lambda i: str(i - 8)))
    .replace("SUBTYPE_VALUES", initializers(subtypes, lambda i: f"({i} + offset) % modulus"))
)
module = ROOT / "borg-rs/src/track_r/item_activation.rs"
with TemporaryDirectory(prefix="track-r-item-activation-") as directory:
    source = Path(directory) / "compare.rs"
    binary = Path(directory) / "compare"
    source.write_text(
        f'#[path = "{module}"]\nmod item_activation;\n'
        f"mod headers {{ pub mod list_tvals_h {{\n{constants}\n}} }}\n"
        f"mod borg_item_activation {{ pub struct ActivationIds {{ {fields(activations)} }} }}\n"
        f"mod borg_item_val {{ pub struct ItemValState {{ {fields(subtypes)} }} }}\n"
        + driver
    )
    subprocess.run(["rustc", "--edition", "2021", "-O", source, "-o", binary], check=True)
    subprocess.run([binary], check=True)
