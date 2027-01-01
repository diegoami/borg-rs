#!/usr/bin/env python3
"""Compare resolved item pval and ordered reads against the pinned Rust rule."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BASE = "18e60829dd1a83efadda00fb5422b21c7085dea3"
source = subprocess.check_output(
    ["git", "show", f"{BASE}:borg-rs/src/borg_item_analyze.rs"], cwd=ROOT, text=True
)
start = source.index('    /* default the pval */')
end = source.index('    /* Kind index', start)
oracle = source[start:end]
for before, after in [
    ('o.pval()', 'probe.observed()'),
    ('real_item.pval()', 'probe.real()'),
    ('real_item.timeout()', 'probe.timeout()'),
    ('real_item.kind_time_min()', 'probe.base()'),
]:
    oracle = oracle.replace(before, after)
oracle = 'fn original_pval(item: &mut BorgItem, probe: &Probe) {\n' + oracle + '}\n'

headers = (ROOT / 'borg-rs/src/headers/list_tvals_h.rs').read_text()
constants = '\n'.join(
    f'pub const {key}: u32 = {value};' for key, value in
    re.findall(r'^pub const (TV_(?:ROD|STAFF|WAND)): \w+ = (\d+);$', headers, re.M)
)
driver = r'''
use borg_item::BorgItem;
use headers::list_tvals_h::*;
use item_analysis::resolve_pval;
use std::cell::RefCell;

mod borg_item {
    #[derive(Clone, Copy)]
    pub struct BorgItem {
        pub tval: u8,
        pub pval: i16,
        pub iqty: u8,
        pub ident: bool,
        pub aware: bool,
    }
}

struct Probe {
    observed: i16,
    real: i16,
    timeout: i16,
    base: i32,
    reads: RefCell<Vec<&'static str>>,
}

impl Probe {
    fn observed(&self) -> i16 { self.reads.borrow_mut().push("observed"); self.observed }
    fn real(&self) -> i16 { self.reads.borrow_mut().push("real"); self.real }
    fn timeout(&self) -> i16 { self.reads.borrow_mut().push("timeout"); self.timeout }
    fn base(&self) -> i32 { self.reads.borrow_mut().push("base"); self.base }
}

fn main() {
    let mut cases = 0;
    for tval in [0, TV_ROD, TV_STAFF, TV_WAND] {
        for ident in [false, true] {
            for aware in [false, true] {
                for iqty in [0, 1, 2, 5, 255] {
                    for observed in [i16::MIN, -1, 0, 1, 12, i16::MAX] {
                        for timeout in [i16::MIN, -1, 0, 1, 4, 5, 10, 11, i16::MAX] {
                            for base in [i32::MIN, -20, -1, 0, 1, 5, 20, i32::MAX] {
                                let item = BorgItem { tval: tval as u8, pval: -5, iqty, ident, aware };
                                let probe = Probe { observed, real: 8, timeout, base, reads: RefCell::default() };
                                let mut expected = item;
                                original_pval(&mut expected, &probe);
                                let reads = probe.reads.take();
                                let actual = resolve_pval(&item, || probe.observed(), || probe.real(), || probe.timeout(), || probe.base());
                                assert_eq!(expected.pval, actual);
                                assert_eq!(reads, probe.reads.take());
                                cases += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{cases} pval comparisons matched, including ordered lookup traces");
}
'''
module = ROOT / "borg-rs/src/track_r/item_analysis.rs"
with TemporaryDirectory(prefix="track-r-item-pval-") as directory:
    source = Path(directory) / "compare.rs"
    binary = Path(directory) / "compare"
    source.write_text(
        f'#[path = "{module}"]\nmod item_analysis;\n'
        + 'mod headers { pub mod list_tvals_h {\n' + constants + '\n}}\n'
        + oracle + driver
    )
    subprocess.run(["rustc", "--edition", "2021", "-Awarnings", "-O", source, "-o", binary], check=True)
    subprocess.run([binary], check=True)
