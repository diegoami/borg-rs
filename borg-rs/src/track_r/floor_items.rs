//! Policy for selecting tracked floor objects as flow targets.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Room {
        has_targets: bool,
        pack_open: bool,
    },
    Ready {
        scary: bool,
        light: i32,
        rune_sea: bool,
    },
    StraightLeashProbe {
        has_stair: bool,
        level: i32,
    },
    StraightLeash {
        player: i32,
        target: i32,
        leash: i32,
    },
    Value {
        value: i32,
    },
    View {
        requested: bool,
        visible: bool,
    },
    Ammo {
        matching: bool,
        count: i32,
        capacity: i32,
    },
    FilterStock {
        gold: i32,
        scum_amount: i32,
    },
    Stock {
        money: bool,
        foreign_book: bool,
        spare_ammo: bool,
    },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::Room {
                has_targets,
                pack_open,
            } => has_targets && pack_open,
            Self::Ready {
                scary,
                light,
                rune_sea,
            } => !scary && light != 0 && !rune_sea,
            Self::StraightLeashProbe { has_stair, level } => has_stair && level < 10,
            Self::StraightLeash {
                player,
                target,
                leash,
            } => target == 255 || player > leash || target < leash,
            Self::Value { value } => value > 0,
            Self::View { requested, visible } => !requested || visible,
            Self::Ammo {
                matching,
                count,
                capacity,
            } => !matching || count < capacity,
            Self::FilterStock { gold, scum_amount } => gold >= 500_000 && scum_amount == 0,
            Self::Stock {
                money,
                foreign_book,
                spare_ammo,
            } => !money && !foreign_book && !spare_ammo,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StairChoice {
    pub best: i32,
    pub candidate: i32,
    pub vanilla: bool,
}

impl StairChoice {
    pub(crate) fn preferred(self) -> bool {
        self.best == -1
            || if self.vanilla {
                self.candidate > self.best
            } else {
                self.candidate < self.best
            }
    }
}

pub(crate) fn quiver_capacity(slot_size: i32, fast_shots: bool) -> i32 {
    (slot_size - 1) * if fast_shots { 2 } else { 1 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Collect,
    StairScum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Flow {
    pub purpose: Purpose,
    pub avoid_unknown: bool,
    pub sneak: bool,
}

impl fmt::Display for Flow {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Purpose {
    pub(crate) fn flow(self, viewable: bool) -> Flow {
        Flow {
            purpose: self,
            avoid_unknown: !viewable,
            sneak: self == Self::StairScum,
        }
    }
}
