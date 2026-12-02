//! Selection policy for rune identification and equipment maintenance.

use std::fmt;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    IdentifyRest { mana: i32, legal: bool },
    IdentifyDanger(i32),
    IdentifyCandidate { quantity: u8, needs_rune: bool },
    IdentifyPreference { score: i32, best: i32 },
    Sight { blind: bool, confused: bool },
    EnchantClock { turns: i32, depth: i32 },
    InTown(i32),
    AnySupply { first: i32, second: i32 },
    EnchantCandidate { quantity: u8, identified: bool, digger: bool },
    SwapCandidate { identified: bool, digger: bool },
    AmmoLauncher { power: i32, special: bool },
    Unbranded { ego: u8 },
    Done { bonus: i32, limit: i32, strong: bool },
    LowPowerBow { power: i32, special: bool },
    Ammo { quantity: u8, minimum: u8, identified: bool, matches: bool },
    Rank { bonus: i32, best: i32, found: bool, rank: Rank },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Rank {
    Least,
    Swap,
    Greatest,
}

impl Check {
    pub(crate) fn applies(self) -> bool {
        use Check::*;
        match self {
            IdentifyRest { mana, legal } => mana < 50 && legal,
            IdentifyDanger(danger) => danger <= 1,
            IdentifyCandidate { quantity, needs_rune } => needs_rune && quantity != 0,
            IdentifyPreference { score, best } => score > best && score != 0,
            Sight { blind, confused } => !(blind || confused),
            EnchantClock { turns, depth } => match depth {
                0 => turns <= 3501,
                1.. => turns <= 5500,
                _ => true,
            },
            InTown(depth) => depth == 0,
            AnySupply { first, second } => first != 0 || second != 0,
            EnchantCandidate { quantity, identified, digger } => identified && !digger && quantity != 0,
            SwapCandidate { identified, digger } => identified && !digger,
            AmmoLauncher { power, special } => power >= 3 && special,
            Unbranded { ego } => ego == 0,
            Done { bonus, limit, strong } => bonus >= if strong { limit } else { 8 },
            LowPowerBow { power, special } => !special && power < 3,
            Ammo { quantity, minimum, identified, matches } => {
                quantity >= minimum && identified && matches
            }
            Rank { bonus, best, found, rank } => match rank {
                self::Rank::Least => !found || bonus <= best,
                self::Rank::Swap => bonus < best,
                self::Rank::Greatest => !found || bonus >= best,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UnknownKind {
    Jewelry,
    Rod,
    Device,
    Consumable,
    Food,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum IdentifyScore {
    Equipment { value: i32, artifact: bool, random_ego: bool, marked: bool },
    Pack { value: i32, artifact: bool, marked: bool, worth_id: bool },
    Unaware { score: i32, depth: i32, kind: UnknownKind },
}

impl IdentifyScore {
    pub(crate) fn score(self) -> i32 {
        match self {
            Self::Equipment { value, artifact, random_ego, marked } => {
                if marked { value.wrapping_add(20_000) }
                else if random_ego { value.wrapping_add(100_000) }
                else if artifact { value.wrapping_add(150_000) }
                else { 0 }
            }
            Self::Pack { value, artifact, marked, worth_id } => {
                if marked { value.wrapping_add(20_000) }
                else if worth_id { value }
                else if artifact { value.wrapping_add(150_000) }
                else { 0 }
            }
            Self::Unaware { score, depth, kind } => {
                let multiplier = match kind {
                    UnknownKind::Jewelry => 5000,
                    UnknownKind::Rod => 3000,
                    UnknownKind::Device => 2000,
                    UnknownKind::Consumable if depth >= 5 => 500,
                    UnknownKind::Food => 10,
                    _ => 0,
                };
                score.wrapping_add(depth.wrapping_mul(multiplier))
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Selection {
    Identify, Armour, Hit, Damage, Brand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    IdentifySpell, IdentifyScroll,
    StarScroll, Scroll, Spell,
    BrandActivation, BrandSpell,
    DecurseArmour, DecurseWeapon, DecurseAny,
    Brand, Hit, Damage, Armour,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Stage {
    Identify, Enchant, BrandAmmo, Decurse, Town,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plan(pub &'static [Action]);

impl fmt::Display for Plan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "\"{:?}\"", self.0)
    }
}

impl Stage {
    pub(crate) fn plan(self) -> Plan {
        use Action::*;
        Plan(match self {
            Self::Identify => &[IdentifySpell, IdentifyScroll],
            Self::Enchant => &[StarScroll, Scroll, Spell],
            Self::BrandAmmo => &[BrandActivation, BrandSpell],
            Self::Decurse => &[DecurseArmour, DecurseWeapon, DecurseAny],
            Self::Town => &[Brand, Hit, Damage, Armour],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identification_overwrites_earlier_bonuses_and_keeps_the_earlier_tie() {
        assert_eq!(IdentifyScore::Equipment {
            value: 10, artifact: true, random_ego: true, marked: true,
        }.score(), 20010);
        assert_eq!(IdentifyScore::Pack {
            value: 10, artifact: true, marked: false, worth_id: true,
        }.score(), 10);
        assert!(!Check::IdentifyPreference { score: 10, best: 10 }.applies());
    }

    #[test]
    fn equipped_and_swap_enchants_treat_equal_bonuses_differently() {
        assert!(Check::Rank { bonus: 5, best: 5, found: true, rank: Rank::Least }.applies());
        assert!(!Check::Rank { bonus: 5, best: 5, found: true, rank: Rank::Swap }.applies());
    }
}
