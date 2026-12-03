//! Short direction probes and town shop entry.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct DirectionInput {
    pub ax: i32,
    pub ay: i32,
    pub south: bool,
    pub east: bool,
    pub fallback: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Directions {
    pub fallback: i32,
    pub probes: [Option<i32>; 6],
}

impl fmt::Display for Directions {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl DirectionInput {
    pub(crate) fn directions(self) -> Directions {
        let mut plan = Directions {
            fallback: self.fallback,
            probes: [None; 6],
        };
        if self.ax <= 1 && self.ay <= 1 {
            return plan;
        }
        let vertical = if self.south { 2 } else { 8 };
        let horizontal = if self.east { 6 } else { 4 };
        plan.probes[0] = match self.ay.cmp(&self.ax) {
            std::cmp::Ordering::Greater => Some(vertical),
            std::cmp::Ordering::Less => Some(horizontal),
            std::cmp::Ordering::Equal => None,
        };
        plan.probes[1] = Some(self.fallback);
        plan.probes[2] = (self.ay <= self.ax).then_some(vertical);
        plan.probes[3] = (self.ay >= self.ax).then_some(horizontal);
        if self.ay == 0 {
            plan.probes[4] = Some(if self.east { 3 } else { 1 });
            plan.probes[5] = Some(if self.east { 9 } else { 7 });
        } else if self.ax == 0 {
            plan.probes[4] = Some(if self.south { 3 } else { 9 });
            plan.probes[5] = Some(if self.south { 1 } else { 7 });
        }
        plan
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShopEntry {
    Ignore,
    Reenter,
    Approach,
}

impl fmt::Display for ShopEntry {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn shop_entry(x: i32, y: i32, player_x: i32, player_y: i32) -> ShopEntry {
    if x == 0 || y == 0 {
        ShopEntry::Ignore
    } else if (x, y) == (player_x, player_y) {
        ShopEntry::Reenter
    } else {
        ShopEntry::Approach
    }
}
