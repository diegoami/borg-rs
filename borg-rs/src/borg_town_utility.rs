//! Live trait inputs to the Track R town utility policy.

use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT};
use crate::borg_town_dispose::{Disposition, Freed};
use crate::borg_town_record::StepInput;
use crate::state::BorgState;
use crate::track_r::town_utility::{self, DispositionContext};

pub use town_utility::{index, purchase_value, shared_groups, urgent_needs, Journey, Utility, UNIT};

pub(crate) use town_utility::burden;

pub fn dispositions(input: &StepInput, utility: &mut Utility, st: &BorgState) -> (Vec<Disposition>, Freed) {
    town_utility::dispositions(
        input,
        utility,
        DispositionContext {
            carry: i64::from(st.borg.tr(BI_CARRY)).max(2) / 2,
            needs_light: st.borg.tr(BI_LIGHT) < 1,
            hungry: st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0,
        },
    )
}
