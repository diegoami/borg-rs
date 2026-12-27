//! Distance, unique and summoner decisions for tracked monsters.

use super::super::{decide, Entry};
use crate::headers::list_mon_race_flags_h::{RF_EVIL, RF_QUESTOR, RF_UNIQUE};
use crate::headers::list_mon_spells_h::{
    RSF_S_AINU, RSF_S_ANIMAL, RSF_S_DEMON, RSF_S_DRAGON, RSF_S_HI_DEMON, RSF_S_HI_DRAGON,
    RSF_S_HI_UNDEAD, RSF_S_HOUND, RSF_S_HYDRA, RSF_S_KIN, RSF_S_MONSTER, RSF_S_MONSTERS,
    RSF_S_SPIDER, RSF_S_UNDEAD, RSF_S_UNIQUE, RSF_S_WRAITH,
};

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
#[repr(u32)]
pub(crate) enum RaceFlag {
    Unique = RF_UNIQUE,
    Questor = RF_QUESTOR,
    Evil = RF_EVIL,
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
#[repr(u32)]
pub(crate) enum Summon {
    Kin = RSF_S_KIN,
    HighDemon = RSF_S_HI_DEMON,
    Monster = RSF_S_MONSTER,
    Monsters = RSF_S_MONSTERS,
    Animal = RSF_S_ANIMAL,
    Spider = RSF_S_SPIDER,
    Hound = RSF_S_HOUND,
    Hydra = RSF_S_HYDRA,
    Ainu = RSF_S_AINU,
    Demon = RSF_S_DEMON,
    Undead = RSF_S_UNDEAD,
    Dragon = RSF_S_DRAGON,
    HighDragon = RSF_S_HI_DRAGON,
    HighUndead = RSF_S_HI_UNDEAD,
    Wraith = RSF_S_WRAITH,
    Unique = RSF_S_UNIQUE,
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

    fn donor_unique(mut rf_has: impl FnMut(u32) -> bool) -> Option<Unique> {
        if rf_has(RF_UNIQUE) {
            let mut weight = 0;
            if rf_has(RF_QUESTOR) {
                weight += 10;
            }
            weight += 1;
            return Some(Unique {
                count: weight,
                evil: rf_has(RF_EVIL),
            });
        }
        None
    }

    fn donor_summoner(d: i32, mut rsf_has: impl FnMut(u32) -> bool) -> Summoner {
        if rsf_has(RSF_S_KIN)
            || rsf_has(RSF_S_HI_DEMON)
            || rsf_has(RSF_S_MONSTER)
            || rsf_has(RSF_S_MONSTERS)
            || rsf_has(RSF_S_ANIMAL)
            || rsf_has(RSF_S_SPIDER)
            || rsf_has(RSF_S_HOUND)
            || rsf_has(RSF_S_HYDRA)
            || rsf_has(RSF_S_AINU)
            || rsf_has(RSF_S_DEMON)
            || rsf_has(RSF_S_UNDEAD)
            || rsf_has(RSF_S_DRAGON)
            || rsf_has(RSF_S_HI_DRAGON)
            || rsf_has(RSF_S_HI_UNDEAD)
            || rsf_has(RSF_S_WRAITH)
            || rsf_has(RSF_S_UNIQUE)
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
            let sample = |flag| {
                let index = [RF_UNIQUE, RF_QUESTOR, RF_EVIL]
                    .iter()
                    .position(|&id| id == flag);
                index.is_some_and(|i| mask & (1 << i) != 0)
            };
            let mut actual_reads = Vec::new();
            let mut donor_reads = Vec::new();
            let actual = unique(|flag| {
                actual_reads.push(flag as u32);
                sample(flag as u32)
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
            for first in [
                0,
                RSF_S_KIN,
                RSF_S_HI_DEMON,
                RSF_S_MONSTER,
                RSF_S_MONSTERS,
                RSF_S_ANIMAL,
                RSF_S_SPIDER,
                RSF_S_HOUND,
                RSF_S_HYDRA,
                RSF_S_AINU,
                RSF_S_DEMON,
                RSF_S_UNDEAD,
                RSF_S_DRAGON,
                RSF_S_HI_DRAGON,
                RSF_S_HI_UNDEAD,
                RSF_S_WRAITH,
                RSF_S_UNIQUE,
            ] {
                let run = |donor| {
                    let mut reads = Vec::new();
                    let mut has = |spell| {
                        reads.push(spell);
                        spell == first
                    };
                    let result = if donor {
                        donor_summoner(distance, has)
                    } else {
                        summoner(distance, |spell| has(spell as u32))
                    };
                    (result, reads)
                };
                assert_eq!(run(false), run(true), "distance {distance}, spell {first}");
            }
        }
    }
}
