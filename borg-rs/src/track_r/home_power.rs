//! Valuation of a home snapshot, including temporary store trials.

use crate::borg_home_notice::HomeState;
use crate::headers::list_stats_h::{STAT_CON, STAT_DEX, STAT_STR};

#[derive(Clone, Copy, Debug)]
pub(crate) struct HomeEquipment<'a> {
    pub counts: &'a HomeState,
    pub casting_bonus: Option<i16>,
}

fn spare(count: i16, first: i64, second: i64, extra: i64) -> i64 {
    match count {
        ..=0 => 0,
        1 => first,
        2.. => second + i64::from(count - 2) * extra,
    }
}

fn physical_stat(amount: i16, first_limit: i64) -> i64 {
    let amount = i64::from(amount);
    if amount < first_limit {
        return amount * 300;
    }
    let middle = (amount - first_limit).min(6);
    let late = (amount - first_limit - 6).max(0);
    first_limit * 300 + middle * 200 + late
}

fn casting_stat(amount: i16) -> i64 {
    match i64::from(amount) {
        amount @ ..=19 => amount * 400,
        amount @ 20..=25 => 8_000 + (amount - 20) * 300,
        // The donor drops the base at 26.
        amount => 3_800 + (amount - 26) * 5,
    }
}

fn excess(count: i16, cap: i64, weight: i64) -> i64 {
    (i64::from(count) - cap).max(0) * weight
}

