//! Final oil ammunition and supply adjustments in the inventory notice.

use super::minimum::CLASS_NECROMANCER;

pub(crate) fn oil_ammo(flasks: i32, level: i32) -> Option<i32> {
    (flasks != 0 && level < 15).then_some(flasks.min(15))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Needs {
    pub(crate) no_fuel_flag: bool,
    pub(crate) class: i32,
    pub(crate) current_stats: [i32; 5],
    pub(crate) experience_drained: bool,
    pub(crate) food: i32,
    pub(crate) high_calorie_food: i32,
    pub(crate) low_calorie_food: i32,
    pub(crate) remove_hunger: i32,
    pub(crate) weak: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Adjustments {
    pub(crate) fuel_bonus: Option<i32>,
    pub(crate) need_stat_gain: [bool; 5],
    pub(crate) has_experience_repair: bool,
    pub(crate) food: i32,
}

pub(crate) fn supply_needs(input: Needs) -> Adjustments {
    let mut food = input.food + input.high_calorie_food;
    food += input.low_calorie_food;
    if food == 0 {
        food = input.remove_hunger;
    }
    if input.weak && food >= 1000 {
        food -= 1000;
    }

    Adjustments {
        fuel_bonus: (input.no_fuel_flag || input.class == CLASS_NECROMANCER).then_some(1000),
        need_stat_gain: input.current_stats.map(|stat| stat < 18 + 100),
        has_experience_repair: !input.experience_drained,
        food,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn donor_oil(flasks: i32, level: i32) -> Option<i32> {
        if flasks != 0 && level < 15 {
            Some(if flasks < 15 { flasks } else { 15 })
        } else {
            None
        }
    }

    fn donor_needs(input: Needs) -> Adjustments {
        let [str, int, wis, dex, con] = input.current_stats;
        let mut result = Adjustments {
            fuel_bonus: None,
            need_stat_gain: [false; 5],
            has_experience_repair: false,
            food: input.food,
        };

        if input.no_fuel_flag || input.class == CLASS_NECROMANCER {
            result.fuel_bonus = Some(1000);
        }
        if str < 18 + 100 {
            result.need_stat_gain[0] = true;
        }
        if int < 18 + 100 {
            result.need_stat_gain[1] = true;
        }
        if wis < 18 + 100 {
            result.need_stat_gain[2] = true;
        }
        if dex < 18 + 100 {
            result.need_stat_gain[3] = true;
        }
        if con < 18 + 100 {
            result.need_stat_gain[4] = true;
        }
        if !input.experience_drained {
            result.has_experience_repair = true;
        }
        result.food += input.high_calorie_food;
        result.food += input.low_calorie_food;
        if result.food == 0 {
            result.food = input.remove_hunger;
        }
        if input.weak && result.food >= 1000 {
            result.food -= 1000;
        }
        result
    }

    #[test]
    fn inventory_oil_ammo_matches_the_inline_donor() {
        for level in [1, 14, 15, 16] {
            for flasks in [-1, 0, 1, 14, 15, 16, 99] {
                assert_eq!(oil_ammo(flasks, level), donor_oil(flasks, level));
            }
        }
    }

    #[test]
    fn inventory_needs_match_the_inline_donor() {
        for mask in 0..32 {
            for mode in 0..16 {
                for (food, high_calorie_food, low_calorie_food, remove_hunger) in [
                    (0, 0, 0, 0),
                    (0, 0, 0, 7),
                    (0, 2, 3, 7),
                    (0, 0, 0, 1000),
                    (997, 1, 1, 7),
                    (997, 1, 2, 7),
                    (998, 1, 2, 7),
                    (2000, 2, 0, 7),
                ] {
                    let input = Needs {
                        no_fuel_flag: mode & 1 != 0,
                        class: if mode & 2 != 0 { CLASS_NECROMANCER } else { 0 },
                        experience_drained: mode & 4 != 0,
                        weak: mode & 8 != 0,
                        current_stats: std::array::from_fn(|i| {
                            if mask & (1 << i) != 0 {
                                117
                            } else {
                                118
                            }
                        }),
                        food,
                        high_calorie_food,
                        low_calorie_food,
                        remove_hunger,
                    };
                    assert_eq!(supply_needs(input), donor_needs(input), "{input:?}");
                }
            }
        }
    }
}
