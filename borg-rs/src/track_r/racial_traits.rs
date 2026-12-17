//! The racial flags, vulnerabilities, immunities, resistances, protections and
//! sustains that start the equipment notice (R10.1).

use super::PATCHED_V17;
use crate::borg_headers::borg_trait_h::*;
use crate::headers::list_elements_h::{
    ELEM_ACID, ELEM_CHAOS, ELEM_COLD, ELEM_DARK, ELEM_DISEN, ELEM_ELEC, ELEM_FIRE, ELEM_LIGHT,
    ELEM_NETHER, ELEM_NEXUS, ELEM_POIS, ELEM_SHARD, ELEM_SOUND,
};
use crate::headers::list_object_flags_h::*;

/// The player's object flags, as `engine::player_flags()` returns them: the
/// race's, the class's, and Protection from Fear for a level-30 character with
/// the bravery ability. They are not only the race's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) slow_digest: bool,
    pub(crate) feather: bool,
    pub(crate) regen: bool,
    pub(crate) telepathy: bool,
    pub(crate) see_invis: bool,
    pub(crate) free_act: bool,
    pub(crate) hold_life: bool,
    pub(crate) impact: bool,
    pub(crate) aggravate: bool,
    pub(crate) afraid: bool,
    pub(crate) drain_exp: bool,
    pub(crate) prot_fear: bool,
    pub(crate) prot_blind: bool,
    pub(crate) prot_conf: bool,
    pub(crate) prot_stun: bool,
    pub(crate) sust_str: bool,
    pub(crate) sust_int: bool,
    pub(crate) sust_wis: bool,
    pub(crate) sust_dex: bool,
    pub(crate) sust_con: bool,
}

/// The race's resistance level to each element: -1 vulnerable, 3 immune.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Resistance {
    pub(crate) fire: i32,
    pub(crate) acid: i32,
    pub(crate) cold: i32,
    pub(crate) elec: i32,
    pub(crate) pois: i32,
    pub(crate) light: i32,
    pub(crate) dark: i32,
    pub(crate) sound: i32,
    pub(crate) shard: i32,
    pub(crate) nexus: i32,
    pub(crate) nether: i32,
    pub(crate) chaos: i32,
    pub(crate) disen: i32,
}

/// A trait the race can switch on. The adapter maps each to its trait index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RacialTrait {
    SlowDigest,
    Feather,
    Regen,
    Telepathy,
    SeeInvis,
    FreeAct,
    HoldLife,
    Impact,
    Aggravate,
    Afraid,
    DrainExp,
    FireVulnerable,
    AcidVulnerable,
    ColdVulnerable,
    ElecVulnerable,
    FireImmune,
    AcidImmune,
    ColdImmune,
    ElecImmune,
    ResistAcid,
    ResistElec,
    ResistFire,
    ResistCold,
    ResistPois,
    ResistLight,
    ResistDark,
    ResistSound,
    ResistShard,
    ResistNexus,
    ResistNether,
    ResistChaos,
    ResistDisen,
    ProtectFear,
    ProtectBlind,
    ProtectConf,
    ProtectStun,
    SustainStr,
    SustainInt,
    SustainWis,
    SustainDex,
    SustainCon,
}

