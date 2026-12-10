//! The traits the pack gives: food, each pack item, rods (`borg_notice_inventory`).
//!
//! Moved from `borg_trait.rs` (Track O2, O14), no body changed.

use super::*;

/// The food part of the inventory scan (C's `case TV_FOOD:`, also reached
/// by falling through from `case TV_MUSHROOM:`).
pub(super) fn notice_food(core: &crate::borg::CoreState, item_val: &crate::borg_item_val::ItemValState, kit: &mut Kit, item: &borg_item) {
    let iqty = i32::from(item.iqty);

    /* check for food that hurts us */
    let capability_mode = core.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
    if (!capability_mode && borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_CRUNCH as u16), -1))
        || borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_TIMED_INC as u16), TMD_CONFUSED as i32)
    {
        return;
    }

    let sval = i32::from(item.sval);
    let v = &item_val;
    let mut t = Traits(&mut kit.borg.trait_);

    /* check for food that gives nutrition */
    if capability_mode {
        if borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 0) || borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 3) {
            t[BI_FOOD_LO] += iqty;
        }
    } else if u32::from(item.tval) == TV_MUSHROOM {
        /* mushrooms that increase nutrition are low effect */
        if borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_NOURISH as u16), 0) {
            t[BI_FOOD_LO] += iqty;
        }
    } else
    /* TV_FOOD */
    {
        if sval == v.sv_food_apple
            || sval == v.sv_food_handful
            || sval == v.sv_food_slime_mold
            || sval == v.sv_food_pint
            || sval == v.sv_food_sip
        {
            t[BI_FOOD_LO] += iqty;
        } else if sval == v.sv_food_ration
            || sval == v.sv_food_slice
            || sval == v.sv_food_honey_cake
            || sval == v.sv_food_waybread
            || sval == v.sv_food_draught
        {
            t[BI_FOOD_HI] += iqty;
        }
    }

    /* check for food that does stuff */
    if borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_CURE as u16), TMD_POISONED as i32) {
        t[BI_ACUREPOIS] += iqty;
    }
    if borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_CURE as u16), TMD_CONFUSED as i32) {
        t[BI_FOOD_CURE_CONF] += iqty;
    }
    if borg_obj_has_effect(item.kind, crate::borg_types::EffectIdx(EF_CURE as u16), TMD_BLIND as i32) {
        t[BI_FOOD_CURE_BLIND] += iqty;
    }
}

/// `int16_t += int` (truncating).
pub(super) fn add_i16(v: &mut i16, x: i32) {
    *v = (i32::from(*v) + x) as i16;
}

