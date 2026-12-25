//! Flags derived from a candidate or selected equipment swap.
//! C reference: `angband/src/borg/borg-trait-swap.c`, lines 278, 649, 865, and 1195.

use crate::borg_headers::borg_item_h::{
    borg_item, BORG_CURSE_ANTI_TELEPORTATION, BORG_CURSE_DEMON_SUMMON, BORG_CURSE_DRAGON_SUMMON,
    BORG_CURSE_HALLUCINATION, BORG_CURSE_PARALYSIS, BORG_CURSE_POISON, BORG_CURSE_SIREN,
    BORG_CURSE_STONE, BORG_CURSE_TELEPORTATION, BORG_CURSE_TREACHEROUS_WEAPON,
    BORG_CURSE_UNDEAD_SUMMON, BORG_CURSE_UNKNOWN,
};
use crate::engine;
use crate::headers::list_elements_h::{
    ELEM_ACID, ELEM_CHAOS, ELEM_COLD, ELEM_DARK, ELEM_DISEN, ELEM_ELEC, ELEM_FIRE, ELEM_LIGHT,
    ELEM_NETHER, ELEM_NEXUS, ELEM_POIS, ELEM_SHARD, ELEM_SOUND,
};
use crate::headers::list_mon_race_flags_h::{
    RF_ANIMAL, RF_DEMON, RF_DRAGON, RF_EVIL, RF_GIANT, RF_ORC, RF_TROLL, RF_UNDEAD,
};
use crate::headers::list_object_flags_h::{
    OF_AGGRAVATE, OF_FEATHER, OF_FREE_ACT, OF_HOLD_LIFE, OF_IMPACT, OF_LIGHT_2, OF_LIGHT_3,
    OF_PROT_BLIND, OF_PROT_CONF, OF_PROT_FEAR, OF_REGEN, OF_SEE_INVIS, OF_SLOW_DIGEST,
    OF_TELEPATHY,
};
use crate::headers::list_object_modifiers_h::OBJ_MOD_INFRA;

use super::weapon_brands::WeaponBrands;

/// The flags of one swap: the `weapon_swap_*` or the `armour_swap_*`
/// globals (C names without the prefix), and `decurse_weapon_swap` /
/// `decurse_armour_swap` as `decurse`. C declares them all `uint8_t`
/// (the decurse flags `bool`); the ones only ever set to `true`/`false`
/// are `bool` here.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SwapFlags {
    pub slay_animal: u8,
    pub slay_evil: u8,
    pub slay_undead: u8,
    pub slay_demon: u8,
    pub slay_orc: u8,
    pub slay_troll: u8,
    pub slay_giant: u8,
    pub slay_dragon: u8,
    pub impact: bool,
    pub(crate) brands: WeaponBrands,
    /// `+=` of the item's infravision modifier (truncated to `uint8_t`)
    pub see_infra: u8,
    pub slow_digest: bool,
    pub aggravate: bool,
    pub bad_curse: bool,
    pub regenerate: bool,
    pub telepathy: bool,
    pub light: bool,
    pub see_invis: bool,
    pub ffall: bool,
    pub free_act: bool,
    pub hold_life: bool,
    pub immune_fire: bool,
    pub immune_acid: bool,
    pub immune_cold: bool,
    pub immune_elec: bool,
    pub resist_acid: bool,
    pub resist_elec: bool,
    pub resist_fire: bool,
    pub resist_cold: bool,
    pub resist_pois: bool,
    pub resist_conf: bool,
    pub resist_sound: bool,
    pub resist_light: bool,
    pub resist_dark: bool,
    pub resist_chaos: bool,
    pub resist_disen: bool,
    pub resist_shard: bool,
    pub resist_nexus: bool,
    pub resist_blind: bool,
    pub resist_neth: bool,
    /// `resist_fear`: set from `OF_PROT_FEAR` since patch 0132 (C bug 45
    /// is fixed there; before it, C never wrote this flag).
    pub resist_fear: bool,
    /// `decurse_weapon_swap` / `decurse_armour_swap`: the swap is
    /// uncursable (C: "my swap is great, except its cursed")
    pub decurse: bool,
}

