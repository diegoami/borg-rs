//! Blessing and speed decisions made during combat defence.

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
