// Test-only code appended to the staged engine adapter in both replay builds.
#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum FixtureRead {
    Terminal,
    Cave,
    Grid,
    Player,
    Pack,
    Equipment,
    Quiver,
    Stock,
    InventoryNotice,
    HomeNotice,
    ClearReactions,
}

const FIXTURE_READ_KINDS: usize = FixtureRead::ClearReactions as usize + 1;

struct FixtureReads {
    hash: u64,
    counts: [u64; FIXTURE_READ_KINDS],
}

impl FixtureReads {
    const fn new() -> Self {
        Self { hash: 0xcbf29ce484222325, counts: [0; FIXTURE_READ_KINDS] }
    }

    fn mix(&mut self, value: i64) {
        self.hash = (self.hash ^ value as u64).wrapping_mul(0x100000001b3);
    }
}

std::thread_local! {
    static FIXTURE_READS: std::cell::RefCell<FixtureReads> =
        const { std::cell::RefCell::new(FixtureReads::new()) };
}

pub(crate) fn fixture_read(kind: FixtureRead, fields: impl IntoIterator<Item = i64>) {
    FIXTURE_READS.with_borrow_mut(|reads| {
        reads.counts[kind as usize] += 1;
        reads.mix(kind as i64);
        for field in fields {
            reads.mix(field);
        }
    });
}

pub(crate) fn fixture_inventory_notice(st: &BorgState, notice_swap: bool) {
    fixture_read(
        FixtureRead::InventoryNotice,
        [i64::from(notice_swap), st.items.items.len() as i64].into_iter()
            .chain(st.items.items.iter().flat_map(fixture_item_fields)),
    );
}

pub(crate) fn fixture_home_notice(
    st: &BorgState,
    item: Option<&crate::borg_headers::borg_item_h::borg_item>,
    empty: bool,
) {
    let ware = st.store.shops.get(crate::borg_store::BORG_HOME)
        .map_or(&[][..], |shop| shop.ware.as_slice());
    fixture_read(
        FixtureRead::HomeNotice,
        [i64::from(empty), i64::from(item.is_some()), ware.len() as i64].into_iter()
            .chain(item.into_iter().flat_map(fixture_item_fields))
            .chain(ware.iter().flat_map(fixture_item_fields)),
    );
}

fn fixture_item_fields(item: &crate::borg_headers::borg_item_h::borg_item) -> [i64; 9] {
    [
        i64::from(item.kind), i64::from(item.iqty), i64::from(item.tval),
        i64::from(item.sval), i64::from(item.pval), i64::from(item.timeout),
        i64::from(item.aware), i64::from(item.ident), i64::from(item.needs_ident),
    ]
}

pub(crate) fn fixture_message_clear(st: &BorgState, update: bool) {
    if st.msgs.num != 0 {
        fixture_read(
            FixtureRead::ClearReactions,
            [i64::from(update), i64::from(st.msgs.num), i64::from(st.msgs.len)],
        );
    }
}

pub(crate) fn fixture_take_reads() -> (u64, [u64; FIXTURE_READ_KINDS]) {
    let reads = FIXTURE_READS.with_borrow_mut(|reads| std::mem::replace(reads, FixtureReads::new()));
    (reads.hash, reads.counts)
}
