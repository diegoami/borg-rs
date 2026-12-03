//! Live observations for the typed town planner budget.

use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_GOLD, BI_WEIGHT};
use crate::borg_town_stock::Stock;
use crate::borg_town_usefulness::Trip;
use crate::state::BorgState;

pub use crate::track_r::town_budget::{Budget, Facts, UrgentPurchase};

impl Facts {
    /// The facts of the current state.
    pub fn of(st: &BorgState) -> Self {
        let z = crate::engine::z_info();
        Facts {
            gold: i64::from(st.borg.tr(BI_GOLD)),
            pack_capacity: i32::from(z.pack_size) - crate::borg_town_packing::reserved(st),
            home_capacity: i32::from(z.store_inven_max),
            carry: st.borg.tr(BI_CARRY),
            weight: st.borg.tr(BI_WEIGHT),
        }
    }
}

impl Budget {
    /// The budget of the current state over a stock built from it; the
    /// trip carries what the urgent needs read beyond the traits (the
    /// curing spell).
    pub fn of(st: &BorgState, stock: &Stock, trip: &Trip) -> Self {
        Self::build(&Facts::of(st), stock, &crate::borg_town_utility::urgent_needs(st, trip), |c| {
            let ware = &st.store.shops[usize::from(c.shop)].ware[usize::from(c.slot)];
            crate::borg_town_stock::needs_served(st, ware)
        })
    }
}
