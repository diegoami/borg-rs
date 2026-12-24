//! Pack inventory contributions from rods, wands, and staves.
//! See `angband/src/borg/borg-trait.c:2450-2548`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::{
    BI_ADETDOOR, BI_ADETEVIL, BI_ADETTRAP, BI_AESCAPE, BI_AHEAL, BI_ALITE, BI_AMAGICMAP, BI_AROD1,
    BI_AROD2, BI_ASPEED, BI_ASTFDEST, BI_ASTFMAGI, BI_ATPORTOTHER, BI_GOOD_S_CHG, BI_GOOD_W_CHG,
    BI_RECALL,
};
use crate::borg_item_val::ItemValState;

/// The rod svals `borg_notice_inventory` compares (copied, so the state
/// can be borrowed mutably for `borg_activate_failure` in between).
pub(crate) struct RodSvals {
    recall: i32,
    detection: i32,
    illumination: i32,
    speed: i32,
    tele_other: i32,
    mapping: i32,
    healing: i32,
    light: i32,
    fire_bolt: i32,
    elec_bolt: i32,
    cold_bolt: i32,
    acid_bolt: i32,
    drain_life: i32,
    fire_ball: i32,
    elec_ball: i32,
    cold_ball: i32,
    acid_ball: i32,
}

pub(crate) fn rod_svals(v: &ItemValState) -> RodSvals {
    RodSvals {
        recall: v.sv_rod_recall,
        detection: v.sv_rod_detection,
        illumination: v.sv_rod_illumination,
        speed: v.sv_rod_speed,
        tele_other: v.sv_rod_teleport_other,
        mapping: v.sv_rod_mapping,
        healing: v.sv_rod_healing,
        light: v.sv_rod_light,
        fire_bolt: v.sv_rod_fire_bolt,
        elec_bolt: v.sv_rod_elec_bolt,
        cold_bolt: v.sv_rod_cold_bolt,
        acid_bolt: v.sv_rod_acid_bolt,
        drain_life: v.sv_rod_drain_life,
        fire_ball: v.sv_rod_fire_ball,
        elec_ball: v.sv_rod_elec_ball,
        cold_ball: v.sv_rod_cold_ball,
        acid_ball: v.sv_rod_acid_ball,
    }
}

// Copy subtype IDs before a device failure query needs mutable Borg state.
pub(crate) struct StaffSvals {
    teleportation: i32,
    speed: i32,
    healing: i32,
    magi: i32,
    destruction: i32,
    power: i32,
    holiness: i32,
}

pub(crate) fn staff_svals(v: &ItemValState) -> StaffSvals {
    StaffSvals {
        teleportation: v.sv_staff_teleportation,
        speed: v.sv_staff_speed,
        healing: v.sv_staff_healing,
        magi: v.sv_staff_the_magi,
        destruction: v.sv_staff_destruction,
        power: v.sv_staff_power,
        holiness: v.sv_staff_holiness,
    }
}

pub(super) fn rods<S>(
    state: &mut S,
    v: &RodSvals,
    sval: i32,
    iqty: i32,
    failure: impl FnOnce(&mut S) -> i32,
    mut write: impl FnMut(&mut S, Write),
) {
    if sval == v.recall {
        /* Don't count on it if I suck at activations */
        let n = if failure(state) < 500 {
            iqty * 100
        } else {
            iqty
        };
        write(state, Write::Add(BI_RECALL, n));
    } else if sval == v.detection {
        write(state, Write::Add(BI_ADETTRAP, iqty * 100));
        write(state, Write::Add(BI_ADETDOOR, iqty * 100));
        write(state, Write::Add(BI_ADETEVIL, iqty * 100));
    } else if sval == v.illumination {
        write(state, Write::Add(BI_ALITE, iqty * 100));
    } else if sval == v.speed {
        /* Don't count on it if I suck at activations */
        let n = if failure(state) < 500 {
            iqty * 100
        } else {
            iqty
        };
        write(state, Write::Add(BI_ASPEED, n));
    } else if sval == v.tele_other {
        /* Counted like a wand of teleport other */
        write(state, Write::Add(BI_ATPORTOTHER, iqty));
    } else if sval == v.mapping {
        write(state, Write::Add(BI_AMAGICMAP, iqty * 100));
    } else if sval == v.healing {
        /* only +2 per rod because of long charge time. */
        /* Don't count on it if I suck at activations */
        let n = if failure(state) < 500 {
            iqty * 3
        } else {
            iqty + 1
        };
        write(state, Write::Add(BI_AHEAL, n));
    } else if sval == v.light
        || sval == v.fire_bolt
        || sval == v.elec_bolt
        || sval == v.cold_bolt
        || sval == v.acid_bolt
    {
        write(state, Write::Add(BI_AROD1, iqty));
    } else if sval == v.drain_life
        || sval == v.fire_ball
        || sval == v.elec_ball
        || sval == v.cold_ball
        || sval == v.acid_ball
    {
        write(state, Write::Add(BI_AROD2, iqty));
    }
}

