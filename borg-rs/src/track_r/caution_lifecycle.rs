//! Lifecycle decisions made by caution before the retreat and escape stages.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Nasty {
        dark: bool,
        fuel: i32,
        ill: bool,
    },
    Bailout {
        depth: i32,
        age: i32,
        prepared_position: bool,
        ready: i32,
        king: bool,
    },
    ExcessEscapes {
        escapes: i16,
        unique: i32,
        ready: i32,
        depth: i32,
    },
    RecallRest {
        recalling: bool,
        safe: bool,
        dungeon: bool,
        hungry: bool,
        afflicted: bool,
    },
    RecallHeal {
        fleeing: bool,
        recalling: bool,
    },
    RecallTown {
        recalling: i32,
        ratio: i32,
        depth: i32,
    },
    Restock {
        unique: i16,
        town_age: i32,
    },
    FleeRestock {
        fleeing: bool,
        cures: i32,
        food: i32,
        fuel: i32,
        level_age: i32,
    },
    ExcessDanger {
        danger: i32,
        hp: i32,
    },
    FleeDanger {
        fleeing: bool,
        unique: i16,
        level: i32,
        vault: bool,
        depth: i32,
        ready: i32,
        vanilla: bool,
    },
    TownDanger {
        depth: i32,
        danger: i32,
        hp: i32,
        level: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Nasty { dark, fuel, ill } => ill || (dark && fuel < 250),
            Self::Bailout {
                depth,
                age,
                prepared_position,
                ready,
                king,
            } => depth == 100 && age < 10 && !prepared_position && ready <= 0 && !king,
            Self::ExcessEscapes {
                escapes,
                unique,
                ready,
                depth,
            } => depth <= 98 && (escapes > 55 || (escapes > 3 && unique == 0 && ready == 0)),
            Self::RecallRest {
                recalling,
                safe,
                dungeon,
                hungry,
                afflicted,
            } => recalling && safe && dungeon && !hungry && !afflicted,
            Self::RecallHeal { fleeing, recalling } => fleeing && recalling,
            Self::RecallTown {
                recalling,
                ratio,
                depth,
            } => recalling != 0 && recalling <= ratio * 2 && depth == 0,
            Self::Restock { unique, town_age } => unique == 0 && town_age > 200,
            Self::FleeRestock {
                fleeing,
                cures,
                food,
                fuel,
                level_age,
            } => !fleeing && cures < 2 && food > 3 && fuel > 2 && level_age > 400,
            Self::ExcessDanger { danger, hp } => danger > hp * 2,
            Self::FleeDanger {
                fleeing,
                unique,
                level,
                vault,
                depth,
                ready,
                vanilla,
            } => {
                !fleeing
                    && unique == 0
                    && level < 50
                    && !vault
                    && depth < 100
                    && vanilla == (ready == 1)
            }
            Self::TownDanger {
                depth,
                danger,
                hp,
                level,
            } => depth == 0 && danger > hp && level < 50,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bailout {
    Spell,
    Scroll,
    Activation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BailoutOrder(pub [Bailout; 3]);

impl fmt::Display for BailoutOrder {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn bailout_order() -> BailoutOrder {
    BailoutOrder([Bailout::Spell, Bailout::Scroll, Bailout::Activation])
}