impl RacialTrait {
    /// The trait index this switches on. The table is the donor's, pair by pair.
    pub(crate) const fn index(self) -> u32 {
        match self {
            Self::SlowDigest => BI_SDIG,
            Self::Feather => BI_FEATH,
            Self::Regen => BI_REG,
            Self::Telepathy => BI_ESP,
            Self::SeeInvis => BI_SINV,
            Self::FreeAct => BI_FRACT,
            Self::HoldLife => BI_HLIFE,
            Self::Impact => BI_W_IMPACT,
            Self::Aggravate => BI_CRSAGRV,
            Self::Afraid => BI_CRSFEAR,
            Self::DrainExp => BI_CRSDRAIN_XP,
            Self::FireVulnerable => BI_CRSFVULN,
            Self::AcidVulnerable => BI_CRSAVULN,
            Self::ColdVulnerable => BI_CRSCVULN,
            Self::ElecVulnerable => BI_CRSEVULN,
            Self::FireImmune => BI_IFIRE,
            Self::AcidImmune => BI_IACID,
            Self::ColdImmune => BI_ICOLD,
            Self::ElecImmune => BI_IELEC,
            Self::ResistAcid => BI_RACID,
            Self::ResistElec => BI_RELEC,
            Self::ResistFire => BI_RFIRE,
            Self::ResistCold => BI_RCOLD,
            Self::ResistPois => BI_RPOIS,
            Self::ResistLight => BI_RLITE,
            Self::ResistDark => BI_RDARK,
            Self::ResistSound => BI_RSND,
            Self::ResistShard => BI_RSHRD,
            Self::ResistNexus => BI_RNXUS,
            Self::ResistNether => BI_RNTHR,
            Self::ResistChaos => BI_RKAOS,
            Self::ResistDisen => BI_RDIS,
            Self::ProtectFear => BI_RFEAR,
            Self::ProtectBlind => BI_RBLIND,
            Self::ProtectConf => BI_RCONF,
            Self::ProtectStun => BI_PSTUN,
            Self::SustainStr => BI_SSTR,
            Self::SustainInt => BI_SINT,
            Self::SustainWis => BI_SWIS,
            Self::SustainDex => BI_SDEX,
            Self::SustainCon => BI_SCON,
        }
    }
}

