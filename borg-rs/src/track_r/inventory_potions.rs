//! Inventory healing, resistance, stat-gain and speed counters for potions.
//! The corresponding potion rules are in `angband/src/borg/borg-trait.c:2369-2412`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_ACLW, BI_ACSW, BI_ACUREPOIS, BI_AEZHEAL, BI_AHEAL, BI_ALIFE, BI_ARESCOLD,
    BI_ARESHEAT, BI_ARESPOIS, BI_ASPEED, BI_HASFIXEXP,
};
use crate::borg_item_val::ItemValState;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_INT, STAT_STR, STAT_WIS};

enum Count {
    Trait(u32),
    Stat(u32),
    AllStats,
    RestoreExperience,
}

pub(super) fn observe(
    sval: i32,
    quantity: i32,
    kinds: &ItemValState,
    stat_gains: &mut [i16; 5],
    mut write: impl FnMut(Write),
) {
    // Subtypes can overlap. Keep the first match in the original order.
    let potions = [
        (kinds.sv_potion_healing, Count::Trait(BI_AHEAL)),
        (kinds.sv_potion_star_healing, Count::Trait(BI_AEZHEAL)),
        (kinds.sv_potion_life, Count::Trait(BI_ALIFE)),
        (kinds.sv_potion_cure_critical, Count::Trait(BI_ACCW)),
        (kinds.sv_potion_cure_serious, Count::Trait(BI_ACSW)),
        (kinds.sv_potion_cure_light, Count::Trait(BI_ACLW)),
        (kinds.sv_potion_cure_poison, Count::Trait(BI_ACUREPOIS)),
        (kinds.sv_potion_resist_heat, Count::Trait(BI_ARESHEAT)),
        (kinds.sv_potion_resist_cold, Count::Trait(BI_ARESCOLD)),
        (kinds.sv_potion_resist_pois, Count::Trait(BI_ARESPOIS)),
        (kinds.sv_potion_inc_str, Count::Stat(STAT_STR)),
        (kinds.sv_potion_inc_int, Count::Stat(STAT_INT)),
        (kinds.sv_potion_inc_wis, Count::Stat(STAT_WIS)),
        (kinds.sv_potion_inc_dex, Count::Stat(STAT_DEX)),
        (kinds.sv_potion_inc_con, Count::Stat(STAT_CON)),
        (kinds.sv_potion_inc_all, Count::AllStats),
        (kinds.sv_potion_restore_life, Count::RestoreExperience),
        (kinds.sv_potion_speed, Count::Trait(BI_ASPEED)),
    ];
    let Some((_, count)) = potions.into_iter().find(|(kind, _)| *kind == sval) else {
        return;
    };

    let add_stat = |gain: &mut i16| *gain = gain.wrapping_add(quantity as i16);
    match count {
        Count::Trait(trait_index) => write(Write::Add(trait_index, quantity)),
        Count::Stat(stat) => add_stat(&mut stat_gains[stat as usize]),
        Count::AllStats => {
            for stat in [STAT_STR, STAT_INT, STAT_WIS, STAT_DEX, STAT_CON] {
                add_stat(&mut stat_gains[stat as usize]);
            }
        }
        Count::RestoreExperience => write(Write::Set(BI_HASFIXEXP, 1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Previous inline Rust potion scan at d646e92c, with trait writes traced.
    fn donor(
        sval: i32,
        iqty: i32,
        v: &ItemValState,
        g: &mut [i16; 5],
        mut write: impl FnMut(Write),
    ) {
        if sval == v.sv_potion_healing {
            write(Write::Add(BI_AHEAL, iqty));
        } else if sval == v.sv_potion_star_healing {
            write(Write::Add(BI_AEZHEAL, iqty));
        } else if sval == v.sv_potion_life {
            write(Write::Add(BI_ALIFE, iqty));
        } else if sval == v.sv_potion_cure_critical {
            write(Write::Add(BI_ACCW, iqty));
        } else if sval == v.sv_potion_cure_serious {
            write(Write::Add(BI_ACSW, iqty));
        } else if sval == v.sv_potion_cure_light {
            write(Write::Add(BI_ACLW, iqty));
        } else if sval == v.sv_potion_cure_poison {
            write(Write::Add(BI_ACUREPOIS, iqty));
        } else if sval == v.sv_potion_resist_heat {
            write(Write::Add(BI_ARESHEAT, iqty));
        } else if sval == v.sv_potion_resist_cold {
            write(Write::Add(BI_ARESCOLD, iqty));
        } else if sval == v.sv_potion_resist_pois {
            write(Write::Add(BI_ARESPOIS, iqty));
        } else if sval == v.sv_potion_inc_str {
            g[STAT_STR as usize] = (i32::from(g[STAT_STR as usize]) + iqty) as i16;
        } else if sval == v.sv_potion_inc_int {
            g[STAT_INT as usize] = (i32::from(g[STAT_INT as usize]) + iqty) as i16;
        } else if sval == v.sv_potion_inc_wis {
            g[STAT_WIS as usize] = (i32::from(g[STAT_WIS as usize]) + iqty) as i16;
        } else if sval == v.sv_potion_inc_dex {
            g[STAT_DEX as usize] = (i32::from(g[STAT_DEX as usize]) + iqty) as i16;
        } else if sval == v.sv_potion_inc_con {
            g[STAT_CON as usize] = (i32::from(g[STAT_CON as usize]) + iqty) as i16;
        } else if sval == v.sv_potion_inc_all {
            for s in [STAT_STR, STAT_INT, STAT_WIS, STAT_DEX, STAT_CON] {
                g[s as usize] = (i32::from(g[s as usize]) + iqty) as i16;
            }
        } else if sval == v.sv_potion_restore_life {
            write(Write::Set(BI_HASFIXEXP, 1));
        } else if sval == v.sv_potion_speed {
            write(Write::Add(BI_ASPEED, iqty));
        }
    }

    fn trace(
        sval: i32,
        quantity: i32,
        kinds: &ItemValState,
        mut stats: [i16; 5],
        original: bool,
    ) -> ([i16; 5], Vec<Write>) {
        let mut writes = Vec::new();
        if original {
            donor(sval, quantity, kinds, &mut stats, |write| {
                writes.push(write)
            });
        } else {
            crate::track_r::inventory_potions(sval, quantity, kinds, &mut stats, |write| {
                writes.push(write)
            });
        }
        (stats, writes)
    }

    #[test]
    fn potion_scan_preserves_first_match_and_wrapping_stat_counts() {
        let kinds = ItemValState {
            sv_potion_healing: 2,
            sv_potion_inc_str: 2,
            sv_potion_inc_all: 3,
            sv_potion_restore_life: 4,
            ..ItemValState::default()
        };
        let stats = [i16::MAX, 1, 2, 3, 4];
        assert_eq!(
            trace(2, 5, &kinds, stats, false),
            (stats, vec![Write::Add(BI_AHEAL, 5)]),
        );
        assert_eq!(
            trace(3, 5, &kinds, stats, false),
            ([i16::MIN + 4, 6, 7, 8, 9], vec![]),
        );
        assert_eq!(
            trace(4, 5, &kinds, stats, false),
            (stats, vec![Write::Set(BI_HASFIXEXP, 1)]),
        );
    }

    #[test]
    fn potion_scan_matches_inline_donor_for_all_subtypes() {
        let kinds = ItemValState {
            sv_potion_healing: 1,
            sv_potion_star_healing: 2,
            sv_potion_life: 3,
            sv_potion_cure_critical: 4,
            sv_potion_cure_serious: 5,
            sv_potion_cure_light: 6,
            sv_potion_cure_poison: 7,
            sv_potion_resist_heat: 8,
            sv_potion_resist_cold: 9,
            sv_potion_resist_pois: 10,
            sv_potion_inc_str: 11,
            sv_potion_inc_int: 12,
            sv_potion_inc_wis: 13,
            sv_potion_inc_dex: 14,
            sv_potion_inc_con: 15,
            sv_potion_inc_all: 16,
            sv_potion_restore_life: 17,
            sv_potion_speed: 18,
            ..ItemValState::default()
        };
        let overlapping = ItemValState {
            sv_potion_cure_poison: 1,
            sv_potion_inc_con: 11,
            sv_potion_speed: 17,
            ..kinds
        };
        for kinds in [&kinds, &overlapping, &ItemValState::default()] {
            for sval in 0..=u8::MAX {
                for quantity in [0, 1, 5, 255] {
                    let stats = [i16::MAX, 1, 9, -4, i16::MIN];
                    assert_eq!(
                        trace(i32::from(sval), quantity, kinds, stats, false),
                        trace(i32::from(sval), quantity, kinds, stats, true),
                        "sval={sval} quantity={quantity}",
                    );
                }
            }
        }
    }
}
