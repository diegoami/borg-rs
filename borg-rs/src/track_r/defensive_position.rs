//! Panel shifts and safe waiting near Morgoth.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    ShiftNeeded { requested: bool, depth: i32 },
    MorgothOffPanel { depth: i32, same_panel: bool },
    ShiftCooldown { previous: bool, shift_age: i32, morgoth_age: i32 },
    FreshAntisummon(i32),
    Dungeon(i32),
    ThreatInRange { dx: i32, dy: i32, range: i32 },
    ThreatPreventsRest { morgoth: bool, ranged: bool, avoidance: i32, hp: i32 },
}

impl Check {
    pub(crate) fn allowed(self) -> bool {
        match self {
            Self::ShiftNeeded { requested, depth } => requested || depth >= 70,
            Self::MorgothOffPanel { depth, same_panel } => depth != 100 || !same_panel,
            Self::ShiftCooldown { previous, shift_age, morgoth_age } => {
                !previous || (shift_age > 10 && morgoth_age > 10)
            }
            Self::FreshAntisummon(age) => age < 50,
            Self::Dungeon(depth) => depth != 0,
            Self::ThreatInRange { dx, dy, range } => dx.max(dy) <= range,
            Self::ThreatPreventsRest { morgoth, ranged, avoidance, hp } => {
                (morgoth || ranged) && avoidance <= hp
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PanelAxis {
    pub offset: i32,
    pub player: i32,
    pub size: i32,
    pub count: i32,
}

impl PanelAxis {
    fn towards_end(self) -> bool {
        self.size - self.player < 5 && self.number() < self.count
    }

    fn towards_start(self) -> bool {
        self.player < 5 && self.number() > 1
    }

    fn number(self) -> i32 {
        if self.offset > self.size {
            (self.offset * 2) / self.size + 1
        } else {
            1
        }
    }
}

pub(crate) fn direction(horizontal: PanelAxis, vertical: PanelAxis) -> i32 {
    if vertical.towards_start() {
        8
    } else if vertical.towards_end() {
        2
    } else if horizontal.towards_start() {
        4
    } else if horizontal.towards_end() {
        6
    } else {
        0
    }
}

#[cfg(test)]
#[test]
fn precaution_prefers_vertical_shift_and_excludes_the_five_space_boundary() {
    let horizontal = PanelAxis { offset: 0, player: 19, size: 20, count: 3 };
    let vertical = PanelAxis { offset: 21, player: 2, size: 20, count: 3 };
    assert_eq!(direction(horizontal, vertical), 8);
    assert_eq!(direction(horizontal, PanelAxis { offset: 20, ..vertical }), 6);
    assert_eq!(direction(PanelAxis { player: 15, ..horizontal }, PanelAxis {
        offset: 20, ..vertical
    }), 0);
}