/// One pack item of `borg_notice_inventory` (the `switch (item->tval)`).
/// `remove_hunger` is C's local count of Remove Hunger scrolls.
pub(super) fn notice_pack_item(core: &crate::borg::CoreState, game: &crate::game_view::LiveGame, item_val: &crate::borg_item_val::ItemValState, kit: &mut Kit, item: &borg_item, remove_hunger: &mut i32) {
    let iqty = i32::from(item.iqty);
    let sval = i32::from(item.sval);
    let pval = i32::from(item.pval);
    let tval = u32::from(item.tval);
    let light = inven_wield() as usize + 5;

    /* Analyze the item */
    match tval {
        /* Books */
        TV_MAGIC_BOOK | TV_PRAYER_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK => {
            /* Skip incorrect books (if we can browse this book, it is good) */
            if !game.can_browse(crate::borg_types::KindIdx(item.kind as u16)) {
                return;
            }
            /* Count the books (a book number of -1 panics where C writes
             * out of bounds) */
            let n = borg_get_book_num(&game, sval);
            add_i16(&mut kit.borg.amt_book[n as usize], iqty);
        }

        /* Food */
        TV_MUSHROOM => {
            /* The munchkin start counted some mushrooms (Purging, Restoring,
             * Clear Mind kept out until the munchkin level, the six combat
             * mushrooms in BI_ASHROOM after it). Without the mode neither
             * rule applies: no mushroom is skipped and BI_ASHROOM stays 0,
             * exactly as with borg_munchkin_start = FALSE (borg-rs#60). */
            /* fall through */
            notice_food(&core, &item_val, kit, item);
        }
        TV_FOOD => notice_food(&core, &item_val, kit, item),

        /* Potions */
        TV_POTION => {
            let v = &item_val;
            let b = &mut kit.borg;
            let mut t = Traits(&mut b.trait_);
            let g = &mut b.amt_statgain;
            /* Analyze */
            if sval == v.sv_potion_healing {
                t[BI_AHEAL] += iqty;
            } else if sval == v.sv_potion_star_healing {
                t[BI_AEZHEAL] += iqty;
            } else if sval == v.sv_potion_life {
                t[BI_ALIFE] += iqty;
            } else if sval == v.sv_potion_cure_critical {
                t[BI_ACCW] += iqty;
            } else if sval == v.sv_potion_cure_serious {
                t[BI_ACSW] += iqty;
            } else if sval == v.sv_potion_cure_light {
                t[BI_ACLW] += iqty;
            } else if sval == v.sv_potion_cure_poison {
                t[BI_ACUREPOIS] += iqty;
            } else if sval == v.sv_potion_resist_heat {
                t[BI_ARESHEAT] += iqty;
            } else if sval == v.sv_potion_resist_cold {
                t[BI_ARESCOLD] += iqty;
            } else if sval == v.sv_potion_resist_pois {
                t[BI_ARESPOIS] += iqty;
            } else if sval == v.sv_potion_inc_str {
                add_i16(&mut g[STAT_STR as usize], iqty);
            } else if sval == v.sv_potion_inc_int {
                add_i16(&mut g[STAT_INT as usize], iqty);
            } else if sval == v.sv_potion_inc_wis {
                add_i16(&mut g[STAT_WIS as usize], iqty);
            } else if sval == v.sv_potion_inc_dex {
                add_i16(&mut g[STAT_DEX as usize], iqty);
            } else if sval == v.sv_potion_inc_con {
                add_i16(&mut g[STAT_CON as usize], iqty);
            } else if sval == v.sv_potion_inc_all {
                for s in [STAT_STR, STAT_INT, STAT_WIS, STAT_DEX, STAT_CON] {
                    add_i16(&mut g[s as usize], iqty);
                }
            } else if sval == v.sv_potion_restore_life {
                t[BI_HASFIXEXP] = 1;
            } else if sval == v.sv_potion_speed {
                t[BI_ASPEED] += iqty;
            }
        }

        /* Scrolls */
        TV_SCROLL => {
            let v = &item_val;
            let mut t = Traits(&mut kit.borg.trait_);
            if sval == v.sv_scroll_identify {
                t[BI_AID] += iqty;
            } else if sval == v.sv_scroll_satisfy_hunger {
                *remove_hunger += iqty;
            } else if sval == v.sv_scroll_recharging {
                t[BI_ARECHARGE] += iqty;
            } else if sval == v.sv_scroll_phase_door {
                t[BI_APHASE] += iqty;
            } else if sval == v.sv_scroll_teleport {
                t[BI_ATELEPORT] += iqty;
            } else if sval == v.sv_scroll_word_of_recall {
                t[BI_RECALL] += iqty;
            } else if sval == v.sv_scroll_enchant_armor {
                t[BI_AENCH_ARM] += iqty;
            } else if sval == v.sv_scroll_star_enchant_armor {
                t[BI_AENCH_SARM] += iqty;
            } else if sval == v.sv_scroll_enchant_weapon_to_hit {
                t[BI_AENCH_TOH] += iqty;
            } else if sval == v.sv_scroll_enchant_weapon_to_dam {
                t[BI_AENCH_TOD] += iqty;
            } else if sval == v.sv_scroll_star_enchant_weapon {
                t[BI_AENCH_SWEP] += iqty;
            } else if sval == v.sv_scroll_protection_from_evil {
                t[BI_APFE] += iqty;
            } else if sval == v.sv_scroll_rune_of_protection {
                t[BI_AGLYPH] += iqty;
            } else if sval == v.sv_scroll_teleport_level {
                t[BI_ATELEPORTLVL] += iqty;
                t[BI_ATELEPORT] += 1;
            } else if sval == v.sv_scroll_mass_banishment {
                t[BI_AMASSBAN] += iqty;
            }
        }

        /* Rods */
        TV_ROD => {
            let v = rod_svals(&item_val);
            /* Analyze */
            if sval == v.recall {
                /* Don't count on it if I suck at activations */
                let n = if borg_activate_failure_as( &kit.me(), tval as i32, sval) < 500 {
                    iqty * 100
                } else {
                    iqty
                };
                Traits(&mut kit.borg.trait_)[BI_RECALL] += n;
            } else if sval == v.detection {
                let mut t = Traits(&mut kit.borg.trait_);
                t[BI_ADETTRAP] += iqty * 100;
                t[BI_ADETDOOR] += iqty * 100;
                t[BI_ADETEVIL] += iqty * 100;
            } else if sval == v.illumination {
                Traits(&mut kit.borg.trait_)[BI_ALITE] += iqty * 100;
            } else if sval == v.speed {
                /* Don't count on it if I suck at activations */
                let n = if borg_activate_failure_as( &kit.me(), tval as i32, sval) < 500 {
                    iqty * 100
                } else {
                    iqty
                };
                Traits(&mut kit.borg.trait_)[BI_ASPEED] += n;
            } else if !cfg!(feature = "vanilla-angband") && sval == v.tele_other {
                /* Counted like a wand of teleport other (not in the stock Borg, 0095, #502) */
                Traits(&mut kit.borg.trait_)[BI_ATPORTOTHER] += iqty;
            } else if sval == v.mapping {
                Traits(&mut kit.borg.trait_)[BI_AMAGICMAP] += iqty * 100;
            } else if sval == v.healing {
                /* only +2 per rod because of long charge time. */
                /* Don't count on it if I suck at activations */
                let n = if borg_activate_failure_as( &kit.me(), tval as i32, sval) < 500 {
                    iqty * 3
                } else {
                    iqty + 1
                };
                Traits(&mut kit.borg.trait_)[BI_AHEAL] += n;
            } else if sval == v.light
                || sval == v.fire_bolt
                || sval == v.elec_bolt
                || sval == v.cold_bolt
                || sval == v.acid_bolt
            {
                Traits(&mut kit.borg.trait_)[BI_AROD1] += iqty;
            } else if sval == v.drain_life
                || sval == v.fire_ball
                || sval == v.elec_ball
                || sval == v.cold_ball
                || sval == v.acid_ball
            {
                Traits(&mut kit.borg.trait_)[BI_AROD2] += iqty;
            }
        }

        /* Wands */
        TV_WAND => {
            let v = &item_val;
            let mut t = Traits(&mut kit.borg.trait_);
            /* Analyze each */
            if sval == v.sv_wand_teleport_away {
                t[BI_ATPORTOTHER] += pval;
            }

            if sval == v.sv_wand_stinking_cloud && t[BI_MAXDEPTH] < 30 {
                t[BI_GOOD_W_CHG] += pval;
            }

            if sval == v.sv_wand_magic_missile && t[BI_MAXDEPTH] < 30 {
                t[BI_GOOD_W_CHG] += pval;
            }

            if sval == v.sv_wand_annihilation {
                t[BI_GOOD_W_CHG] += pval;
            }
        }

        /* Staffs */
        TV_STAFF => {
            let v = &item_val;
            /* Analyze */
            if sval == v.sv_staff_teleportation {
                Traits(&mut kit.borg.trait_)[BI_AESCAPE] += iqty;
                if borg_activate_failure_as( &kit.me(), tval as i32, sval) < 500 {
                    Traits(&mut kit.borg.trait_)[BI_AESCAPE] += pval;
                }
            } else {
                let mut t = Traits(&mut kit.borg.trait_);
                if sval == v.sv_staff_speed {
                    t[BI_ASPEED] += pval;
                } else if sval == v.sv_staff_healing {
                    t[BI_AHEAL] += pval;
                } else if sval == v.sv_staff_the_magi {
                    t[BI_ASTFMAGI] += pval;
                } else if sval == v.sv_staff_destruction {
                    t[BI_ASTFDEST] += pval;
                } else if sval == v.sv_staff_power {
                    t[BI_GOOD_S_CHG] += iqty;
                } else if sval == v.sv_staff_holiness {
                    t[BI_GOOD_S_CHG] += iqty;
                    t[BI_AHEAL] += pval;
                }
            }
        }

        /* Flasks */
        TV_FLASK => {
            /* Use as fuel if we equip a lantern */
            if i32::from(kit.items[light].sval) == item_val.sv_light_lantern {
                Traits(&mut kit.borg.trait_)[BI_AFUEL] += iqty;
            }
        }

        /* Torches */
        TV_LIGHT => {
            let torch = item_val.sv_light_torch;
            let l = &kit.items[light];
            /* Use as fuel if it is a torch and we carry a torch */
            if (sval == torch && item.timeout >= 1) && i32::from(l.sval) == torch && l.iqty != 0 {
                Traits(&mut kit.borg.trait_)[BI_AFUEL] += iqty;
            }
        }

        /* Weapons */
        TV_HAFTED | TV_POLEARM | TV_SWORD => {
            /* These items are checked a bit later in a sub routine
             * to notice the flags.  It is done outside this switch.
             */
        }

        /* Shovels and such */
        TV_DIGGING => {
            /* Ignore worthless ones (including cursed) */
            if item.value <= 0 {
                return;
            }
            if item.cursed {
                return;
            }

            /* Do not carry if weak, won't be able to dig anyway */
            if kit.borg.tr(BI_DIG) < BORG_DIG {
                return;
            }

            Traits(&mut kit.borg.trait_)[BI_ADIGGER] += iqty;
        }

        _ => {}
    }
}

