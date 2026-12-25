//! Port of `borg-trait-swap.c`: the attributes of the swap weapon and the
//! swap armour.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.
//!
//! A swap is an item carried in the pack to be worn when needed (a digger,
//! or past dungeon level 50 a weapon or an armour with resists the worn
//! gear lacks). `borg_notice_weapon_swap` and `borg_notice_armour_swap`
//! pick the best one of each and note its flags; the C globals they write
//! are `TraitSwapState` (`st.trait_swap`).
//!
//! C's `int32_t v` sums mix `int` and `long` products and truncate the sum
//! to 32 bits after every step. Truncation commutes with addition and
//! multiplication, so the sums are `i32` wrapping arithmetic here.

use crate::borg_inventory::borg_wield_slot;
use crate::borg_item::inven_wield;
use crate::borg_magic::borg_spell_legal_fail;
use crate::engine;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{ENCHANT_ARMOUR, ENCHANT_WEAPON, TURN_STONE_TO_MUD};
use crate::borg_headers::borg_trait_h::{
    BI_AENCH_SARM, BI_AENCH_SWEP, BI_BLOWS, BI_ESP, BI_FEATH, BI_FRACT, BI_GOLD, BI_HLIFE,
    BI_IACID, BI_ICOLD, BI_IELEC, BI_IFIRE, BI_LIGHT, BI_MAXCLEVEL, BI_MAXDEPTH, BI_RACID,
    BI_RBLIND, BI_RCOLD, BI_RCONF, BI_RDARK, BI_RDIS, BI_REG, BI_RELEC, BI_RFEAR, BI_RFIRE,
    BI_RKAOS, BI_RLITE, BI_RNTHR, BI_RNXUS, BI_RPOIS, BI_RSHRD, BI_RSND, BI_SDIG, BI_SINV,
    BI_TODAM, BI_TOHIT,
    BI_WK_DRAGON, BI_WS_ANIMAL, BI_WS_DEMON, BI_WS_DRAGON, BI_WS_EVIL, BI_WS_GIANT, BI_WS_ORC,
    BI_WS_TROLL, BI_WS_UNDEAD,
};
use crate::headers::list_object_flags_h::{OF_DIG_1, OF_DIG_2, OF_DIG_3};
use crate::headers::list_tvals_h::{
    TV_AMULET, TV_BOOTS, TV_CLOAK, TV_CROWN, TV_DIGGING, TV_DRAG_ARMOR, TV_GLOVES, TV_HAFTED,
    TV_HARD_ARMOR, TV_HELM, TV_LIGHT, TV_POLEARM, TV_RING, TV_SHIELD, TV_SOFT_ARMOR, TV_SWORD,
};
use crate::state::BorgState;
use crate::track_r;
use crate::track_r::swap_power::{SwapCheck, SwapEnchant, SwapPower, SwapPreference, SwapRole};

pub use crate::track_r::swap_item_flags::SwapFlags;

impl SwapFlags {
    /// C's "Clear all the swap weapon flags" block (patch 0132 also
    /// clears `resist_fear` there).
    fn clear(&mut self) {
        *self = SwapFlags::default();
    }

    /// Note the flags of a candidate or selected swap.
    fn note(&mut self, item: &borg_item) {
        track_r::swap_item_flags(self, item);
    }
}

/// The globals of borg-trait-swap.c.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct TraitSwapState {
    /// `weapon_swap`: pack slot of the swap weapon + 1 (0 = none)
    pub weapon_swap: i32,
    /// `armour_swap`: pack slot of the swap armour + 1 (0 = none)
    pub armour_swap: i32,
    /// `weapon_swap_value`
    pub weapon_swap_value: i32,
    /// `armour_swap_value`
    pub armour_swap_value: i32,
    /// `enchant_weapon_swap_to_h`: to-hit enchantment the swap weapon wants
    pub enchant_weapon_swap_to_h: i32,
    /// `enchant_weapon_swap_to_d`: to-dam enchantment the swap weapon wants
    pub enchant_weapon_swap_to_d: i32,
    /// `enchant_armour_swap_to_a`: to-AC enchantment the swap armour wants
    pub enchant_armour_swap_to_a: i32,
    /// `weapon_swap_digger`: digging power of the last digger looked at
    pub weapon_swap_digger: i16,
    /// `weapon_swap_*` and `decurse_weapon_swap`
    pub weapon: SwapFlags,
    /// `armour_swap_*` and `decurse_armour_swap`
    pub armour: SwapFlags,
}

/// `of_has(item->flags, flag)`
fn of_has(item: &borg_item, flag: u32) -> bool {
    engine::flag_has(&item.flags, flag as i32)
}

/// `borg.trait[bi]`
fn tr(st: &BorgState, bi: u32) -> i32 {
    st.borg.trait_[bi as usize]
}