/// The traits in the order the notice switches them on. The variants are
/// declared in this order, so a variant's discriminant is its position.
pub(crate) const ORDER: [RacialTrait; 41] = [
    RacialTrait::SlowDigest,
    RacialTrait::Feather,
    RacialTrait::Regen,
    RacialTrait::Telepathy,
    RacialTrait::SeeInvis,
    RacialTrait::FreeAct,
    RacialTrait::HoldLife,
    RacialTrait::Impact,
    RacialTrait::Aggravate,
    RacialTrait::Afraid,
    RacialTrait::DrainExp,
    RacialTrait::FireVulnerable,
    RacialTrait::AcidVulnerable,
    RacialTrait::ColdVulnerable,
    RacialTrait::ElecVulnerable,
    RacialTrait::FireImmune,
    RacialTrait::AcidImmune,
    RacialTrait::ColdImmune,
    RacialTrait::ElecImmune,
    RacialTrait::ResistAcid,
    RacialTrait::ResistElec,
    RacialTrait::ResistFire,
    RacialTrait::ResistCold,
    RacialTrait::ResistPois,
    RacialTrait::ResistLight,
    RacialTrait::ResistDark,
    RacialTrait::ResistSound,
    RacialTrait::ResistShard,
    RacialTrait::ResistNexus,
    RacialTrait::ResistNether,
    RacialTrait::ResistChaos,
    RacialTrait::ResistDisen,
    RacialTrait::ProtectFear,
    RacialTrait::ProtectBlind,
    RacialTrait::ProtectConf,
    RacialTrait::ProtectStun,
    RacialTrait::SustainStr,
    RacialTrait::SustainInt,
    RacialTrait::SustainWis,
    RacialTrait::SustainDex,
    RacialTrait::SustainCon,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Racial {
    pub(crate) flags: Flags,
    pub(crate) resist: Resistance,
}

/// The traits the race switches on, indexed by [`RacialTrait`] discriminant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ActiveTraits([bool; ORDER.len()]);

impl ActiveTraits {
    pub(crate) fn contains(self, which: RacialTrait) -> bool {
        self.0[which as usize]
    }
}

impl Racial {
    /// Builds the input by asking whether the player has an object flag and
    /// what the race's level is for an element. Each flag and element feeds the
    /// field the donor tested it for.
    pub(crate) fn from_sources(has_flag: impl Fn(u32) -> bool, level: impl Fn(u32) -> i32) -> Self {
        Self {
            flags: Flags {
                slow_digest: has_flag(OF_SLOW_DIGEST),
                feather: has_flag(OF_FEATHER),
                regen: has_flag(OF_REGEN),
                telepathy: has_flag(OF_TELEPATHY),
                see_invis: has_flag(OF_SEE_INVIS),
                free_act: has_flag(OF_FREE_ACT),
                hold_life: has_flag(OF_HOLD_LIFE),
                impact: has_flag(OF_IMPACT),
                aggravate: has_flag(OF_AGGRAVATE),
                afraid: has_flag(OF_AFRAID),
                drain_exp: has_flag(OF_DRAIN_EXP),
                prot_fear: has_flag(OF_PROT_FEAR),
                prot_blind: has_flag(OF_PROT_BLIND),
                prot_conf: has_flag(OF_PROT_CONF),
                prot_stun: has_flag(OF_PROT_STUN),
                sust_str: has_flag(OF_SUST_STR),
                sust_int: has_flag(OF_SUST_INT),
                sust_wis: has_flag(OF_SUST_WIS),
                sust_dex: has_flag(OF_SUST_DEX),
                sust_con: has_flag(OF_SUST_CON),
            },
            resist: Resistance {
                fire: level(ELEM_FIRE),
                acid: level(ELEM_ACID),
                cold: level(ELEM_COLD),
                elec: level(ELEM_ELEC),
                pois: level(ELEM_POIS),
                light: level(ELEM_LIGHT),
                dark: level(ELEM_DARK),
                sound: level(ELEM_SOUND),
                shard: level(ELEM_SHARD),
                nexus: level(ELEM_NEXUS),
                nether: level(ELEM_NETHER),
                chaos: level(ELEM_CHAOS),
                disen: level(ELEM_DISEN),
            },
        }
    }

    pub(crate) fn traits(self) -> ActiveTraits {
        let (f, r) = (self.flags, self.resist);
        // Patched-v17 reads the race's acid resistance from acid. The donor
        // reads it from fire, so a race resistant to fire only shows a
        // resistance to acid there (C bug 48).
        let acid_source = if PATCHED_V17 { r.acid } else { r.fire };
        ActiveTraits([
            f.slow_digest,
            f.feather,
            f.regen,
            f.telepathy,
            f.see_invis,
            f.free_act,
            f.hold_life,
            f.impact,
            f.aggravate,
            f.afraid,
            f.drain_exp,
            r.fire == -1,
            r.acid == -1,
            r.cold == -1,
            r.elec == -1,
            r.fire == 3,
            r.acid == 3,
            r.cold == 3,
            r.elec == 3,
            acid_source > 0,
            r.elec > 0,
            r.fire > 0,
            r.cold > 0,
            r.pois > 0,
            r.light > 0,
            r.dark > 0,
            r.sound > 0,
            r.shard > 0,
            r.nexus > 0,
            r.nether > 0,
            r.chaos > 0,
            r.disen > 0,
            f.prot_fear,
            f.prot_blind,
            f.prot_conf,
            f.prot_stun,
            f.sust_str,
            f.sust_int,
            f.sust_wis,
            f.sust_dex,
            f.sust_con,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Racial {
        Racial { flags: Flags::default(), resist: Resistance::default() }
    }

    /// The trait indexes of the removed block, in the order it wrote them. Taken
    /// from the donor's source, not from `RacialTrait::index`.
    const DONOR_INDEX: [u32; 41] = [
        BI_SDIG,
        BI_FEATH,
        BI_REG,
        BI_ESP,
        BI_SINV,
        BI_FRACT,
        BI_HLIFE,
        BI_W_IMPACT,
        BI_CRSAGRV,
        BI_CRSFEAR,
        BI_CRSDRAIN_XP,
        BI_CRSFVULN,
        BI_CRSAVULN,
        BI_CRSCVULN,
        BI_CRSEVULN,
        BI_IFIRE,
        BI_IACID,
        BI_ICOLD,
        BI_IELEC,
        BI_RACID,
        BI_RELEC,
        BI_RFIRE,
        BI_RCOLD,
        BI_RPOIS,
        BI_RLITE,
        BI_RDARK,
        BI_RSND,
        BI_RSHRD,
        BI_RNXUS,
        BI_RNTHR,
        BI_RKAOS,
        BI_RDIS,
        BI_RFEAR,
        BI_RBLIND,
        BI_RCONF,
        BI_PSTUN,
        BI_SSTR,
        BI_SINT,
        BI_SWIS,
        BI_SDEX,
        BI_SCON,
    ];

    #[test]
    fn the_variants_are_declared_in_order() {
        for (position, which) in ORDER.iter().enumerate() {
            assert_eq!(*which as usize, position, "{which:?}");
        }
    }

    #[test]
    fn every_trait_switches_on_the_donors_index() {
        for (which, donor) in ORDER.iter().zip(DONOR_INDEX) {
            assert_eq!(which.index(), donor, "{which:?}");
        }
        let mut seen = DONOR_INDEX.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), ORDER.len(), "the donor writes 41 distinct indexes");
    }

    /// The tables below are copied from the donor's source: which flag or
    /// element feeds which trait, before the rules were typed.
    const DONOR_FLAGS: [(u32, u32); 20] = [
        (OF_SLOW_DIGEST, BI_SDIG),
        (OF_FEATHER, BI_FEATH),
        (OF_REGEN, BI_REG),
        (OF_TELEPATHY, BI_ESP),
        (OF_SEE_INVIS, BI_SINV),
        (OF_FREE_ACT, BI_FRACT),
        (OF_HOLD_LIFE, BI_HLIFE),
        (OF_IMPACT, BI_W_IMPACT),
        (OF_AGGRAVATE, BI_CRSAGRV),
        (OF_AFRAID, BI_CRSFEAR),
        (OF_DRAIN_EXP, BI_CRSDRAIN_XP),
        (OF_PROT_FEAR, BI_RFEAR),
        (OF_PROT_BLIND, BI_RBLIND),
        (OF_PROT_CONF, BI_RCONF),
        (OF_PROT_STUN, BI_PSTUN),
        (OF_SUST_STR, BI_SSTR),
        (OF_SUST_INT, BI_SINT),
        (OF_SUST_WIS, BI_SWIS),
        (OF_SUST_DEX, BI_SDEX),
        (OF_SUST_CON, BI_SCON),
    ];

    const DONOR_VULNERABLE: [(u32, u32); 4] = [
        (ELEM_FIRE, BI_CRSFVULN),
        (ELEM_ACID, BI_CRSAVULN),
        (ELEM_COLD, BI_CRSCVULN),
        (ELEM_ELEC, BI_CRSEVULN),
    ];

    const DONOR_IMMUNE: [(u32, u32); 4] = [
        (ELEM_FIRE, BI_IFIRE),
        (ELEM_ACID, BI_IACID),
        (ELEM_COLD, BI_ICOLD),
        (ELEM_ELEC, BI_IELEC),
    ];

    const DONOR_RESISTANT: [(u32, u32); 13] = [
        ((if PATCHED_V17 { ELEM_ACID } else { ELEM_FIRE }), BI_RACID),
        (ELEM_ELEC, BI_RELEC),
        (ELEM_FIRE, BI_RFIRE),
        (ELEM_COLD, BI_RCOLD),
        (ELEM_POIS, BI_RPOIS),
        (ELEM_LIGHT, BI_RLITE),
        (ELEM_DARK, BI_RDARK),
        (ELEM_SOUND, BI_RSND),
        (ELEM_SHARD, BI_RSHRD),
        (ELEM_NEXUS, BI_RNXUS),
        (ELEM_NETHER, BI_RNTHR),
        (ELEM_CHAOS, BI_RKAOS),
        (ELEM_DISEN, BI_RDIS),
    ];

    fn active(racial: Racial) -> Vec<u32> {
        ORDER.iter().filter(|&&t| racial.traits().contains(t)).map(|t| t.index()).collect()
    }

    #[test]
    fn each_flag_input_reaches_the_donors_trait() {
        for (flag, donor) in DONOR_FLAGS {
            let racial = Racial::from_sources(|f| f == flag, |_| 0);
            assert_eq!(active(racial), [donor], "flag {flag}");
        }
    }

    #[test]
    fn each_element_input_reaches_the_donors_traits() {
        let elements = [
            ELEM_FIRE, ELEM_ACID, ELEM_COLD, ELEM_ELEC, ELEM_POIS, ELEM_LIGHT, ELEM_DARK, ELEM_SOUND,
            ELEM_SHARD, ELEM_NEXUS, ELEM_NETHER, ELEM_CHAOS, ELEM_DISEN,
        ];
        for element in elements {
            // 2 and 4 sit either side of the immune threshold of exactly 3.
            for level in [-3, -2, -1, 0, 1, 2, 3, 4] {
                let racial = Racial::from_sources(|_| false, |e| if e == element { level } else { 0 });
                let mut expected = Vec::new();
                if level == -1 {
                    expected.extend(DONOR_VULNERABLE.iter().filter(|(e, _)| *e == element).map(|(_, bi)| *bi));
                }
                if level == 3 {
                    expected.extend(DONOR_IMMUNE.iter().filter(|(e, _)| *e == element).map(|(_, bi)| *bi));
                }
                if level > 0 {
                    expected.extend(DONOR_RESISTANT.iter().filter(|(e, _)| *e == element).map(|(_, bi)| *bi));
                }
                let mut got = active(racial);
                got.sort_unstable();
                expected.sort_unstable();
                assert_eq!(got, expected, "element {element} at level {level}");
            }
        }
    }

    #[test]
    fn a_plain_race_switches_nothing_on() {
        assert!(ORDER.iter().all(|&t| !none().traits().contains(t)));
    }

    #[test]
    fn vulnerable_at_minus_one_immune_at_three_resistant_above_zero() {
        let mut r = none();
        r.resist.cold = -1;
        assert!(r.traits().contains(RacialTrait::ColdVulnerable));
        assert!(!r.traits().contains(RacialTrait::ResistCold) && !r.traits().contains(RacialTrait::ColdImmune));
        r.resist.cold = 1;
        assert!(r.traits().contains(RacialTrait::ResistCold));
        assert!(!r.traits().contains(RacialTrait::ColdImmune) && !r.traits().contains(RacialTrait::ColdVulnerable));
        r.resist.cold = 3;
        assert!(r.traits().contains(RacialTrait::ResistCold) && r.traits().contains(RacialTrait::ColdImmune));
        r.resist.cold = -2;
        assert!(!r.traits().contains(RacialTrait::ColdVulnerable), "only exactly -1 is vulnerable");
        r.resist.cold = 2;
        assert!(!r.traits().contains(RacialTrait::ColdImmune), "only exactly 3 is immune");
    }

    #[test]
    fn the_acid_resistance_source_follows_the_profile() {
        let mut fire_only = none();
        fire_only.resist.fire = 1;
        assert_eq!(fire_only.traits().contains(RacialTrait::ResistAcid), !PATCHED_V17);
        let mut acid_only = none();
        acid_only.resist.acid = 1;
        assert_eq!(acid_only.traits().contains(RacialTrait::ResistAcid), PATCHED_V17);
    }

    #[test]
    fn flags_map_one_to_one() {
        let mut r = none();
        r.flags = Flags { feather: true, afraid: true, sust_con: true, ..Flags::default() };
        let on: Vec<RacialTrait> = ORDER.iter().copied().filter(|&t| r.traits().contains(t)).collect();
        assert_eq!(on, [RacialTrait::Feather, RacialTrait::Afraid, RacialTrait::SustainCon]);
    }

    /// The block as it was written before R10.1, on plain booleans.
    fn original(f: Flags, r: Resistance) -> Vec<RacialTrait> {
        let mut on = Vec::new();
        for (flag, which) in [
            (f.slow_digest, RacialTrait::SlowDigest),
            (f.feather, RacialTrait::Feather),
            (f.regen, RacialTrait::Regen),
            (f.telepathy, RacialTrait::Telepathy),
            (f.see_invis, RacialTrait::SeeInvis),
            (f.free_act, RacialTrait::FreeAct),
            (f.hold_life, RacialTrait::HoldLife),
            (f.impact, RacialTrait::Impact),
            (f.aggravate, RacialTrait::Aggravate),
            (f.afraid, RacialTrait::Afraid),
            (f.drain_exp, RacialTrait::DrainExp),
        ] {
            if flag {
                on.push(which);
            }
        }
        if r.fire == -1 {
            on.push(RacialTrait::FireVulnerable);
        }
        if r.acid == -1 {
            on.push(RacialTrait::AcidVulnerable);
        }
        if r.cold == -1 {
            on.push(RacialTrait::ColdVulnerable);
        }
        if r.elec == -1 {
            on.push(RacialTrait::ElecVulnerable);
        }
        if r.fire == 3 {
            on.push(RacialTrait::FireImmune);
        }
        if r.acid == 3 {
            on.push(RacialTrait::AcidImmune);
        }
        if r.cold == 3 {
            on.push(RacialTrait::ColdImmune);
        }
        if r.elec == 3 {
            on.push(RacialTrait::ElecImmune);
        }
        for (level, which) in [
            (if PATCHED_V17 { r.acid } else { r.fire }, RacialTrait::ResistAcid),
            (r.elec, RacialTrait::ResistElec),
            (r.fire, RacialTrait::ResistFire),
            (r.cold, RacialTrait::ResistCold),
            (r.pois, RacialTrait::ResistPois),
            (r.light, RacialTrait::ResistLight),
            (r.dark, RacialTrait::ResistDark),
            (r.sound, RacialTrait::ResistSound),
            (r.shard, RacialTrait::ResistShard),
            (r.nexus, RacialTrait::ResistNexus),
            (r.nether, RacialTrait::ResistNether),
            (r.chaos, RacialTrait::ResistChaos),
            (r.disen, RacialTrait::ResistDisen),
        ] {
            if level > 0 {
                on.push(which);
            }
        }
        for (flag, which) in [
            (f.prot_fear, RacialTrait::ProtectFear),
            (f.prot_blind, RacialTrait::ProtectBlind),
            (f.prot_conf, RacialTrait::ProtectConf),
            (f.prot_stun, RacialTrait::ProtectStun),
            (f.sust_str, RacialTrait::SustainStr),
            (f.sust_int, RacialTrait::SustainInt),
            (f.sust_wis, RacialTrait::SustainWis),
            (f.sust_dex, RacialTrait::SustainDex),
            (f.sust_con, RacialTrait::SustainCon),
        ] {
            if flag {
                on.push(which);
            }
        }
        on
    }

    #[test]
    fn matches_the_original_logic_and_write_order_on_many_inputs() {
        let mut seed = 0x2545f4914f6cdd1du64;
        let mut next = move |modulus: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % modulus
        };
        for _ in 0..20_000 {
            let mut bit = || next(4) == 0;
            let flags = Flags {
                slow_digest: bit(),
                feather: bit(),
                regen: bit(),
                telepathy: bit(),
                see_invis: bit(),
                free_act: bit(),
                hold_life: bit(),
                impact: bit(),
                aggravate: bit(),
                afraid: bit(),
                drain_exp: bit(),
                prot_fear: bit(),
                prot_blind: bit(),
                prot_conf: bit(),
                prot_stun: bit(),
                sust_str: bit(),
                sust_int: bit(),
                sust_wis: bit(),
                sust_dex: bit(),
                sust_con: bit(),
            };
            let mut level = || next(7) as i32 - 3; // -3..=3, around the -1 and 3 thresholds
            let resist = Resistance {
                fire: level(),
                acid: level(),
                cold: level(),
                elec: level(),
                pois: level(),
                light: level(),
                dark: level(),
                sound: level(),
                shard: level(),
                nexus: level(),
                nether: level(),
                chaos: level(),
                disen: level(),
            };
            let racial = Racial { flags, resist };
            let new: Vec<RacialTrait> = ORDER.iter().copied().filter(|&t| racial.traits().contains(t)).collect();
            let mut old = original(flags, resist);
            // The old code never set a trait twice, so its order is the write order.
            let position = |t: &RacialTrait| ORDER.iter().position(|o| o == t).unwrap();
            assert!(old.windows(2).all(|w| position(&w[0]) < position(&w[1])), "old order = ORDER");
            old.dedup();
            assert_eq!(new, old, "{racial:?}");
        }
    }
}
