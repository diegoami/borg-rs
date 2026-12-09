//! Port of `borg-recover.c`: attempt to recover from damage and such after
//! a battle.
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

use crate::borg_danger::Means;
use crate::borg_danger::borg_danger;
use crate::borg_inventory::borg_slot;
use crate::borg_execute::{borg_execute, Command};
use crate::borg_io::borg_note;
use crate::borg_item_use::{
    borg_activate_item, borg_eat, borg_quaff_crit, borg_quaff_potion, borg_read_scroll,
    borg_use_staff_fail, borg_zap_rod,
};
use crate::borg_light::{borg_check_light_only, borg_maintain_light, BorgNeed};
use crate::borg_magic::{borg_spell, borg_spell_okay};
use crate::borg_flow_misc;
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, CURE_POISON, HEALING, HERBAL_CURING, HEROISM, HOLY_WORD, MINOR_HEALING,
    RECHARGING, REMEMBRANCE, REMOVE_HUNGER, RESTORATION, REVITALIZE, UNHOLY_REPRIEVE,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CRSFEAR, BI_CURHP, BI_CURSP, BI_FOOD, BI_ISAFRAID, BI_ISBLIND,
    BI_ISCONFUSED, BI_ISCUT, BI_ISFIXALL, BI_ISFIXCON, BI_ISFIXDEX, BI_ISFIXEXP, BI_ISFIXINT,
    BI_ISFIXSTR, BI_ISFIXWIS, BI_ISHEAVYSTUN, BI_ISHUNGRY, BI_ISIMAGE, BI_ISPOISONED, BI_ISSTUN,
    BI_ISWEAK, BI_MAXHP, BI_MAXSP,
};
use crate::headers::list_tvals_h::{TV_FOOD, TV_MUSHROOM, TV_ROD};
use crate::state::BorgState;

/// `GOAL_RECOVER` (borg-flow.h): the goal of flowing somewhere safe to rest.
const GOAL_RECOVER: i16 = 9;

/// The rest keys `R`, `c`, Enter (`c` is `'&'` or `'*'`).
fn rest(cmds: &crate::borg_execute::CommandLog, c: u8) {
    borg_execute(cmds, Command::RestMode(c));
}

/// `borg_items[borg_slot(TV_ROD, sval)].pval == 0`: the rod is charging.
///
/// Like C, this assumes the slot exists (the caller has checked
/// `borg.has[kind]`); a missing rod would index `borg_items[-1]` in C and
/// panics here.
fn rod_charging(m: &Means, sval: i32) -> bool {
    let slot = borg_slot(m, TV_ROD as i32, sval).expect("the rod is carried");
    m.items.items[slot.ix()].pval == 0
}