/// "Skip un-aware items", "Skip empty items", "Skip non-wearable items".
fn wearable(item: &borg_item) -> bool {
    item.iqty != 0 && item.aware && borg_wield_slot(item) != -1
}

/// The weapon tvals of the switch in `borg_notice_weapon_swap`.
fn is_weapon(tval: u8) -> bool {
    matches!(u32::from(tval), TV_HAFTED | TV_POLEARM | TV_SWORD | TV_DIGGING)
}

/// The armour tvals of the switch in `borg_notice_armour_swap` (no
/// light).
fn is_armour(tval: u8) -> bool {
    matches!(
        u32::from(tval),
        TV_RING
            | TV_AMULET
            | TV_BOOTS
            | TV_HELM
            | TV_CROWN
            | TV_SHIELD
            | TV_GLOVES
            | TV_CLOAK
            | TV_SOFT_ARMOR
            | TV_HARD_ARMOR
            | TV_DRAG_ARMOR
    )
}

fn swap_power<'a>(
    st: &BorgState,
    item: &borg_item,
    role: SwapRole<'a>,
    flags: &'a SwapFlags,
) -> SwapPower<'a> {
    let present = |trait_id| tr(st, trait_id) != 0;
    let worn = SwapFlags {
        slay_animal: u8::from(present(BI_WS_ANIMAL)),
        slay_evil: u8::from(present(BI_WS_EVIL)),
        slay_undead: u8::from(present(BI_WS_UNDEAD)),
        slay_demon: u8::from(present(BI_WS_DEMON)),
        slay_orc: u8::from(present(BI_WS_ORC)),
        slay_troll: u8::from(present(BI_WS_TROLL)),
        slay_giant: u8::from(present(BI_WS_GIANT)),
        slay_dragon: u8::from(present(BI_WS_DRAGON)),
        brands: crate::track_r::weapon_brands::WeaponBrands::from_traits(|id| tr(st, id)),
        slow_digest: present(BI_SDIG),
        regenerate: present(BI_REG),
        telepathy: present(BI_ESP),
        light: present(BI_LIGHT),
        see_invis: present(BI_SINV),
        ffall: present(BI_FEATH),
        free_act: present(BI_FRACT),
        hold_life: present(BI_HLIFE),
        immune_fire: present(BI_IFIRE),
        immune_acid: present(BI_IACID),
        immune_cold: present(BI_ICOLD),
        immune_elec: present(BI_IELEC),
        resist_fire: present(BI_RFIRE),
        resist_acid: present(BI_RACID),
        resist_cold: present(BI_RCOLD),
        resist_elec: present(BI_RELEC),
        resist_pois: present(BI_RPOIS),
        resist_conf: present(BI_RCONF),
        resist_sound: present(BI_RSND),
        resist_light: present(BI_RLITE),
        resist_dark: present(BI_RDARK),
        resist_chaos: present(BI_RKAOS),
        resist_disen: present(BI_RDIS),
        resist_shard: present(BI_RSHRD),
        resist_nexus: present(BI_RNXUS),
        resist_blind: present(BI_RBLIND),
        resist_neth: present(BI_RNTHR),
        resist_fear: present(BI_RFEAR),
        ..SwapFlags::default()
    };
    let max_depth = tr(st, BI_MAXDEPTH);
    let gains_immunity = (!worn.immune_cold && flags.immune_cold)
        || (!worn.immune_fire && flags.immune_fire);
    SwapPower {
        role,
        item: flags,
        worn,
        worn_kills_dragon: present(BI_WK_DRAGON),
        dice: item.dd,
        sides: item.ds,
        blows: tr(st, BI_BLOWS),
        to_hit: tr(st, BI_TOHIT).wrapping_add(i32::from(item.to_h)),
        to_damage: tr(st, BI_TODAM).wrapping_add(i32::from(item.to_d)),
        max_depth,
        max_level: tr(st, BI_MAXCLEVEL),
        gold: tr(st, BI_GOLD),
        tarrasque_alive: max_depth >= 75 && gains_immunity
            && st.kills.race_death[st.borg.id.tarrasque as usize] == 0,
    }
}

