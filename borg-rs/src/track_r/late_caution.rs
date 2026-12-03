//! Late caution gates for cures, flight and pending Recall.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Confusion {
        missing_hp: i32,
    },
    Fear {
        afraid: bool,
        cursed: bool,
    },
    FearRoll {
        draw: i32,
        unarmed_warrior: bool,
    },
    LowHp {
        hp: i32,
        max_hp: i32,
        level: i32,
        cures: i32,
        heals: i32,
        depth: i32,
    },
    Bleeding {
        hurt: bool,
        hp: i32,
        max_hp: i32,
        depth: i32,
    },
    FleeRoll {
        draw: i32,
    },
    Reserve {
        hp: i32,
        max_hp: i32,
        danger: i32,
        escapes: i32,
        reserve: i32,
        unique: bool,
        depth: i32,
    },
    FleeRecall {
        fleeing: bool,
        to_town: bool,
        depth: i32,
    },
    RecallDanger {
        recalling: bool,
        danger: i32,
        avoidance: i32,
    },
    LastResort {
        danger: i32,
        hp: i32,
        level: i32,
        max_mana: i32,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Confusion { missing_hp } => missing_hp >= 300,
            Self::Fear { afraid, cursed } => afraid && !cursed,
            Self::FearRoll {
                draw,
                unarmed_warrior,
            } => draw < 70 || unarmed_warrior,
            Self::LowHp {
                hp,
                max_hp,
                level,
                cures,
                heals,
                depth,
            } => {
                (hp < max_hp / 3 || (hp < max_hp / 2 && hp < level * 3))
                    && cures < 3
                    && heals < 1
                    && depth != 0
            }
            Self::Bleeding {
                hurt,
                hp,
                max_hp,
                depth,
            } => hurt && hp < max_hp / 2 && depth != 0,
            Self::FleeRoll { draw } => draw < 25,
            Self::Reserve {
                hp,
                max_hp,
                danger,
                escapes,
                reserve,
                unique,
                depth,
            } => {
                hp < max_hp / 10
                    || (hp < max_hp / 4 && ((danger > hp && escapes <= 2) || reserve > 5))
                    || (max_hp - hp >= 600 && unique && depth >= 85)
            }
            Self::FleeRecall {
                fleeing,
                to_town,
                depth,
            } => fleeing && !to_town && depth >= 1,
            Self::RecallDanger {
                recalling,
                danger,
                avoidance,
            } => recalling && danger > avoidance * 2,
            Self::LastResort {
                danger,
                hp,
                level,
                max_mana,
            } => danger > hp * 4 && level < 20 && max_mana == 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Roll {
    Fear,
    LowHp,
    Bleeding,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CureSituation {
    SevereConfusion,
    Confusion,
    Fear,
    Reserve,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cure {
    Healing,
    StarHealing,
    Life,
    Mushroom,
    Serious,
    Critical,
    CureConfusion,
    HealingStaff,
    Boldness,
    HeroismPotion,
    BerserkPotion,
    BerserkSpell,
    HeroismSpell,
    CureParanoia,
    Hero,
    Shero,
    CureMind,
    RageBlessResist,
    RemoveFearPoison,
    HolyWord,
    UseUnknown,
    ReadUnknown,
    QuaffUnknown,
    EatUnknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CureOrder(pub &'static [Cure]);

impl std::fmt::Display for CureOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{:?}\"", self.0)
    }
}

pub(crate) fn cures(situation: CureSituation) -> CureOrder {
    use Cure::*;

    CureOrder(match situation {
        CureSituation::SevereConfusion => &[Healing, StarHealing, Life],
        CureSituation::Confusion => &[
            Mushroom,
            Serious,
            Critical,
            Healing,
            CureConfusion,
            HealingStaff,
        ],
        CureSituation::Fear => &[
            Mushroom,
            Boldness,
            HeroismPotion,
            BerserkPotion,
            BerserkSpell,
            HeroismSpell,
            CureParanoia,
            Hero,
            Shero,
            CureMind,
            RageBlessResist,
            RemoveFearPoison,
            HolyWord,
        ],
        CureSituation::Reserve => &[StarHealing, Healing, Life],
        CureSituation::Unknown => &[UseUnknown, ReadUnknown, QuaffUnknown, EatUnknown],
    })
}
