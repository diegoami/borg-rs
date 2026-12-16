//! Healing and curing: the rods, the amounts, the stats to fix (`borg_heal`).
//!
//! Moved from `borg_caution.rs` (Track O2, O14), no body changed.

use crate::borg_danger::Means;
use super::*;

/// `!borg.trait[BI_ATELEPORT] && !borg.trait[BI_AESCAPE]) || rod_good`: may
/// the Borg use its healing rod (it is kept for when it cannot escape)?
pub(super) fn rod_ok(borg: &crate::borg::Borg, rod_good: bool) -> bool {
    (borg.tr(BI_ATELEPORT) == 0 && borg.tr(BI_AESCAPE) == 0) || rod_good
}

/// `*_heal = (hp_down * pct / 100)`, at least `min`.
pub(super) fn heal_amount(hp_down: i32, pct: i32, min: i32) -> i32 {
    let v = hp_down * pct / 100;
    if v < min {
        min
    } else {
        v
    }
}

/// How many stat drains are worth a Life potion against Morgoth
/// (`stats_needing_fix`).
pub(super) fn stats_needing_fix(borg: &crate::borg::Borg) -> i32 {
    let tr = |i| borg.tr(i);
    let mut n = 0;
    for f in [BI_ISFIXSTR, BI_ISFIXINT, BI_ISFIXWIS, BI_ISFIXDEX, BI_ISFIXCON] {
        if tr(f) != 0 {
            n += 1;
        }
    }

    // Special cases get a second vote
    let class = tr(BI_CLASS);
    if class == CLASS_MAGE && tr(BI_ISFIXINT) != 0 {
        n += 1;
    }
    if class == CLASS_PRIEST && tr(BI_ISFIXWIS) != 0 {
        n += 1;
    }
    if class == CLASS_DRUID && tr(BI_ISFIXWIS) != 0 {
        n += 1;
    }
    if class == CLASS_NECROMANCER && tr(BI_ISFIXINT) != 0 {
        n += 1;
    }
    if class == CLASS_WARRIOR && tr(BI_ISFIXCON) != 0 {
        n += 1;
    }
    if tr(BI_MAXHP) <= 850 && tr(BI_ISFIXCON) != 0 {
        n += 1;
    }
    if tr(BI_MAXHP) <= 700 && tr(BI_ISFIXCON) != 0 {
        n += 3;
    }
    if class == CLASS_PRIEST && tr(BI_MAXSP) < 100 && tr(BI_ISFIXWIS) != 0 {
        n += 5;
    }
    if class == CLASS_MAGE && tr(BI_MAXSP) < 100 && tr(BI_ISFIXINT) != 0 {
        n += 5;
    }
    n
}

