//! Track O, O4: the shadow check of a converted trial (feature
//! `track-o-shadow`, never part of a play build).
//!
//! A trial used to swap a candidate into the live inventory, recompute the
//! traits (`borg_notice`) and the power, then restore the items, leaving
//! the trial's traits in the live records until a restoring notice. The
//! converted trial computes on a copy (a [`Kit`]) and leaves the live
//! records alone; what the donor's live records held after the trial is the
//! live state with the trial's loadout (`last`).
//!
//! In a shadow build every converted site first runs the donor's code on
//! the live state (with the loadout the donor's live records would hold
//! installed), records the result and the records it left, puts the state
//! back, runs the converted code, and compares: the values (power, danger)
//! and every record the donor's code wrote. Each comparison is written to
//! stderr as one `track-o-shadow:` line; a difference is a `MISMATCH` line.

use crate::borg::Borg;
use crate::borg_home_notice::HomeState;
use crate::borg_item::BorgItem;
use crate::borg_trait::{Kit, TraitState};
use crate::borg_trait_swap::TraitSwapState;
use crate::state::BorgState;

/// Everything a donor trial (or a restoring notice) writes.
pub(crate) struct Snap {
    borg: Borg,
    items: Vec<BorgItem>,
    safe_items: Vec<BorgItem>,
    trait_swap: TraitSwapState,
    traits: TraitState,
    home: HomeState,
    magic: Vec<(u8, i32)>,
    do_spell: bool,
    buffer: Vec<u8>,
    wares: Vec<Vec<BorgItem>>,
    scum: (i32, i32),
    cfg: Vec<i32>,
}

impl Snap {
    pub(crate) fn take(st: &BorgState) -> Snap {
        Snap {
            borg: st.borg.clone(),
            items: st.items.items.clone(),
            safe_items: st.items.safe_items.clone(),
            trait_swap: st.trait_swap.clone(),
            traits: st.traits.clone(),
            home: st.home.clone(),
            magic: magic(st),
            do_spell: st.think.do_spell,
            buffer: st.prepared.buffer.clone(),
            wares: st.store.shops.iter().map(|s| s.ware.clone()).collect(),
            scum: (st.buy.money_scum_who, st.buy.money_scum_ware),
            cfg: st.core.cfg.clone(),
        }
    }

    pub(crate) fn restore(self, st: &mut BorgState) {
        st.borg = self.borg;
        st.items.items = self.items;
        st.items.safe_items = self.safe_items;
        st.trait_swap = self.trait_swap;
        st.traits = self.traits;
        st.home = self.home;
        for (m, (status, times)) in st.magic.magics.iter_mut().zip(self.magic) {
            m.status = status;
            m.times = times;
        }
        st.think.do_spell = self.do_spell;
        st.prepared.buffer = self.buffer;
        for (shop, w) in st.store.shops.iter_mut().zip(self.wares) {
            shop.ware = w;
        }
        (st.buy.money_scum_who, st.buy.money_scum_ware) = self.scum;
        st.core.cfg = self.cfg;
    }
}

fn magic(st: &BorgState) -> Vec<(u8, i32)> {
    st.magic.magics.iter().map(|m| (m.status, m.times)).collect()
}

/// Put into the live records the loadout the donor's would hold (`last`).
pub(crate) fn install(st: &mut BorgState, last: Option<&Kit>) {
    if let Some(k) = last {
        copy_loadout(&mut st.borg, &k.borg);
        st.trait_swap = k.trait_swap.clone();
        st.traits = k.traits.clone();
        st.home = k.home.clone();
    }
}

/// The trait arrays and counts the notice computes (not `book_idx`, which
/// a trial copies back to the live record).
fn copy_loadout(to: &mut Borg, from: &Borg) {
    to.trait_ = from.trait_.clone();
    to.has = from.has.clone();
    to.activation = from.activation.clone();
    to.amt_book = from.amt_book;
    to.need_statgain = from.need_statgain;
    to.amt_statgain = from.amt_statgain;
}

