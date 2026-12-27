//! Level-wide threat classification for tracked monsters.

use crate::borg::BorgIdInfo;
use crate::borg_headers::borg_trait_h::{
    BI_CLASS, BI_RPOIS, BI_SRBLIND, BI_SRCONF, BI_SRDARK, BI_SRKAOS, BI_SRLITE, BI_SRNTHR,
};
use crate::headers::list_mon_spells_h::RSF_BR_CHAO;

use super::super::{decide, Entry};

const CLASS_MAGE: i32 = 1;
const CLASS_PRIEST: i32 = 3;

#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum Trait {
    Class = BI_CLASS,
    Nether = BI_SRNTHR,
    Blindness = BI_SRBLIND,
    Light = BI_SRLITE,
    Dark = BI_SRDARK,
    Chaos = BI_SRKAOS,
    Confusion = BI_SRCONF,
    Poison = BI_RPOIS,
}

pub(crate) fn scary(
    ridx: u32,
    id: &BorgIdInfo,
    clevel: i32,
    breeder_count: i32,
    mut read: impl FnMut(Trait) -> i32,
    ancient_dragon: impl FnOnce() -> bool,
    spell: impl FnOnce(u32) -> bool,
) -> bool {
    decide(Entry::NearMonsterThreat, || {
        // All the donor checks run even when an earlier one marked the monster.
        let mut scary = false;
        // run from certain scaries
        scary |= clevel <= 5 && ridx == id.squint_eyed_rogue;

        // Mage and priest are extra fearful
        scary |= clevel <= 6
            && (read(Trait::Class) == CLASS_MAGE || read(Trait::Class) == CLASS_PRIEST)
            && ridx == id.squint_eyed_rogue;

        // run from certain dungeon scaries
        scary |= clevel <= 5 && (ridx == id.grip || ridx == id.fang || ridx == id.small_kobold);

        // run from certain scaries
        scary |= clevel <= 8
            && (ridx == id.soldier
                || ridx == id.cutpurse
                || ridx == id.acolyte
                || ridx == id.apprentice
                || ridx == id.kobold
                || ridx == id.shrieker_mushroom_patch
                || ridx == id.maggot
                || ridx == id.filthy_street_urchin
                || ridx == id.battle_scarred_veteran
                || ridx == id.mean_looking_mercenary);

        scary |= clevel <= 15
            && (ridx == id.bullroarer
                || ((ridx == id.giant_white_mouse
                    || ridx == id.white_worm_mass
                    || ridx == id.green_worm_mass)
                    && breeder_count >= clevel));

        scary |= clevel <= 20
            && (ridx == id.cave_spider
                || ridx == id.red_naga
                || ridx == id.giant_red_frog
                || ridx == id.radiation_eye
                || (ridx == id.yellow_worm_mass && breeder_count >= clevel));

        scary |= clevel < 45
            && (ridx == id.gravity_hound
                || ridx == id.inertia_hound
                || ancient_dragon()
                || ridx == id.beorn
                || ridx == id.dread);

        // Nether breath is bad
        scary |= read(Trait::Nether) == 0
            && (ridx == id.osse // Ossë, Herald of Ulmo
                || ridx == id.dracolich
                || ridx == id.dracolisk);

        // Blindness is really bad
        scary |= read(Trait::Blindness) == 0
            && ((ridx == id.light_hound && read(Trait::Light) == 0)
                || (ridx == id.dark_hound && read(Trait::Dark) == 0));

        // Chaos and Confusion are really bad
        scary |= (read(Trait::Chaos) == 0 && read(Trait::Confusion) == 0) && spell(RSF_BR_CHAO);

        scary |= read(Trait::Confusion) == 0 && (ridx == id.pukelman || ridx == id.night_mare);

        // Poison is really Bad (note the RPois not SRPois)
        scary |= read(Trait::Poison) == 0 && ridx == id.drolem;
        scary
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // Transcription of the level-wide checks in the pinned C donor.
    fn donor_threat(
        ridx: u32,
        id: &BorgIdInfo,
        clevel: i32,
        breeder_count: i32,
        mut trait_value: impl FnMut(u32) -> i32,
        ancient_dragon: impl FnOnce() -> bool,
        mut spell: impl FnMut(u32) -> bool,
    ) -> bool {
        let mut scary = false;
        // run from certain scaries
        if clevel <= 5 && ridx == id.squint_eyed_rogue {
            scary = true;
        }

        // Mage and priest are extra fearful
        if clevel <= 6
            && (trait_value(BI_CLASS) == CLASS_MAGE || trait_value(BI_CLASS) == CLASS_PRIEST)
            && ridx == id.squint_eyed_rogue
        {
            scary = true;
        }

        // run from certain dungeon scaries
        if clevel <= 5 && (ridx == id.grip || ridx == id.fang || ridx == id.small_kobold) {
            scary = true;
        }

        // run from certain scaries
        if clevel <= 8
            && (ridx == id.soldier
                || ridx == id.cutpurse
                || ridx == id.acolyte
                || ridx == id.apprentice
                || ridx == id.kobold
                || ridx == id.shrieker_mushroom_patch
                || ridx == id.maggot
                || ridx == id.filthy_street_urchin
                || ridx == id.battle_scarred_veteran
                || ridx == id.mean_looking_mercenary)
        {
            scary = true;
        }

        if clevel <= 15
            && (ridx == id.bullroarer
                || ((ridx == id.giant_white_mouse
                    || ridx == id.white_worm_mass
                    || ridx == id.green_worm_mass)
                    && breeder_count >= clevel))
        {
            scary = true;
        }

        if clevel <= 20
            && (ridx == id.cave_spider
                || ridx == id.red_naga
                || ridx == id.giant_red_frog
                || ridx == id.radiation_eye
                || (ridx == id.yellow_worm_mass && breeder_count >= clevel))
        {
            scary = true;
        }

        if clevel < 45
            && (ridx == id.gravity_hound
                || ridx == id.inertia_hound
                || ancient_dragon()
                || ridx == id.beorn
                || ridx == id.dread)
        {
            scary = true;
        }

        // Nether breath is bad
        if trait_value(BI_SRNTHR) == 0
            && (ridx == id.osse // Ossë, Herald of Ulmo
                || ridx == id.dracolich
                || ridx == id.dracolisk)
        {
            scary = true;
        }

        // Blindness is really bad
        if trait_value(BI_SRBLIND) == 0
            && ((ridx == id.light_hound && trait_value(BI_SRLITE) == 0)
                || (ridx == id.dark_hound && trait_value(BI_SRDARK) == 0))
        {
            scary = true;
        }

        // Chaos and Confusion are really bad
        if (trait_value(BI_SRKAOS) == 0 && trait_value(BI_SRCONF) == 0) && spell(RSF_BR_CHAO) {
            scary = true;
        }

        if trait_value(BI_SRCONF) == 0 && (ridx == id.pukelman || ridx == id.night_mare) {
            scary = true;
        }

        // Poison is really Bad (note the RPois not SRPois)
        if trait_value(BI_RPOIS) == 0 && ridx == id.drolem {
            scary = true;
        }
        scary
    }

    #[test]
    fn threat_matches_c_at_level_and_resistance_boundaries() {
        let id = BorgIdInfo {
            squint_eyed_rogue: 1,
            grip: 2,
            fang: 3,
            small_kobold: 4,
            soldier: 5,
            cutpurse: 6,
            acolyte: 7,
            apprentice: 8,
            kobold: 9,
            shrieker_mushroom_patch: 10,
            maggot: 11,
            filthy_street_urchin: 12,
            battle_scarred_veteran: 13,
            mean_looking_mercenary: 14,
            bullroarer: 15,
            giant_white_mouse: 16,
            white_worm_mass: 17,
            green_worm_mass: 18,
            cave_spider: 19,
            red_naga: 20,
            giant_red_frog: 21,
            radiation_eye: 22,
            yellow_worm_mass: 23,
            gravity_hound: 24,
            inertia_hound: 25,
            beorn: 26,
            dread: 27,
            osse: 28,
            dracolich: 29,
            dracolisk: 30,
            light_hound: 31,
            dark_hound: 32,
            pukelman: 33,
            night_mare: 34,
            drolem: 35,
            ..BorgIdInfo::default()
        };
        let traits = [
            BI_SRNTHR, BI_SRBLIND, BI_SRLITE, BI_SRDARK, BI_SRKAOS, BI_SRCONF, BI_RPOIS,
        ];
        for ridx in 1..=36 {
            for clevel in [5, 6, 7, 8, 9, 15, 16, 20, 21, 44, 45] {
                for (class, breeders) in [
                    (0, clevel - 1),
                    (CLASS_MAGE, clevel),
                    (CLASS_PRIEST, clevel + 1),
                ] {
                    for mask in [0u16, 0x1ff, 1, 2, 4, 8, 16, 32, 64, 128, 256] {
                        let run = |donor| {
                            let log = RefCell::new(Vec::new());
                            let read = |key| {
                                log.borrow_mut().push((0, key));
                                if key == BI_CLASS {
                                    return class;
                                }
                                let i = traits.iter().position(|&id| id == key).unwrap();
                                i32::from(mask & (1 << i) != 0)
                            };
                            let base = || {
                                log.borrow_mut().push((1, 0));
                                mask & 128 != 0
                            };
                            let spell = |flag| {
                                log.borrow_mut().push((2, flag));
                                mask & 256 != 0
                            };
                            let result = if donor {
                                donor_threat(ridx, &id, clevel, breeders, read, base, spell)
                            } else {
                                scary(
                                    ridx,
                                    &id,
                                    clevel,
                                    breeders,
                                    |key| read(key as u32),
                                    base,
                                    spell,
                                )
                            };
                            (result, log.into_inner())
                        };
                        assert_eq!(run(false), run(true), "race {ridx}, level {clevel}, class {class}, breeders {breeders}, mask {mask}");
                    }
                }
            }
        }
    }
}
