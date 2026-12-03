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
    HolyWordMissingHp(i32),
    CurseHp(i32),
    HolinessBoost { hp: i32, max_hp: i32 },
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
            Self::HolyWordMissingHp(missing) => missing >= 300,
            Self::CurseHp(hp) => hp >= 120,
            Self::HolinessBoost { hp, max_hp } => hp < max_hp / 2,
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

/// Damage, radius and range estimates derived from the current player level.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Estimate {
    MagicMissile,
    ReserveMissile,
    FrostBolt,
    StinkingCloud,
    FireBall,
    IceStorm,
    MeteorSwarm,
    Rift,
    ManaStorm,
    ShockWave,
    Explosion,
    OrbOfDraining,
    DispelUndead,
    DispelEvil,
    HolyWordFallback,
    HolyWord,
    Annihilate,
    ElectricArc,
    AcidSpray,
    ManaBolt,
    ThrustAway,
    LightningStrike,
    EarthRising,
    VolcanicEruption,
    RiverOfLightning,
    SpearOfOrome,
    LightOfVarda,
    NetherBolt,
    TapUnlife,
    SleepEvil,
    Disenchant,
    Frighten,
    DispelLife,
    DarkSpear,
    UnleashChaos,
    StormOfDarkness,
    HowlOfTheDamned,
    ActivationDispelEvil,
    HolyOrbRadius,
    ThrustRange,
    EarthRange,
}

impl Estimate {
    pub(crate) fn value(self, level: i32) -> i32 {
        match self {
            Self::MagicMissile => ((((level - 1) / 5) + 3) * (4 + 1)) / 2,
            Self::ReserveMissile => (((level - 1) / 5) + 3) * (4 + 1),
            Self::FrostBolt => ((((level - 5) / 3) + 6) * (8 + 1)) / 2,
            Self::StinkingCloud => 10 + (level / 2),
            Self::FireBall | Self::ShockWave => level * 2,
            Self::IceStorm => (3 * ((level * 3) + 1)) / 2,
            Self::MeteorSwarm => (30 + level / 2) + (level / 20) + 2,
            Self::Rift => (level * 3) + 40,
            Self::ManaStorm => 300 + (level * 2),
            Self::Explosion => (level * 2) + (level / 5),
            Self::OrbOfDraining => ((level * 3) / 2) + (3 * (6 + 1)) / 2,
            Self::DispelUndead | Self::DispelEvil => ((level * 5) + 1) / 2,
            Self::HolyWordFallback => ((level * 3) / 2) - 50,
            Self::HolyWord => level * 10,
            Self::Annihilate => level * 4,
            Self::ElectricArc => ((((level - 1) / 5) + 3) * (6 + 1)) / 2,
            Self::AcidSpray => ((level / 2) * (8 + 1)) / 2,
            Self::ManaBolt => (level - 10) * (8 + 1) / 2,
            Self::ThrustAway => level * (8 + 1) / 2,
            Self::LightningStrike => ((level / 4) * (4 + 1) / 2) + level + 5,
            Self::EarthRising => (((level / 3) + 2) * (6 + 1) / 2) + level + 5,
            Self::VolcanicEruption => (((level * 3) / 2) * ((level * 3) + 1)) / 2,
            Self::RiverOfLightning => (level + 10) * (8 + 1) / 2,
            Self::SpearOfOrome => ((level / 2) + (8 + 1)) / 2,
            Self::LightOfVarda => level * 5 + 100,
            Self::NetherBolt | Self::TapUnlife => (((level / 4) + 3) * (4 + 1)) / 2,
            Self::SleepEvil => level * 10 + 500,
            Self::Disenchant => ((((level * 2) + 10) + 1) / 2) * 2,
            Self::Frighten | Self::HowlOfTheDamned => level,
            Self::DispelLife => ((level * 3) + 1) / 2,
            Self::DarkSpear => (((level * 2) + 1) / 2) * 2,
            Self::UnleashChaos => ((level + 1) / 2) * 8,
            Self::StormOfDarkness => (((level * 2) + 1) / 2) * 4,
            Self::ActivationDispelEvil => 10 + (level * 5) / 2,
            Self::HolyOrbRadius => if level >= 30 { 3 } else { 2 },
            Self::ThrustRange => (level / 10) + 1,
            Self::EarthRange => (level / 5) + 4,
        }
    }
}

#[cfg(test)]
#[test]
fn spell_estimates_keep_signed_levels_reserve_damage_and_radius_threshold() {
    assert_eq!(Estimate::MagicMissile.value(1), 7);
    assert_eq!(Estimate::ReserveMissile.value(1), 15);
    assert_eq!(Estimate::ManaBolt.value(9), -4);
    assert_eq!(Estimate::HolyWordFallback.value(1), -49);
    assert_eq!(Estimate::HolyOrbRadius.value(29), 2);
    assert_eq!(Estimate::HolyOrbRadius.value(30), 3);
}
