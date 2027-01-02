//! Spell, activation, and player contributions to the home counters.
//!
//! Patched-v16 donor: `angband/src/borg/borg-home-notice.c`, lines 796–934.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!

use super::home_equipment::add;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_headers::borg_trait_h::{BI_SCON, BI_SDEX, BI_SINT, BI_SSTR, BI_SWIS};
use crate::borg_home_notice::HomeState;
use crate::headers::list_elements_h::*;
use crate::headers::list_object_flags_h::*;
use crate::headers::list_stats_h::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HomeProbe {
    Spell(borg_spells),
    SpellFailure(borg_spells, i32),
    GlyphActivation,
}

pub(crate) struct HomeCapability {
    pub any: &'static [HomeProbe],
    pub apply: fn(&mut HomeState),
}

const AVAILABLE_SUPPLY: i32 = 1000;

pub(crate) const HOME_CAPABILITIES: &[HomeCapability] = {
    use HomeProbe::*;
    &[
        HomeCapability {
            any: &[Spell(REMOVE_HUNGER), Spell(HERBAL_CURING)],
            apply: |h| add(&mut h.num_food, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[Spell(IDENTIFY_RUNE)],
            apply: |h| add(&mut h.num_ident, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[SpellFailure(ENCHANT_WEAPON, 65)],
            apply: |h| {
                add(&mut h.num_enchant_to_h, AVAILABLE_SUPPLY);
                add(&mut h.num_enchant_to_d, AVAILABLE_SUPPLY);
            },
        },
        HomeCapability {
            any: &[Spell(PROTECTION_FROM_EVIL)],
            apply: |h| add(&mut h.num_pfe, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[Spell(GLYPH_OF_WARDING), GlyphActivation],
            apply: |h| add(&mut h.num_glyph, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[Spell(WORD_OF_RECALL)],
            apply: |h| add(&mut h.num_recall, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[Spell(TELEPORT_LEVEL)],
            apply: |h| add(&mut h.num_teleport_level, AVAILABLE_SUPPLY),
        },
        HomeCapability {
            any: &[Spell(RECHARGING)],
            apply: |h| add(&mut h.num_recharge, AVAILABLE_SUPPLY),
        },
    ]
};

/// A sustained stat has no restoration requirement.
pub(crate) fn record_stat_needs(home: &mut HomeState, mut trait_value: impl FnMut(u32) -> i32) {
    for (bi, s) in [
        (BI_SSTR, STAT_STR),
        (BI_SINT, STAT_INT),
        (BI_SWIS, STAT_WIS),
        (BI_SDEX, STAT_DEX),
        (BI_SCON, STAT_CON),
    ] {
        if trait_value(bi) != 0 {
            add(&mut home.num_fix_stat[s as usize], AVAILABLE_SUPPLY);
        }
    }
}

/// Count the player's flags and racial resistances after the home scan.
pub(crate) fn record_player_properties(
    h: &mut HomeState,
    mut has: impl FnMut(u32) -> bool,
    mut race: impl FnMut(u32) -> i16,
) {
    // Good flags
    if has(OF_SLOW_DIGEST) {
        add(&mut h.num_slow_digest, 1);
    }
    if has(OF_FEATHER) {
        add(&mut h.num_ffall, 1);
    }
    // (C uses rf_has for OF_LIGHT_3; the same bit test.)
    if has(OF_LIGHT_2) || has(OF_LIGHT_3) {
        add(&mut h.num_LIGHT, 1);
    }
    if has(OF_REGEN) {
        add(&mut h.num_regenerate, 1);
    }
    if has(OF_TELEPATHY) {
        add(&mut h.num_telepathy, 1);
    }
    if has(OF_SEE_INVIS) {
        add(&mut h.num_see_inv, 1);
    }
    if has(OF_FREE_ACT) {
        add(&mut h.num_free_act, 1);
    }
    if has(OF_HOLD_LIFE) {
        add(&mut h.num_hold_life, 1);
    }
    if has(OF_PROT_CONF) {
        add(&mut h.num_resist_conf, 1);
    }
    if has(OF_PROT_BLIND) {
        add(&mut h.num_resist_blind, 1);
    }

    // Weird flags

    // Bad flags

    // Immunity flags
    if race(ELEM_FIRE) == 3 {
        add(&mut h.num_immune_fire, 1);
    }
    if race(ELEM_ACID) == 3 {
        add(&mut h.num_immune_acid, 1);
    }
    if race(ELEM_COLD) == 3 {
        add(&mut h.num_immune_cold, 1);
    }
    if race(ELEM_ELEC) == 3 {
        add(&mut h.num_immune_elec, 1);
    }

    // Resistance flags
    if race(ELEM_ACID) > 0 {
        add(&mut h.num_resist_acid, 1);
    }
    if race(ELEM_ELEC) > 0 {
        add(&mut h.num_resist_elec, 1);
    }
    if race(ELEM_FIRE) > 0 {
        add(&mut h.num_resist_fire, 1);
    }
    if race(ELEM_COLD) > 0 {
        add(&mut h.num_resist_cold, 1);
    }
    if race(ELEM_POIS) > 0 {
        add(&mut h.num_resist_pois, 1);
    }
    if race(ELEM_LIGHT) > 0 {
        add(&mut h.num_resist_LIGHT, 1);
    }
    if race(ELEM_DARK) > 0 {
        add(&mut h.num_resist_dark, 1);
    }
    if race(ELEM_SOUND) > 0 {
        add(&mut h.num_resist_sound, 1);
    }
    if race(ELEM_SHARD) > 0 {
        add(&mut h.num_resist_shard, 1);
    }
    if race(ELEM_NEXUS) > 0 {
        add(&mut h.num_resist_nexus, 1);
    }
    if race(ELEM_NETHER) > 0 {
        add(&mut h.num_resist_neth, 1);
    }
    if race(ELEM_CHAOS) > 0 {
        add(&mut h.num_resist_chaos, 1);
    }
    if race(ELEM_DISEN) > 0 {
        add(&mut h.num_resist_disen, 1);
    }

    // Sustain flags (C uses rf_has; the same bit test)
    if has(OF_SUST_STR) {
        add(&mut h.num_sustain_str, 1);
    }
    if has(OF_SUST_INT) {
        add(&mut h.num_sustain_int, 1);
    }
    if has(OF_SUST_WIS) {
        add(&mut h.num_sustain_wis, 1);
    }
    if has(OF_SUST_DEX) {
        add(&mut h.num_sustain_dex, 1);
    }
    if has(OF_SUST_CON) {
        add(&mut h.num_sustain_con, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_flags_and_racial_resistances_have_distinct_thresholds() {
        let mut h = HomeState::default();
        let mut flags = Vec::new();
        let mut resistance_reads = Vec::new();
        record_player_properties(
            &mut h,
            |flag| {
                flags.push(flag);
                matches!(flag, OF_LIGHT_2 | OF_SUST_DEX)
            },
            |elem| {
                resistance_reads.push(elem);
                match elem {
                    ELEM_FIRE => 3,
                    ELEM_COLD => 2,
                    ELEM_ACID => -1,
                    _ => 0,
                }
            },
        );
        assert!(!flags.contains(&OF_LIGHT_3));
        assert_eq!(
            (h.num_LIGHT, h.num_sustain_dex, h.num_sustain_str),
            (1, 1, 0)
        );
        assert_eq!(
            (
                h.num_immune_fire,
                h.num_resist_fire,
                h.num_immune_cold,
                h.num_resist_cold
            ),
            (1, 1, 0, 1)
        );
        assert_eq!((h.num_immune_acid, h.num_resist_acid), (0, 0));
        assert_eq!(
            &resistance_reads[..8],
            &[
                ELEM_FIRE, ELEM_ACID, ELEM_COLD, ELEM_ELEC, ELEM_ACID, ELEM_ELEC, ELEM_FIRE,
                ELEM_COLD
            ]
        );
    }
}
