//! Blessing and speed decisions made during combat defence.

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TimedSpeed {
    pub(crate) fast: bool,
    pub(crate) sprint: bool,
    pub(crate) terror: bool,
    pub(crate) slow: bool,
    pub(crate) stone_skin: bool,
}

impl TimedSpeed {
    pub(crate) fn bonus(self) -> i32 {
        10 * i32::from(self.fast || self.sprint)
            + 10 * i32::from(self.terror)
            - 10 * i32::from(self.slow)
            - 5 * i32::from(self.stone_skin)
    }

    pub(crate) fn already_fast(self, patched_v17: bool) -> bool {
        self.fast || (patched_v17 && self.sprint)
    }
}

#[cfg(test)]
#[test]
fn overlapping_speed_effects_count_haste_and_sprint_once() {
    let speed = TimedSpeed { fast: true, sprint: true, terror: true, slow: true, stone_skin: true };
    assert_eq!(speed.bonus(), 5);
    let sprinting = TimedSpeed { sprint: true, ..TimedSpeed::default() };
    assert!(sprinting.already_fast(true));
    assert!(!sprinting.already_fast(false));
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Blessing {
    pub danger: i32,
    pub avoidance: i32,
    pub level: i32,
    pub nearby_monster: bool,
}

impl Blessing {
    pub(crate) fn worthwhile(self) -> bool {
        self.nearby_monster
            && self.danger > 0
            && self.danger < self.avoidance / 2
            && (self.level <= 15 || self.danger > self.avoidance / 12)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpeedProjection {
    pub danger: i32,
    pub scary_monster: bool,
    pub renewable_speed: bool,
    pub summoner: bool,
    pub unique: i32,
    pub depth: i32,
    pub named_unique: bool,
}

impl SpeedProjection {
    pub(crate) fn adjusted(self) -> i32 {
        let mut danger = self.danger;
        if self.scary_monster {
            danger = danger * 3 / 10;
        }
        if self.unique != 0 {
            if self.renewable_speed {
                danger = danger * 7 / 10;
            }
            if self.summoner {
                danger = danger * 7 / 10;
            }
            if self.depth == 99 && self.unique >= 10 {
                danger = danger * 6 / 10;
            }
            if self.named_unique {
                danger = danger * 6 / 10;
            }
            if self.depth == 100 && self.unique >= 10 {
                danger = danger * 5 / 10;
            }
        } else if self.depth >= 97 && !self.renewable_speed {
            return 9999;
        }
        danger
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpeedUse {
    pub before: i32,
    pub after: i32,
    pub avoidance: i32,
    pub unique: bool,
    pub renewable_speed: bool,
}

impl SpeedUse {
    pub(crate) fn worthwhile(self) -> bool {
        if self.before <= self.after {
            return false;
        }
        let danger_limit = |common_divisor| {
            if self.unique {
                self.avoidance * 2 / 3
            } else {
                self.avoidance / common_divisor
            }
        };
        (self.renewable_speed && self.before > self.avoidance / 5 && self.after <= danger_limit(2))
            || (self.before > self.avoidance / 7 && self.after <= danger_limit(3))
    }
}
