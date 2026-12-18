//! Timed speed contributions to the equipment notice.

use super::{equipment_traits::Write, reactive_speed::TimedSpeed};
use crate::borg_headers::borg_trait_h::BI_SPEED;
use crate::headers::list_player_timed_h::{TMD_FAST, TMD_SPRINT, TMD_TERROR};

pub(super) fn write(
    patched_v17: bool,
    snapshot: TimedSpeed,
    mut timed: impl FnMut(u32) -> i16,
) -> Option<Write> {
    let bonus = if patched_v17 {
        snapshot.bonus()
    } else if timed(TMD_FAST) != 0 || timed(TMD_SPRINT) != 0 {
        10
    } else if timed(TMD_TERROR) != 0 {
        5
    } else {
        return None;
    };
    Some(Write::Add(BI_SPEED, bonus))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_speed_reads_legacy_timers_in_donor_order() {
        for (values, delta, expected_reads) in [
            ([1, 2, 3], Some(10), &[TMD_FAST][..]),
            ([0, -2, 3], Some(10), &[TMD_FAST, TMD_SPRINT]),
            ([0, 0, -3], Some(5), &[TMD_FAST, TMD_SPRINT, TMD_TERROR]),
            ([0, 0, 0], None, &[TMD_FAST, TMD_SPRINT, TMD_TERROR]),
        ] {
            let mut reads = Vec::new();
            let result = write(false, TimedSpeed::default(), |effect| {
                reads.push(effect);
                match effect {
                    TMD_FAST => values[0],
                    TMD_SPRINT => values[1],
                    TMD_TERROR => values[2],
                    other => panic!("unexpected timed-effect read {other}"),
                }
            });
            assert_eq!(reads, expected_reads);
            assert_eq!(result, delta.map(|bonus| Write::Add(BI_SPEED, bonus)));
        }
    }

    #[test]
    fn equipment_speed_uses_the_compiled_profile() {
        let snapshot = TimedSpeed {
            terror: true,
            slow: true,
            ..TimedSpeed::default()
        };
        let mut reads = Vec::new();
        let result = crate::track_r::equipment_speed(snapshot, |effect| {
            reads.push(effect);
            assert_eq!(effect, TMD_FAST);
            1
        });
        if crate::track_r::PATCHED_V17 {
            // The snapshot's effects cancel. The donor still writes the zero.
            assert_eq!(result, Some(Write::Add(BI_SPEED, 0)));
            assert!(reads.is_empty());
        } else {
            assert_eq!(result, Some(Write::Add(BI_SPEED, 10)));
            assert_eq!(reads, [TMD_FAST]);
        }
    }

    // The equipment notice from 31742619, with the old snapshot bonus
    // expanded and the trait writes recorded.
    fn donor(
        patched_v17: bool,
        timed_speed: TimedSpeed,
        mut player_timed: impl FnMut(u32) -> i16,
    ) -> Option<Write> {
        if patched_v17 {
            let bonus = 10 * i32::from(timed_speed.fast || timed_speed.sprint)
                + 10 * i32::from(timed_speed.terror)
                - 10 * i32::from(timed_speed.slow)
                - 5 * i32::from(timed_speed.stone_skin);
            Some(Write::Add(BI_SPEED, bonus))
        } else if player_timed(TMD_FAST) != 0 || player_timed(TMD_SPRINT) != 0 {
            Some(Write::Add(BI_SPEED, 10))
        } else if player_timed(TMD_TERROR) != 0 {
            Some(Write::Add(BI_SPEED, 5))
        } else {
            None
        }
    }

    #[test]
    fn equipment_speed_matches_donor_writes_and_engine_reads() {
        let mut seed = 0xc13fa9a902a6328fu64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for _ in 0..30_000 {
            let flags = next();
            let snapshot = TimedSpeed {
                fast: flags & 1 != 0,
                sprint: flags & 2 != 0,
                terror: flags & 4 != 0,
                slow: flags & 8 != 0,
                stone_skin: flags & 16 != 0,
            };
            let mut sample = || {
                let value = next();
                if value & 1 == 0 {
                    0
                } else {
                    (value >> 1) as i16
                }
            };
            let fast = sample();
            let sprint = sample();
            let terror = sample();
            let read = |effect| match effect {
                TMD_FAST => fast,
                TMD_SPRINT => sprint,
                TMD_TERROR => terror,
                other => panic!("unexpected timed-effect read {other}"),
            };

            for patched_v17 in [false, true] {
                let mut expected_reads = Vec::new();
                let expected_write = donor(patched_v17, snapshot, |effect| {
                    expected_reads.push(effect);
                    read(effect)
                });
                let mut actual_reads = Vec::new();
                let actual_write = write(patched_v17, snapshot, |effect| {
                    actual_reads.push(effect);
                    read(effect)
                });
                assert_eq!(actual_write, expected_write, "{patched_v17} {snapshot:?}");
                assert_eq!(actual_reads, expected_reads);
            }
        }
    }
}
