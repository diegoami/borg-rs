//! Eligibility and mana policy for aimed attack spells.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Caster {
    Mage,
    Druid,
    Priest,
    Necromancer,
    Ranger,
    Rogue,
    Paladin,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Primary {
    MagicMissile,
    StinkingCloud,
    OrbOfDraining,
    NetherBolt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Profile {
    pub primary: Primary,
    pub escape_mana: i32,
}

impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}, {}\"", self.primary, self.escape_mana)
    }
}

pub(crate) fn profile(caster: Caster) -> Profile {
    use Caster::*;
    match caster {
        Mage => Profile {
            primary: Primary::MagicMissile,
            escape_mana: 6,
        },
        Druid => Profile {
            primary: Primary::StinkingCloud,
            escape_mana: 0,
        },
        Priest => Profile {
            primary: Primary::OrbOfDraining,
            escape_mana: 8,
        },
        Necromancer => Profile {
            primary: Primary::NetherBolt,
            escape_mana: 10,
        },
        Ranger => Profile {
            primary: Primary::MagicMissile,
            escape_mana: 22,
        },
        Rogue | Paladin => Profile {
            primary: Primary::MagicMissile,
            escape_mana: 20,
        },
        Other => Profile {
            primary: Primary::MagicMissile,
            escape_mana: 0,
        },
    }
}

pub(crate) fn failure(unique: bool) -> i32 {
    if unique {
        40
    } else {
        25
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Aim {
        blind: bool,
        confused: bool,
        hallucinating: bool,
    },
    Roll {
        simulating: bool,
        caster: Caster,
        level: i32,
    },
    Hungry {
        food: i32,
        weak: bool,
    },
    PrimaryExemption {
        reliable_teleport: bool,
        max_level: i32,
        simulating: bool,
    },
    BorrowLevel(i32),
    BorrowDanger {
        danger: i32,
        avoidance: i32,
    },
    Nearby(i32),
    BorrowTarget {
        hp: i32,
        damage: i32,
        depth: i32,
    },
    BorrowCount(i32),
    MissedTap {
        target: i32,
        tap_unlife: bool,
        score: i32,
    },
    CrushHealth {
        hp: i32,
        level: i32,
    },
    CrushProjected {
        simulation: bool,
        danger: i32,
        hp: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Aim {
                blind,
                confused,
                hallucinating,
            } => !(blind || confused || hallucinating),
            Self::Roll {
                simulating,
                caster,
                level,
            } => simulating && !matches!(caster, Caster::Mage | Caster::Necromancer) && level <= 2,
            Self::Hungry { food, weak } => food == 0 && weak,
            Self::PrimaryExemption {
                reliable_teleport,
                max_level,
                simulating,
            } => simulating && (!reliable_teleport || max_level <= 30),
            Self::BorrowLevel(level) => level < 15,
            Self::BorrowDanger { danger, avoidance } => danger >= avoidance * 2,
            Self::Nearby(distance) => distance < 7,
            Self::BorrowTarget { hp, damage, depth } => hp <= damage + 4 && depth != 0,
            Self::BorrowCount(nearby) => nearby <= 1,
            Self::MissedTap {
                target,
                tap_unlife,
                score,
            } => target < 0 && tap_unlife && score > 0,
            Self::CrushHealth { hp, level } => hp + 10 >= level * 4,
            Self::CrushProjected {
                simulation,
                danger,
                hp,
            } => !simulation || (hp > 50 && danger < hp * 2),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AreaSpellCost {
    pub before: i32,
    pub after: i32,
    pub mana: i32,
    pub below_half: bool,
}

impl AreaSpellCost {
    pub(crate) fn adjusted(self) -> i32 {
        let reduction = self.before - self.after - self.mana;
        reduction - if self.below_half { self.mana * 10 } else { 0 }
    }
}
