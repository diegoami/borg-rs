//! Portable light upkeep and hallway beam policies.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Light {
    pub no_fuel: bool,
    pub necromancer: bool,
    pub equipped: bool,
    pub torch: bool,
    pub lantern: bool,
    pub timeout: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Upkeep {
    Keep,
    CheckSpareTorch,
    Refuel,
    Equip,
}

impl fmt::Display for Upkeep {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

impl Light {
    pub(crate) fn upkeep(self) -> Upkeep {
        if self.no_fuel || self.necromancer {
            return Upkeep::Keep;
        }
        if !self.equipped {
            return Upkeep::Equip;
        }
        if self.torch {
            if self.timeout <= 250 {
                return Upkeep::CheckSpareTorch;
            }
        } else if self.lantern && self.timeout < 1000 {
            return Upkeep::Refuel;
        }
        Upkeep::Keep
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ray {
    pub dx: i32,
    pub dy: i32,
    pub first: i32,
    pub key: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rays(pub [Ray; 4]);

impl fmt::Display for Rays {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn rays() -> Rays {
    Rays([
        Ray {
            dx: 0,
            dy: -1,
            first: 0,
            key: 8,
        },
        Ray {
            dx: 0,
            dy: 1,
            first: 0,
            key: 2,
        },
        Ray {
            dx: 1,
            dy: 0,
            first: 0,
            key: 6,
        },
        Ray {
            dx: -1,
            dy: 0,
            first: 1,
            key: 4,
        },
    ])
}

impl Ray {
    pub(crate) fn inside(self, x: i32, y: i32, radius: i32, width: i32, height: i32) -> bool {
        let x = x + self.dx * (radius + 1);
        let y = y + self.dy * (radius + 1);
        match self.key {
            8 => y > 0,
            2 => y < height,
            6 => x < width,
            4 => x > 0,
            _ => unreachable!("light beams use the four cardinal directions"),
        }
    }
}

pub(crate) fn beam_allowed(
    dir: i32,
    available: bool,
    blocked: bool,
    near_panel_edge: bool,
) -> bool {
    available && !blocked && dir != 5 && !near_panel_edge
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BeamSource {
    Spell,
    Rod,
    Wand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BeamSources(pub [BeamSource; 3]);

impl fmt::Display for BeamSources {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn beam_sources() -> BeamSources {
    BeamSources([BeamSource::Spell, BeamSource::Rod, BeamSource::Wand])
}