/// Run the donor's code `donor` on the state the donor would have had
/// (`last` installed), then put the state back. Returns its result and the
/// records it left.
pub(crate) fn run_donor<R>(
    st: &mut BorgState,
    last: Option<&Kit>,
    donor: impl FnOnce(&mut BorgState) -> R,
) -> (R, Snap) {
    let before = Snap::take(st);
    install(st, last);
    let r = donor(st);
    let after = Snap::take(st);
    before.restore(st);
    (r, after)
}

/// Compare the donor's records (`donor`) with the converted code's: the
/// live state with the loadout `last` (the records the donor's live state
/// held). Writes one line; `what` names the site.
pub(crate) fn compare(st: &BorgState, last: Option<&Kit>, donor: &Snap, what: &str, values: &[(i32, i32)]) {
    let mut diff: Vec<String> = Vec::new();
    for (k, (a, b)) in values.iter().enumerate() {
        if a != b {
            diff.push(format!("value{k} donor={a} converted={b}"));
        }
    }
    let (borg, trait_swap, traits, home) = match last {
        Some(k) => (&k.borg, &k.trait_swap, &k.traits, &k.home),
        None => (&st.borg, &st.trait_swap, &st.traits, &st.home),
    };
    for (i, (a, b)) in donor.borg.trait_.iter().zip(&borg.trait_).enumerate() {
        if a != b {
            diff.push(format!("trait[{i}] donor={a} converted={b}"));
        }
    }
    if donor.borg.has != borg.has {
        diff.push("has".into());
    }
    if donor.borg.activation != borg.activation {
        diff.push("activation".into());
    }
    if donor.borg.amt_book != borg.amt_book
        || donor.borg.need_statgain != borg.need_statgain
        || donor.borg.amt_statgain != borg.amt_statgain
    {
        diff.push("book/statgain counts".into());
    }
    if donor.borg.book_idx != st.borg.book_idx {
        diff.push("book_idx".into());
    }
    if donor.borg.ready_morgoth != st.borg.ready_morgoth {
        diff.push("ready_morgoth".into());
    }
    if donor.trait_swap != *trait_swap {
        diff.push("trait_swap".into());
    }
    if donor.traits != *traits {
        diff.push("traits".into());
    }
    if donor.home != *home {
        let (a, b) = (format!("{:?}", donor.home), format!("{:?}", home));
        let fields: Vec<String> = a
            .split(", ")
            .zip(b.split(", "))
            .filter(|(x, y)| x != y)
            .map(|(x, y)| format!("{x} -> {y}"))
            .collect();
        diff.push(format!("home [{}]", fields.join("; ")));
    }
    if donor.magic != magic(st) || donor.do_spell != st.think.do_spell {
        diff.push("magic".into());
    }
    if donor.buffer != st.prepared.buffer {
        diff.push("prepared buffer".into());
    }
    if donor.scum != (st.buy.money_scum_who, st.buy.money_scum_ware) {
        diff.push("money scum".into());
    }
    if donor.cfg != st.core.cfg {
        diff.push("cfg".into());
    }
    if donor.borg.goal.shop != st.borg.goal.shop || donor.borg.goal.ware != st.borg.goal.ware {
        diff.push("goal".into());
    }
    for (k, (a, b)) in donor.wares.iter().zip(&st.store.shops).enumerate() {
        for (n, (x, y)) in a.iter().zip(&b.ware).enumerate() {
            if let Some(f) = item_diff(x, y) {
                diff.push(format!("ware[{k}][{n}].{f}"));
            }
        }
    }
    for (i, (a, b)) in donor.items.iter().zip(&st.items.items).enumerate() {
        if let Some(f) = item_diff(a, b) {
            diff.push(format!("item[{i}].{f}"));
        }
    }
    for (i, (a, b)) in donor.safe_items.iter().zip(&st.items.safe_items).enumerate() {
        if let Some(f) = item_diff(a, b) {
            diff.push(format!("safe_item[{i}].{f}"));
        }
    }
    if diff.is_empty() {
        eprintln!("track-o-shadow: ok {what}");
    } else {
        eprintln!("track-o-shadow: MISMATCH {what}: {}", diff.join(", "));
    }
}