pub(super) fn wands<S>(
    state: &mut S,
    v: &ItemValState,
    sval: i32,
    charges: i32,
    mut max_depth: impl FnMut(&S) -> i32,
    mut write: impl FnMut(&mut S, Write),
) {
    if sval == v.sv_wand_teleport_away {
        write(state, Write::Add(BI_ATPORTOTHER, charges));
    }

    if sval == v.sv_wand_stinking_cloud && max_depth(state) < 30 {
        write(state, Write::Add(BI_GOOD_W_CHG, charges));
    }

    if sval == v.sv_wand_magic_missile && max_depth(state) < 30 {
        write(state, Write::Add(BI_GOOD_W_CHG, charges));
    }

    if sval == v.sv_wand_annihilation {
        write(state, Write::Add(BI_GOOD_W_CHG, charges));
    }
}

pub(super) fn staves<S>(
    state: &mut S,
    v: &StaffSvals,
    sval: i32,
    iqty: i32,
    charges: i32,
    failure: impl FnOnce(&mut S) -> i32,
    mut write: impl FnMut(&mut S, Write),
) {
    if sval == v.teleportation {
        write(state, Write::Add(BI_AESCAPE, iqty));
        if failure(state) < 500 {
            write(state, Write::Add(BI_AESCAPE, charges));
        }
    } else {
        if sval == v.speed {
            write(state, Write::Add(BI_ASPEED, charges));
        } else if sval == v.healing {
            write(state, Write::Add(BI_AHEAL, charges));
        } else if sval == v.magi {
            write(state, Write::Add(BI_ASTFMAGI, charges));
        } else if sval == v.destruction {
            write(state, Write::Add(BI_ASTFDEST, charges));
        } else if sval == v.power {
            write(state, Write::Add(BI_GOOD_S_CHG, iqty));
        } else if sval == v.holiness {
            write(state, Write::Add(BI_GOOD_S_CHG, iqty));
            write(state, Write::Add(BI_AHEAL, charges));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rod_failure_boundary_preserves_recall_speed_and_healing_weights() {
        let kinds = rod_svals(&ItemValState {
            sv_rod_recall: 1,
            sv_rod_speed: 2,
            sv_rod_healing: 3,
            ..ItemValState::default()
        });
        for (sval, counter, below, at) in [
            (1, BI_RECALL, 400, 4),
            (2, BI_ASPEED, 400, 4),
            (3, BI_AHEAL, 12, 5),
        ] {
            for (failure, amount) in [(499, below), (500, at)] {
                let mut writes = Vec::new();
                rods(&mut writes, &kinds, sval, 4, |_| failure, Vec::push);
                assert_eq!(writes, [Write::Add(counter, amount)]);
            }
        }
        let mut writes = Vec::new();
        rods(
            &mut writes,
            &kinds,
            0,
            4,
            |_| panic!("detection needs no failure query"),
            Vec::push,
        );
        assert_eq!(
            writes,
            [
                Write::Add(BI_ADETTRAP, 400),
                Write::Add(BI_ADETDOOR, 400),
                Write::Add(BI_ADETEVIL, 400),
            ]
        );
    }

    #[test]
    fn overlapping_wands_contribute_independently_at_the_depth_boundary() {
        let kinds = ItemValState {
            sv_wand_teleport_away: 7,
            sv_wand_stinking_cloud: 7,
            sv_wand_magic_missile: 7,
            sv_wand_annihilation: 7,
            ..ItemValState::default()
        };
        for (depth, expected) in [(29, 3), (30, 1)] {
            let mut writes = Vec::new();
            wands(&mut writes, &kinds, 7, 5, |_| depth, Vec::push);
            let mut wanted = vec![Write::Add(BI_ATPORTOTHER, 5)];
            wanted.extend(vec![Write::Add(BI_GOOD_W_CHG, 5); expected]);
            assert_eq!(writes, wanted);
        }
    }

    #[test]
    fn teleport_staff_counts_the_stack_before_querying_failure() {
        let kinds = staff_svals(&ItemValState {
            sv_staff_teleportation: 7,
            sv_staff_holiness: 8,
            ..ItemValState::default()
        });
        for failure in [499, 500] {
            let mut writes = Vec::new();
            staves(
                &mut writes,
                &kinds,
                7,
                2,
                5,
                |writes| {
                    assert_eq!(*writes, [Write::Add(BI_AESCAPE, 2)]);
                    failure
                },
                Vec::push,
            );
            let mut wanted = vec![Write::Add(BI_AESCAPE, 2)];
            if failure < 500 {
                wanted.push(Write::Add(BI_AESCAPE, 5));
            }
            assert_eq!(writes, wanted);
        }
        let mut writes = Vec::new();
        staves(
            &mut writes,
            &kinds,
            8,
            2,
            5,
            |_| panic!("holiness needs no failure query"),
            Vec::push,
        );
        assert_eq!(
            writes,
            [Write::Add(BI_GOOD_S_CHG, 2), Write::Add(BI_AHEAL, 5)]
        );
    }
}
