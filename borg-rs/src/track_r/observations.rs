//! Engine observations consumed by a Borg world update.

#[derive(Clone, Copy)]
pub(crate) struct PanelOffsets {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy)]
pub(crate) struct CaveExtent {
    pub width: i32,
    pub height: i32,
}

impl CaveExtent {
    pub(crate) fn read() -> Self {
        let (width, height) = crate::engine::cave_size();
        Self { width, height }
    }

    pub(crate) fn old_panel_exceeds_cave(self, old: PanelOffsets) -> bool {
        old.x > self.width || old.y > self.height
    }
}

impl PanelOffsets {
    pub(crate) fn current() -> Self {
        let panel = crate::engine::term_geometry();
        Self {
            x: panel.offset_x,
            y: panel.offset_y,
        }
    }
}

pub(crate) fn panels_along(extent: i32, mut panel_size: impl FnMut() -> i32) -> i32 {
    // Notice traditionally reads these values in order. A small cave only
    // takes the first observation; a wide cave also reads both term sizes.
    if extent > panel_size() {
        ((extent - panel_size()) * 2) / panel_size() + 1
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::{panels_along, CaveExtent, PanelOffsets};

    #[test]
    fn compact_caves_take_one_panel_size_observation() {
        let mut widths = [20].into_iter();
        assert_eq!(panels_along(20, || widths.next().unwrap()), 1);
        assert_eq!(widths.next(), None);
    }

    #[test]
    fn larger_caves_read_the_subtraction_and_divisor_in_order() {
        let mut widths = [20, 18, 12].into_iter();
        assert_eq!(panels_along(30, || widths.next().unwrap()), 3);
        assert_eq!(widths.next(), None);
    }

    #[test]
    fn stale_offsets_reset_only_after_exceeding_an_extent() {
        let cave = CaveExtent {
            width: 60,
            height: 30,
        };
        assert!(!cave.old_panel_exceeds_cave(PanelOffsets { x: 60, y: 30 }));
        assert!(cave.old_panel_exceeds_cave(PanelOffsets { x: 61, y: 30 }));
        assert!(cave.old_panel_exceeds_cave(PanelOffsets { x: 60, y: 31 }));
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ScreenMatch {
    KnownMonster {
        radius: i32,
        allow_form_change: bool,
    },
    KnownObject,
    NewObject,
    NewMonster,
}

impl ScreenMatch {
    pub(crate) fn is_monster(self) -> bool {
        matches!(self, Self::KnownMonster { .. } | Self::NewMonster)
    }
}

pub(crate) const SCREEN_MATCH_ORDER: [ScreenMatch; 8] = [
    ScreenMatch::KnownMonster {
        radius: 0,
        allow_form_change: false,
    },
    ScreenMatch::KnownObject,
    ScreenMatch::KnownMonster {
        radius: 1,
        allow_form_change: false,
    },
    ScreenMatch::KnownMonster {
        radius: 2,
        allow_form_change: false,
    },
    ScreenMatch::KnownMonster {
        radius: 3,
        allow_form_change: false,
    },
    ScreenMatch::KnownMonster {
        radius: 7,
        allow_form_change: true,
    },
    ScreenMatch::NewObject,
    ScreenMatch::NewMonster,
];

const MEMORY_AGE_LIMIT: i32 = 2000;

pub(crate) fn retain_monster(
    age: i32,
    hallucinating: impl FnOnce() -> bool,
    afraid: impl FnOnce() -> bool,
) -> bool {
    age < MEMORY_AGE_LIMIT && !(hallucinating() && afraid())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjectMemory {
    Retain,
    Forget,
    Expire,
}

impl ObjectMemory {
    pub(crate) fn observe(
        occupied: bool,
        hallucinating: impl FnOnce() -> bool,
        age: impl FnOnce() -> i32,
    ) -> Self {
        if occupied || hallucinating() {
            Self::Forget
        } else if age() >= MEMORY_AGE_LIMIT {
            Self::Expire
        } else {
            Self::Retain
        }
    }
}

#[cfg(test)]
#[test]
fn monster_memory_preserves_short_circuit_and_age_boundary() {
    assert!(!retain_monster(2000, || panic!("status read"), || panic!("fear read")));
    assert!(retain_monster(1999, || false, || panic!("fear read")));
    assert!(!retain_monster(1999, || true, || true));
}

#[cfg(test)]
#[test]
fn object_memory_forgets_occupied_or_hallucinated_objects_before_reading_age() {
    assert_eq!(
        ObjectMemory::observe(true, || panic!("status read"), || panic!("age read")),
        ObjectMemory::Forget,
    );
    assert_eq!(
        ObjectMemory::observe(false, || true, || panic!("age read")),
        ObjectMemory::Forget,
    );
    assert_eq!(ObjectMemory::observe(false, || false, || 1999), ObjectMemory::Retain);
    assert_eq!(ObjectMemory::observe(false, || false, || 2000), ObjectMemory::Expire);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuneKnowledge {
    Known,
    Unknown,
}

impl RuneKnowledge {
    pub(crate) fn observe(
        identified: bool,
        needs_identification: bool,
        inscription: impl FnOnce() -> Vec<u8>,
    ) -> Self {
        if identified {
            Self::Known
        } else if needs_identification || inscription().windows(4).any(|part| part == b"{??}") {
            Self::Unknown
        } else {
            Self::Known
        }
    }
}

#[cfg(test)]
#[test]
fn rune_knowledge_reads_inscription_only_without_an_explicit_fact() {
    assert_eq!(RuneKnowledge::observe(true, true, || panic!("inscription read")), RuneKnowledge::Known);
    assert_eq!(RuneKnowledge::observe(false, true, || panic!("inscription read")), RuneKnowledge::Unknown);
    assert_eq!(
        RuneKnowledge::observe(false, false, || b"magic {??} x".to_vec()),
        RuneKnowledge::Unknown,
    );
    assert_eq!(RuneKnowledge::observe(false, false, || b"{?}".to_vec()), RuneKnowledge::Known);
}