/// The first field in which two items differ.
fn item_diff(a: &BorgItem, b: &BorgItem) -> Option<&'static str> {
    macro_rules! fields {
        ($($f:ident),*) => {
            $(if a.$f != b.$f { return Some(stringify!($f)); })*
        };
    }
    fields!(
        desc, note, kind, ident, needs_ident, aware, flavour_aware, xxxx, tval, sval, pval, iqty, weight,
        art_idx, ego_idx, activ_idx, one_ring, timeout, to_h, to_d, to_a, ac, dd, ds, level, cost, value,
        cursed, uncursable, curses, flags, modifiers, slays
    );
    if a.brands[..] != b.brands[..] {
        return Some("brands");
    }
    for (x, y) in a.el_info.iter().zip(&b.el_info) {
        if x.res_level != y.res_level || x.flags != y.flags {
            return Some("el_info");
        }
    }
    None
}

/// The donor's restoring notice at the end of a trial loop: run it on the
/// state the donor had and compare with the live records, which the
/// converted trials never changed.
pub(crate) fn restoring_notice(st: &mut BorgState, last: Option<&Kit>, notice_swap: bool, what: &str) {
    let conv_home = st.home.clone();
    let ((), donor) = run_donor(st, last, |st| {
        if std::env::var_os("TRACK_O_HOME_DEBUG").is_some() && st.borg.tr(crate::borg_headers::borg_trait_h::BI_MAXDEPTH) >= 99 {
            let mut probe = crate::borg_trait::Kit::copy_of(st);
            let (me, home) = probe.split();
            crate::borg_home_notice::borg_notice_home_as(st, &me, home, None, false);
            let pre = probe.home.clone();
            let traits_pre = st.borg.trait_.clone();
            crate::borg_trait::borg_notice(st, notice_swap);
            let diff = |a: &crate::borg_home_notice::HomeState, b: &crate::borg_home_notice::HomeState| {
                let (x, y) = (format!("{a:?}"), format!("{b:?}"));
                x.split(", ").zip(y.split(", ")).filter(|(p, q)| p != q).map(|(p, q)| format!("{p}->{q}")).collect::<Vec<_>>().join("; ")
            };
            let tdiff: Vec<String> = traits_pre.iter().zip(&st.borg.trait_).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("{i}:{a}->{b}")).collect();
            eprintln!("track-o-homedebug {what}: conv-vs-probe [{}] probe-vs-donor [{}] traits(installed->notice) [{}]", diff(&conv_home, &pre), diff(&pre, &st.home), tdiff.join(" "));
        } else {
            crate::borg_trait::borg_notice(st, notice_swap);
        }
    });
    compare(st, None, &donor, what, &[]);
}

/// The shadow check of a whole trial function: run the donor's version on
/// the state, put the state back, run the converted one and compare the
/// results and the records each left.
pub(crate) fn whole<R: Copy + Into<ShadowValue>>(
    st: &mut BorgState,
    what: &str,
    donor: impl FnOnce(&mut BorgState) -> R,
    converted: impl FnOnce(&mut BorgState) -> R,
) -> R {
    let (d, snap) = run_donor(st, None, donor);
    let r = converted(st);
    compare(st, None, &snap, what, &[(d.into().0, r.into().0)]);
    r
}

/// A trial function's result as a number to compare.
pub(crate) struct ShadowValue(i32);

impl From<bool> for ShadowValue {
    fn from(b: bool) -> Self {
        ShadowValue(i32::from(b))
    }
}

impl From<i32> for ShadowValue {
    fn from(v: i32) -> Self {
        ShadowValue(v)
    }
}

/// `whole` for a trial function whose result is compared as a value.
pub(crate) fn whole_eq<R: PartialEq + std::fmt::Debug>(
    st: &mut BorgState,
    what: &str,
    donor: impl FnOnce(&mut BorgState) -> R,
    converted: impl FnOnce(&mut BorgState) -> R,
) -> R {
    let (d, snap) = run_donor(st, None, donor);
    let r = converted(st);
    let same = d == r;
    compare(st, None, &snap, what, &[(i32::from(!same), 0)]);
    if !same {
        eprintln!("track-o-shadow: MISMATCH {what}: result donor={d:?} converted={r:?}");
    }
    r
}