/// Attempt to recover from damage and such after a battle.
///
/// Note that resting while in danger is counter-productive, unless
/// the danger is low, in which case it may induce "farming".
///
/// Note that resting while recall is active will often cause you
/// to lose hard-won treasure from nasty monsters, so we disable
/// resting when waiting for recall in the dungeon near objects.
///
/// First we try spells/prayers, which are "free", and then we
/// try food, potions, scrolls, staffs, rods, artifacts, etc.
///
/// XXX XXX XXX
/// Currently, we use healing spells as if they were "free", but really,
/// this is only true if the "danger" is less than the "reward" of doing
/// the healing spell, and if there are no monsters which might soon step
/// around the corner and attack.
pub fn borg_recover(st: &mut BorgState, rng: &mut dyn crate::rng::Draw) -> bool {
    /*** Handle annoying situations ***/
    let need = borg_maintain_light(st);
    if need == BorgNeed::MetNeed {
        return true;
    } else if need == BorgNeed::UnmetNeed {
        borg_note(&st.log, "# Need to refuel but cant!");
    }

    /*** Do not recover when in danger ***/

    // Look around for danger
    let p = borg_danger(st, st.borg.c, 1, true, false);

    // Never recover in dangerous situations
    if p > i32::from(st.borg.avoidance) / 4 {
        return false;
    }

    /*** Roll for "paranoia" ***/

    // Base roll
    let mut q = rng.randint0(100);

    // Half dead
    if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
        q -= 10;
    }

    // Almost dead
    if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 4 {
        q -= 10;
    }

    /*** Use "cheap" cures ***/

    // Cure stun
    if st.borg.tr(BI_ISSTUN) != 0
        && q < 75
        && (borg_activate_item(st, st.act.cure_body)
            || borg_activate_item(st, st.act.cure_critical)
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_temp)
            || borg_activate_item(st, st.act.heal3)
            || borg_spell(st, MINOR_HEALING)
            || borg_spell(st, HEALING)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, HOLY_WORD))
    {
        borg_note(&st.log, &format!("# Cure Stun - danger {p}"));
        return true;
    }

    // Cure stun
    if st.borg.tr(BI_ISHEAVYSTUN) != 0
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            || borg_activate_item(st, st.act.cure_body)
            || borg_activate_item(st, st.act.cure_critical)
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_temp)
            || borg_activate_item(st, st.act.heal3)
            || borg_spell(st, MINOR_HEALING)
            || borg_spell(st, HEALING)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, HOLY_WORD))
    {
        borg_note(&st.log, &format!("# Cure Heavy Stun - danger {p}"));
        return true;
    }

    // Cure cuts
    if st.borg.tr(BI_ISCUT) != 0
        && q < 75
        && (borg_activate_item(st, st.act.cure_light)
            || borg_spell(st, MINOR_HEALING)
            || borg_spell(st, HEALING)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, HOLY_WORD))
    {
        borg_note(&st.log, &format!("# Cure Cuts - danger {p}"));
        return true;
    }

    // Cure poison
    if st.borg.tr(BI_ISPOISONED) != 0
        && q < 75
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, CURE_POISON))
    {
        borg_note(&st.log, &format!("# Cure poison - danger {p}"));
        return true;
    }

    // Cure fear
    if st.borg.tr(BI_ISAFRAID) != 0
        && st.borg.tr(BI_CRSFEAR) == 0
        && q < 75
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_spell(st, HEROISM)
            || borg_spell(st, BERSERK_STRENGTH)
            || borg_spell(st, HOLY_WORD))
    {
        borg_note(&st.log, &format!("# Cure fear - danger {p}"));
        return true;
    }

    // Satisfy hunger
    if (st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0)
        && q < 75
        && (borg_spell(st, REMOVE_HUNGER) || borg_spell(st, HERBAL_CURING))
    {
        return true;
    }

    // Hallucination
    if st.borg.tr(BI_ISIMAGE) != 0
        && q < 75
        && borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
    {
        return true;
    }

    // Heal damage
    if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2
        && q < 75
        && p == 0
        && st.borg.tr(BI_CURSP) > st.borg.tr(BI_MAXSP) / 4
        && (borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            || borg_spell(st, HEALING)
            || borg_spell(st, HOLY_WORD)
            || borg_spell(st, MINOR_HEALING)
            || borg_spell(st, HEROISM))
    {
        borg_note(&st.log, "# heal damage (recovering)");
        return true;
    }

    // cure experience loss with prayer
    if st.borg.tr(BI_ISFIXEXP) != 0
        && (borg_activate_item(st, st.act.restore_exp)
            || borg_activate_item(st, st.act.restore_st_lev)
            || borg_activate_item(st, st.act.restore_life)
            || borg_spell(st, REVITALIZE)
            || borg_spell(st, REMEMBRANCE)
            || (st.borg.tr(BI_CURHP) > 90 && borg_spell(st, UNHOLY_REPRIEVE)))
    {
        return true;
    }

    // cure stat drain with prayer
    if (st.borg.tr(BI_ISFIXSTR) != 0
        || st.borg.tr(BI_ISFIXINT) != 0
        || st.borg.tr(BI_ISFIXWIS) != 0
        || st.borg.tr(BI_ISFIXDEX) != 0
        || st.borg.tr(BI_ISFIXCON) != 0
        || st.borg.tr(BI_ISFIXALL) != 0)
        && (borg_spell(st, RESTORATION) || borg_spell(st, REVITALIZE))
    {
        return true;
    }

    // cure stat drain with prayer
    if (st.borg.tr(BI_ISFIXSTR) != 0 || st.borg.tr(BI_ISFIXINT) != 0 || st.borg.tr(BI_ISFIXCON) != 0)
        && st.borg.tr(BI_CURHP) > 90
        && borg_spell(st, UNHOLY_REPRIEVE)
    {
        return true;
    }

    /*** Use "expensive" cures ***/

    // Cure stun
    // (the HEAL1 and HEAL2 activations cure only cuts, not stun; patch 0134)
    if st.borg.tr(BI_ISSTUN) != 0
        && q < 25
        && (borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_healing)
            // the stock Borg also tries the HEAL1 and HEAL2 activations (#502)
            || (cfg!(feature = "vanilla-angband") && (borg_activate_item(st, st.act.heal1) || borg_activate_item(st, st.act.heal2)))
            || borg_quaff_crit(st, false, rng))
    {
        return true;
    }

    // Cure heavy stun
    if st.borg.tr(BI_ISHEAVYSTUN) != 0
        && q < 95
        && (borg_quaff_crit(st, true, rng)
            || borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_healing)
            // the stock Borg also tries the HEAL1 and HEAL2 activations (#502)
            || (cfg!(feature = "vanilla-angband") && (borg_activate_item(st, st.act.heal1) || borg_activate_item(st, st.act.heal2))))
    {
        return true;
    }

    // Cure cuts
    if st.borg.tr(BI_ISCUT) != 0
        && q < 25
        && (borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_healing)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_quaff_crit(st, st.borg.tr(BI_CURHP) < 10, rng))
    {
        return true;
    }

    // Cure poison
    if st.borg.tr(BI_ISPOISONED) != 0
        && q < 25
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_poison)
            || borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_waybread)
            || borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            || borg_quaff_crit(st, st.borg.tr(BI_CURHP) < 10, rng)
            || borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_curing)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_activate_item(st, st.act.food_waybread))
    {
        return true;
    }

    // Cure blindness
    // (Waybread cures only poison, so it is not tried here; patch 0134)
    if st.borg.tr(BI_ISBLIND) != 0
        && q < 25
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            // the stock Borg also tries Waybread, eaten and activated (#502)
            || (cfg!(feature = "vanilla-angband") && borg_eat(st, TV_FOOD as i32, st.item_val.sv_food_waybread))
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_crit(st, false, rng)
            || borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_zap_rod(st, st.item_val.sv_rod_curing)
            || (cfg!(feature = "vanilla-angband") && borg_activate_item(st, st.act.food_waybread)))
    {
        return true;
    }

    // Cure confusion
    if st.borg.tr(BI_ISCONFUSED) != 0
        && q < 25
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_crit(st, false, rng)
            || borg_use_staff_fail(st, st.item_val.sv_staff_curing)
            || borg_activate_item(st, st.act.cure_confusion)
            || borg_zap_rod(st, st.item_val.sv_rod_curing))
    {
        return true;
    }

    // Cure fear
    if st.borg.tr(BI_ISAFRAID) != 0
        && st.borg.tr(BI_CRSFEAR) == 0
        && q < 25
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_boldness)
            || borg_quaff_potion(st, st.item_val.sv_potion_heroism)
            || borg_quaff_potion(st, st.item_val.sv_potion_berserk)
            || borg_activate_item(st, st.act.rem_fear_pois))
    {
        return true;
    }

    // Satisfy hunger
    if (st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0)
        && q < 25
        && (borg_read_scroll(st, st.item_val.sv_scroll_satisfy_hunger)
            || borg_activate_item(st, st.act.satisfy))
    {
        return true;
    }

    // Heal damage
    if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2
        && q < 25
        && (borg_zap_rod(st, st.item_val.sv_rod_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_crit(st, false, rng)
            || borg_activate_item(st, st.act.cure_serious))
    {
        return true;
    }

    // Rest to recharge Rods of Healing or Recall
    let kv_recall = st.item_val.kv_rod_recall as usize;
    let kv_healing = st.item_val.kv_rod_healing as usize;
    if (st.borg.has[kv_recall] != 0 || st.borg.has[kv_healing] != 0)
        // Step 1.  Recharge just 1 rod.
        && ((st.borg.has[kv_healing] != 0 && rod_charging(&Means::of(st), st.item_val.sv_rod_healing))
            || (st.borg.has[kv_recall] != 0 && rod_charging(&Means::of(st), st.item_val.sv_rod_recall)))
        // Mages can cast the recharge spell

        // Rest until at least one recharges
        && st.borg.tr(BI_ISWEAK) == 0
        && st.borg.tr(BI_ISCUT) == 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && st.borg.tr(BI_ISPOISONED) == 0
        && borg_flow_misc::borg_check_rest(st, st.borg.c)
        && !borg_spell_okay(&Means::of(st), RECHARGING)
    {
        borg_note(&st.log, "# Resting to recharge a rod...");

        // Reset the Bouncing-borg Timer
        st.borg.antibounce_count = 0;

        // Rest until done
        borg_execute(&st.cmds, Command::RestTurns(100));

        // I'm not in a store
        st.borg.in_shop = false;

        return true;
    }

    /*** Just Rest ***/

    // Rest until healed
    let sp_tenths = if st.borg.tr(BI_CDEPTH) > 85 { 7 } else { 6 };
    if st.borg.tr(BI_ISBLIND) == 0
        && st.borg.tr(BI_ISPOISONED) == 0
        && st.borg.tr(BI_ISCUT) == 0
        && st.borg.tr(BI_ISWEAK) == 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && (st.borg.tr(BI_ISCONFUSED) != 0
            || st.borg.tr(BI_ISIMAGE) != 0
            || st.borg.tr(BI_ISAFRAID) != 0
            || st.borg.tr(BI_ISSTUN) != 0
            || st.borg.tr(BI_ISHEAVYSTUN) != 0
            || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP)
            || st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) * sp_tenths / 10)
        && borg_flow_misc::borg_check_rest(st, st.borg.c)
        && !st.borg.mon.scary
        && p <= i32::from(
            st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize],
        )
        && st.borg.goal.type_0 != GOAL_RECOVER
    {
        // check for then call lite in dark room before resting
        if !borg_check_light_only(st) {
            borg_note(&st.log, "# Resting to recover HP/SP...");

            // Rest until done
            rest(&st.cmds, b'&');

            // Reset anti-bounce count, we need to be here
            st.borg.antibounce_count = 0;

            // reset the inviso clock to avoid loops
            st.borg.need_see_invis = st.borg.time.now;

            return true;
        } else {
            // Must have been a dark room
            borg_note(&st.log, "# Lighted the darkened room instead of resting.");
            return true;
        }
    }

    // Hack to recharge mana if a low level mage or priest
    if st.borg.tr(BI_MAXSP) != 0
        && (st.borg.tr(BI_CLEVEL) <= 40 || st.borg.tr(BI_CDEPTH) >= 85)
        && st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) * 8 / 10
        && p < i32::from(st.borg.avoidance) / 10
        && borg_flow_misc::borg_check_rest(st, st.borg.c)
        && st.borg.tr(BI_ISWEAK) == 0
        && st.borg.tr(BI_ISCUT) == 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && st.borg.tr(BI_ISPOISONED) == 0
        && st.borg.tr(BI_FOOD) > 2
    {
        borg_note(&st.log, &format!("# Resting to gain Mana. (danger {p})..."));

        // Rest until done
        rest(&st.cmds, b'*');

        // I'm not in a store
        st.borg.in_shop = false;

        return true;
    }

    // Nope
    false
}
