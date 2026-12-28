//! Match a parsed monster message to an existing tracked slot.

use crate::headers::z_type_h::loc;

use super::super::{decide, Entry};

pub(crate) fn existing_match<World>(
    world: &mut World,
    end: i32,
    race: u32,
    radius: i32,
    mut tracked: impl FnMut(&World, i32) -> (u32, loc),
    mut distance: impl FnMut(loc) -> i32,
    mut projectable: impl FnMut(&mut World, loc) -> bool,
) -> Option<i32> {
    decide(Entry::LocateExistingMonster, || {
        let mut scan = |extra, require_projection| {
            let mut best = None;
            let mut best_distance = 999;
            for slot in 1..end {
                let (tracked_race, position) = tracked(world, slot);
                if tracked_race == 0 || tracked_race != race {
                    continue;
                }

                let candidate_distance = distance(position);
                if candidate_distance > radius + extra {
                    continue;
                }
                if require_projection && !projectable(world, position) {
                    continue;
                }
                // The donor keeps the later slot on equal distances.
                if candidate_distance <= best_distance {
                    best = Some(slot);
                    best_distance = candidate_distance;
                }
            }
            best
        };
        scan(3, true).or_else(|| scan(20, false))
    })
}

#[derive(Clone, Copy)]
pub(crate) struct Appearance {
    pub glyph: libc::wchar_t,
    pub attr: u8,
}

#[derive(Clone, Copy)]
pub(crate) struct ConversionCandidate {
    pub appearance: Appearance,
    pub position: loc,
    pub flavored: bool,
}

pub(crate) fn conversion_match(
    end: i32,
    radius: i32,
    target: Appearance,
    attr_free: bool,
    mut candidate: impl FnMut(i32) -> Option<ConversionCandidate>,
    mut distance: impl FnMut(loc) -> i32,
) -> Option<i32> {
    decide(Entry::LocateConversionCandidate, || {
        let mut best = None;
        let mut best_distance = 999;
        for slot in 1..end {
            let Some(candidate) = candidate(slot) else {
                continue;
            };
            if candidate.appearance.glyph != target.glyph
                || (!attr_free && !candidate.flavored && candidate.appearance.attr != target.attr)
            {
                continue;
            }

            let candidate_distance = distance(candidate.position);
            if candidate_distance <= radius && candidate_distance <= best_distance {
                best = Some(slot);
                best_distance = candidate_distance;
            }
        }
        best
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // Transcription of the existing-monster and last-chance selection loops.
    fn donor_existing_match(
        end: i32,
        race: u32,
        radius: i32,
        mut tracked: impl FnMut(i32) -> (u32, loc),
        mut distance: impl FnMut(loc) -> i32,
        mut projectable: impl FnMut(loc) -> bool,
    ) -> Option<i32> {
        let mut best = -1;
        let mut best_distance = 999;
        for i in 1..end {
            let (r, pos) = tracked(i);
            if r == 0 || r != race {
                continue;
            }
            let d = distance(pos);
            if d > radius + 3 || !projectable(pos) || d > best_distance {
                continue;
            }
            best = i;
            best_distance = d;
        }
        if best == -1 {
            for i in 1..end {
                let (r, pos) = tracked(i);
                if r == 0 || r != race {
                    continue;
                }
                let d = distance(pos);
                if d > radius + 20 || d > best_distance {
                    continue;
                }
                best = i;
                best_distance = d;
            }
        }
        (best >= 0).then_some(best)
    }

    #[test]
    fn existing_match_preserves_ties_ranges_and_ordered_reads() {
        for mask in 0u8..64 {
            for distances in [[2, 2, 3], [3, 4, 20], [20, 21, 22], [1000, 999, 999]] {
                for radius in [0, 1, 980, 1000] {
                    let evaluate = |donor| {
                        let trace = RefCell::new(Vec::new());
                        let read = |slot: i32| {
                            trace.borrow_mut().push(("track", slot));
                            let class = (mask >> (2 * (slot - 1))) & 3;
                            (u32::from(class.min(2)), loc { x: slot, y: 0 })
                        };
                        let distance = |pos: loc| {
                            trace.borrow_mut().push(("distance", pos.x));
                            distances[pos.x as usize - 1]
                        };
                        let project = |pos: loc| {
                            trace.borrow_mut().push(("projection", pos.x));
                            (mask >> (2 * (pos.x - 1))) & 3 == 3
                        };
                        let best = if donor {
                            donor_existing_match(4, 2, radius, read, distance, project)
                        } else {
                            existing_match(
                                &mut (),
                                4,
                                2,
                                radius,
                                |_, slot| read(slot),
                                distance,
                                |_, pos| project(pos),
                            )
                        };
                        (best, trace.into_inner())
                    };
                    assert_eq!(
                        evaluate(false),
                        evaluate(true),
                        "mask {mask}, radius {radius}, distances {distances:?}"
                    );
                }
            }
        }
    }
    // Selection part of both donor conversion searches. The live adapter
    // provides the different eligibility checks and display observations.
    fn donor_conversion_match(
        end: i32,
        radius: i32,
        target: Appearance,
        attr_free: bool,
        mut candidate: impl FnMut(i32) -> Option<ConversionCandidate>,
        mut distance: impl FnMut(loc) -> i32,
    ) -> Option<i32> {
        let mut best = -1;
        let mut best_distance = 999;
        for slot in 1..end {
            let Some(object) = candidate(slot) else {
                continue;
            };
            if object.appearance.glyph != target.glyph {
                continue;
            }
            if !attr_free {
                if !object.flavored {
                    if object.appearance.attr != target.attr {
                        continue;
                    }
                }
            }
            let d = distance(object.position);
            if d > radius {
                continue;
            }
            if d > best_distance {
                continue;
            }
            best = slot;
            best_distance = d;
        }
        (best >= 0).then_some(best)
    }

    #[test]
    fn conversion_match_preserves_display_exceptions_and_ordered_distances() {
        let target = Appearance { glyph: 36, attr: 7 };
        for mask in 0u16..512 {
            for attr_free in [false, true] {
                for distances in [[2, 2, 2], [3, 5, 1], [1000, 999, 999]] {
                    for radius in [1, 2, 1000] {
                        let evaluate = |donor| {
                            let trace = RefCell::new(Vec::new());
                            let read = |slot: i32| {
                                trace.borrow_mut().push(("candidate", slot));
                                let class = (mask >> (3 * (slot - 1))) & 7;
                                (class != 0).then_some(ConversionCandidate {
                                    appearance: Appearance {
                                        glyph: if class & 1 == 0 { 36 } else { 42 },
                                        attr: if class & 2 == 0 { 7 } else { 3 },
                                    },
                                    position: loc { x: slot, y: 0 },
                                    flavored: class & 4 != 0,
                                })
                            };
                            let distance = |pos: loc| {
                                trace.borrow_mut().push(("distance", pos.x));
                                distances[pos.x as usize - 1]
                            };
                            let best = if donor {
                                donor_conversion_match(4, radius, target, attr_free, read, distance)
                            } else {
                                conversion_match(4, radius, target, attr_free, read, distance)
                            };
                            (best, trace.into_inner())
                        };
                        assert_eq!(evaluate(false), evaluate(true), "mask {mask}, radius {radius}, attr_free {attr_free}, distances {distances:?}");
                    }
                }
            }
        }
    }
}