/// Notice the player swap weapon.
///
/// Diggers are looked at at any depth, other weapons from max depth 50 on
/// and only if the Borg uses swaps. C bugs kept (43): a non-digger weapon
/// when swaps are off returns at once, leaving the flags of the last item
/// looked at and the old enchantment needs; `weapon_swap_digger` is not
/// cleared at the end.
pub fn borg_notice_weapon_swap(st: &mut BorgState) {
    let mut b_i: i32 = -1;
    let mut b_v: i32 = -1;

    st.trait_swap.weapon_swap = 0;
    st.trait_swap.weapon_swap_value = -1;

    /*** Process the inventory ***/
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

        if !wearable(item) {
            continue;
        }

        /* Don't carry swaps until dlevel 50.  They are heavy.
           Unless the item is a digger, then carry it */
        let digging = u32::from(item.tval) == TV_DIGGING;
        let depth = SwapCheck::WeaponDepth { max_depth: tr(st, BI_MAXDEPTH), digger: digging };
        if !track_r::swap_check(depth) {
            continue;
        }

        /* borg option to not use swaps (again, except diggers) */
        let stop = SwapCheck::StopWeaponScan {
            enabled: crate::borg_trait::borg_uses_swaps(st),
            digger: digging,
        };
        if track_r::swap_check(stop) {
            return;
        }
        let item = st.items.items[i as usize];

        /* Clear all the swap weapon flags as I look at each one. */
        st.trait_swap.weapon_swap_digger = 0;
        st.trait_swap.weapon.clear();

        /* Analyze the item */
        if !is_weapon(item.tval) {
            continue;
        }

        /* Digging */
        if of_has(&item, OF_DIG_1) || of_has(&item, OF_DIG_2) || of_has(&item, OF_DIG_3) {
            /* Ignore worthless ones (including cursed): C's `break` out
             * of the switch */
            let useful = SwapCheck::UsefulDigger { value: item.value, cursed: item.cursed };
            if !track_r::swap_check(useful) {
                continue;
            }
            /* Don't notice digger if we can turn stone to mud,
             * or I am using one. */
            let wield = &st.items.items[inven_wield() as usize];
            if !borg_spell_legal_fail(st, TURN_STONE_TO_MUD, 40)
                && !of_has(wield, OF_DIG_1)
                && !of_has(wield, OF_DIG_2)
                && !of_has(wield, OF_DIG_3)
            {
                st.trait_swap.weapon_swap_digger = item.pval;
            }
        }

        st.trait_swap.weapon.note(&item);

        let role = SwapRole::Weapon { digger: st.trait_swap.weapon_swap_digger };
        let value = track_r::swap_value(
            || swap_power(st, &item, role, &st.trait_swap.weapon),
        );
        let preference = SwapPreference { candidate: value, best: Some(b_v) };
        if !track_r::swap_preferred(preference) {
            continue;
        }

        /* track it */
        b_i = i;
        b_v = value;
    }

    /* Clear all the swap weapon flags. */
    st.trait_swap.weapon.clear();

    /* Assume no enchantment needed */
    st.trait_swap.enchant_weapon_swap_to_h = 0;
    st.trait_swap.enchant_weapon_swap_to_d = 0;

    if b_i == -1 {
        return;
    }

    /* mark the swap item and its value */
    st.trait_swap.weapon_swap_value = b_v;
    st.trait_swap.weapon_swap = b_i + 1;

    /*** Process the best inven item ***/
    let item = st.items.items[b_i as usize];
    let not_digger = u32::from(item.tval) != TV_DIGGING;
    let (to_h, to_d) = (i32::from(item.to_h), i32::from(item.to_d));

    /* Enchant swap weapons (to hit) */
    let enchant = SwapEnchant {
        eligible: not_digger,
        can_enchant: borg_spell_legal_fail(st, ENCHANT_WEAPON, 65),
        strong_enchantment_scrolls: tr(st, BI_AENCH_SWEP),
    };
    let target = track_r::swap_enchant(enchant);
    if target != 0 {
        let ts = &mut st.trait_swap;
        if to_h < target {
            ts.enchant_weapon_swap_to_h += target - to_h;
        }
        /* Enchant my swap (to damage) */
        if to_d < target {
            ts.enchant_weapon_swap_to_d += target - to_d;
        }
    }

    st.trait_swap.weapon.note(&item);
}