pub(super) fn rod_svals(v: &crate::borg_item_val::ItemValState) -> RodSvals {
    RodSvals {
        recall: v.sv_rod_recall,
        detection: v.sv_rod_detection,
        illumination: v.sv_rod_illumination,
        speed: v.sv_rod_speed,
        tele_other: v.sv_rod_teleport_other,
        mapping: v.sv_rod_mapping,
        healing: v.sv_rod_healing,
        light: v.sv_rod_light,
        fire_bolt: v.sv_rod_fire_bolt,
        elec_bolt: v.sv_rod_elec_bolt,
        cold_bolt: v.sv_rod_cold_bolt,
        acid_bolt: v.sv_rod_acid_bolt,
        drain_life: v.sv_rod_drain_life,
        fire_ball: v.sv_rod_fire_ball,
        elec_ball: v.sv_rod_elec_ball,
        cold_ball: v.sv_rod_cold_ball,
        acid_ball: v.sv_rod_acid_ball,
    }
}

/// Helper function -- notice the player inventory (`borg_notice_inventory`).
pub(super) fn borg_notice_inventory(st: &BorgState, kit: &mut Kit) {
    let mut remove_hunger = 0;

    /*** Reset counters ***/

    /* Reset stat potions */
    for i in 0..STAT_MAX as usize {
        kit.borg.need_statgain[i] = false;
        kit.borg.amt_statgain[i] = 0;
    }

    /* Reset books */
    kit.borg.amt_book.fill(0);

    /*** Process the inventory ***/

    /* Scan the inventory (PACK_SLOTS is re-read at each step, as C's
     * macro) */
    let mut i = 0i32;
    while i < i32::from(crate::knowledge::z_info().pack_size) - kit.borg.tr(BI_QUIVER_SLOTS) {
        let item = kit.items[i as usize];
        i += 1;
        let slot = i - 1;

        /* Skip empty items */
        if item.iqty == 0 {
            Traits(&mut kit.borg.trait_)[BI_EMPTY] += 1;
            continue;
        }

        /* special case for ammo outside the quiver. */
        /* this happens when we are deciding what to buy so items */
        /* are put in empty slots */
        if borg_is_ammo(i32::from(item.tval)) {
            borg_notice_ammo(st, kit, crate::borg_types::Slot(slot));
            continue;
        }

        {
            let needs_id = borg_item_note_needs_id_as(&st.store, &kit.me(), &item);
            let mut t = Traits(&mut kit.borg.trait_);

            /* total up the weight of the items */
            t[BI_WEIGHT] += i32::from(borg_item_weight(&item));

            /* Does the borg need to get an ID for it? */
            if needs_id {
                t[BI_ALL_NEED_ID] += 1;
            }

            /* track first uncursable item */
            if item.uncursable {
                t[BI_WHERE_CURSED] |= BORG_INVEN as i32;
                if t[BI_FIRST_CURSED] == 0 {
                    t[BI_FIRST_CURSED] = slot + 1;
                }
            }
        }

        /* Skip un-aware items */
        if !item.aware {
            continue;
        }

        /* count up the items on the borg (do not count artifacts  */
        /* that are not being wielded) */
        kit.borg.has[item.kind as usize] += i32::from(item.iqty);

        /* skip cursed non-artifacts */
        if cursed_nonartifact(&item) {
            continue;
        }

        notice_pack_item(&st.core, &st.game, &st.item_val, kit, &item, &mut remove_hunger);
    }

    /* flasks of oil are ammo at low levels */
    let oil = kit.borg.has[st.item_val.kv_flask_oil as usize];
    if oil != 0 && kit.borg.tr(BI_CLEVEL) < 15 {
        /* only count the first 15 */
        Traits(&mut kit.borg.trait_)[BI_AMISSILES] += if oil < 15 { oil } else { 15 };
    }

    /*** Process the Spells and Prayers ***/
    /*    artifact activations are accounted here
     *  But some artifacts are not counted for two reasons .
     *  1.  Some spells-powers are needed instantly and are considered in
     *  the borg preparation code.  An artifact maybe non-charged at the
     *  moment he needs it.  Then he would need the spell and not be able
     *  to cast it. (ie. teleport, phase)
     *  2.  An artifact may grant a power then he assumes he has infinite
     *  amounts.  He then sells off his scrolls with the duplicate power.
     *  When it comes time to upgrade and swap out the artifact, he won't
     *  because his power drops since he does not have the scrolls anymore.
     *  and he does not buy items first.
     *
     *  A possible solution would be to have him keep a few scrolls as a
     *  back-up, or to remove the bonus for level preparation from borg_power.
     *  Right now I think it is better that he not consider the artifacts
     *  Whose powers are considered in borg_prep.
     */

    /* Handle "satisfy hunger" -> infinite food */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), REMOVE_HUNGER, 80) || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), HERBAL_CURING, 80)
    /* VAMPIRE_STRIKE? */
    {
        Traits(&mut kit.borg.trait_)[BI_FOOD] += 1000;
    }

    /* Handle "identify" -> infinite identifies */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), IDENTIFY_RUNE) {
        Traits(&mut kit.borg.trait_)[BI_AID] += 1000;
    }

    /* Handle "detect traps" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), FIND_TRAPS_DOORS_STAIRS) || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), DETECTION) {
        Traits(&mut kit.borg.trait_)[BI_ADETTRAP] = 1000;
    }

    /* Handle "detect evil & monsters" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), REVEAL_MONSTERS)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), DETECT_LIFE)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), DETECT_EVIL)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), READ_MINDS)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), DETECT_MONSTERS)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), SEEK_BATTLE)
    {
        Traits(&mut kit.borg.trait_)[BI_ADETEVIL] = 1000;
    }

    /* Handle DETECTION */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), DETECTION) || equips!(st, kit, enlightenment) || equips!(st, kit, clairvoyance) {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_ADETDOOR] = 1000;
        t[BI_ADETTRAP] = 1000;
        t[BI_ADETEVIL] = 1000;
    }

    /* Handle "See Invisible" in a special way. */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), SENSE_INVISIBLE) {
        Traits(&mut kit.borg.trait_)[BI_DINV] = 1;
    }

    /* Handle "magic mapping" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), SENSE_SURROUNDINGS)
        || equips!(st, kit, detect_all)
        || equips!(st, kit, mapping)
    {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_ADETDOOR] = 1000;
        t[BI_ADETTRAP] = 1000;
        t[BI_AMAGICMAP] = 1000;
    }

    /* Handle "call lite" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), LIGHT_ROOM)
        || equips!(st, kit, light)
        || equips!(st, kit, illumination)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), CALL_LIGHT)
    {
        Traits(&mut kit.borg.trait_)[BI_ALITE] += 1000;
    }

    /* Handle PROTECTION_FROM_EVIL */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), PROTECTION_FROM_EVIL)
        || equips!(st, kit, protevil)
        || kit.borg.has[st.item_val.kv_staff_holiness as usize] != 0
        || equips!(st, kit, staff_holy)
    {
        Traits(&mut kit.borg.trait_)[BI_APFE] += 1000;
    }

    /* Handle "rune of protection" glyph" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), GLYPH_OF_WARDING) || equips!(st, kit, glyph) {
        Traits(&mut kit.borg.trait_)[BI_AGLYPH] += 1000;
    }

    /* Handle "detect traps/doors" */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), FIND_TRAPS_DOORS_STAIRS) {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_ADETDOOR] = 1000;
        t[BI_ADETTRAP] = 1000;
    }

    /* Handle ENCHANT_WEAPON */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), ENCHANT_WEAPON, 65) || equips!(st, kit, enchant_weapon) {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_AENCH_TOH] += 1000;
        t[BI_AENCH_TOD] += 1000;
        t[BI_AENCH_SWEP] += 1000;
    }
    if equips!(st, kit, enchant_tohit) {
        Traits(&mut kit.borg.trait_)[BI_AENCH_TOH] += 1000;
    }
    if equips!(st, kit, enchant_todam) {
        Traits(&mut kit.borg.trait_)[BI_AENCH_TOD] += 1000;
    }

    /* Handle "Brand Weapon (bolts)" */
    if equips!(st, kit, firebrand) || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), BRAND_AMMUNITION, 65) {
        Traits(&mut kit.borg.trait_)[BI_ABRAND] += 1000;
    }

    /* Handle "enchant armor" */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), ENCHANT_ARMOUR, 65)
        || equips!(st, kit, enchant_armor)
        || equips!(st, kit, enchant_armor2)
    {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_AENCH_ARM] += 1000;
        t[BI_AENCH_SARM] += 1000;
    }

    /* Handle Diggers (stone to mud) */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), TURN_STONE_TO_MUD, 40) || equips!(st, kit, stone_to_mud) || {
        let s = st.item_val.sv_ring_digging;
        borg_equips_ring_as( &kit.me(), s)
    } {
        Traits(&mut kit.borg.trait_)[BI_ADIGGER] += 1;
    }

    /* Handle recall */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), WORD_OF_RECALL, 40)
        || (kit.borg.tr(BI_CDEPTH) == 100 && borg_spell_legal_as(&st.game, &st.magic, &kit.me(), WORD_OF_RECALL))
    {
        Traits(&mut kit.borg.trait_)[BI_RECALL] += 1000;
    }
    if equips!(st, kit, recall) {
        Traits(&mut kit.borg.trait_)[BI_RECALL] += 1;
    }

    /* Handle teleport_level */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), TELEPORT_LEVEL, 20) {
        Traits(&mut kit.borg.trait_)[BI_ATELEPORTLVL] += 1000;
    }

    /* Handle PhaseDoor spell carefully */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), PHASE_DOOR, 3) {
        Traits(&mut kit.borg.trait_)[BI_APHASE] += 1000;
    }
    if equips!(st, kit, tele_phase) {
        Traits(&mut kit.borg.trait_)[BI_APHASE] += 1;
    }

    /* Handle teleport spell carefully */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), TELEPORT_SELF, 1)
        || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), PORTAL, 1)
        || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), SHADOW_SHIFT, 1)
        || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), DIMENSION_DOOR, 1)
    {
        Traits(&mut kit.borg.trait_)[BI_ATELEPORT] += 1000;
    }
    if equips!(st, kit, tele_long) {
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_AESCAPE] += 1;
        t[BI_ATELEPORT] += 1;
    }

    /* Handle teleport away */
    if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), TELEPORT_OTHER, 40) {
        Traits(&mut kit.borg.trait_)[BI_ATPORTOTHER] += 1000;
    }

    /* Handle Holy Word prayer just to see if legal */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), HOLY_WORD) {
        Traits(&mut kit.borg.trait_)[BI_AHWORD] += 1000;
    }

    /* speed spells HASTE*/
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), HASTE_SELF)
        || equips!(st, kit, haste)
        || equips!(st, kit, haste1)
        || equips!(st, kit, haste2)
    {
        Traits(&mut kit.borg.trait_)[BI_ASPEED] += 1000;
    }

    /* Handle "cure light wounds" */
    if equips!(st, kit, cure_light) {
        Traits(&mut kit.borg.trait_)[BI_ACLW] += 1000;
    }

    /* Handle "cure serious wounds" */
    if equips!(st, kit, cure_serious) {
        Traits(&mut kit.borg.trait_)[BI_ACSW] += 1000;
    }

    /* Handle "cure critical wounds" */
    if equips!(st, kit, cure_critical) {
        Traits(&mut kit.borg.trait_)[BI_ACCW] += 1000;
    }

    /* Handle "heal" */
    if equips!(st, kit, cure_full)
        || equips!(st, kit, cure_full2)
        || equips!(st, kit, cure_nonorlybig)
        || equips!(st, kit, heal1)
        || equips!(st, kit, heal2)
        || equips!(st, kit, heal3)
        || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), HEALING)
    {
        Traits(&mut kit.borg.trait_)[BI_AHEAL] += 1000;
    }

    /* Handle "fix exp" */
    if equips!(st, kit, cure_nonorlybig)
        || equips!(st, kit, restore_exp)
        || equips!(st, kit, restore_st_lev)
        || equips!(st, kit, restore_life)
    {
        Traits(&mut kit.borg.trait_)[BI_HASFIXEXP] = 1;
    }

    /* Handle REMEMBRANCE -- is just as good as Hold Life */
    if borg_spell_legal_as(&st.game, &st.magic, &kit.me(), REMEMBRANCE)
        || equips!(st, kit, cure_nonorlybig)
        || equips!(st, kit, restore_exp)
        || equips!(st, kit, restore_st_lev)
        || equips!(st, kit, restore_life)
    {
        Traits(&mut kit.borg.trait_)[BI_HLIFE] = 1;
    }

    /* Handle "recharge" */
    if equips!(st, kit, recharge) || borg_spell_legal_as(&st.game, &st.magic, &kit.me(), RECHARGING) {
        Traits(&mut kit.borg.trait_)[BI_ARECHARGE] += 1000;
    }

    /*** Process the Needs ***/

    /* No need for fuel if we know it doesn't need it */
    let light = inven_wield() as usize + 5;
    if of_has(&kit.items[light].flags, OF_NO_FUEL) || kit.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        Traits(&mut kit.borg.trait_)[BI_AFUEL] += 1000;
    }

    /* No need to *buy* stat increase potions */
    for (bi, s) in [
        (BI_CSTR, STAT_STR),
        (BI_CINT, STAT_INT),
        (BI_CWIS, STAT_WIS),
        (BI_CDEX, STAT_DEX),
        (BI_CCON, STAT_CON),
    ] {
        if kit.borg.tr(bi) < 18 + 100 {
            kit.borg.need_statgain[s as usize] = true;
        }
    }

    let mut t = Traits(&mut kit.borg.trait_);

    /* No need for experience repair */
    if t[BI_ISFIXEXP] == 0 {
        t[BI_HASFIXEXP] = 1;
    }

    /* Correct the high and low calorie foods */
    t[BI_FOOD] += t[BI_FOOD_HI];
    t[BI_FOOD] += t[BI_FOOD_LO];

    /* With no other food, Remove Hunger scrolls are the food supply */
    /* (the stock Borg has no such fallback, 0090, #502) */
    if !cfg!(feature = "vanilla-angband") && t[BI_FOOD] == 0 {
        t[BI_FOOD] = remove_hunger;
    }

    /* If weak, do not count food spells */
    if t[BI_ISWEAK] != 0 && t[BI_FOOD] >= 1000 {
        t[BI_FOOD] -= 1000;
    }
}
