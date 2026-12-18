//! Stat adjustments and maximum slay multipliers from one equipped item.

use super::equipment_traits::Write;
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::BorgItem;
use crate::headers::list_mon_race_flags_h::{
    RF_ANIMAL, RF_DEMON, RF_DRAGON, RF_EVIL, RF_GIANT, RF_ORC, RF_TROLL, RF_UNDEAD,
};
use crate::headers::list_stats_h::{
    OBJ_MOD_CON, OBJ_MOD_DEX, OBJ_MOD_INT, OBJ_MOD_STR, OBJ_MOD_WIS,
};

const STATS: [(u32, u32); 5] = [
    (OBJ_MOD_STR, BI_ASTR),
    (OBJ_MOD_INT, BI_AINT),
    (OBJ_MOD_WIS, BI_AWIS),
    (OBJ_MOD_DEX, BI_ADEX),
    (OBJ_MOD_CON, BI_ACON),
];

const SLAYS: [(u32, u32); 8] = [
    (RF_ANIMAL, BI_WS_ANIMAL),
    (RF_EVIL, BI_WS_EVIL),
    (RF_UNDEAD, BI_WS_UNDEAD),
    (RF_DEMON, BI_WS_DEMON),
    (RF_ORC, BI_WS_ORC),
    (RF_TROLL, BI_WS_TROLL),
    (RF_GIANT, BI_WS_GIANT),
    (RF_DRAGON, BI_WS_DRAGON),
];

const KILLS: [(u32, u32); 3] = [
    (RF_UNDEAD, BI_WK_UNDEAD),
    (RF_DEMON, BI_WK_DEMON),
    (RF_DRAGON, BI_WK_DRAGON),
];

pub(crate) struct EquipmentStatsSlays<'a> {
    item: &'a BorgItem,
    known_modifiers: &'a [i16; 16],
}

impl<'a> EquipmentStatsSlays<'a> {
    pub(crate) fn from_item(item: &'a BorgItem, known_modifiers: &'a [i16; 16]) -> Self {
        Self {
            item,
            known_modifiers,
        }
    }

    pub(super) fn contribution(self, mut trait_value: impl FnMut(u32) -> i32) -> Contribution {
        let stats = STATS.map(|(modifier, index)| {
            let modifier = modifier as usize;
            let adjustment = i32::from(self.item.modifiers[modifier])
                * i32::from(self.known_modifiers[modifier]);
            Write::Add(index, adjustment)
        });
        let slays = SLAYS.map(|(race, index)| {
            Write::Set(
                index,
                trait_value(index).max(self.item.slays[race as usize]),
            )
        });
        let kills = KILLS.map(|(race, index)| {
            (self.item.slays[race as usize] >= 5).then_some(Write::Set(index, 1))
        });

        Contribution {
            stats,
            slays,
            kills,
        }
    }
}

pub(crate) struct Contribution {
    stats: [Write; 5],
    slays: [Write; 8],
    kills: [Option<Write>; 3],
}

impl Contribution {
    pub(crate) fn writes(self) -> impl Iterator<Item = Write> {
        self.stats
            .into_iter()
            .chain(self.slays)
            .chain(self.kills.into_iter().flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    #[test]
    fn equipped_stats_slays_preserve_the_donor_bindings_and_write_order() {
        let mut item = blank_item();
        let mut known = [0; 16];
        for (modifier, value, knowledge) in [
            (OBJ_MOD_STR, 2, 11),
            (OBJ_MOD_INT, -3, 13),
            (OBJ_MOD_WIS, 5, 17),
            (OBJ_MOD_DEX, 7, 0),
            (OBJ_MOD_CON, 11, 23),
        ] {
            item.modifiers[modifier as usize] = value;
            known[modifier as usize] = knowledge;
        }
        for (race, multiplier) in [
            (RF_ANIMAL, 2),
            (RF_EVIL, 3),
            (RF_UNDEAD, 4),
            (RF_DEMON, 5),
            (RF_ORC, 6),
            (RF_TROLL, 7),
            (RF_GIANT, 8),
            (RF_DRAGON, 9),
        ] {
            item.slays[race as usize] = multiplier;
        }

        let mut reads = Vec::new();
        let writes: Vec<_> = EquipmentStatsSlays::from_item(&item, &known)
            .contribution(|index| {
                reads.push(index);
                match index {
                    BI_WS_ANIMAL => 11,
                    BI_WS_UNDEAD => 12,
                    BI_WS_EVIL | BI_WS_DEMON | BI_WS_ORC | BI_WS_TROLL | BI_WS_GIANT
                    | BI_WS_DRAGON => 1,
                    _ => panic!("unexpected trait read {index}"),
                }
            })
            .writes()
            .collect();

        assert_eq!(
            reads,
            [
                BI_WS_ANIMAL,
                BI_WS_EVIL,
                BI_WS_UNDEAD,
                BI_WS_DEMON,
                BI_WS_ORC,
                BI_WS_TROLL,
                BI_WS_GIANT,
                BI_WS_DRAGON,
            ]
        );
        assert_eq!(
            writes,
            [
                Write::Add(BI_ASTR, 22),
                Write::Add(BI_AINT, -39),
                Write::Add(BI_AWIS, 85),
                Write::Add(BI_ADEX, 0),
                Write::Add(BI_ACON, 253),
                Write::Set(BI_WS_ANIMAL, 11),
                Write::Set(BI_WS_EVIL, 3),
                Write::Set(BI_WS_UNDEAD, 12),
                Write::Set(BI_WS_DEMON, 5),
                Write::Set(BI_WS_ORC, 6),
                Write::Set(BI_WS_TROLL, 7),
                Write::Set(BI_WS_GIANT, 8),
                Write::Set(BI_WS_DRAGON, 9),
                Write::Set(BI_WK_DEMON, 1),
                Write::Set(BI_WK_DRAGON, 1),
            ]
        );
    }
}
