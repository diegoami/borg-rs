//! Detection on newly observed panels and after cooldowns.

use std::fmt;

use crate::borg_headers::borg_magic_h::{
    borg_spells, DETECTION, DETECT_EVIL, DETECT_MONSTERS, DETECT_STAIRS, FIND_TRAPS_DOORS_STAIRS,
    OBJECT_DETECTION, READ_MINDS, SEEK_BATTLE, SENSE_SURROUNDINGS,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Eligibility {
    pub max_level: i32,
    pub depth: i32,
    pub impaired: bool,
}

impl Eligibility {
    pub(crate) fn allowed(self) -> bool {
        (self.depth != 0 || self.max_level <= 10) && !self.impaired
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detection {
    General,
    Monsters,
    TrapsDoorsStairs,
    Traps,
    Doors,
    Walls,
    Objects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order(pub [Detection; 7]);

impl fmt::Display for Order {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn order() -> Order {
    use Detection::*;
    Order([
        General,
        Monsters,
        TrapsDoorsStairs,
        Traps,
        Doors,
        Walls,
        Objects,
    ])
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Panel {
    pub traps: bool,
    pub doors: bool,
    pub walls: bool,
    pub monsters: bool,
    pub objects: bool,
    pub dungeon: bool,
    pub telepathy: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cooldowns {
    pub now: i32,
    pub traps: i32,
    pub doors: i32,
    pub walls: i32,
    pub monsters: i32,
    pub objects: i32,
}

impl Cooldowns {
    fn due(self, since: i32, limit: i32) -> bool {
        since == 0 || self.now.wrapping_sub(since) >= limit
    }
}

impl Detection {
    pub(crate) fn needed(self, panel: Panel, time: Cooldowns) -> bool {
        let traps = panel.dungeon && panel.traps;
        let doors = panel.dungeon && panel.doors;
        let monsters = panel.monsters && !panel.telepathy;
        match self {
            Self::General => {
                panel.dungeon
                    && (traps || doors || monsters)
                    && (time.due(time.traps, 5)
                        || time.due(time.monsters, 5)
                        || time.due(time.doors, 5))
            }
            Self::Monsters => monsters && time.due(time.monsters, 20),
            Self::TrapsDoorsStairs => {
                (traps || doors) && (time.due(time.traps, 5) || time.due(time.doors, 5))
            }
            Self::Traps => traps && time.due(time.traps, 7),
            Self::Doors => doors && time.due(time.doors, 9),
            Self::Walls => panel.dungeon && panel.walls && time.due(time.walls, 15),
            Self::Objects => panel.objects && time.due(time.objects, 20),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    ActivateAll,
    ActivateMapping,
    ActivateObjects,
    RodDetection,
    ScrollMapping,
    StaffMapping,
    RodMapping,
    Spell(borg_spells),
    SpellWithoutFailureLimit(borg_spells),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sources(pub &'static [Source]);

impl fmt::Display for Sources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Detection {
    pub(crate) fn sources(self) -> Sources {
        use Source::*;
        const DETECT_DOORS: [Source; 4] = [
            ActivateAll,
            ActivateMapping,
            Spell(DETECTION),
            Spell(FIND_TRAPS_DOORS_STAIRS),
        ];
        Sources(match self {
            Self::General => &[
                ActivateAll,
                ActivateMapping,
                RodDetection,
                Spell(SENSE_SURROUNDINGS),
            ],
            Self::Monsters => &[
                Spell(DETECT_EVIL),
                Spell(DETECT_MONSTERS),
                Spell(READ_MINDS),
                Spell(SEEK_BATTLE),
            ],
            Self::TrapsDoorsStairs => &[
                DETECT_DOORS[0],
                DETECT_DOORS[1],
                DETECT_DOORS[2],
                DETECT_DOORS[3],
                Spell(DETECT_STAIRS),
            ],
            Self::Traps => &[Spell(DETECTION), Spell(FIND_TRAPS_DOORS_STAIRS)],
            Self::Doors => &DETECT_DOORS,
            Self::Walls => &[
                ActivateMapping,
                ScrollMapping,
                StaffMapping,
                RodMapping,
                SpellWithoutFailureLimit(SENSE_SURROUNDINGS),
            ],
            Self::Objects => &[ActivateObjects, Spell(OBJECT_DETECTION)],
        })
    }
}
