//! The closing adjustments of the equipment notice (R10.1): class and level
//! skill bonuses, the stealth and digging limits, the Resist Fear grant, the
//! fear penalty and the priest weapon adjustment.

/// The trait values this step reads and writes. They are not all skills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Traits {
    pub(crate) stealth: i32,
    pub(crate) disarm_phys: i32,
    pub(crate) disarm_magic: i32,
    pub(crate) device: i32,
    pub(crate) save: i32,
    pub(crate) search: i32,
    pub(crate) melee: i32,
    pub(crate) bow: i32,
    pub(crate) throw: i32,
    pub(crate) dig: i32,
    pub(crate) to_hit: i32,
    pub(crate) to_dam: i32,
    pub(crate) armor: i32,
    pub(crate) resist_fear: i32,
}

/// The class skills scaled by the maximum level, one value per skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ClassSkills {
    pub(crate) disarm_phys: i32,
    pub(crate) disarm_magic: i32,
    pub(crate) device: i32,
    pub(crate) save: i32,
    pub(crate) stealth: i32,
    pub(crate) search: i32,
    pub(crate) melee: i32,
    pub(crate) bow: i32,
    pub(crate) throw: i32,
}

/// The stat-table bonuses, already looked up by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StatBonuses {
    pub(crate) dex_disarm: i32,
    pub(crate) int_disarm: i32,
    pub(crate) int_device: i32,
    pub(crate) wis_save: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Closeout {
    pub(crate) current: Traits,
    pub(crate) level: ClassSkills,
    pub(crate) stats: StatBonuses,
    /// The current level (`BI_CLEVEL`), which gates the Resist Fear grant. The
    /// class skills are scaled by the maximum level instead (`level_skill`).
    pub(crate) character_level: i32,
    /// The race or class grants Resist Fear at level 30 (high-level warriors).
    pub(crate) bravery_at_30: bool,
    /// Afraid from a spell or effect, or cursed with fear.
    pub(crate) afraid: bool,
    /// A priest (`PF_BLESS_WEAPON`) wielding a hafted or blessed weapon. The
    /// donor then adds 2 to hit and damage. Its C comment, "non-blessed edged
    /// weapons", describes the opposite of the condition the code tests.
    pub(crate) priest_weapon_adjustment: bool,
}

