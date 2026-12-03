//! Eligibility and valuation for Grim Purpose, Protection from Evil and Shield.

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    GrimCovered {
        confusion: bool,
        free_action: bool,
    },
    React {
        active: bool,
        impaired: bool,
    },
    EvilMagic {
        spell: bool,
        scroll: bool,
        disoriented: bool,
        dark: bool,
        activation: bool,
    },
    EvilInTown {
        money_goal: i32,
        depth: i32,
    },
    ShieldMushroom(i32),
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::GrimCovered {
                confusion,
                free_action,
            } => confusion && free_action,
            Self::React { active, impaired } => !active && !impaired,
            Self::EvilMagic {
                spell,
                scroll,
                disoriented,
                dark,
                activation,
            } => activation || (!disoriented && !dark && (spell || scroll)),
            Self::EvilInTown { money_goal, depth } => money_goal >= 1 && depth == 0,
            Self::ShieldMushroom(count) => count > 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Score {
    GrimPurpose { before: i32, after: i32 },
    ShieldProjection { danger: i32, unique: bool },
}

impl Score {
    pub(crate) fn adjusted(self) -> i32 {
        match self {
            Self::GrimPurpose { before, after } => before - after + 2,
            Self::ShieldProjection { danger, unique } if unique => danger * 7 / 10,
            Self::ShieldProjection { danger, .. } => danger,
        }
    }
}
