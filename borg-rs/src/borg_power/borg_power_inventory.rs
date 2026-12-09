//! The power of the pack (`borg_power_inventory_as`).
//!
//! Moved from `borg_power.rs` (Track O2, O14), no body changed.

use super::*;

/// `borg_power_inventory` reading the Borg's own records from `me` (Track O, O4).
pub(super) fn borg_power_inventory_as(game: &crate::game_view::LiveGame, item_val: &crate::borg_item_val::ItemValState, magic: &crate::borg_magic::MagicState, me: &Me) -> i32 {
    let tr = |i: u32| me.borg.tr(i);
    let has = |kv: i32| me.borg.has[kv as usize];
    let iv = &item_val;

    let mut value: i32 = 0;
    let v = &mut value;

    // *** Basic abilities ***

    // Reward fuel
    let mut k = 0;
    count_up(v, &mut k, 6, tr(BI_AFUEL), 60000);
    if tr(BI_STR) >= 15 {
        while k < 10 && k < tr(BI_AFUEL) {
            *v = add(*v, 6000 - i64::from(k * 100));
            k += 1;
        }
    }

    // Reward Food
    // if hungry, food is THE top priority
    if (tr(BI_ISHUNGRY) != 0 || tr(BI_ISWEAK) != 0) && tr(BI_FOOD) != 0 {
        *v = addi(*v, 100000);
    }
    k = 0;
    count_up(v, &mut k, 7, tr(BI_FOOD), 50000);
    if tr(BI_STR) >= 15 {
        count_up(v, &mut k, 10, tr(BI_FOOD), 200);
    }
    if tr(BI_REG) != 0 && tr(BI_CLEVEL) <= 15 {
        k = 0;
        count_up(v, &mut k, 15, tr(BI_FOOD), 700);
    }

    // Prefer to buy HiCalorie foods over LowCalorie
    k = 0;
    count_up(v, &mut k, 7, tr(BI_FOOD_HI), 52);
    k = 0;
    count_down(v, &mut k, 15, tr(BI_FOOD_LO), 2);

    // Reward Cure Poison and Cuts
    let hurt = tr(BI_ISCUT) != 0 || tr(BI_ISPOISONED) != 0;
    if hurt && tr(BI_ACCW) != 0 {
        *v = addi(*v, 100000);
    }
    if hurt && tr(BI_AHEAL) != 0 {
        *v = addi(*v, 50000);
    }
    if hurt && tr(BI_ACSW) != 0 {
        // usually takes more than one
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACSW), 25000);
    }
    if tr(BI_ISPOISONED) != 0 && tr(BI_ACUREPOIS) != 0 {
        *v = addi(*v, 15000);
    }

    // collect Resistance pots if not immune -- All Classes
    if tr(BI_IPOIS) == 0 && tr(BI_ACUREPOIS) <= 20 {
        // the stock Borg carries `k` over from the loop before (0062, #502)
        if !cfg!(feature = "vanilla-angband") {
            k = 0;
        }
        count_up(v, &mut k, 4, tr(BI_ARESPOIS), 300);
    }

    // Reward Resistance Potions for Warriors
    if tr(BI_CLASS) == CLASS_WARRIOR && tr(BI_MAXDEPTH) > 20 {
        k = 0;
        // collect pots if not immune
        if tr(BI_IFIRE) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESHEAT), 500);
        }
        k = 0;
        // collect pots if not immune
        if tr(BI_ICOLD) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESCOLD), 500);
        }
        // the stock Borg carries `k` over from the cold loop (0063, #502)
        if !cfg!(feature = "vanilla-angband") {
            k = 0;
        }
        // collect pots if not immune
        if tr(BI_IPOIS) == 0 {
            count_up(v, &mut k, 4, tr(BI_ARESPOIS), 500);
        }
    }

    // Reward ident
    k = 0;
    if tr(BI_CLEVEL) >= 10 {
        count_up(v, &mut k, 5, tr(BI_AID), 6000);
        if tr(BI_STR) >= 15 {
            count_up(v, &mut k, 15, tr(BI_AID), 600);
        }
    }
    // Reward ID if I am carrying a {magical} or {excellent} item
    if tr(BI_ALL_NEED_ID) != 0 {
        k = 0;
        while k < tr(BI_ALL_NEED_ID) && k < tr(BI_AID) {
            *v = add(*v, 6000);
            k += 1;
        }
    }

    //  Reward PFE carry lots of these
    k = 0;
    count_up(v, &mut k, 10, tr(BI_APFE), 10000);
    count_up(v, &mut k, 25, tr(BI_APFE), 2000);
    //  Reward Glyph- Rune of Protection-  carry lots of these
    k = 0;
    count_up(v, &mut k, 10, tr(BI_AGLYPH), 10000);
    count_up(v, &mut k, 25, tr(BI_AGLYPH), 2000);
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_AGLYPH), 2500);
        count_up(v, &mut k, 75, tr(BI_AGLYPH), 2500);
    }

    // Reward Scroll of Mass Genocide, only when fighting Morgoth
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 99, tr(BI_AMASSBAN), 2500);
    }

    // Reward recall
    k = 0;
    if tr(BI_CLEVEL) > 7 {
        count_up(v, &mut k, 3, tr(BI_RECALL), 50000);
        if tr(BI_STR) >= 15 {
            count_up(v, &mut k, 7, tr(BI_RECALL), 5000);
        }
        // Deep borgs need the rod to avoid low mana traps
        if tr(BI_MAXDEPTH) >= 50 && has(iv.kv_rod_recall) != 0 {
            *v = addi(*v, 12000);
        }
    }

    // Reward phase
    k = 1;
    // first phase door is very important
    if tr(BI_APHASE) != 0 {
        *v = addi(*v, 50000);
    }
    count_up(v, &mut k, 8, tr(BI_APHASE), 500);
    if tr(BI_STR) >= 15 {
        count_up(v, &mut k, 15, tr(BI_APHASE), 500);
    }

    // Reward escape (staff of teleport or artifact)
    k = 0;
    count_up(v, &mut k, 2, tr(BI_AESCAPE), 10000);
    if tr(BI_MAXDEPTH) > 70 {
        k = 0;
        count_up(v, &mut k, 3, tr(BI_AESCAPE), 10000);
    }

    // Reward teleport scroll
    k = 0;
    if tr(BI_CLEVEL) >= 3 && tr(BI_ATELEPORT) != 0 {
        *v = add(*v, 10000);
    }
    if tr(BI_CLEVEL) >= 7 {
        count_up(v, &mut k, 3, tr(BI_ATELEPORT), 10000);
    }
    if tr(BI_CLEVEL) >= 30 {
        count_up(v, &mut k, 10, tr(BI_ATELEPORT), 10000);
    }

    // Reward Teleport Level scrolls
    k = 0;
    if tr(BI_CLEVEL) >= 15 {
        count_up(v, &mut k, 5, tr(BI_ATELEPORTLVL), 5000);
    }

    // carry a couple of *Healing* for emergency, store the rest
    let ezheal = |v: &mut i32| {
        let mut k = 0;
        if tr(BI_MAXDEPTH) >= 46 {
            if tr(BI_PREP_BIG_FIGHT) != 0 {
                count_up(v, &mut k, 1, tr(BI_AEZHEAL), 10000);
            } else {
                count_up(v, &mut k, 2, tr(BI_AEZHEAL), 10000);
            }
        }
    };

    // *** Healing ***
    // !TODO !FIX make sure these numbers make sense for the new classes
    let class = tr(BI_CLASS);
    if class == CLASS_WARRIOR || class == CLASS_ROGUE || class == CLASS_BLACKGUARD {
        k = 0;
        count_up(v, &mut k, 15, tr(BI_AHEAL), 8000);

        ezheal(v);

        // These guys need to carry the rods more, town runs low on supply.
        k = 0;
        count_up(v, &mut k, 6, has(iv.kv_rod_healing), 20000);
    } else if class == CLASS_RANGER
        || class == CLASS_PALADIN
        || class == CLASS_NECROMANCER
        || class == CLASS_MAGE
    {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_AHEAL), 4000);

        ezheal(v);

        if tr(BI_CLASS) == CLASS_PALADIN {
            // Reward heal potions
            k = 0;
            count_up(v, &mut k, 3, has(iv.kv_potion_healing), 5000);
        }

        // These guys need to carry the rods more, town runs low on supply.
        k = 0;
        count_up(v, &mut k, 4, has(iv.kv_rod_healing), 20000);
    } else if class == CLASS_PRIEST || class == CLASS_DRUID {
        // Level 1 priests are given a Potion of Healing.  It is better
        // for them to sell that potion and buy equipment or several
        // Cure Crits with it.
        if tr(BI_CLEVEL) == 1 {
            k = 0;
            count_down(v, &mut k, 10, has(iv.kv_potion_healing), 2000);
        }
        // Reward heal potions
        k = 0;
        count_up(v, &mut k, 5, has(iv.kv_potion_healing), 2000);

        ezheal(v);
    }

    // Collecting Potions, prepping for Morgoth/Sauron fight
    // only carry them if we aren't prepping, otherwise they store at
    // home
    if tr(BI_MAXDEPTH) >= 99 && tr(BI_PREP_BIG_FIGHT) == 0 {
        k = 0;
        count_up(v, &mut k, 99, has(iv.kv_potion_healing), 8000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_AEZHEAL), 10000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_ASPEED), 8000);
        k = 0;
        count_up(v, &mut k, 99, tr(BI_ALIFE), 10000);
        k = 0;
        if tr(BI_CLASS) != CLASS_WARRIOR {
            count_up(v, &mut k, 99, has(iv.kv_potion_restore_mana), 5000);
        }
        k = 0;
        count_up(v, &mut k, 40, has(iv.kv_mush_stoneskin), 5000);

        // Sauron is dead -- store them unless I have enough
        if tr(BI_SAURON_DEAD) != 0 {
            // Reward Scroll of Mass Genocide, only when fighting Morgoth
            k = 0;
            count_up(v, &mut k, 99, tr(BI_AMASSBAN), 2500);
        }
    }

    // Restore Mana
    if tr(BI_MAXSP) > 100 {
        k = 0;
        count_up(v, &mut k, 10, has(iv.kv_potion_restore_mana), 4000);
        k = 0;
        count_up(v, &mut k, 100, tr(BI_ASTFMAGI), 4000);
    }

    // Reward Cure Critical.  Heavy reward on first 5
    if tr(BI_CLEVEL) < 35 && tr(BI_CLEVEL) > 10 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_ACCW), 5000);
    } else if tr(BI_CLEVEL) >= 35 {
        // Reward cure critical.  Later on in game.
        k = 0;
        count_up(v, &mut k, 10, tr(BI_ACCW), 5000);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 15, tr(BI_ACCW), 500);
        }
    }

    // Reward cure serious -- only reward serious if low on crits
    if tr(BI_ACCW) < 5 && tr(BI_MAXCLEVEL) > 10 && (tr(BI_CLEVEL) < 35 || tr(BI_RCONF) == 0) {
        k = 0;
        count_up(v, &mut k, 7, tr(BI_ACSW), 50);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 10, tr(BI_ACSW), 5);
        }
    }

    // Reward cure light -- Low Level Characters
    if tr(BI_ACCW) + tr(BI_ACSW) < 5 && tr(BI_CLEVEL) < 8 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACLW), 550);
    }

    // Reward Cures
    if tr(BI_RCONF) == 0 {
        k = 0;
        count_up(v, &mut k, 10, tr(BI_FOOD_CURE_CONF), 400);
    }
    if tr(BI_RBLIND) == 0 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_FOOD_CURE_BLIND), 300);
    }
    if tr(BI_RPOIS) == 0 {
        k = 0;
        count_up(v, &mut k, 5, tr(BI_ACUREPOIS), 250);
    }

    // *** Detection ***

    // Reward detect trap
    k = 0;
    count_up(v, &mut k, 1, tr(BI_ADETTRAP), 4000);

    // Reward detect door
    k = 0;
    count_up(v, &mut k, 1, tr(BI_ADETDOOR), 2000);

    // Reward detect evil
    if tr(BI_ESP) == 0 {
        k = 0;
        count_up(v, &mut k, 1, tr(BI_ADETEVIL), 1000);
    }

    // Reward magic mapping
    k = 0;
    count_up(v, &mut k, 1, tr(BI_AMAGICMAP), 4000);

    // Reward call lite
    if tr(BI_CLASS) != CLASS_NECROMANCER {
        k = 0;
        count_up(v, &mut k, 1, tr(BI_ALITE), 1000);
    }

    // Genocide scrolls. Just scrolls, mainly used for Morgoth
    if tr(BI_MAXDEPTH) >= 100 {
        k = 0;
        count_up(v, &mut k, 10, has(iv.kv_scroll_mass_banishment), 10000);
        count_up(v, &mut k, 25, has(iv.kv_scroll_mass_banishment), 2000);
    }

    // Reward speed potions/rods/staves (but no staves deeper than depth 95)
    k = 0;
    count_up(v, &mut k, 20, tr(BI_ASPEED), 5000);

    // Reward Recharge ability
    if tr(BI_ARECHARGE) != 0 && tr(BI_MAXDEPTH) < 99 {
        *v = add(*v, 5000);
    }

    // *** Missiles ***

    // Reward missiles
    if tr(BI_CLASS) == CLASS_RANGER || tr(BI_CLASS) == CLASS_WARRIOR {
        k = 0;
        count_up(v, &mut k, 40, tr(BI_AMISSILES), 100);
        if tr(BI_STR) > 15 && tr(BI_STR) <= 18 {
            count_up(v, &mut k, 80, tr(BI_AMISSILES), 10);
        }
        if tr(BI_STR) > 18 {
            count_up(v, &mut k, 180, tr(BI_AMISSILES), 8);
        }

        // penalize use of too many quiver slots
        k = 4;
        while k < tr(BI_QUIVER_SLOTS) {
            *v = sub(*v, 10000);
            k += 1;
        }
    } else {
        k = 0;
        count_up(v, &mut k, 20, tr(BI_AMISSILES), 100);
        if tr(BI_STR) > 15 {
            count_up(v, &mut k, 50, tr(BI_AMISSILES), 10);
        }
        // Don't carry too many
        if tr(BI_STR) <= 15 && tr(BI_AMISSILES) > 20 {
            *v = sub(*v, 1000);
        }
        // penalize use of too many quiver slots
        k = 2;
        while k < tr(BI_QUIVER_SLOTS) {
            *v = sub(*v, 10000);
            k += 1;
        }
    }

    // cursed arrows are "bad"
    *v = sub(*v, 1000 * i64::from(tr(BI_AMISSILES_CURSED)));

    // ego arrows are worth a bonus
    *v = add(*v, 100 * i64::from(tr(BI_AMISSILES_SPECIAL)));

    // *** Various ***

    //  -- Reward carrying a staff of destruction.
    if tr(BI_ASTFDEST) != 0 {
        *v = add(*v, 5000);
    }
    k = 0;
    count_up(v, &mut k, 9, tr(BI_ASTFDEST), 200);

    //  -- Reward carrying a wand of Teleport Other.
    if tr(BI_ATPORTOTHER) != 0 {
        *v = add(*v, 5000);
    }
    // Much greater reward for Warrior
    if tr(BI_CLASS) == CLASS_WARRIOR && tr(BI_ATPORTOTHER) != 0 {
        *v = add(*v, 50000);
    }
    // reward per charge
    k = 0;
    count_up(v, &mut k, 15, tr(BI_ATPORTOTHER), 5000);

    //  -- Reward carrying an attack wand.
    if (has(iv.kv_wand_magic_missile) != 0 || has(iv.kv_wand_stinking_cloud) != 0)
        && tr(BI_MAXDEPTH) < 30
    {
        *v = add(*v, 5000);
    }
    if has(iv.kv_wand_annihilation) != 0 && tr(BI_CDEPTH) < 30 {
        *v = add(*v, 5000);
    }
    // Much greater reward for Warrior or lower level
    if (tr(BI_CLASS) == CLASS_WARRIOR || tr(BI_CLEVEL) <= 20)
        && (has(iv.kv_wand_magic_missile) != 0
            || has(iv.kv_wand_annihilation) != 0
            || has(iv.kv_wand_stinking_cloud) != 0)
    {
        *v = add(*v, 10000);
    }
    // reward per charge
    *v = add(*v, i64::from(tr(BI_GOOD_W_CHG)) * 50);

    // These staves are great but do not clutter inven with them
    //  -- Reward carrying a staff of holiness/power
    if tr(BI_GOOD_S_CHG) != 0 {
        *v = add(*v, 2500);
    }
    k = 0;
    count_up(v, &mut k, 3, tr(BI_GOOD_S_CHG), 500);

    // Rods of attacking are good too
    k = 0;
    count_up(v, &mut k, 6, tr(BI_AROD1), 8000);
    k = 0;
    count_up(v, &mut k, 6, tr(BI_AROD2), 12000);

    // Reward being at max stat
    let need = &me.borg.need_statgain;
    if !need[STAT_STR as usize] {
        *v = addi(*v, 50000);
    }
    if !need[STAT_INT as usize] {
        *v = addi(*v, 20000);
    }
    if !need[STAT_WIS as usize] {
        *v = addi(*v, 20000);
    }
    if !need[STAT_DEX as usize] {
        *v = addi(*v, 50000);
    }
    if !need[STAT_CON as usize] {
        *v = addi(*v, 50000);
    }

    let spell_stat = borg_spell_stat(&game);
    if spell_stat >= 0 && !need[spell_stat as usize] {
        *v = addi(*v, 50000);
    }

    // Reward stat potions
    let amt = &me.borg.amt_statgain;
    if amt[STAT_STR as usize] != 0 && tr(BI_CSTR) < 18 + 100 {
        *v = addi(*v, 550000);
    }
    if amt[STAT_INT as usize] != 0 && tr(BI_CINT) < 18 + 100 {
        *v = addi(*v, 520000);
    }
    if spell_stat >= 0
        && amt[spell_stat as usize] != 0
        && tr(BI_CSTR + spell_stat as u32) < 18 + 100
    {
        *v = addi(*v, 575000);
    }
    if amt[STAT_WIS as usize] != 0 && tr(BI_CWIS) < 18 + 100 {
        *v = addi(*v, 520000);
    }
    if amt[STAT_DEX as usize] != 0 && tr(BI_CDEX) < 18 + 100 {
        *v = addi(*v, 550000);
    }
    if amt[STAT_CON as usize] != 0 && tr(BI_CCON) < 18 + 100 {
        *v = addi(*v, 550000);
    }

    // Reward Remove Curse
    if tr(BI_FIRST_CURSED) != 0 {
        if has(iv.kv_scroll_star_remove_curse) != 0 {
            *v = addi(*v, 90000);
        }
        if has(iv.kv_scroll_remove_curse) != 0 {
            *v = addi(*v, 90000);
        }
    }

    // Restore experience
    if tr(BI_HASFIXEXP) != 0 {
        *v = addi(*v, 50000);
    }

    // *** Enchantment ***

    // Reward enchant armor
    if tr(BI_AENCH_ARM) < 1000 && tr(BI_NEED_ENCHANT_TO_A) != 0 {
        *v = add(*v, 540);
    }

    // Reward enchant weapon to hit
    if tr(BI_AENCH_TOH) < 1000 && tr(BI_NEED_ENCHANT_TO_H) != 0 {
        *v = add(*v, 540);
    }

    // Reward enchant weapon to damage
    if tr(BI_AENCH_TOD) < 1000 && tr(BI_NEED_ENCHANT_TO_D) != 0 {
        *v = add(*v, 500);
    }

    // Reward *enchant weapon* to damage
    if tr(BI_AENCH_SWEP) != 0 {
        *v = add(*v, 5000);
    }

    // Reward *enchant armour*
    if tr(BI_AENCH_SARM) != 0 {
        *v = add(*v, 5000);
    }

    // Reward empty slots (up to 6)
    k = 1;
    count_up(v, &mut k, 6, tr(BI_EMPTY), 40);

    // first empty slot is highly rewarded
    if tr(BI_EMPTY) != 0 {
        *v = add(*v, 4000);
    }

    // Reward carrying a shovel if low level
    if tr(BI_MAXDEPTH) <= 40
        && tr(BI_MAXDEPTH) >= 25
        && tr(BI_GOLD) < 100000
        && u32::from(me.items[inven(WIELD)].tval) != TV_DIGGING
        && tr(BI_ADIGGER) == 1
    {
        *v = add(*v, 5000);
    }

    // *** Books ***
    //   Reward books
    for book in 0..9 {
        let copies = i32::from(me.borg.amt_book[book as usize]);

        // No copies
        if copies == 0 {
            continue;
        }

        // The "hard" books
        if game.class().book(crate::borg_types::BookIdx(book)).dungeon {
            // Scan the spells
            for what in 0..9 {
                let Some(si) = borg_get_spell_entry(&game, &magic, crate::borg_types::BookIdx(book), what) else {
                    break;
                };
                let spell = &magic.magics[si];

                // Track minimum level
                if i32::from(spell.level) > tr(BI_MAXCLEVEL) {
                    continue;
                }

                // Track Mana req.
                if i32::from(spell.power) > tr(BI_MAXSP) {
                    continue;
                }

                // Reward the book based on the spells I can cast
                *v = add(*v, 15000);
            }
        }
        // The "easy" books
        else {
            let mut when = 99;

            // Scan the spells
            for what in 0..9 {
                let Some(si) = borg_get_spell_entry(&game, &magic, crate::borg_types::BookIdx(book), what) else {
                    break;
                };

                // Track minimum level
                let level = i32::from(magic.magics[si].level);
                if level < when {
                    when = level;
                }

                // Track Mana req.
                // if (as->power < mana) mana = as->power;
            }

            // Ignore "difficult" normal books
            if when > 5 && when >= tr(BI_MAXCLEVEL) + 2 {
                continue;
            }
            // if (mana > borg.trait[BI_MAXSP]) continue;

            // Reward the book
            k = 0;
            count_up(v, &mut k, 1, copies, 500000);
            if tr(BI_STR) > 5 {
                count_up(v, &mut k, 2, copies, 10000);
            }
        }
    }

    // Apply "encumbrance" from weight

    // XXX XXX XXX Apply "encumbrance" from weight
    if tr(BI_WEIGHT) > tr(BI_CARRY) / 2 {
        // *HACK*  when testing items, the borg puts them in the last empty
        // slot so this is POSSIBLY just a test item
        // (C starts at `PACK_SLOTS`, one past the last usable pack slot)
        let pack_slots = i32::from(crate::knowledge::z_info().pack_size) - tr(BI_QUIVER_SLOTS);
        let mut found = None;
        let mut i = pack_slots;
        while i >= 0 {
            if me.items[i as usize].iqty != 0 {
                found = Some(&me.items[i as usize]);
                break;
            }
            i -= 1;
        }

        // Some items will be used immediately and should not contribute to
        // encumbrance
        let used_at_once = found.is_some_and(|item| {
            let sval = i32::from(item.sval);
            let tval = u32::from(item.tval);
            item.iqty != 0
                && item.aware
                && ((tval == TV_SCROLL
                    && ((sval == iv.sv_scroll_enchant_armor
                        && tr(BI_AENCH_ARM) < 1000
                        && tr(BI_NEED_ENCHANT_TO_A) != 0)
                        || (sval == iv.sv_scroll_enchant_weapon_to_hit
                            && tr(BI_AENCH_TOH) < 1000
                            && tr(BI_NEED_ENCHANT_TO_H) != 0)
                        || (sval == iv.sv_scroll_enchant_weapon_to_dam
                            && tr(BI_AENCH_TOD) < 1000
                            && tr(BI_NEED_ENCHANT_TO_D) != 0)
                        || sval == iv.sv_scroll_star_enchant_weapon
                        || sval == iv.sv_scroll_star_enchant_armor))
                    || (tval == TV_POTION
                        && (sval == iv.sv_potion_inc_str
                            || sval == iv.sv_potion_inc_int
                            || sval == iv.sv_potion_inc_wis
                            || sval == iv.sv_potion_inc_dex
                            || sval == iv.sv_potion_inc_con
                            || sval == iv.sv_potion_inc_all)))
        });
        if !used_at_once {
            // No encumbrance penalty for purchasing the items above;
            // C divides by `BI_CARRY / 10` unchecked (0 traps, Rust panics)
            let over = (tr(BI_WEIGHT) - tr(BI_CARRY) / 2) / (tr(BI_CARRY) / 10);
            *v = sub(*v, i64::from(over) * 1000);
        }
    }

    // Return the value
    value
}
