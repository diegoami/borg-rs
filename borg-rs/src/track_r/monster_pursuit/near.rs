//! Distance, unique and summoner decisions for tracked monsters.

use super::super::{decide, Entry};

pub(crate) fn nearby_distance(
    player: (i32, i32),
    monster: (i32, i32),
    limit: i32,
    depth: impl FnOnce() -> i32,
) -> Option<i32> {
    decide(Entry::NearMonsterDistance, || {
        let distance = (monster.0 - player.0)
            .abs()
            .max((monster.1 - player.1).abs());
        if distance > limit && depth() != 0 {
            return None;
        }
        Some(distance)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RaceFlag {
    Unique,
    Questor,
    Evil,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Unique {
    pub count: i16,
    pub evil: bool,
}

pub(crate) fn unique(mut has: impl FnMut(RaceFlag) -> bool) -> Option<Unique> {
    decide(Entry::NearMonsterUnique, || {
        if !has(RaceFlag::Unique) {
            return None;
        }
        let count = if has(RaceFlag::Questor) { 11 } else { 1 };
        Some(Unique {
            count,
            evil: has(RaceFlag::Evil),
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Summon {
    Kin,
    HighDemon,
    Monster,
    Monsters,
    Animal,
    Spider,
    Hound,
    Hydra,
    Ainu,
    Demon,
    Undead,
    Dragon,
    HighDragon,
    HighUndead,
    Wraith,
    Unique,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Summoner {
    None,
    Present,
    Close,
}

pub(crate) fn summoner(distance: i32, has: impl FnMut(Summon) -> bool) -> Summoner {
    decide(Entry::NearMonsterSummoner, || {
        use Summon::*;
        let any = [
            Kin, HighDemon, Monster, Monsters, Animal, Spider, Hound, Hydra, Ainu, Demon, Undead,
            Dragon, HighDragon, HighUndead, Wraith, Unique,
        ]
        .into_iter()
        .any(has);
        if !any {
            Summoner::None
        } else if distance < 8 {
            Summoner::Close
        } else {
            Summoner::Present
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    // Decision transcription of the distance and classification tail of
    // borg_near_monster_type in borg-flow-kill.c.
    fn donor_distance(
        (cx, cy): (i32, i32),
        (x9, y9): (i32, i32),
        dist: i32,
        depth: impl FnOnce() -> i32,
    ) -> Option<i32> {
        let ax = if x9 > cx { x9 - cx } else { cx - x9 };
        let ay = if y9 > cy { y9 - cy } else { cy - y9 };
        let d = if ax > ay { ax } else { ay };
        if d > dist {
            if depth() != 0 {
                return None;
            }
        }
        Some(d)
    }

    fn donor_unique(mut rf_has: impl FnMut(RaceFlag) -> bool) -> Option<Unique> {
        if rf_has(RaceFlag::Unique) {
            let mut weight = 0;
            if rf_has(RaceFlag::Questor) {
                weight += 10;
            }
            weight += 1;
            return Some(Unique {
                count: weight,
                evil: rf_has(RaceFlag::Evil),
            });
        }
        None
    }

    fn donor_summoner(d: i32, mut rsf_has: impl FnMut(Summon) -> bool) -> Summoner {
        if rsf_has(Summon::Kin)
            || rsf_has(Summon::HighDemon)
            || rsf_has(Summon::Monster)
            || rsf_has(Summon::Monsters)
            || rsf_has(Summon::Animal)
            || rsf_has(Summon::Spider)
            || rsf_has(Summon::Hound)
            || rsf_has(Summon::Hydra)
            || rsf_has(Summon::Ainu)
            || rsf_has(Summon::Demon)
            || rsf_has(Summon::Undead)
            || rsf_has(Summon::Dragon)
            || rsf_has(Summon::HighDragon)
            || rsf_has(Summon::HighUndead)
            || rsf_has(Summon::Wraith)
            || rsf_has(Summon::Unique)
        {
            if d < 8 {
                return Summoner::Close;
            }
            return Summoner::Present;
        }
        Summoner::None
    }

    #[test]
    fn distance_matches_donor_and_only_reads_depth_outside_limit() {
        let player = (8, 15);
        for dx in -9..=9 {
            for dy in -9..=9 {
                let monster = (player.0 + dx, player.1 + dy);
                for limit in [0, 7, 8] {
                    for depth in [0, 1] {
                        let reads = Cell::new(0);
                        let query = || {
                            reads.set(reads.get() + 1);
                            depth
                        };
                        let actual = nearby_distance(player, monster, limit, query);
                        let actual_reads = reads.replace(0);
                        assert_eq!(actual, donor_distance(player, monster, limit, query));
                        assert_eq!(actual_reads, reads.get());
                    }
                }
            }
        }
    }

    #[test]
    fn classifications_match_donor_and_probe_order() {
        for mask in 0u8..8 {
            let sample = |flag| (mask & (1u8 << flag as u8)) != 0u8;
            let mut actual_reads = Vec::new();
            let mut donor_reads = Vec::new();
            let actual = unique(|flag| {
                actual_reads.push(flag);
                sample(flag)
            });
            assert_eq!(
                actual,
                donor_unique(|flag| {
                    donor_reads.push(flag);
                    sample(flag)
                })
            );
            assert_eq!(actual_reads, donor_reads);
        }
        for distance in [0, 7, 8, 20] {
            for first in 0..=16 {
                let run = |donor| {
                    let mut reads = Vec::new();
                    let has = |spell| {
                        reads.push(spell);
                        spell as usize == first
                    };
                    let result = if donor {
                        donor_summoner(distance, has)
                    } else {
                        summoner(distance, has)
                    };
                    (result, reads)
                };
                assert_eq!(run(false), run(true), "distance {distance}, spell {first}");
            }
        }
    }
}
