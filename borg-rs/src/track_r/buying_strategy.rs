//! Configured early buy policies and their stock ranking.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuyingStrategy {
    Current,
    Reserve410,
}

impl std::fmt::Display for BuyingStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\"{self:?}\"")
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub class: i32,
    pub default: i32,
    pub current_mask: i32,
    pub reserve_mask: i32,
}

impl Settings {
    pub(crate) fn strategy(self) -> BuyingStrategy {
        let bit = if (0..9).contains(&self.class) {
            1 << self.class
        } else {
            0
        };
        if self.reserve_mask & bit != 0 {
            BuyingStrategy::Reserve410
        } else if self.current_mask & bit != 0 {
            BuyingStrategy::Current
        } else if self.default == 1 {
            BuyingStrategy::Reserve410
        } else {
            BuyingStrategy::Current
        }
    }
}

pub const RESERVE410_MAXCLEVEL: i32 = 7;
pub const RESERVE410_PHASE: i32 = 4;
pub const RESERVE410_CURE: i32 = 3;
pub const IDENTIFY_MAXCLEVEL: i32 = 7;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Window {
        enabled: bool,
        level: i32,
        limit: i32,
        food: i32,
        light: i32,
        hurt: bool,
    },
    Deficit {
        phase: i32,
        cures: i32,
    },
    Learning {
        first_cures: bool,
        utility_scrolls: bool,
    },
    NewKind {
        listed: bool,
        aware: bool,
    },
    ReserveItem {
        phase: bool,
        heals: bool,
    },
    MissingStock {
        phase_item: bool,
        healing_item: bool,
        phase_needed: i32,
        cures_needed: i32,
    },
    Preferred {
        gold: i32,
        price: i32,
        best: Option<i32>,
    },
}

impl Check {
    pub(crate) fn matches(self) -> bool {
        match self {
            Self::Window {
                enabled,
                level,
                limit,
                food,
                light,
                hurt,
            } => enabled && level <= limit && food != 0 && light > 1 && !hurt,
            Self::Deficit { phase, cures } => phase < RESERVE410_PHASE || cures < RESERVE410_CURE,
            Self::Learning {
                first_cures,
                utility_scrolls,
            } => first_cures || utility_scrolls,
            Self::NewKind { listed, aware } => listed && !aware,
            Self::ReserveItem { phase, heals } => phase || heals,
            Self::MissingStock {
                phase_item,
                healing_item,
                phase_needed,
                cures_needed,
            } => (phase_item && phase_needed > 0) || (healing_item && cures_needed > 0),
            Self::Preferred { gold, price, best } => {
                gold >= price && best.is_none_or(|best| price < best)
            }
        }
    }
}
