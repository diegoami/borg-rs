//! Policy for anti-summon and direct digging routes.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Corridor {
        monsters: bool,
        summoner: bool,
        hungry: bool,
        weak: bool,
        bounce: i32,
        confused: bool,
        lit: bool,
        rune_sea: bool,
        active: bool,
    },
    Summoner {
        stationary: bool,
        passes_walls: bool,
        destroys_walls: bool,
        awake: bool,
    },
    PatternCell {
        needs_wall: bool,
        unseen: bool,
        wall: bool,
        floor: bool,
    },
    Fits {
        score: i32,
    },
    Direct {
        twitchy: bool,
        hungry: bool,
        weak: bool,
        food: i32,
        elapsed: i32,
        twitch: i32,
        confused: bool,
        lit: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Corridor {
                monsters,
                summoner,
                hungry,
                weak,
                bounce,
                confused,
                lit,
                rune_sea,
                active,
            } => {
                monsters
                    && summoner
                    && !hungry
                    && !weak
                    && bounce <= 500
                    && !confused
                    && lit
                    && !rune_sea
                    && !active
            }
            Self::Summoner {
                stationary,
                passes_walls,
                destroys_walls,
                awake,
            } => awake && !(stationary || passes_walls || destroys_walls),
            Self::PatternCell {
                needs_wall,
                unseen,
                wall,
                floor,
            } => wall || if needs_wall { unseen } else { floor },
            Self::Fits { score } => score == 25,
            Self::Direct {
                twitchy,
                hungry,
                weak,
                food,
                elapsed,
                twitch,
                confused,
                lit,
            } => {
                (twitchy || (!hungry && !weak && food != 0 && (elapsed >= 3000 || twitch >= 5)))
                    && !confused
                    && lit
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    StoneToMud,
    ShatterStone,
    Ring,
    Activation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub [Source; 4]);

impl fmt::Display for Sources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn sources() -> Sources {
    Sources([
        Source::StoneToMud,
        Source::ShatterStone,
        Source::Ring,
        Source::Activation,
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    North,
    South,
    East,
    West,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub direction: Direction,
    pub first_offset: i32,
    pub anchor: usize,
    pub reassert_digging: bool,
}

impl Placement {
    pub(crate) fn offset(self, value: i32) -> (i32, i32) {
        match self.direction {
            Direction::North | Direction::South => (0, value),
            Direction::East | Direction::West => (value, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placements(pub [Placement; 4]);

impl fmt::Display for Placements {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

pub(crate) fn placements() -> Placements {
    use Direction::*;
    Placements([
        Placement {
            direction: North,
            first_offset: -2,
            anchor: 7,
            reassert_digging: false,
        },
        Placement {
            direction: South,
            first_offset: -1,
            anchor: 17,
            reassert_digging: false,
        },
        Placement {
            direction: East,
            first_offset: -1,
            anchor: 13,
            reassert_digging: true,
        },
        Placement {
            direction: West,
            first_offset: -2,
            anchor: 11,
            reassert_digging: false,
        },
    ])
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DistanceRank {
    Corridor { best: i32, candidate: i32 },
    Direct { best: i32, candidate: i32 },
}

impl DistanceRank {
    pub(crate) fn preferred(self) -> bool {
        match self {
            Self::Corridor { best, candidate } => candidate < best,
            Self::Direct { best, candidate } => candidate <= best,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    SummonerPath,
    Corridor(Direction),
    Center,
    Monster,
}

pub(crate) fn range(route: Route) -> i32 {
    match route {
        Route::SummonerPath => 10,
        Route::Corridor(Direction::South) => 6,
        Route::Corridor(_) => 5,
        Route::Center => 150,
        Route::Monster => 15,
    }
}
