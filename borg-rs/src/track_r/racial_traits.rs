//! The racial flags, vulnerabilities, immunities, resistances, protections and
//! sustains that start the equipment notice (R10.1).

use super::PATCHED_V17;

/// The object flags the race grants, as the notice reads them.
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
pub(crate) enum Trait {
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

/// The traits in the order the notice switches them on.
pub(crate) const ORDER: [Trait; 41] = [
    Trait::SlowDigest,
    Trait::Feather,
    Trait::Regen,
    Trait::Telepathy,
    Trait::SeeInvis,
    Trait::FreeAct,
    Trait::HoldLife,
    Trait::Impact,
    Trait::Aggravate,
    Trait::Afraid,
    Trait::DrainExp,
    Trait::FireVulnerable,
    Trait::AcidVulnerable,
    Trait::ColdVulnerable,
    Trait::ElecVulnerable,
    Trait::FireImmune,
    Trait::AcidImmune,
    Trait::ColdImmune,
    Trait::ElecImmune,
    Trait::ResistAcid,
    Trait::ResistElec,
    Trait::ResistFire,
    Trait::ResistCold,
    Trait::ResistPois,
    Trait::ResistLight,
    Trait::ResistDark,
    Trait::ResistSound,
    Trait::ResistShard,
    Trait::ResistNexus,
    Trait::ResistNether,
    Trait::ResistChaos,
    Trait::ResistDisen,
    Trait::ProtectFear,
    Trait::ProtectBlind,
    Trait::ProtectConf,
    Trait::ProtectStun,
    Trait::SustainStr,
    Trait::SustainInt,
    Trait::SustainWis,
    Trait::SustainDex,
    Trait::SustainCon,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Racial {
    pub(crate) flags: Flags,
    pub(crate) resist: Resistance,
}

/// The traits the race switches on, indexed like [`ORDER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Set([bool; ORDER.len()]);

impl Set {
    pub(crate) fn contains(self, which: Trait) -> bool {
        self.0[ORDER.iter().position(|&t| t == which).expect("trait is in ORDER")]
    }
}

impl Racial {
    pub(crate) fn traits(self) -> Set {
        let (f, r) = (self.flags, self.resist);
        // Patched-v17 reads the race's acid resistance from acid. The donor
        // reads it from fire, so a race resistant to fire only shows a
        // resistance to acid there (C bug 48).
        let acid_source = if PATCHED_V17 { r.acid } else { r.fire };
        Set([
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

    #[test]
    fn a_plain_race_switches_nothing_on() {
        assert!(ORDER.iter().all(|&t| !none().traits().contains(t)));
    }

    #[test]
    fn vulnerable_at_minus_one_immune_at_three_resistant_above_zero() {
        let mut r = none();
        r.resist.cold = -1;
        assert!(r.traits().contains(Trait::ColdVulnerable));
        assert!(!r.traits().contains(Trait::ResistCold) && !r.traits().contains(Trait::ColdImmune));
        r.resist.cold = 1;
        assert!(r.traits().contains(Trait::ResistCold));
        assert!(!r.traits().contains(Trait::ColdImmune) && !r.traits().contains(Trait::ColdVulnerable));
        r.resist.cold = 3;
        assert!(r.traits().contains(Trait::ResistCold) && r.traits().contains(Trait::ColdImmune));
        r.resist.cold = -2;
        assert!(!r.traits().contains(Trait::ColdVulnerable), "only exactly -1 is vulnerable");
        r.resist.cold = 2;
        assert!(!r.traits().contains(Trait::ColdImmune), "only exactly 3 is immune");
    }

    #[test]
    fn the_acid_resistance_source_follows_the_profile() {
        let mut fire_only = none();
        fire_only.resist.fire = 1;
        assert_eq!(fire_only.traits().contains(Trait::ResistAcid), !PATCHED_V17);
        let mut acid_only = none();
        acid_only.resist.acid = 1;
        assert_eq!(acid_only.traits().contains(Trait::ResistAcid), PATCHED_V17);
    }

    #[test]
    fn flags_map_one_to_one() {
        let mut r = none();
        r.flags = Flags { feather: true, afraid: true, sust_con: true, ..Flags::default() };
        let on: Vec<Trait> = ORDER.iter().copied().filter(|&t| r.traits().contains(t)).collect();
        assert_eq!(on, [Trait::Feather, Trait::Afraid, Trait::SustainCon]);
    }

    /// The block as it was written before R10.1, on plain booleans.
    fn original(f: Flags, r: Resistance) -> Vec<Trait> {
        let mut on = Vec::new();
        for (flag, which) in [
            (f.slow_digest, Trait::SlowDigest),
            (f.feather, Trait::Feather),
            (f.regen, Trait::Regen),
            (f.telepathy, Trait::Telepathy),
            (f.see_invis, Trait::SeeInvis),
            (f.free_act, Trait::FreeAct),
            (f.hold_life, Trait::HoldLife),
            (f.impact, Trait::Impact),
            (f.aggravate, Trait::Aggravate),
            (f.afraid, Trait::Afraid),
            (f.drain_exp, Trait::DrainExp),
        ] {
            if flag {
                on.push(which);
            }
        }
        if r.fire == -1 {
            on.push(Trait::FireVulnerable);
        }
        if r.acid == -1 {
            on.push(Trait::AcidVulnerable);
        }
        if r.cold == -1 {
            on.push(Trait::ColdVulnerable);
        }
        if r.elec == -1 {
            on.push(Trait::ElecVulnerable);
        }
        if r.fire == 3 {
            on.push(Trait::FireImmune);
        }
        if r.acid == 3 {
            on.push(Trait::AcidImmune);
        }
        if r.cold == 3 {
            on.push(Trait::ColdImmune);
        }
        if r.elec == 3 {
            on.push(Trait::ElecImmune);
        }
        for (level, which) in [
            (if PATCHED_V17 { r.acid } else { r.fire }, Trait::ResistAcid),
            (r.elec, Trait::ResistElec),
            (r.fire, Trait::ResistFire),
            (r.cold, Trait::ResistCold),
            (r.pois, Trait::ResistPois),
            (r.light, Trait::ResistLight),
            (r.dark, Trait::ResistDark),
            (r.sound, Trait::ResistSound),
            (r.shard, Trait::ResistShard),
            (r.nexus, Trait::ResistNexus),
            (r.nether, Trait::ResistNether),
            (r.chaos, Trait::ResistChaos),
            (r.disen, Trait::ResistDisen),
        ] {
            if level > 0 {
                on.push(which);
            }
        }
        for (flag, which) in [
            (f.prot_fear, Trait::ProtectFear),
            (f.prot_blind, Trait::ProtectBlind),
            (f.prot_conf, Trait::ProtectConf),
            (f.prot_stun, Trait::ProtectStun),
            (f.sust_str, Trait::SustainStr),
            (f.sust_int, Trait::SustainInt),
            (f.sust_wis, Trait::SustainWis),
            (f.sust_dex, Trait::SustainDex),
            (f.sust_con, Trait::SustainCon),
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
            let new: Vec<Trait> = ORDER.iter().copied().filter(|&t| racial.traits().contains(t)).collect();
            let mut old = original(flags, resist);
            // The old code never set a trait twice, so its order is the write order.
            let position = |t: &Trait| ORDER.iter().position(|o| o == t).unwrap();
            assert!(old.windows(2).all(|w| position(&w[0]) < position(&w[1])), "old order = ORDER");
            old.dedup();
            assert_eq!(new, old, "{racial:?}");
        }
    }
}
