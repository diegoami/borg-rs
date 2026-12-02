//! Decisions shared by the make-space and overweight disposal paths.

#[derive(Clone, Copy, Debug)]
pub(crate) enum DisposalPath {
    Space,
    Overweight,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DisposalCheck {
    BlockedTown { town_plan: bool },
    MakeSpace { full: bool, on_floor: bool },
    CheckSpaceDanger { danger: i32, hp: i32 },
    CheckSpaceDangerAgain { hp: i32, max_hp: i32 },
    ExcessSpaceDanger { danger: i32, hp: i32 },
    OverweightDanger { danger: i32, hp: i32 },
    Overweight { depth: i32, speed: i32 },
    KeepProtected { desperate: bool },
    ConsumeFood { full: bool },
    ConsumeStat { stat: PotionStat, current: i32, class: PotionClass },
    KeepSpaceSupply {
        guaranteed: bool, restore_mana: bool, mana: i32,
        teleport_level: bool, escape_scrolls: i32,
        healing_rod: bool, mapping_rod: bool, quantity: u8,
        teleport_wand: bool, teleports: i32, warrior: bool, light_rod: bool, light: i32,
    },
    KeepFood { food: bool, supply: i32 },
    KeepOverweightRod { light_rod: bool, healing_rod: bool, light: i32 },
    SpaceRank { found: bool, after: i32, best: i32, weight: i32, best_weight: i32 },
    OverweightRank { after: i32, best: i32 },
    AcceptOverweight { found: bool, best: i32, baseline: i32 },
    RetrySpace { desperate: bool },
}

impl DisposalCheck {
    pub(crate) fn applies(self) -> bool {
        use DisposalCheck::*;
        match self {
            BlockedTown { town_plan } => town_plan,
            MakeSpace { full, on_floor } => full && on_floor,
            CheckSpaceDanger { danger, hp } => danger > hp / 10,
            CheckSpaceDangerAgain { hp, max_hp } => hp == max_hp,
            ExcessSpaceDanger { danger, hp } => danger > hp.wrapping_mul(2) / 3,
            OverweightDanger { danger, hp } => danger > hp / 20,
            Overweight { depth, speed } => depth != 0 && speed < 110,
            KeepProtected { desperate } => !desperate,
            ConsumeFood { full } => !full,
            ConsumeStat { stat, current, class } => {
                current < 118 && match stat {
                    PotionStat::Strength => matches!(class, PotionClass::Priest | PotionClass::Other),
                    PotionStat::Intelligence => matches!(class, PotionClass::Mage | PotionClass::Necromancer),
                    PotionStat::Wisdom => matches!(class, PotionClass::Priest | PotionClass::Druid),
                    PotionStat::Dexterity => matches!(class, PotionClass::Other),
                    PotionStat::Constitution => true,
                }
            }
            KeepSpaceSupply {
                guaranteed, restore_mana, mana, teleport_level, escape_scrolls,
                healing_rod, mapping_rod, quantity, teleport_wand, teleports, warrior, light_rod, light,
            } => {
                guaranteed || (restore_mana && mana > 0) || (teleport_level && escape_scrolls < 1000)
                    || (quantity <= 5 && (healing_rod || (mapping_rod && warrior)))
                    || (teleport_wand && warrior && teleports <= 8) || (light_rod && light <= 0)
            }
            KeepFood { food, supply } => food && supply < 5,
            KeepOverweightRod { light_rod, healing_rod, light } => healing_rod || (light_rod && light <= 0),
            SpaceRank { found, after, best, weight, best_weight } => {
                match after.cmp(&best) {
                    std::cmp::Ordering::Less => !found,
                    std::cmp::Ordering::Equal => weight >= best_weight,
                    std::cmp::Ordering::Greater => true,
                }
            }
            OverweightRank { after, best } => after >= best,
            AcceptOverweight { found, best, baseline } => found && best >= baseline,
            RetrySpace { desperate } => !desperate,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DisposalValue {
    Greed { gold: i32, level: i32, speed: i32 },
    AdjustWeight { power: i32, value: i32, weight: i32, greed: i32 },
    AdjustSpace { power: i32, value: i32, town_without_food: bool },
    SpaceBoost { value: i32, stat: bool, ammo: bool, missiles: i32, depth: i32 },
    SpaceReserve(ReserveReason),
    UnknownDepth { depth: i32, kind: KnowledgeKind, value: i32 },
    UnidentifiedValue { value: i32, kind: KnowledgeKind },
    StackPrice { quantity: u8, unit: i32, pricing: StackPricing },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReserveReason {
    BootsOrWeapon,
    Runes,
    DesperatePass,
    RandomEgo,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PotionStat {
    Strength,
    Intelligence,
    Wisdom,
    Dexterity,
    Constitution,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PotionClass {
    Mage,
    Druid,
    Priest,
    Necromancer,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum StackPricing {
    Standard,
    Ring,
    Gear,
    Cloak { random_ego: bool },
    Rod { reserve: bool },
    Staff { always: bool, strong: bool, strong_charges: i32, destroys: bool, destruction_charges: i32 },
    Wand { reserve: bool },
    Scroll { reserve: bool },
    Potion { reserve: bool },
    Other,
}

impl StackPricing {
    fn unit_and_multiplier(self, unit: i32) -> (i32, i32) {
        use StackPricing::*;
        match self {
            Standard | Cloak { random_ego: false } | Rod { reserve: false } => (unit, 1),
            Ring => (unit, 10),
            Gear => (unit, 5),
            Cloak { random_ego: true } | Rod { reserve: true } | Wand { reserve: true }
            | Potion { reserve: true } => (300_000, 1),
            Staff { always, strong, strong_charges, destroys, destruction_charges } => {
                let reserve = always || (strong && strong_charges < 2) || (destroys && destruction_charges < 2);
                (if reserve { 300_000 } else { unit / 2 }, 1)
            }
            Wand { reserve: false } => (unit / 2, 1),
            Scroll { reserve: true } => (30_000, 1),
            Scroll { reserve: false } | Potion { reserve: false } => (unit / 10, 1),
            Other => (unit / 3, 1),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum KnowledgeKind {
    Ammo, Bow, Digger, Weapon, Armor, Jewelry, Rod, Device, Consumable, Food, Other,
}


impl DisposalValue {
    pub(crate) fn score(self) -> i32 {
        use DisposalValue::*;
        match self {
            Greed { gold, level, speed } => {
                let base = gold / 100 + 100;
                let minimum = if level > 35 { 500 } else { i32::MIN };
                base.clamp(minimum, 25_000)
                    .wrapping_sub(110_i32.wrapping_sub(speed).wrapping_mul(500))
                    .max(0)
            }
            AdjustWeight { power, value, weight, greed } => {
                let price = value.min(30_000);
                let penalty = if price < greed { 0 } else { price };
                power.wrapping_sub(penalty).wrapping_add(weight.wrapping_mul(100))
            }
            AdjustSpace { power, value, town_without_food } => {
                let divisor = if town_without_food { 50_000 } else { 100 };
                power.wrapping_sub(value / divisor)
            }
            SpaceBoost { value, stat, ammo, missiles, depth } => {
                let mut value = value.wrapping_add(if stat { 20_000 } else { 0 });
                if ammo && value > 0 && missiles <= 35 && depth >= 1 {
                    value = value.wrapping_add(5_000);
                }
                value
            }
            SpaceReserve(reason) => match reason {
                ReserveReason::BootsOrWeapon | ReserveReason::RandomEgo => 10_000,
                ReserveReason::Runes => 5_000,
                ReserveReason::DesperatePass => 7_000,
            },
            UnknownDepth { depth, kind, value } => {
                let factor = match kind {
                    KnowledgeKind::Jewelry => 5000,
                    KnowledgeKind::Rod => 3000,
                    KnowledgeKind::Device => 2000,
                    KnowledgeKind::Consumable => 500,
                    KnowledgeKind::Food => 10,
                    _ => return value,
                };
                depth.wrapping_mul(factor)
            }
            UnidentifiedValue { value, kind } => {
                let bonus = match kind {
                    KnowledgeKind::Ammo => 100,
                    KnowledgeKind::Bow => 20000,
                    KnowledgeKind::Digger => 10,
                    KnowledgeKind::Weapon => 10000,
                    KnowledgeKind::Armor => 15000,
                    KnowledgeKind::Jewelry => 5000,
                    KnowledgeKind::Device => 1000,
                    _ => 0,
                };
                value.wrapping_add(bonus)
            }
            StackPrice { quantity, unit, pricing } => {
                let (price, multiplier) = pricing.unit_and_multiplier(unit);
                i32::from(quantity).wrapping_mul(price).wrapping_mul(multiplier)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disposal_ranks_ties_like_the_donor() {
        let rank = |after, weight| DisposalCheck::SpaceRank {
            found: true, after, best: 100, weight, best_weight: 10,
        }.applies();
        assert!(!rank(100, 9));
        assert!(rank(100, 10));
        assert!(rank(100, 11));
        assert!(!rank(99, 11));
        assert!(DisposalCheck::OverweightRank { after: 100, best: 100 }.applies());
    }
}