impl Closeout {
    pub(crate) fn apply(self) -> Traits {
        let mut s = self.current;

        /* Reward high level warriors with Resist Fear */
        if self.bravery_at_30 && self.character_level >= 30 {
            s.resist_fear = 1;
        }

        /* Stealth bonus of one, then the stat bonuses */
        s.stealth += 1;
        s.disarm_phys += self.stats.dex_disarm;
        s.disarm_magic += self.stats.int_disarm;
        s.device += self.stats.int_device;
        s.save += self.stats.wis_save;

        /* Level bonuses by class */
        s.disarm_phys += self.level.disarm_phys;
        s.disarm_magic += self.level.disarm_magic;
        s.device += self.level.device;
        s.save += self.level.save;
        s.stealth += self.level.stealth;
        s.search += self.level.search;
        s.melee += self.level.melee;
        s.bow += self.level.bow;
        s.throw += self.level.throw;

        /* Limits */
        s.stealth = s.stealth.clamp(0, 30);
        if s.dig < 1 {
            s.dig = 1;
        }

        /* Fear from a spell, an effect or a flag */
        if self.afraid {
            s.to_hit -= 20;
            s.armor += 8;
            s.device = s.device * 95 / 100;
        }

        /* Priest weapon adjustment, as the donor applies it */
        if self.priest_weapon_adjustment {
            s.to_hit += 2;
            s.to_dam += 2;
        }

        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZERO: Traits = Traits {
        stealth: 0,
        disarm_phys: 0,
        disarm_magic: 0,
        device: 0,
        save: 0,
        search: 0,
        melee: 0,
        bow: 0,
        throw: 0,
        dig: 0,
        to_hit: 0,
        to_dam: 0,
        armor: 0,
        resist_fear: 0,
    };
    const NO_LEVEL: ClassSkills = ClassSkills {
        disarm_phys: 0,
        disarm_magic: 0,
        device: 0,
        save: 0,
        stealth: 0,
        search: 0,
        melee: 0,
        bow: 0,
        throw: 0,
    };
    const NO_STATS: StatBonuses =
        StatBonuses { dex_disarm: 0, int_disarm: 0, int_device: 0, wis_save: 0 };

    fn base() -> Closeout {
        Closeout {
            current: ZERO,
            level: NO_LEVEL,
            stats: NO_STATS,
            character_level: 1,
            bravery_at_30: false,
            afraid: false,
            priest_weapon_adjustment: false,
        }
    }

    /// The block as it was written before R10.1, on a plain array.
    fn original(f: Closeout) -> Traits {
        let mut t = [
            f.current.stealth,      // 0
            f.current.disarm_phys,  // 1
            f.current.disarm_magic, // 2
            f.current.device,       // 3
            f.current.save,         // 4
            f.current.search,       // 5
            f.current.melee,        // 6
            f.current.bow,          // 7
            f.current.throw,        // 8
            f.current.dig,          // 9
            f.current.to_hit,       // 10
            f.current.to_dam,       // 11
            f.current.armor,        // 12
            f.current.resist_fear,  // 13
        ];
        if f.bravery_at_30 && f.character_level >= 30 {
            t[13] = 1;
        }
        t[0] += 1;
        t[1] += f.stats.dex_disarm;
        t[2] += f.stats.int_disarm;
        t[3] += f.stats.int_device;
        t[4] += f.stats.wis_save;
        t[1] += f.level.disarm_phys;
        t[2] += f.level.disarm_magic;
        t[3] += f.level.device;
        t[4] += f.level.save;
        t[0] += f.level.stealth;
        t[5] += f.level.search;
        t[6] += f.level.melee;
        t[7] += f.level.bow;
        t[8] += f.level.throw;
        t[0] = t[0].clamp(0, 30);
        if t[9] < 1 {
            t[9] = 1;
        }
        if f.afraid {
            t[10] -= 20;
            t[12] += 8;
            t[3] = t[3] * 95 / 100;
        }
        if f.priest_weapon_adjustment {
            t[10] += 2;
            t[11] += 2;
        }
        Traits {
            stealth: t[0],
            disarm_phys: t[1],
            disarm_magic: t[2],
            device: t[3],
            save: t[4],
            search: t[5],
            melee: t[6],
            bow: t[7],
            throw: t[8],
            dig: t[9],
            to_hit: t[10],
            to_dam: t[11],
            armor: t[12],
            resist_fear: t[13],
        }
    }

    #[test]
    fn stealth_gets_one_and_is_limited_to_zero_through_thirty() {
        assert_eq!(base().apply().stealth, 1);
        let mut low = base();
        low.current.stealth = -9;
        assert_eq!(low.apply().stealth, 0);
        let mut high = base();
        high.current.stealth = 40;
        high.level.stealth = 5;
        assert_eq!(high.apply().stealth, 30);
    }

    #[test]
    fn digging_has_a_floor_of_one() {
        assert_eq!(base().apply().dig, 1);
        let mut f = base();
        f.current.dig = -4;
        assert_eq!(f.apply().dig, 1);
        f.current.dig = 7;
        assert_eq!(f.apply().dig, 7);
    }

    #[test]
    fn resist_fear_needs_the_flag_and_level_thirty() {
        let mut f = base();
        f.bravery_at_30 = true;
        f.character_level = 29;
        assert_eq!(f.apply().resist_fear, 0);
        f.character_level = 30;
        assert_eq!(f.apply().resist_fear, 1);
        f.bravery_at_30 = false;
        assert_eq!(f.apply().resist_fear, 0);
        f.current.resist_fear = 1;
        assert_eq!(f.apply().resist_fear, 1, "an existing value is kept");
    }

    #[test]
    fn fear_cuts_the_device_skill_after_the_bonuses_and_truncates() {
        let mut f = base();
        f.afraid = true;
        f.current.device = 30;
        f.stats.int_device = 2;
        f.level.device = 1;
        let out = f.apply();
        assert_eq!(out.device, 33 * 95 / 100);
        assert_eq!(out.device, 31);
        assert_eq!(out.to_hit, -20);
        assert_eq!(out.armor, 8);
        f.current.device = -10;
        assert_eq!(f.apply().device, (-10 + 2 + 1) * 95 / 100, "truncates toward zero");
    }

    #[test]
    fn the_priest_adjustment_adds_two_to_hit_and_damage() {
        let mut f = base();
        f.priest_weapon_adjustment = true;
        let out = f.apply();
        assert_eq!((out.to_hit, out.to_dam), (2, 2));
        f.afraid = true;
        let out = f.apply();
        assert_eq!((out.to_hit, out.to_dam), (-18, 2));
    }

    #[test]
    fn matches_the_original_arithmetic_on_many_inputs() {
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut next = move |range: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (2 * range as u64 + 1)) as i32 - range
        };
        for _ in 0..20_000 {
            let f = Closeout {
                current: Traits {
                    stealth: next(40),
                    disarm_phys: next(80),
                    disarm_magic: next(80),
                    device: next(120),
                    save: next(80),
                    search: next(60),
                    melee: next(200),
                    bow: next(200),
                    throw: next(200),
                    dig: next(60),
                    to_hit: next(60),
                    to_dam: next(60),
                    armor: next(100),
                    resist_fear: next(1).abs(),
                },
                level: ClassSkills {
                    disarm_phys: next(40),
                    disarm_magic: next(40),
                    device: next(40),
                    save: next(40),
                    stealth: next(10),
                    search: next(20),
                    melee: next(90),
                    bow: next(90),
                    throw: next(90),
                },
                stats: StatBonuses {
                    dex_disarm: next(20),
                    int_disarm: next(20),
                    int_device: next(20),
                    wis_save: next(20),
                },
                character_level: next(30).abs() + 1,
                bravery_at_30: next(1) > 0,
                afraid: next(1) > 0,
                priest_weapon_adjustment: next(1) < 0,
            };
            assert_eq!(f.apply(), original(f), "{f:?}");
        }
    }
}