/// Try healing.
///
/// This function tries to heal the borg before trying to flee.
/// The ez_heal items (*Heal* and Life) are reserved for Morgoth.
/// In severe emergencies the borg can drink an ez_heal item but that is
/// checked in borg_caution().  He should bail out of the fight before
/// using an ez_heal.
///
/// Divides by `BI_MAXHP` like C (0 panics where C would trap).
pub(super) fn borg_heal(st: &mut BorgState, danger: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let allow_fail = 15;
    let avoidance = |st: &BorgState| i32::from(st.borg.avoidance);

    let hp_down = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    let pct_down = (st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP)) * 100 / st.borg.tr(BI_MAXHP);
    // Cure Light, Serious and Critical Wounds heal a fixed 20, 40 and 60
    // hit points (object.txt HEAL_HP dice, no percentage part) - patch 0133.
    // cmw_heal (30%, at least 50) is computed in C but never used.
    let (clw_heal, csw_heal, ccw_heal) = if cfg!(feature = "vanilla-angband") {
        (heal_amount(hp_down, 15, 15), heal_amount(hp_down, 20, 25), heal_amount(hp_down, 25, 30))
    } else {
        (20, 40, 60)
    };
    let heal_heal = heal_amount(hp_down, 35, 300);

    // Quick check for rod success (used later on)
    let mut rod_good = false;
    if borg_slot(&Means::of(st), TV_ROD as i32, st.item_val.sv_rod_healing).is_some() {
        // Reasonable chance of success
        if borg_activate_failure(&Means::of(st), TV_ROD as i32, st.item_val.sv_rod_healing) < 500 {
            rod_good = true;
        }
    }

    // when fighting Morgoth, we want the borg to use Life potion to fix his
    // stats.  So we need to add up the ones that are dropped.
    let stats_needing_fix = stats_needing_fix(&st.borg);

    // Heal when confused. This is deadly.
    // This is checked twice, once, here, to see if he is in low danger
    // and again at the end of borg_caution, when all other avenues have
    // failed
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        if pct_down >= 80
            && danger - heal_heal < st.borg.tr(BI_CURHP)
            && borg_quaff_potion(st, st.item_val.sv_potion_healing)
        {
            borg_note(&st.log, "# Fixing Confusion. Level 1");
            return true;
        }
        if pct_down >= 85
            && danger >= st.borg.tr(BI_CURHP) * 2
            && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(&st.log, "# Fixing Confusion. Level 1.a");
            return true;
        }
        if danger < st.borg.tr(BI_CURHP) + csw_heal
            && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                || borg_quaff_crit(st, false, rng)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
                || borg_activate_item(st, st.act.cure_confusion)
                || borg_use_staff_fail(st, st.item_val.sv_staff_curing))
        {
            borg_note(&st.log, "# Fixing Confusion. Level 2");
            return true;
        }

        // If my ability to use a teleport staff is really
        // bad, then I should heal up then use the staff.
        // Check for a charged teleport staff
        if borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_teleportation) {
            // check my skill, drink a potion
            if borg_activate_failure(&Means::of(st), TV_STAFF as i32, st.item_val.sv_staff_teleportation)
                > 650
                && danger < (avoidance(st) + ccw_heal) * 15 / 10
                && (borg_quaff_crit(st, true, rng)
                    || borg_quaff_potion(st, st.item_val.sv_potion_healing))
            {
                borg_note(&st.log, "# Fixing Confusion. Level 3");
                return true;
            }
            // However, if I am in really big trouble and there is no way
            // I am going to be able to survive another round, take my
            // chances on the staff.
            else if danger > avoidance(st) * 2 {
                borg_note(&st.log, "# Too scary to fix Confusion. Level 4");
                return false;
            }
        } else {
            // If I do not have a staff to teleport, take the potion
            // and try to fix the confusion
            if borg_quaff_crit(st, true, rng)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            {
                borg_note(&st.log, "# Fixing Confusion. Level 5");
                return true;
            }
        }
    }
    // Heal when blind. This is deadly.
    if st.borg.tr(BI_ISBLIND) != 0 && rng.randint0(100) < 85 {
        // if in extreme danger, use teleport then fix the
        // blindness later.
        // Check for a charged teleport staff
        if danger > avoidance(st) * 25 / 10
            && borg_equips_staff_fail(&Means::of(st), st.item_val.sv_staff_teleportation)
        {
            return false;
        }
        if hp_down >= 300 && borg_quaff_potion(st, st.item_val.sv_potion_healing) {
            return true;
        }
        // Warriors with ESP won't need it so quickly
        if !(st.borg.tr(BI_CLASS) == CLASS_WARRIOR
            && st.borg.tr(BI_CURHP) > st.borg.tr(BI_MAXHP) / 4
            && st.borg.tr(BI_ESP) != 0)
            && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                || borg_quaff_crit(st, true, rng)
                || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
                || borg_use_staff_fail(st, st.item_val.sv_staff_curing)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing))
        {
            borg_note(&st.log, "# Fixing Blindness.");
            return true;
        }
    }

    // We generally try to conserve ez-heal pots
    if (st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0)
        && (hp_down >= 400 || (danger > st.borg.tr(BI_CURHP) * 5 && hp_down > 100))
        && borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
    {
        borg_note(&st.log, "# Fixing Confusion/Blind.");
        return true;
    }

    // Healing and fighting Morgoth.
    if st.borg.near.unique >= 10
        && st.borg.tr(BI_CURHP) <= 700
        && ((st.borg.tr(BI_CURHP) > 250 && borg_spell_fail(st, HOLY_WORD, 14))
            // Choose Life over *Healing* to fix stats
            || (stats_needing_fix >= 5 && borg_quaff_potion(st, st.item_val.sv_potion_life))
            // Choose Life over Healing if way down on pts
            || (hp_down > 500
                && {
                    let sv = st.item_val.sv_potion_star_healing;
                    let k = borg_lookup_kind(st, TV_POTION as i32, sv);
                    st.borg.has[k as usize]
                } <= 0
                && borg_quaff_potion(st, st.item_val.sv_potion_life))
            || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            || (st.borg.tr(BI_CURHP) < 250 && borg_spell_fail(st, HOLY_WORD, 5))
            || (st.borg.tr(BI_CURHP) > 550 && borg_spell_fail(st, HOLY_WORD, 15))
            || borg_spell_fail(st, HEALING, 15)
            || borg_quaff_potion(st, st.item_val.sv_potion_life)
            || borg_zap_rod(st, st.item_val.sv_rod_healing))
    {
        borg_note(&st.log, "# Healing in Questor Combat.");
        return true;
    }

    // restore Mana
    // note, blow the staff charges easy because the staff will not last.
    if st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) / 5
        && rng.randint0(100) < 50
        && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
            || borg_activate_item(st, st.act.staff_magi))
    {
        borg_note(&st.log, "# Use Magi Staff");
        return true;
    }
    // blowing potions is harder
    // NOTE: must have enough mana to keep up or do a HEAL
    if (st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) / 10
        || (st.borg.tr(BI_CURSP) < 70 && st.borg.tr(BI_MAXSP) > 200))
        // use the potion if battling a unique and not too dangerous
        && (st.borg.near.unique >= 10
            || (st.borg.near.unique != 0 && danger < avoidance(st) * 2)
            || (st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) == 0
                && danger > avoidance(st)))
        && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
            || borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
            || borg_activate_item(st, st.act.staff_magi))
    {
        borg_note(&st.log, "# Restored My Mana");
        return true;
    }

    // if unhurt no healing needed
    if hp_down == 0 {
        return false;
    }

    // Don't bother healing if not in danger
    if danger == 0 && st.borg.tr(BI_ISPOISONED) == 0 && st.borg.tr(BI_ISCUT) == 0 {
        return false;
    }

    // Restoring while fighting Morgoth
    if stats_needing_fix >= 5
        && st.borg.near.unique >= 10
        && st.borg.tr(BI_CURHP) > 650
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_restoring)
            || borg_activate_item(st, st.act.restore_all))
    {
        borg_note(&st.log, "# Trying to fix stats in combat.");
        return true;
    }

    // No further Healing considerations if fighting Questors
    if st.borg.near.unique >= 10 {
        // No further healing considerations right now
        return false;
    }

    // Heal when wounded a percent of the time
    let mut chance = rng.randint0(100);

    // if we are fighting a unique increase the odds of healing
    if st.borg.near.unique != 0 {
        chance += 10;
    }

    // if danger is close to the hp and healing will help, do it
    if danger >= st.borg.tr(BI_CURHP) && danger < st.borg.tr(BI_MAXHP) {
        chance += 75;
    } else if st.borg.tr(BI_CLASS) != CLASS_PRIEST && st.borg.tr(BI_CLASS) != CLASS_PALADIN {
        chance -= 25;
    }

    // Risky Borgs are less likely to heal in the fight
    if st.cfg(BORG_PLAYS_RISKY) != 0 {
        chance -= 5;
    }

    if ((pct_down <= 15 && chance < 98)
        || ((16..=25).contains(&pct_down) && chance < 95)
        || ((26..=50).contains(&pct_down) && chance < 80)
        || ((51..=65).contains(&pct_down) && chance < 50)
        || ((66..=74).contains(&pct_down) && chance < 25)
        || (pct_down >= 75 && chance < 1))
        && (st.borg.tr(BI_ISHEAVYSTUN) == 0
            && st.borg.tr(BI_ISSTUN) == 0
            && st.borg.tr(BI_ISPOISONED) == 0
            && st.borg.tr(BI_ISCUT) == 0)
    {
        return false;
    }

    // Cure light Wounds (20)
    if pct_down >= 30
        && (pct_down <= 40 || st.borg.tr(BI_CLEVEL) < 10)
        && danger < st.borg.tr(BI_CURHP) + clw_heal
        && clw_heal > danger / 3 // No rope-a-doping
        && (borg_spell_fail(st, MINOR_HEALING, allow_fail)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_activate_item(st, st.act.cure_light))
    {
        borg_note(&st.log, "# Healing Level 1.");
        return true;
    }
    // Cure Serious Wounds (40)
    if pct_down >= 40
        && (pct_down <= 50 || st.borg.tr(BI_CLEVEL) < 20)
        && danger < st.borg.tr(BI_CURHP) + csw_heal
        && csw_heal > danger / 3 // No rope-a-doping
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_activate_item(st, st.act.cure_serious))
    {
        borg_note(&st.log, "# Healing Level 2.");
        return true;
    }

    // Cure Critical Wounds (60)
    if (50..=55).contains(&pct_down)
        && danger < st.borg.tr(BI_CURHP) + ccw_heal
        && ccw_heal > danger / 3 // No rope-a-doping
        && (borg_activate_item(st, st.act.cure_critical) || borg_quaff_crit(st, false, rng))
    {
        borg_note(&st.log, "# Healing Level 3.");
        return true;
    }

    // If in danger try  one more Cure Critical if it will help
    if danger >= st.borg.tr(BI_CURHP)
        && danger < st.borg.tr(BI_MAXHP)
        && st.borg.tr(BI_CURHP) < 50
        && danger < ccw_heal
        && borg_quaff_crit(st, true, rng)
    {
        borg_note(&st.log, "# Healing Level 5.");
        return true;
    }

    // if deep, and low on HP, but in a zero danger spot, drink some CCW to
    // add a few HP before resting
    if st.borg.tr(BI_CDEPTH) >= 80
        && danger < 50
        && pct_down >= 20
        && borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
    {
        borg_note(&st.log, "# Healing Level 5B.");
        return true;
    }

    // Heal step one (200hp)
    if pct_down >= 55
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        && ((rod_ok(&st.borg, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing))
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_nonorlybig)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
            || borg_spell_fail(st, HEALING, allow_fail))
    {
        borg_note(&st.log, "# Healing Level 6.");
        return true;
    }

    // Generally continue to heal.  But if we are preparing for the end
    // game uniques, then bail out here in order to save our heal pots.
    // (unless morgoth is dead)
    // Priests won't need to bail, they have good heal spells.
    if st.borg.tr(BI_MAXDEPTH) >= 98
        && st.borg.tr(BI_KING) == 0
        && st.borg.near.unique == 0
        && st.borg.tr(BI_CLASS) != CLASS_PRIEST
    {
        // Bail out to save the heal pots for Morgoth
        return false;
    }

    // Heal step two (300hp)
    if pct_down > 50
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        && (borg_use_staff_fail(st, st.item_val.sv_staff_healing)
            || (st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail))
            || borg_spell_fail(st, HEALING, allow_fail)
            || (rod_ok(&st.borg, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing))
            || borg_zap_rod(st, st.item_val.sv_rod_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing))
    {
        borg_note(&st.log, "# Healing Level 7.");
        return true;
    }

    // Healing step three (300hp).
    if pct_down > 60
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        && ((st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail))
            || (rod_ok(&st.borg, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing))
            || borg_spell_fail(st, HEALING, allow_fail)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_nonorlybig)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3))
    {
        borg_note(&st.log, "# Healing Level 8.");
        return true;
    }

    // Healing.  First use of EZ_Heals
    if pct_down > 65
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        && ((st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail))
            || borg_spell_fail(st, HEALING, allow_fail)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
            || (rod_ok(&st.borg, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing))
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_nonorlybig)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            || (st.borg.near.unique != 0
                && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                    || borg_quaff_potion(st, st.item_val.sv_potion_healing)
                    || borg_quaff_potion(st, st.item_val.sv_potion_life))))
    {
        borg_note(&st.log, "# Healing Level 9.");
        return true;
    }

    // Healing final check.  Note that *heal* and Life potions are not
    // wasted.  They are saved for Morgoth and emergencies.  The
    // Emergency check is at the end of borg_caution() which is after the
    // borg_escape() routine.
    if pct_down > 75
        && danger > st.borg.tr(BI_CURHP)
        && st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) <= 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_life))
    {
        borg_note(&st.log, "# Healing Level 10.");
        return true;
    }

    /*** Cures ***/

    // Dont do these in the middle of a fight, teleport out then try it
    if danger > avoidance(st) * 2 / 10 {
        return false;
    }

    // Cure poison when poisoned
    // This was moved from borg_caution.
    if st.borg.tr(BI_ISPOISONED) != 0 && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 2 {
        if borg_spell_fail(st, CURE_POISON, 60)
            || borg_spell_fail(st, HERBAL_CURING, 60)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_poison)
            || borg_activate_item(st, st.act.cure_body)
            || borg_activate_item(st, st.act.cure_critical)
            || borg_activate_item(st, st.act.cure_temp)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_nonorlybig)
            || borg_use_staff(st, st.item_val.sv_staff_curing)
            || borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)
            || borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_purging)
            || borg_activate_item(st, st.act.shroom_purging)
            // buy time
            || borg_quaff_crit(st, true, rng)
            || borg_spell_fail(st, HEALING, 60)
            || borg_spell_fail(st, HOLY_WORD, 60)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
        {
            borg_note(&st.log, "# Curing.");
            return true;
        }

        // attempt to fix mana then poison on next round
        if (borg_spell_legal(&Means::of(st), CURE_POISON) || borg_spell_legal(&Means::of(st), HERBAL_CURING))
            && (borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
                || borg_activate_item(st, st.act.restore_mana))
        {
            borg_note(&st.log, "# Curing next round.");
            return true;
        }
    }

    // Cure poison when poisoned CRITICAL CHECK
    if st.borg.tr(BI_ISPOISONED) != 0
        && (st.borg.tr(BI_CURHP) < 2 || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 20)
    {
        let sv_mana = st.borg.tr(BI_CURSP);

        set_cursp(st, st.borg.tr(BI_MAXSP));

        if borg_spell(st, CURE_POISON)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, HOLY_WORD)
            || borg_spell(st, HEALING)
        {
            // verify use of spell
            // borg_keypress('y');

            // Flee!
            borg_note(&st.log, "# Emergency Cure Poison! Gasp!!!....");

            return true;
        }
        set_cursp(st, sv_mana);

        // Quaff healing pots to buy some time- in this emergency.
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        {
            return true;
        }

        // Try to Restore Mana
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Emergency check on healing.  Borg_heal has already been checked
        // but we did not use our ez_heal potions.  All other attempts to
        // save ourself have failed.  Use the ez_heal if I have it.
        if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 20
            && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing))
        {
            borg_note(&st.log, "# Healing. Curing section.");
            return true;
        }

        // Quaff unknown potions / eat unknown mushrooms / use unknown
        // staffs in this emergency.  We might get lucky.
        if borg_quaff_unknown(st) || borg_eat_unknown(&st.items, &st.log, &st.cmds) || borg_use_unknown(st) {
            return true;
        }
    }

    // Cure wounds when bleeding, also critical check
    if st.borg.tr(BI_ISCUT) != 0
        && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 3 || rng.randint0(100) < 20)
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_crit(st, st.borg.tr(BI_CURHP) < 10, rng)
            || borg_spell(st, MINOR_HEALING)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical))
    {
        return true;
    }
    // bleeding and about to die CRITICAL CHECK
    if st.borg.tr(BI_ISCUT) != 0
        && (st.borg.tr(BI_CURHP) < 2 || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 20)
    {
        let sv_mana = st.borg.tr(BI_CURSP);

        set_cursp(st, st.borg.tr(BI_MAXSP));

        // Quaff healing pots to buy some time- in this emergency.
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        {
            return true;
        }

        // Try to Restore Mana
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Emergency check on healing.  Borg_heal has already been checked
        // but we did not use our ez_heal potions.  All other attempts to
        // save ourselves have failed.  Use the ez_heal if I have it.
        if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / 20
            && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(&st.log, "# Healing.  Bleeding.");
            return true;
        }

        // Cast a spell, go into negative mana
        if borg_spell(st, MINOR_HEALING) {
            // verify use of spell
            // borg_keypress('y');

            // Flee!
            borg_note(&st.log, "# Emergency Wound Patch! Gasp!!!....");

            return true;
        }
        set_cursp(st, sv_mana);

        // Quaff unknown potions / eat unknown mushrooms / use unknown
        // staffs in this emergency.  We might get lucky.
        if borg_quaff_unknown(st) || borg_eat_unknown(&st.items, &st.log, &st.cmds) || borg_use_unknown(st) {
            return true;
        }
    }

    // nothing to do
    false
}
