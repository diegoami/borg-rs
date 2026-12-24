use crate::borg_item::BorgItem;

/// A write to the trait array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Write {
    Set(u32, i32),
    Add(u32, i32),
}

/// `int16_t += int` (truncating).
pub(crate) fn add_i16(v: &mut i16, x: i32) {
    *v = (i32::from(*v) + x) as i16;
}

/// The shared to-hit penalty for a weapon or launcher that is too heavy.
pub(super) fn heavy_penalty(hold: i32, weight_in_pounds: i32) -> Option<i32> {
    (hold < weight_in_pounds).then(|| 2 * (hold - weight_in_pounds))
}

/// Don't give credit for permanently cursed non-artifacts.
pub(crate) fn cursed_nonartifact(item: &BorgItem) -> bool {
    item.iqty != 0 && item.art_idx == 0 && !item.uncursable && item.cursed
}
