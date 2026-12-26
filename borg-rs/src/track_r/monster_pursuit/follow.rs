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

    // borg_follow_kill through its visibility check. The underfoot
    // deletion is a patched-v19 addition to the pinned C.
    fn donor_before_note(
        race: u16,
        old_grid: (i32, i32),
        player: (i32, i32),
        patched_v19: bool,
        should_see: impl FnOnce() -> bool,
    ) -> Decision {
        if race == 0 {
            return Decision::Keep;
        }
        if patched_v19 && old_grid.0 == player.0 && old_grid.1 == player.1 {
            return Decision::Delete;
        }
        if !should_see() {
            return Decision::Keep;
        }
        Decision::Continue
    }

    // borg_follow_kill from "Prevent silliness" through "Some never move".
    fn donor_after_note(
        floor_bold: impl FnOnce() -> bool,
        randint1: impl FnOnce(u32) -> i32,
        never_move: impl FnOnce() -> bool,
        awake: bool,
        kill_pos: (i32, i32),
        player: (i32, i32),
    ) -> Decision {
        if !floor_bold() {
            return Decision::Delete;
        }
        if randint1(100) < 1 {
            return Decision::Delete;
        }
        if never_move() || !awake {
            if kill_pos.1 == player.1 && kill_pos.0 == player.0 {
                return Decision::Delete;
            }
            return Decision::Keep;
        }
        Decision::Continue
    }

    #[test]
    fn follow_gates_match_c_decisions_and_probe_order() {
        let player = (8, 9);
        for pos in [(8, 9), (8, 8), (9, 9), (9, 8)] {
            for mask in 0u8..64 {
                let on = |bit| mask & (1u8 << bit) != 0u8;
                let start = |donor| {
                    let events = RefCell::new(Vec::new());
                    let inspect = || {
                        events.borrow_mut().push("inspect");
                        on(2)
                    };
                    let decision = if donor {
                        donor_before_note(u16::from(on(0)), pos, player, on(1), inspect)
                    } else {
                        before_note(on(0), pos == player, on(1), inspect)
                    };
                    (decision, events.into_inner())
                };
                assert_eq!(start(false), start(true), "start mask {mask}, grid {pos:?}");
                // Include one out-of-domain stub result to pin the otherwise
                // unreachable draw threshold as well as both valid endpoints.
                for roll in [-1, 0, 99] {
                    let after = |donor| {
                        let events = RefCell::new(Vec::new());
                        let floor = || {
                            events.borrow_mut().push(("floor", 0));
                            on(3)
                        };
                        let draw = |bound| {
                            events.borrow_mut().push(("draw", bound));
                            roll
                        };
                        let race = || {
                            events.borrow_mut().push(("race", 0));
                            on(4)
                        };
                        let decision = if donor {
                            donor_after_note(
                                floor,
                                |bound| draw(bound) + 1,
                                race,
                                on(5),
                                pos,
                                player,
                            )
                        } else {
                            after_note(floor, draw, race, on(5), pos == player)
                        };
                        (decision, events.into_inner())
                    };
                    assert_eq!(
                        after(false),
                        after(true),
                        "after-note mask {mask}, grid {pos:?}, draw {roll}"
                    );
                }
            }
        }
    }
}