/// Notice the player swap armour.
///
/// Lights are wearable but never valued (not in C's switch; gloves are,
/// since better-borg-c milestone5 patch 0045);
/// a cursed item counts only if it can be uncursed, and the One Ring
/// never.
pub fn borg_notice_armour_swap(st: &mut BorgState) {
    let mut b_i: i32 = -1;
    let mut b_v: i32 = 0;

    st.trait_swap.armour_swap = 0;
    st.trait_swap.armour_swap_value = -1;

    /* borg option to not use them */
    if !crate::borg_trait::borg_uses_swaps(st) {
        return;
    }

    /*** Process the inventory ***/
    for i in 0..inven_wield() {
        let item = st.items.items[i as usize];

        if !wearable(&item) {
            continue;
        }

        let candidate = SwapCheck::ArmorCandidate {
            max_depth: tr(st, BI_MAXDEPTH),
            cursed: item.cursed,
            can_uncurse: item.uncursable,
            one_ring: item.one_ring,
        };
        if !track_r::swap_check(candidate) {
            continue;
        }

        /* Clear all the swap weapon flags as I look at each one. */
        st.trait_swap.armour.clear();

        /* Analyze the item */
        if !is_armour(item.tval) {
            continue;
        }

        /* as of 280, armours don't have slays but random artifacts might. */
        st.trait_swap.armour.note(&item);

        let role = SwapRole::Armor { weapon: &st.trait_swap.weapon };
        let value = track_r::swap_value(
            || swap_power(st, &item, role, &st.trait_swap.armour),
        );
        let preference = SwapPreference { candidate: value, best: (b_i >= 0).then_some(b_v) };
        if !track_r::swap_preferred(preference) {
            continue;
        }

        b_i = i;
        b_v = value;
        st.trait_swap.armour_swap_value = value;
        st.trait_swap.armour_swap = i + 1;
    }

    /* Clear all the swap weapon flags as I look at each one. */
    st.trait_swap.armour.clear();

    if b_i == -1 {
        return;
    }

    /*** Process the best inven item ***/
    let item = st.items.items[b_i as usize];
    st.trait_swap.armour.note(&item);

    st.trait_swap.enchant_armour_swap_to_a = 0;

    /* don't look for enchantment on non armours */
    if u32::from(item.tval) >= TV_LIGHT {
        return;
    }

    /* Enchant the swap equipment (armor) */
    let to_a = i32::from(item.to_a);
    let enchant = SwapEnchant {
        eligible: true,
        can_enchant: borg_spell_legal_fail(st, ENCHANT_ARMOUR, 65),
        strong_enchantment_scrolls: tr(st, BI_AENCH_SARM),
    };
    let target = track_r::swap_enchant(enchant);
    if to_a < target {
        st.trait_swap.enchant_armour_swap_to_a += target - to_a;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_resets_every_flag_including_fear() {
        let mut f = SwapFlags {
            slay_evil: 3,
            see_infra: 7,
            resist_neth: true,
            decurse: true,
            resist_fear: true,
            ..SwapFlags::default()
        };
        f.clear();
        assert_eq!(f, SwapFlags::default());
    }

    #[test]
    fn prot_fear_marks_the_swap_resist_fear() {
        // Patch 0132: OF_PROT_FEAR on a swap item sets `resist_fear`
        // (before it, C never wrote the flag and it stayed false).
        let mut item = crate::borg_item::blank_item();
        // flags are bit-packed from FLAG_START = 1: flag 6 is bit 5 of byte 0
        let bit = crate::headers::list_object_flags_h::OF_PROT_FEAR as i32 - crate::engine::FLAG_START;
        item.flags[(bit / 8) as usize] |= 1 << (bit % 8);
        let mut f = SwapFlags::default();
        f.note(&item);
        assert!(f.resist_fear);
        assert!(!f.resist_blind);

        // and clear() wipes it again (the 0132 reset blocks)
        f.clear();
        assert!(!f.resist_fear);
    }

    #[test]
    fn note_applies_swap_item_fields_to_existing_flags() {
        use crate::headers::list_elements_h::ELEM_FIRE;
        use crate::headers::list_mon_race_flags_h::{RF_EVIL, RF_UNDEAD};
        use crate::headers::list_object_modifiers_h::OBJ_MOD_INFRA;

        let mut item = crate::borg_item::blank_item();
        item.slays[RF_EVIL as usize] = 3;
        item.modifiers[OBJ_MOD_INFRA as usize] = 4;
        item.el_info[ELEM_FIRE as usize].res_level = 3;
        item.uncursable = true;

        let mut flags = SwapFlags { see_infra: 254, resist_conf: true, slay_undead: 4, ..SwapFlags::default() };
        flags.note(&item);
        assert!(flags.immune_fire && flags.resist_fire && flags.resist_conf && flags.decurse);
        assert_eq!((flags.slay_evil, flags.slay_undead, flags.see_infra), (3, 0, 2));

        item.el_info[ELEM_FIRE as usize].res_level = -1;
        item.slays[RF_UNDEAD as usize] = 5;
        item.modifiers[OBJ_MOD_INFRA as usize] = -3;
        flags.note(&item);
        assert!(flags.immune_fire && flags.resist_fire);
        assert_eq!((flags.slay_evil, flags.slay_undead, flags.see_infra), (3, 5, 255));
    }

    #[test]
    fn tvals() {
        assert!(is_weapon(TV_DIGGING as u8) && is_weapon(TV_SWORD as u8));
        assert!(!is_weapon(TV_BOOTS as u8));
        assert!(is_armour(TV_RING as u8) && is_armour(TV_DRAG_ARMOR as u8));
        assert!(is_armour(TV_GLOVES as u8));
        assert!(!is_armour(TV_LIGHT as u8));
    }
}