/// Apply the item's flags to a candidate or selected swap.
pub(crate) fn apply(flags: &mut SwapFlags, item: &borg_item, patched_v17: bool) {
    flags.slay_animal = item.slays[RF_ANIMAL as usize] as u8;
    flags.slay_evil = item.slays[RF_EVIL as usize] as u8;
    flags.slay_undead = item.slays[RF_UNDEAD as usize] as u8;
    flags.slay_demon = item.slays[RF_DEMON as usize] as u8;
    flags.slay_orc = item.slays[RF_ORC as usize] as u8;
    flags.slay_troll = item.slays[RF_TROLL as usize] as u8;
    flags.slay_giant = item.slays[RF_GIANT as usize] as u8;
    flags.slay_dragon = item.slays[RF_DRAGON as usize] as u8;

    flags.impact |= of_has(item, OF_IMPACT);
    let brands = WeaponBrands::from_item(&item.brands, patched_v17);
    for (flag, present) in flags
        .brands
        .weak
        .iter_mut()
        .zip(brands.weak)
        .chain(flags.brands.strong.iter_mut().zip(brands.strong))
    {
        *flag |= present;
    }

    /* Affect infravision */
    flags.see_infra = flags
        .see_infra
        .wrapping_add(item.modifiers[OBJ_MOD_INFRA as usize] as u8);

    /* Various flags */
    flags.slow_digest |= of_has(item, OF_SLOW_DIGEST);
    flags.aggravate |= of_has(item, OF_AGGRAVATE);
    flags.regenerate |= of_has(item, OF_REGEN);
    flags.telepathy |= of_has(item, OF_TELEPATHY);
    flags.light |= of_has(item, OF_LIGHT_2) || of_has(item, OF_LIGHT_3);
    flags.see_invis |= of_has(item, OF_SEE_INVIS);
    flags.ffall |= of_has(item, OF_FEATHER);
    flags.free_act |= of_has(item, OF_FREE_ACT);
    flags.hold_life |= of_has(item, OF_HOLD_LIFE);
    flags.resist_conf |= of_has(item, OF_PROT_CONF);
    flags.resist_blind |= of_has(item, OF_PROT_BLIND);
    flags.resist_fear |= of_has(item, OF_PROT_FEAR);

    /* curses */
    flags.bad_curse |= borg_has_bad_curse(item);

    /* Immunity flags */
    let res = |elem: u32| item.el_info[elem as usize].res_level;
    flags.immune_fire |= res(ELEM_FIRE) == 3;
    flags.immune_acid |= res(ELEM_ACID) == 3;
    flags.immune_cold |= res(ELEM_COLD) == 3;
    flags.immune_elec |= res(ELEM_ELEC) == 3;

    /* Resistance flags */
    flags.resist_acid |= res(ELEM_ACID) > 0;
    flags.resist_elec |= res(ELEM_ELEC) > 0;
    flags.resist_fire |= res(ELEM_FIRE) > 0;
    flags.resist_cold |= res(ELEM_COLD) > 0;
    flags.resist_pois |= res(ELEM_POIS) > 0;
    flags.resist_sound |= res(ELEM_SOUND) > 0;
    flags.resist_light |= res(ELEM_LIGHT) > 0;
    flags.resist_dark |= res(ELEM_DARK) > 0;
    flags.resist_chaos |= res(ELEM_CHAOS) > 0;
    flags.resist_disen |= res(ELEM_DISEN) > 0;
    flags.resist_shard |= res(ELEM_SHARD) > 0;
    flags.resist_nexus |= res(ELEM_NEXUS) > 0;
    flags.resist_neth |= res(ELEM_NETHER) > 0;
    flags.decurse |= item.uncursable;
}

