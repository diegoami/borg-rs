//! Visibility and early decisions when following a missing tracked monster.

#[derive(Clone, Copy)]
pub(crate) struct Grid {
    pub on_panel: bool,
    pub in_view: bool,
    pub lit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RaceFlag {
    Invisible,
    ColdBlooded,
    EmptyMind,
    WeirdMind,
}

pub(crate) fn visible(
    distance: i32,
    sight_limit: i32,
    grid: impl FnOnce() -> Grid,
    see_invisible: impl FnOnce() -> bool,
    infravision: impl FnOnce() -> i32,
    esp: impl FnOnce() -> bool,
    mut race_flag: impl FnMut(RaceFlag) -> bool,
) -> bool {
    super::super::decide(super::super::Entry::FollowKillVisibility, || {
        if distance > sight_limit {
            return false;
        }
        let grid = grid();
        if !grid.on_panel {
            return false;
        }
        if grid.in_view {
            if grid.lit && (see_invisible() || !race_flag(RaceFlag::Invisible)) {
                return true;
            }
            if distance <= infravision() && !race_flag(RaceFlag::ColdBlooded) {
                return true;
            }
        }
        esp() && !race_flag(RaceFlag::EmptyMind) && !race_flag(RaceFlag::WeirdMind)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Decision {
    Keep,
    Delete,
    Continue,
}

pub(crate) fn before_note(
    tracking: bool,
    standing_on_old_grid: bool,
    remove_underfoot: bool,
    inspect: impl FnOnce() -> bool,
) -> Decision {
    super::super::decide(super::super::Entry::FollowKillStart, || {
        if !tracking {
            return Decision::Keep;
        }
        if remove_underfoot && standing_on_old_grid {
            return Decision::Delete;
        }
        if inspect() {
            Decision::Continue
        } else {
            Decision::Keep
        }
    })
}

pub(crate) fn after_note(
    floor: impl FnOnce() -> bool,
    draw: impl FnOnce(u32) -> i32,
    never_moves: impl FnOnce() -> bool,
    awake: bool,
    standing_on_old_grid: bool,
) -> Decision {
    super::super::decide(super::super::Entry::FollowKillAfterNote, || {
        if !floor() {
            return Decision::Delete;
        }
        // The donor consumes this draw even though no valid result passes.
        let roll = super::super::decide(super::super::Entry::FollowKillDraw, || draw(100));
        if roll + 1 < 1 {
            return Decision::Delete;
        }
        if never_moves() || !awake {
            return if standing_on_old_grid {
                Decision::Delete
            } else {
                Decision::Keep
            };
        }
        Decision::Continue
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // Decision transcription of borg_follow_kill_aux in the pinned C source.
    fn donor_visibility(
        d: i32,
        limit: i32,
        grid: impl FnOnce() -> Grid,
        see_inv: impl FnOnce() -> bool,
        infra: impl FnOnce() -> i32,
        esp: impl FnOnce() -> bool,
        mut has: impl FnMut(RaceFlag) -> bool,
    ) -> bool {
        if d > limit {
            return false;
        }
        let g = grid();
        if !g.on_panel {
            return false;
        }
        if g.in_view {
            if g.lit {
                if see_inv() {
                    return true;
                }
                if !has(RaceFlag::Invisible) {
                    return true;
                }
            }
            if d <= infra() {
                if !has(RaceFlag::ColdBlooded) {
                    return true;
                }
            }
        }
        if esp() {
            if has(RaceFlag::EmptyMind) {
                return false;
            }
            if has(RaceFlag::WeirdMind) {
                return false;
            }
            return true;
        }
        false
    }

    #[test]
    fn visibility_matches_c_decision_and_probe_order() {
        for mask in 0u16..512 {
            let on = |bit: u16| mask & (1u16 << bit) != 0;
            for distance in [3, 4, 5, 20, 21] {
                let check = |donor| {
                    let events = RefCell::new(Vec::new());
                    let grid = || {
                        events.borrow_mut().push(0);
                        Grid {
                            on_panel: on(0),
                            in_view: on(1),
                            lit: on(2),
                        }
                    };
                    let see = || {
                        events.borrow_mut().push(1);
                        on(3)
                    };
                    let infra = || {
                        events.borrow_mut().push(2);
                        4
                    };
                    let esp = || {
                        events.borrow_mut().push(3);
                        on(4)
                    };
                    let flag = |flag| {
                        let bit = match flag {
                            RaceFlag::Invisible => 5,
                            RaceFlag::ColdBlooded => 6,
                            RaceFlag::EmptyMind => 7,
                            RaceFlag::WeirdMind => 8,
                        };
                        events.borrow_mut().push(bit as u8);
                        on(bit)
                    };
                    let visible = if donor {
                        donor_visibility(distance, 20, grid, see, infra, esp, flag)
                    } else {
                        visible(distance, 20, grid, see, infra, esp, flag)
                    };
                    (visible, events.into_inner())
                };
                assert_eq!(
                    check(false),
                    check(true),
                    "mask {mask}, distance {distance}"
                );
            }
        }
    }

    #[test]
    fn follow_start_keeps_the_profile_specific_underfoot_exit() {
        assert_eq!(
            before_note(false, true, true, || panic!("no tracked race")),
            Decision::Keep
        );
        assert_eq!(
            before_note(true, true, true, || panic!("underfoot")),
            Decision::Delete
        );
        assert_eq!(before_note(true, true, false, || false), Decision::Keep);
        assert_eq!(before_note(true, false, true, || true), Decision::Continue);
    }

    #[test]
    fn follow_only_draws_after_floor_check_and_only_once() {
        assert_eq!(
            after_note(
                || false,
                |_| panic!("wall exits before draw"),
                || panic!("wall"),
                true,
                false
            ),
            Decision::Delete
        );
        for (awake, immobile, underfoot, expected) in [
            (true, false, false, Decision::Continue),
            (false, false, false, Decision::Keep),
            (true, true, true, Decision::Delete),
            (false, false, true, Decision::Delete),
        ] {
            let log = RefCell::new(Vec::new());
            let actual = after_note(
                || {
                    log.borrow_mut().push("floor");
                    true
                },
                |limit| {
                    assert_eq!(limit, 100);
                    log.borrow_mut().push("draw");
                    0
                },
                || {
                    log.borrow_mut().push("race");
                    immobile
                },
                awake,
                underfoot,
            );
            assert_eq!(actual, expected);
            assert_eq!(log.into_inner(), ["floor", "draw", "race"]);
        }
    }
}
