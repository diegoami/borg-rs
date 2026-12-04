//! Policy for learning a spell and testing it for the first time.

use crate::borg_headers::borg_magic_h::{
    borg_spells, COMMAND, CURSE, DECOY, FORCEFUL_BLOW, GLYPH_OF_WARDING, GRONDS_BLOW,
    LIGHTNING_STRIKE, MAIM_FOE, REMOVE_CURSE, SINGLE_COMBAT, TAP_MAGICAL_ENERGY, TAP_UNLIFE,
    TREMOR, VAMPIRE_STRIKE, WORD_OF_DESTRUCTION,
};
use crate::headers::list_effects_h::{
    EF_BANISH, EF_BRAND_AMMO, EF_BRAND_BOLTS, EF_CREATE_ARROWS, EF_ENCHANT, EF_IDENTIFY,
    EF_RANDOM, EF_RECHARGE, EF_TELEPORT_TO,
};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Ready { spells: bool, impaired: bool, lit: bool, known_dark: bool },
    Learn { carried: bool, learnable: bool, bored: bool, rating: i32, best: i32 },
    Study { can_study: bool, found: bool },
    TownTest { in_town: bool, bored: bool },
    Test { carried: bool, untried: bool, spell: borg_spells, effect: u32 },
}

impl Check {
    pub(crate) fn applies(self) -> bool {
        match self {
            Self::Ready { spells, impaired, lit, known_dark } => {
                spells && !impaired && lit && !known_dark
            }
            Self::Learn { carried, learnable, bored, rating, best } => {
                let threshold = if bored { 0 } else { 50 };
                carried && learnable && rating > threshold.max(best)
            }
            Self::Study { can_study, found } => can_study && found,
            Self::TownTest { in_town, bored } => in_town && bored,
            Self::Test { carried, untried, spell, effect } => {
                carried && untried
                    && !matches!(
                        spell,
                        LIGHTNING_STRIKE | TAP_UNLIFE | TAP_MAGICAL_ENERGY | REMOVE_CURSE | TREMOR
                            | WORD_OF_DESTRUCTION | GRONDS_BLOW | DECOY | GLYPH_OF_WARDING
                            | SINGLE_COMBAT | VAMPIRE_STRIKE | COMMAND | CURSE | FORCEFUL_BLOW
                            | MAIM_FOE
                    )
                    && !matches!(
                        effect,
                        EF_BRAND_BOLTS | EF_CREATE_ARROWS | EF_BRAND_AMMO | EF_ENCHANT
                            | EF_IDENTIFY | EF_RECHARGE
                    )
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TestPrompt {
    None,
    SelfTarget,
    MonsterType,
}

impl std::fmt::Display for TestPrompt {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "\"{self:?}\"")
    }
}

pub(crate) fn test_prompt(effect: u32, aims: bool) -> TestPrompt {
    match effect {
        _ if aims => TestPrompt::SelfTarget,
        EF_BANISH => TestPrompt::MonsterType,
        EF_RANDOM | EF_TELEPORT_TO => TestPrompt::SelfTarget,
        _ => TestPrompt::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::list_effects_h::EF_BOLT;

    #[test]
    fn study_preserves_strict_thresholds_and_ties() {
        let eligible = |bored, rating, best| Check::Learn {
            carried: true,
            learnable: true,
            bored,
            rating,
            best,
        }.applies();

        assert!(!eligible(false, 50, -1));
        assert!(eligible(false, 51, -1));
        assert!(!eligible(true, 0, -1));
        assert!(!eligible(true, 51, 51));
        assert!(eligible(true, 52, 51));
    }

    #[test]
    fn town_test_keeps_special_prompt_rules() {
        assert_eq!(test_prompt(EF_BOLT, true), TestPrompt::SelfTarget);
        assert_eq!(test_prompt(EF_RANDOM, false), TestPrompt::SelfTarget);
        assert_eq!(test_prompt(EF_TELEPORT_TO, false), TestPrompt::SelfTarget);
        assert_eq!(test_prompt(EF_BANISH, false), TestPrompt::MonsterType);
        assert_eq!(test_prompt(EF_BANISH, true), TestPrompt::SelfTarget);
        assert_eq!(test_prompt(0, false), TestPrompt::None);
    }
}