/// For swap items all curses are lumped together as "bad".
fn borg_has_bad_curse(item: &borg_item) -> bool {
    [
        BORG_CURSE_TELEPORTATION,
        BORG_CURSE_POISON,
        BORG_CURSE_SIREN,
        BORG_CURSE_HALLUCINATION,
        BORG_CURSE_PARALYSIS,
        BORG_CURSE_DEMON_SUMMON,
        BORG_CURSE_DRAGON_SUMMON,
        BORG_CURSE_UNDEAD_SUMMON,
        BORG_CURSE_STONE,
        BORG_CURSE_ANTI_TELEPORTATION,
        BORG_CURSE_TREACHEROUS_WEAPON,
        BORG_CURSE_UNKNOWN,
    ]
    .iter()
    .any(|&c| item.curses[c as usize])
}

fn of_has(item: &borg_item, flag: u32) -> bool {
    engine::flag_has(&item.flags, flag as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    fn donor(flags: &mut SwapFlags, item: &borg_item, patched_v17: bool) {
        flags.slay_animal = item.slays[RF_ANIMAL as usize] as u8;
        flags.slay_evil = item.slays[RF_EVIL as usize] as u8;
        flags.slay_undead = item.slays[RF_UNDEAD as usize] as u8;
        flags.slay_demon = item.slays[RF_DEMON as usize] as u8;
        flags.slay_orc = item.slays[RF_ORC as usize] as u8;
        flags.slay_troll = item.slays[RF_TROLL as usize] as u8;
        flags.slay_giant = item.slays[RF_GIANT as usize] as u8;
        flags.slay_dragon = item.slays[RF_DRAGON as usize] as u8;

        if of_has(item, OF_IMPACT) {
            flags.impact = true;
        }
        let brands = WeaponBrands::from_item(&item.brands, patched_v17);
        for (flag, present) in flags
            .brands
            .weak
            .iter_mut()
            .zip(brands.weak)
            .chain(flags.brands.strong.iter_mut().zip(brands.strong))
        {
            *flag |= present;
        }

        /* Affect infravision */
        flags.see_infra = i32::from(flags.see_infra)
            .wrapping_add(i32::from(item.modifiers[OBJ_MOD_INFRA as usize]))
            as u8;

        /* Various flags */
        if of_has(item, OF_SLOW_DIGEST) {
            flags.slow_digest = true;
        }
        if of_has(item, OF_AGGRAVATE) {
            flags.aggravate = true;
        }
        if of_has(item, OF_REGEN) {
            flags.regenerate = true;
        }
        if of_has(item, OF_TELEPATHY) {
            flags.telepathy = true;
        }
        if of_has(item, OF_LIGHT_2) || of_has(item, OF_LIGHT_3) {
            flags.light = true;
        }
        if of_has(item, OF_SEE_INVIS) {
            flags.see_invis = true;
        }
        if of_has(item, OF_FEATHER) {
            flags.ffall = true;
        }
        if of_has(item, OF_FREE_ACT) {
            flags.free_act = true;
        }
        if of_has(item, OF_HOLD_LIFE) {
            flags.hold_life = true;
        }
        if of_has(item, OF_PROT_CONF) {
            flags.resist_conf = true;
        }
        if of_has(item, OF_PROT_BLIND) {
            flags.resist_blind = true;
        }
        if of_has(item, OF_PROT_FEAR) {
            flags.resist_fear = true;
        }

        /* curses */
        if item.curses[BORG_CURSE_TELEPORTATION as usize]
            || item.curses[BORG_CURSE_POISON as usize]
            || item.curses[BORG_CURSE_SIREN as usize]
            || item.curses[BORG_CURSE_HALLUCINATION as usize]
            || item.curses[BORG_CURSE_PARALYSIS as usize]
            || item.curses[BORG_CURSE_DEMON_SUMMON as usize]
            || item.curses[BORG_CURSE_DRAGON_SUMMON as usize]
            || item.curses[BORG_CURSE_UNDEAD_SUMMON as usize]
            || item.curses[BORG_CURSE_STONE as usize]
            || item.curses[BORG_CURSE_ANTI_TELEPORTATION as usize]
            || item.curses[BORG_CURSE_TREACHEROUS_WEAPON as usize]
            || item.curses[BORG_CURSE_UNKNOWN as usize]
        {
            flags.bad_curse = true;
        }

        /* Immunity flags */
        let res = |elem: u32| item.el_info[elem as usize].res_level;
        if res(ELEM_FIRE) == 3 {
            flags.immune_fire = true;
        }
        if res(ELEM_ACID) == 3 {
            flags.immune_acid = true;
        }
        if res(ELEM_COLD) == 3 {
            flags.immune_cold = true;
        }
        if res(ELEM_ELEC) == 3 {
            flags.immune_elec = true;
        }

        /* Resistance flags */
        if res(ELEM_ACID) > 0 {
            flags.resist_acid = true;
        }
        if res(ELEM_ELEC) > 0 {
            flags.resist_elec = true;
        }
        if res(ELEM_FIRE) > 0 {
            flags.resist_fire = true;
        }
        if res(ELEM_COLD) > 0 {
            flags.resist_cold = true;
        }
        if res(ELEM_POIS) > 0 {
            flags.resist_pois = true;
        }
        if res(ELEM_SOUND) > 0 {
            flags.resist_sound = true;
        }
        if res(ELEM_LIGHT) > 0 {
            flags.resist_light = true;
        }
        if res(ELEM_DARK) > 0 {
            flags.resist_dark = true;
        }
        if res(ELEM_CHAOS) > 0 {
            flags.resist_chaos = true;
        }
        if res(ELEM_DISEN) > 0 {
            flags.resist_disen = true;
        }
        if res(ELEM_SHARD) > 0 {
            flags.resist_shard = true;
        }
        if res(ELEM_NEXUS) > 0 {
            flags.resist_nexus = true;
        }
        if res(ELEM_NETHER) > 0 {
            flags.resist_neth = true;
        }
        if item.uncursable {
            flags.decurse = true;
        }
    }

    #[test]
    fn swap_item_flags_matches_donor_for_isolated_and_accumulated_inputs() {
        let blank = blank_item();
        let mut items = vec![blank];
        for index in 0..blank.slays.len() {
            let mut item = blank;
            item.slays[index] = if index % 2 == 0 { 3 } else { 5 };
            items.push(item);
        }
        for index in 0..blank.brands.len() {
            let mut item = blank;
            item.brands[index] = true;
            items.push(item);
        }
        for index in 0..blank.curses.len() {
            let mut item = blank;
            item.curses[index] = true;
            items.push(item);
        }
        for bit in 0..blank.flags.len() * 8 {
            let mut item = blank;
            item.flags[bit / 8] = 1 << (bit % 8);
            items.push(item);
        }
        for index in 0..blank.el_info.len() {
            for level in [-1, 1, 2, 3, 4] {
                let mut item = blank;
                item.el_info[index].res_level = level;
                items.push(item);
            }
        }
        for infra in [-257, -1, 0, 1, 255, 257] {
            let mut item = blank;
            item.modifiers[OBJ_MOD_INFRA as usize] = infra;
            item.uncursable = true;
            items.push(item);
        }
        for patched_v17 in [false, true] {
            let mut accumulated = SwapFlags::default();
            let mut donor_accumulated = SwapFlags::default();
            for (index, item) in items.iter().enumerate() {
                let mut actual = SwapFlags::default();
                let mut expected = SwapFlags::default();
                apply(&mut actual, item, patched_v17);
                donor(&mut expected, item, patched_v17);
                assert_eq!(
                    actual, expected,
                    "profile {patched_v17}, isolated case {index}"
                );

                apply(&mut accumulated, item, patched_v17);
                donor(&mut donor_accumulated, item, patched_v17);
                assert_eq!(
                    accumulated, donor_accumulated,
                    "profile {patched_v17}, accumulated case {index}"
                );
            }
            apply(&mut accumulated, &blank, patched_v17);
            donor(&mut donor_accumulated, &blank, patched_v17);
            assert_eq!(
                accumulated, donor_accumulated,
                "profile {patched_v17}, blank after accumulation"
            );
        }
    }
}