impl HomeEquipment<'_> {
    pub(crate) fn score(self) -> i32 {
        let home = self.counts;
        let boons = [
            (home.num_LIGHT, 150, 170, 5),
            (home.num_slow_digest, 50, 70, 5),
            (home.num_regenerate, 75, 100, 10),
            (home.num_telepathy, 1_000, 1_500, 10),
            (home.num_see_inv, 800, 1_200, 10),
            (home.num_ffall, 10, 15, 1),
            (home.num_free_act, 1_000, 1_500, 10),
            (home.num_hold_life, 1_000, 1_500, 10),
            (home.num_resist_acid, 1_000, 1_500, 1),
            (home.num_immune_acid, 3_000, 5_000, 30),
            (home.num_resist_elec, 1_000, 1_500, 1),
            (home.num_immune_elec, 3_000, 5_000, 30),
            (home.num_resist_fire, 1_000, 1_500, 1),
            (home.num_immune_fire, 3_000, 5_000, 30),
            (home.num_resist_cold, 1_000, 1_500, 1),
            (home.num_immune_cold, 3_000, 5_000, 30),
            (home.num_resist_pois, 5_000, 9_000, 40),
            (home.num_resist_conf, 2_000, 8_000, 45),
            (home.num_resist_sound, 500, 700, 30),
            (home.num_resist_LIGHT, 100, 150, 1),
            (home.num_resist_dark, 100, 150, 1),
            (home.num_resist_chaos, 1_000, 1_500, 10),
            (home.num_resist_disen, 5_000, 7_000, 35),
            (home.num_resist_shard, 100, 150, 1),
            (home.num_resist_nexus, 200, 300, 2),
            (home.num_resist_blind, 500, 1_000, 5),
            (home.num_resist_neth, 3_000, 4_000, 45),
            (home.num_sustain_str, 200, 250, 1),
            (home.num_sustain_int, 200, 250, 1),
            (home.num_sustain_wis, 200, 250, 1),
            (home.num_sustain_con, 200, 250, 1),
            (home.num_sustain_dex, 200, 250, 1),
            (home.num_sustain_all, 1_000, 1_500, 1),
        ].into_iter().map(|(count, first, second, extra)| spare(count, first, second, extra)).sum::<i64>();
        let stats = physical_stat(home.home_stat_add[STAT_STR as usize], 9)
            + physical_stat(home.home_stat_add[STAT_DEX as usize], 9)
            + physical_stat(home.home_stat_add[STAT_CON as usize], 15)
            + self.casting_bonus.map_or(0, casting_stat);

        let weapon_limit = if home.num_weapons > 5 { (5, 2_000) } else { (1, 100) };
        let ring_limit = if home.num_rings > 6 { (6, 4_000) } else { (4, 2_000) };
        let duplicates = excess(home.num_weapons, weapon_limit.0, weapon_limit.1)
            + excess(home.num_rings, ring_limit.0, ring_limit.1)
            + excess(home.num_bow, 2, 1_000)
            + excess(home.num_neck, 3, 1_500)
            + excess(home.num_armor, 6, 1_000)
            + excess(home.num_cloaks, 3, 1_000)
            + excess(home.num_shields, 3, 1_000)
            + excess(home.num_hats, 4, 1_000)
            + excess(home.num_gloves, 3, 1_000)
            + excess(home.num_boots, 3, 1_000)
            + i64::from(home.num_duplicate_items) * 50_000;
        (boons + stats + i64::from(home.home_damage) - duplicates
            - i64::from(home.num_edged_weapon) * 50
            - i64::from(home.num_bad_gloves) * 3_000) as i32
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct HomeStackLimits {
    pub food: i32,
    pub scroll: i32,
    pub potion: i32,
    pub staff: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct HomeInventory<'a> {
    pub counts: &'a HomeState,
    pub limits: HomeStackLimits,
    pub warrior: bool,
    pub level: i32,
    pub max_level: i32,
    pub max_depth: i32,
    pub max_mana: i32,
    pub identify: i32,
}

fn stack(count: i16, limit: i32, initial: i64, step: i64) -> i64 {
    let count = i64::from(i32::from(count).min(limit).max(0));
    count * initial - (count * (count - 1) / 2) * step
}

impl HomeInventory<'_> {
    pub(crate) fn score(self) -> i32 {
        let home = self.counts;
        let limits = self.limits;
        let mut score = stack(home.num_ident, limits.scroll, 2_000, 10)
            + stack(home.num_pfe, limits.scroll, 500, 10)
            + stack(home.num_glyph, limits.scroll, 500, 10)
            + stack(home.num_genocide, limits.scroll.wrapping_mul(2), 500, 10)
            + stack(home.num_mass_genocide, limits.scroll.wrapping_mul(2), 500, 0)
            + stack(home.num_recharge, limits.scroll, 500, 10);

        if self.max_level < 10 {
            score += stack(home.num_food, limits.food, 8_000, 10)
                + stack(home.num_phase, limits.scroll, 5_000, 0);
        }
        if self.level < 45 {
            score += stack(home.num_enchant_to_a, limits.scroll, 500, 10)
                + stack(home.num_enchant_to_h, limits.scroll, 500, 10)
                + stack(home.num_enchant_to_d, limits.scroll, 500, 10);
        }
        if self.warrior && (21..80).contains(&self.max_depth) {
            // The cold loop starts at the end of the heat loop.
            score += stack(home.num_pot_rheat.max(home.num_pot_rcold), limits.potion, 100, 10);
        }

        score += stack(home.num_recall, 5, 100, 0)
            + stack(home.num_escape, 85, 2_000, 10)
            + stack(home.num_teleport, 85, 5_000, 0)
            - excess(home.num_tele_staves, i64::from(limits.staff), 50_000);

        if self.max_mana > 1 {
            score += stack(home.num_mana, limits.potion, 6_000, 8);
        }
        if self.level == 1 {
            score += stack(home.num_heal, 10, -5_000, 0);
        }
        score += stack(home.num_cure_critical, limits.potion, 1_500, 10)
            + stack(home.num_heal, 90, 3_000, 0)
            + stack(home.num_ezheal, 198, 8_000, 0)
            + stack(home.num_life, 198, 9_000, 0);
        if self.level > 35 {
            score += stack(home.num_cure_serious, 90, -1_500, -10);
        }

        score += match self.level {
            50 if home.num_fix_exp != 0 => -7_500,
            36..=49 => stack(home.num_fix_exp, 70, 1_000, 10),
            ..=35 => stack(home.num_fix_exp, 5, 1_000, 10),
            _ => 0,
        };
        if self.level < 15 {
            score += home.num_book.iter().map(|count| stack(*count, 5, 5_000, 10)).sum::<i64>();
        }
        score += i64::from(home.num_artifact) * 500 + i64::from(home.num_ego) * 5_000;
        if home.home_un_id != 0 {
            score += i64::from(i32::from(home.home_un_id).wrapping_sub(self.identify)) * 1_005;
        }
        score as i32
    }
}
