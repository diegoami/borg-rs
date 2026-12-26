//! The traits the equipment gives: blows, ammunition, the worn items (`borg_notice_equipment`).
//!
//! Moved from `borg_trait.rs` (Track O2, O14), no body changed.

use super::*;

/// Helper to turn off swap items when deeper than depth 90
/// (`borg_uses_swaps`).
pub fn borg_uses_swaps(st: &BorgState) -> bool {
    borg_uses_swaps_as(&st.core, &Me::of(st))
}

/// `borg_uses_swaps` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_uses_swaps_as(core: &crate::borg::CoreState, me: &Me) -> bool {
    core.cfg[BORG_USES_SWAPS as usize] != 0 && tm(me, BI_MAXDEPTH) < 90
}

/// `borg_calc_blows` reading the Borg's own records from `me` (Track O, O4).
pub fn borg_calc_blows_as(game: &crate::game_view::LiveGame, me: &Me, item: &borg_item) -> i32 {
    let class = game.class();

    /* The engine weighs one weapon (object_weight_one): blows per
     * weapon must not depend on how many weapons are stacked. */
    /* (the stock Borg weighs the whole stack, 0031, #502) */
    let weight = if cfg!(feature = "vanilla-angband") { i32::from(item.weight) * i32::from(item.iqty) } else { i32::from(item.weight) };
    let min_weight = class.min_weight;

    /* Enforce a minimum "weight" (tenth pounds) */
    let div = if weight < min_weight { min_weight } else { weight };

    /* Get the strength vs weight */
    let mut str_index =
        crate::knowledge::adj_str_blow(tm(me, BI_STR_INDEX) as usize) * class.att_multiply / div;

    /* Maximal value */
    if str_index > 11 {
        str_index = 11;
    }

    /* Index by dexterity */
    let dex_index = BORG_ADJ_DEX_BLOW[tm(me, BI_DEX_INDEX) as usize].min(11);

    /* Use the blows table to get energy per blow */
    let blow_energy = BORG_BLOWS_TABLE[str_index as usize][dex_index as usize];

    let blows = (10000 / blow_energy).min(100 * class.max_attacks);

    /* Require at least one blow, two for O-combat */
    let min = if game.opt(OPT_birth_percent_damage) { 200 } else { 100 };
    (blows + 100 * (i32::from(item.modifiers[OBJ_MOD_BLOWS as usize]) + tm(me, BI_EXTRA_BLOWS)))
        .max(min)
        / 100
}

/// Helper function -- notice one slot of ammo (`borg_notice_ammo`).
pub(super) fn borg_notice_ammo(st: &BorgState, kit: &mut Kit, slot: crate::borg_types::Slot) {
    let item = kit.items[slot.ix()];

    /* Skip empty items */
    if item.iqty == 0 {
        return;
    }

    let iqty = i32::from(item.iqty);
    {
        let mut t = Traits(&mut kit.borg.trait_);

        /* number of inventory slots the quiver used  */
        if slot >= crate::borg_types::Slot(quiver_start()) {
            t[BI_QUIVER_SLOTS] += 1;
        }

        /* total up the weight of the items */
        t[BI_WEIGHT] += i32::from(borg_item_weight(&item));

        /* Count all ammo */
        t[BI_AMMO_COUNT] += iqty;

        if i32::from(item.tval) != t[BI_AMMO_TVAL] {
            return;
        }

        /* Count missiles that fit your bow */
        t[BI_AMISSILES] += iqty;

        /* track first uncursable item */
        if item.uncursable {
            t[BI_WHERE_CURSED] |= BORG_QUILL as i32;
            if t[BI_FIRST_CURSED] == 0 {
                t[BI_FIRST_CURSED] = slot.0 + 1;
            }

            t[BI_AMISSILES_CURSED] += iqty;
            return;
        }

        if item.ego_idx != crate::borg_types::EgoIdx::NONE {
            t[BI_AMISSILES_SPECIAL] += iqty;
        }

        /* Ignore worthless missiles */
        if item.value <= 0 {
            return;
        }
    }

    /* Only enchant ammo if we have a good shooter,
     * otherwise, store the enchants in the home.
     */
    if kit.borg.tr(BI_AMMO_POWER) >= 3 {
        if (equips!(st, kit, firebrand) || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), BRAND_AMMUNITION, 65))
            && item.iqty >= 5
            /* Skip artifacts and ego-items */
            && item.ego_idx == crate::borg_types::EgoIdx::NONE
            && item.art_idx == crate::borg_types::ArtIdx::NONE
            && item.ident
            && i32::from(item.tval) == kit.borg.tr(BI_AMMO_TVAL)
        {
            Traits(&mut kit.borg.trait_)[BI_NEED_BRAND_WEAPON] += 10;
        }

        /* if we have loads of cash (as we will at level 35),  */
        /* enchant missiles */
        if kit.borg.tr(BI_CLEVEL) > 35 {
            let limit = if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), ENCHANT_WEAPON, 65) && item.iqty >= 5 {
                10
            } else {
                8
            };
            let mut t = Traits(&mut kit.borg.trait_);
            if i32::from(item.to_h) < limit {
                t[BI_NEED_ENCHANT_TO_H] += limit - i32::from(item.to_h);
            }

            if i32::from(item.to_d) < limit {
                t[BI_NEED_ENCHANT_TO_D] += limit - i32::from(item.to_d);
            }
        }
    } /* Ammo Power > 3 */

    /* The stock Borg checks the brand a second time (0035, #502) */
    if cfg!(feature = "vanilla-angband")
        && kit.borg.tr(BI_AMMO_POWER) >= 3
        && (equips!(st, kit, firebrand) || borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), BRAND_AMMUNITION, 65))
        && item.iqty >= 5
        && item.art_idx == crate::borg_types::ArtIdx::NONE
        && item.ego_idx == crate::borg_types::EgoIdx::NONE
        && item.ident
        && i32::from(item.tval) == kit.borg.tr(BI_AMMO_TVAL)
    {
        Traits(&mut kit.borg.trait_)[BI_NEED_BRAND_WEAPON] += 10;
    }
}

/// don't give credit for perm-cursed non-artifacts (`cursed_nonartifact`)
pub(super) fn cursed_nonartifact(item: &borg_item) -> bool {
    if item.iqty == 0 {
        return false;
    }

    if item.art_idx != crate::borg_types::ArtIdx::NONE {
        return false;
    }

    if item.uncursable {
        return false;
    }

    item.cursed
}

/// The skill of the race plus the class (`rb_ptr->r_skills[s] +
/// cb_ptr->c_skills[s]`).
pub(super) fn base_skill(game: &crate::game_view::GameView, s: u32) -> i32 {
    game.race().r_skills[s as usize] + game.class().c_skills[s as usize]
}

/// `level_skill` reading the Borg's own records from `me` (Track O, O4).
pub(super) fn level_skill_as(game: &crate::game_view::LiveGame, me: &Me, s: u32) -> i32 {
    game.class().x_skills[s as usize] * tm(me, BI_MAXCLEVEL) / 10
}

/// Helper function -- notice the player equipment (`borg_notice_equipment`).
pub(super) fn borg_notice_equipment(st: &BorgState, kit: &mut Kit) {
    let rb = st.game.race();
    let cb = st.game.class();
    let p = st.game.notice();

    let mut extra_shots = 0i32;
    let mut extra_might = 0i32;

    /* Start with a single shot per turn */
    let mut my_num_fire = 1i32;

    let res = |e: u32| i32::from(rb.res_level[e as usize]);

    {
        let mut t = Traits(&mut kit.borg.trait_);

        /* Base infravision (purely racial) */
        t[BI_INFRA] = rb.infra;

        /* Base skill -- disarming */
        t[BI_DISP] = base_skill(&st.game, SKILL_DISARM_PHYS);
        t[BI_DISM] = base_skill(&st.game, SKILL_DISARM_MAGIC);

        /* Base skill -- magic devices */
        t[BI_DEV] = base_skill(&st.game, SKILL_DEVICE);

        /* Base skill -- saving throw */
        t[BI_SAV] = base_skill(&st.game, SKILL_SAVE);

        /* Base skill -- stealth */
        t[BI_STL] = base_skill(&st.game, SKILL_STEALTH);

        /* Base skill -- searching ability */
        t[BI_SRCH] = base_skill(&st.game, SKILL_SEARCH);

        /* Base skill -- combat (normal) */
        t[BI_THN] = base_skill(&st.game, SKILL_TO_HIT_MELEE);

        /* Base skill -- combat (shooting) */
        t[BI_THB] = base_skill(&st.game, SKILL_TO_HIT_BOW);

        /* Base skill -- combat (throwing) */
        t[BI_THT] = base_skill(&st.game, SKILL_TO_HIT_THROW);

        /* Affect Skill -- digging (STR) */
        t[BI_DIG] = base_skill(&st.game, SKILL_DIGGING);

        /* Racial Skills */

        /* Extract the player flags */
        let f = st.game.player_flags;

        /* Good flags */
        for (flag, bi) in [
            (OF_SLOW_DIGEST, BI_SDIG),
            (OF_FEATHER, BI_FEATH),
            (OF_REGEN, BI_REG),
            (OF_TELEPATHY, BI_ESP),
            (OF_SEE_INVIS, BI_SINV),
            (OF_FREE_ACT, BI_FRACT),
            (OF_HOLD_LIFE, BI_HLIFE),
            /* Bad flags */
            (OF_IMPACT, BI_W_IMPACT),
            (OF_AGGRAVATE, BI_CRSAGRV),
            (OF_AFRAID, BI_CRSFEAR),
            (OF_DRAIN_EXP, BI_CRSDRAIN_XP),
        ] {
            if of_has(&f, flag) {
                t[bi] = 1;
            }
        }

        if res(ELEM_FIRE) == -1 {
            t[BI_CRSFVULN] = 1;
        }
        if res(ELEM_ACID) == -1 {
            t[BI_CRSAVULN] = 1;
        }
        if res(ELEM_COLD) == -1 {
            t[BI_CRSCVULN] = 1;
        }
        if res(ELEM_ELEC) == -1 {
            t[BI_CRSEVULN] = 1;
        }

        /* Immunity flags */
        if res(ELEM_FIRE) == 3 {
            t[BI_IFIRE] = 1;
        }
        if res(ELEM_ACID) == 3 {
            t[BI_IACID] = 1;
        }
        if res(ELEM_COLD) == 3 {
            t[BI_ICOLD] = 1;
        }
        if res(ELEM_ELEC) == 3 {
            t[BI_IELEC] = 1;
        }

        /* Resistance flags (the stock Borg's racial fire resistance sets
         * BI_RACID, C bug 48; patched carry 0153, official `d6649b9`,
         * reads the acid resistance) */
        for (elem, bi) in [
            (if cfg!(feature = "vanilla-angband") { ELEM_FIRE } else { ELEM_ACID }, BI_RACID),
            (ELEM_ELEC, BI_RELEC),
            (ELEM_FIRE, BI_RFIRE),
            (ELEM_COLD, BI_RCOLD),
            (ELEM_POIS, BI_RPOIS),
            (ELEM_LIGHT, BI_RLITE),
            (ELEM_DARK, BI_RDARK),
            (ELEM_SOUND, BI_RSND),
            (ELEM_SHARD, BI_RSHRD),
            (ELEM_NEXUS, BI_RNXUS),
            (ELEM_NETHER, BI_RNTHR),
            (ELEM_CHAOS, BI_RKAOS),
            (ELEM_DISEN, BI_RDIS),
        ] {
            if res(elem) > 0 {
                t[bi] = 1;
            }
        }
        /* C tests these with `rf_has` (size RF_SIZE) on the OF_SIZE
         * array; the object flags are below 8 * OF_SIZE, so it reads the
         * same byte as `of_has`. */
        for (flag, bi) in [
            (OF_PROT_FEAR, BI_RFEAR),
            (OF_PROT_BLIND, BI_RBLIND),
            (OF_PROT_CONF, BI_RCONF),
            (OF_PROT_STUN, BI_PSTUN),
            /* Sustain flags */
            (OF_SUST_STR, BI_SSTR),
            (OF_SUST_INT, BI_SINT),
            (OF_SUST_WIS, BI_SWIS),
            (OF_SUST_DEX, BI_SDEX),
            (OF_SUST_CON, BI_SCON),
        ] {
            /* The stock Borg has no stun protection trait (0135) */
            if cfg!(feature = "vanilla-angband") && bi == BI_PSTUN {
                continue;
            }
            if of_has(&f, flag) {
                t[bi] = 1;
            }
        }

        /* if hasting */
        if cfg!(feature = "vanilla-angband") {
            if st.game.timed(crate::borg_types::TmdIdx(TMD_FAST)) != 0 || st.game.timed(crate::borg_types::TmdIdx(TMD_SPRINT)) != 0 {
                t[BI_SPEED] += 10;
            } else if st.game.timed(crate::borg_types::TmdIdx(TMD_TERROR)) != 0 {
                t[BI_SPEED] += 5;
            }
        } else {
            /* the speed each timed effect gives, read from the Borg's own
             * flags (official 2512255, patched-borg-c 0154): the game gives
             * +10 for haste, sprint and terror, -10 for slow, -5 for stone
             * skin */
            let temp = kit.borg.temp;
            if temp.fast || temp.sprint {
                t[BI_SPEED] += 10;
            }
            if temp.terror {
                t[BI_SPEED] += 10;
            }
            if temp.slow {
                t[BI_SPEED] -= 10;
            }
            if temp.stone_skin {
                t[BI_SPEED] -= 5;
            }
        }
    }

    /* track activations */
    /* note this is done first so that it we can use this */
    /* array in borg_equips_item */
    let wield = inven_wield();
    let total = wield + 12;
    for i in wield..total {
        let a = kit.items[i as usize].activ_idx;
        if a != crate::borg_types::ActIdx::NONE {
            kit.borg.activation[a.ix()] += 1;
        }
    }

    if kit.borg.activation[st.act.staff_magi.ix()] != 0 {
        Traits(&mut kit.borg.trait_)[BI_ASTFMAGI] += 10;
    }

    /* Scan the usable inventory */
    let class = kit.borg.tr(BI_CLASS);
    for i in wield..total {
        // A pure read of the note (it may point into another slot's
        // `desc`, as C's pointer does), taken before the field borrows;
        // nothing below changes an item before C's test.
        let needs_id = borg_item_note_needs_id_as(&st.store, &kit.me(), &kit.items[i as usize]);
        let Kit { borg, items, .. } = &mut *kit;
        let item = &mut items[i as usize];
        let mut t = Traits(&mut borg.trait_);

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* track first uncursable item */
        if item.uncursable {
            t[BI_WHERE_CURSED] |= BORG_EQUIP as i32;
            if t[BI_FIRST_CURSED] == 0 {
                t[BI_FIRST_CURSED] = i + 1;
            }
        }

        if !cfg!(feature = "vanilla-angband") {
            for (curse, trait_id) in [
                (BORG_CURSE_DULLNESS, BI_CRSDULL),
                (BORG_CURSE_SICKLINESS, BI_CRSSICK),
                (BORG_CURSE_WEAKNESS, BI_CRSWEAK),
                (BORG_CURSE_CLUMSINESS, BI_CRSCLUM),
            ] {
                if item.curses[curse as usize] {
                    t[trait_id] = 1;
                }
            }
        }

        /* skip cursed non-artifacts */
        if cursed_nonartifact(item) {
            continue;
        }

        /* total up the weight of the items */
        t[BI_WEIGHT] += i32::from(borg_item_weight(item));

        if needs_id {
            t[BI_ALL_NEED_ID] += 1;
            t[BI_WORN_NEED_ID] += 1;
        }

        let m = |k: u32| i32::from(item.modifiers[k as usize]);
        let known = |k: u32| i32::from(p.obj_k_modifiers[k as usize]);

        /* Affect stats */
        t[BI_ASTR] += m(OBJ_MOD_STR) * known(OBJ_MOD_STR);
        t[BI_AINT] += m(OBJ_MOD_INT) * known(OBJ_MOD_INT);
        t[BI_AWIS] += m(OBJ_MOD_WIS) * known(OBJ_MOD_WIS);
        t[BI_ADEX] += m(OBJ_MOD_DEX) * known(OBJ_MOD_DEX);
        t[BI_ACON] += m(OBJ_MOD_CON) * known(OBJ_MOD_CON);

        /* various slays: keep the largest multiplier across slots.  Assigning them per
         * slot made the last occupied slot (usually the light or boots,
         * with no slays) erase the wielded weapon's slays. */
        t[BI_WS_ANIMAL] = t[BI_WS_ANIMAL].max(item.slays[RF_ANIMAL as usize]);
        t[BI_WS_EVIL] = t[BI_WS_EVIL].max(item.slays[RF_EVIL as usize]);
        t[BI_WS_UNDEAD] = t[BI_WS_UNDEAD].max(item.slays[RF_UNDEAD as usize]);
        t[BI_WS_DEMON] = t[BI_WS_DEMON].max(item.slays[RF_DEMON as usize]);
        t[BI_WS_ORC] = t[BI_WS_ORC].max(item.slays[RF_ORC as usize]);
        t[BI_WS_TROLL] = t[BI_WS_TROLL].max(item.slays[RF_TROLL as usize]);
        t[BI_WS_GIANT] = t[BI_WS_GIANT].max(item.slays[RF_GIANT as usize]);
        t[BI_WS_DRAGON] = t[BI_WS_DRAGON].max(item.slays[RF_DRAGON as usize]);

        /* the greater, race-destroying slays are stored under the same
         * race flag with the largest multiplier */
        if item.slays[RF_UNDEAD as usize] >= 5 {
            t[BI_WK_UNDEAD] = 1;
        }
        if item.slays[RF_DEMON as usize] >= 5 {
            t[BI_WK_DEMON] = 1;
        }
        if item.slays[RF_DRAGON as usize] >= 5 {
            t[BI_WK_DRAGON] = 1;
        }

        /* various brands (patched carry 0153: by the Borg's own brand
         * index; the stock Borg read the element enumeration, which names
         * another brand: see `item_brands`) */
        for (has, bi) in crate::borg_item_analyze::item_brands(item).into_iter().zip([
            BI_WB_ACID2, BI_WB_ELEC2, BI_WB_FIRE2, BI_WB_COLD2, BI_WB_POIS2,
            BI_WB_ACID3, BI_WB_ELEC3, BI_WB_FIRE3, BI_WB_COLD3, BI_WB_POIS3,
        ]) {
            if has {
                t[bi] = 1;
            }
        }
        if of_has(&item.flags, OF_IMPACT) {
            t[BI_W_IMPACT] = 1;
        }

        /* Affect infravision */
        t[BI_INFRA] += m(OBJ_MOD_INFRA);

        /* Affect stealth */
        t[BI_STL] += m(OBJ_MOD_STEALTH);

        /* Affect searching ability (factor of five) */
        t[BI_SRCH] += m(OBJ_MOD_SEARCH) * 5;

        /* weapons of digging type get a special bonus */
        let mut dig = 0;
        if u32::from(item.tval) == TV_DIGGING {
            if of_has(&item.flags, OF_DIG_1) {
                dig = 1;
            } else if of_has(&item.flags, OF_DIG_2) {
                dig = 2;
            } else if of_has(&item.flags, OF_DIG_3) {
                dig = 3;
            }
        }
        dig += m(OBJ_MOD_TUNNEL);

        /* Affect digging (factor of 20) */
        t[BI_DIG] += dig * 20;

        /* Affect speed */
        t[BI_SPEED] += m(OBJ_MOD_SPEED);

        /* Affect blows (not from primary weapon) */
        if i != wield {
            t[BI_EXTRA_BLOWS] += m(OBJ_MOD_BLOWS);
        }

        /* Boost shots */
        extra_shots += m(OBJ_MOD_SHOTS);

        /* Boost might */
        extra_might += m(OBJ_MOD_MIGHT);

        if i != wield + 5 || of_has(&item.flags, OF_NO_FUEL) || item.timeout != 0 {
            /* Item makes player glow or has a light radius  */
            t[BI_LIGHT] += m(OBJ_MOD_LIGHT);

            /* LIGHT_2 and LIGHT_3 */
            if of_has(&item.flags, OF_LIGHT_2) {
                t[BI_LIGHT] += 2;
            } else if of_has(&item.flags, OF_LIGHT_3) {
                t[BI_LIGHT] += 3;
            }

            /* people with "unlight" can use radius 1 light artifacts */
            if m(OBJ_MOD_LIGHT) > 0 && class == CLASS_NECROMANCER {
                t[BI_LIGHT] -= 1;
            }

            /* The stock Borg counts the modifier twice (0029, #502) */
            if cfg!(feature = "vanilla-angband") {
                t[BI_LIGHT] += m(OBJ_MOD_LIGHT);
            }
        }

        /* Boost mod moves */
        t[BI_MOD_MOVES] += m(OBJ_MOD_MOVES);

        /* Boost damage reduction */
        t[BI_DAM_RED] += m(OBJ_MOD_DAM_RED);

        /* Various flags */
        for (flag, bi) in [
            (OF_SLOW_DIGEST, BI_SDIG),
            (OF_AGGRAVATE, BI_CRSAGRV),
            (OF_IMPAIR_HP, BI_CRSHPIMP),
            (OF_IMPAIR_MANA, BI_CRSMPIMP),
            (OF_AFRAID, BI_CRSFEAR),
            (OF_DRAIN_EXP, BI_CRSDRAIN_XP),
        ] {
            if of_has(&item.flags, flag) {
                t[bi] = 1;
            }
        }

        /* curses that don't have flags or stat changes that are tracked
         * elsewhere */
        let c = |k: u32| item.curses[k as usize];
        if c(BORG_CURSE_VULNERABILITY) {
            t[BI_CRSVULN] = 1;
        }
        if c(BORG_CURSE_TELEPORTATION) {
            t[BI_CRSTELE] = 1;
        }
        if cfg!(feature = "vanilla-angband") && c(BORG_CURSE_DULLNESS) {
            t[BI_CRSDULL] = 1;
        }
        if cfg!(feature = "vanilla-angband") && c(BORG_CURSE_SICKLINESS) {
            t[BI_CRSSICK] = 1;
        }
        if c(BORG_CURSE_ENVELOPING) {
            t[BI_CRSENVELOPING] = 1;
        }
        if c(BORG_CURSE_IRRITATION) {
            t[BI_CRSAGRV] = 1;
            t[BI_CRSIRRITATION] = 1;
        }
        if cfg!(feature = "vanilla-angband") && c(BORG_CURSE_WEAKNESS) {
            t[BI_CRSWEAK] = 1;
        }
        if cfg!(feature = "vanilla-angband") && c(BORG_CURSE_CLUMSINESS) {
            t[BI_CRSCLUM] = 1;
        }
        if c(BORG_CURSE_SLOWNESS) {
            t[BI_CRSSLOW] = 1;
        }
        if c(BORG_CURSE_ANNOYANCE) {
            t[BI_CRSANNOY] = 1;
        }
        if c(BORG_CURSE_POISON) {
            t[BI_CRSPOIS] = 1;
        }
        if c(BORG_CURSE_SIREN) {
            t[BI_CRSSIREN] = 1;
        }
        if c(BORG_CURSE_HALLUCINATION) {
            t[BI_CRSHALU] = 1;
        }
        if c(BORG_CURSE_PARALYSIS) {
            t[BI_CRSPARA] = 1;
        }
        if c(BORG_CURSE_DEMON_SUMMON) {
            t[BI_CRSSDEM] = 1;
        }
        if c(BORG_CURSE_DRAGON_SUMMON) {
            t[BI_CRSSDRA] = 1;
        }
        if c(BORG_CURSE_UNDEAD_SUMMON) {
            t[BI_CRSSUND] = 1;
        }
        if c(BORG_CURSE_IMPAIR_MANA_RECOVERY) {
            t[BI_CRSMPIMP] = 1;
        }
        if c(BORG_CURSE_IMPAIR_HITPOINT_RECOVERY) {
            t[BI_CRSHPIMP] = 1;
        }
        if c(BORG_CURSE_COWARDICE) {
            t[BI_CRSFEAR] = 1;
        }
        if c(BORG_CURSE_STONE) {
            t[BI_CRSSTONE] = 1;
        }
        if c(BORG_CURSE_ANTI_TELEPORTATION) {
            t[BI_CRSNOTEL] = 1;
        }
        if c(BORG_CURSE_TREACHEROUS_WEAPON) {
            t[BI_CRSTWEP] = 1;
        }
        if c(BORG_CURSE_BURNING_UP) {
            t[BI_CRSFVULN] = 1;
            t[BI_RCOLD] = 1;
        }
        if c(BORG_CURSE_CHILLED_TO_THE_BONE) {
            t[BI_CRSCVULN] = 1;
            t[BI_RFIRE] = 1;
        }
        if c(BORG_CURSE_STEELSKIN) {
            t[BI_CRSSTEELSKIN] = 1;
        }
        if c(BORG_CURSE_AIR_SWING) {
            t[BI_CRSAIRSWING] = 1;
        }
        if c(BORG_CURSE_UNKNOWN) {
            t[BI_CRSUNKNO] = 1;
        }

        let r = |e: u32| i32::from(item.el_info[e as usize].res_level);
        if r(ELEM_FIRE) == -1 {
            t[BI_CRSFVULN] = 1;
        }
        if r(ELEM_ACID) == -1 {
            t[BI_CRSAVULN] = 1;
        }
        if r(ELEM_COLD) == -1 {
            t[BI_CRSCVULN] = 1;
        }
        if r(ELEM_ELEC) == -1 {
            t[BI_CRSEVULN] = 1;
        }

        for (flag, bi) in [
            (OF_REGEN, BI_REG),
            (OF_TELEPATHY, BI_ESP),
            (OF_SEE_INVIS, BI_SINV),
            (OF_FEATHER, BI_FEATH),
            (OF_FREE_ACT, BI_FRACT),
            (OF_HOLD_LIFE, BI_HLIFE),
            (OF_PROT_CONF, BI_RCONF),
            (OF_PROT_BLIND, BI_RBLIND),
            (OF_PROT_STUN, BI_PSTUN),
        ] {
            /* The stock Borg has no stun protection trait (0135) */
            if cfg!(feature = "vanilla-angband") && bi == BI_PSTUN {
                continue;
            }
            if of_has(&item.flags, flag) {
                t[bi] = 1;
            }
        }

        /* Immunity flags */
        /* if you are immune you automatically resist */
        if r(ELEM_FIRE) == 3 {
            t[BI_IFIRE] = 1;
            t[BI_RFIRE] = 1;
            borg.temp.res_fire = true;
        }
        if r(ELEM_ACID) == 3 {
            t[BI_IACID] = 1;
            t[BI_RACID] = 1;
            borg.temp.res_acid = true;
        }
        if r(ELEM_COLD) == 3 {
            t[BI_ICOLD] = 1;
            t[BI_RCOLD] = 1;
            borg.temp.res_cold = true;
        }
        if r(ELEM_ELEC) == 3 {
            t[BI_IELEC] = 1;
            t[BI_RELEC] = 1;
            borg.temp.res_elec = true;
        }

        /* Resistance flags */
        for (elem, bi) in [
            (ELEM_ACID, BI_RACID),
            (ELEM_ELEC, BI_RELEC),
            (ELEM_FIRE, BI_RFIRE),
            (ELEM_COLD, BI_RCOLD),
            (ELEM_POIS, BI_RPOIS),
            (ELEM_SOUND, BI_RSND),
            (ELEM_LIGHT, BI_RLITE),
            (ELEM_DARK, BI_RDARK),
            (ELEM_CHAOS, BI_RKAOS),
            (ELEM_DISEN, BI_RDIS),
            (ELEM_SHARD, BI_RSHRD),
            (ELEM_NEXUS, BI_RNXUS),
            (ELEM_NETHER, BI_RNTHR),
        ] {
            if r(elem) > 0 {
                t[bi] = 1;
            }
        }

        /* Sustain flags */
        for (flag, bi) in [
            (OF_SUST_STR, BI_SSTR),
            (OF_SUST_INT, BI_SINT),
            (OF_SUST_WIS, BI_SWIS),
            (OF_SUST_DEX, BI_SDEX),
            (OF_SUST_CON, BI_SCON),
        ] {
            if of_has(&item.flags, flag) {
                t[bi] = 1;
            }
        }

        /* Good to have one item with multiple high resists */
        let high = [ELEM_POIS, ELEM_SOUND, ELEM_SHARD, ELEM_NEXUS, ELEM_NETHER, ELEM_CHAOS, ELEM_DISEN]
            .into_iter()
            .filter(|&e| r(e) > 0)
            .count() as i32;
        /* resist base 4 */
        let base4 = r(ELEM_FIRE) > 0 && r(ELEM_COLD) > 0 && r(ELEM_ELEC) > 0 && r(ELEM_ACID) > 0;
        /* sustains all stats  */
        let sust_all = [OF_SUST_STR, OF_SUST_INT, OF_SUST_WIS, OF_SUST_DEX, OF_SUST_CON]
            .into_iter()
            .all(|f| of_has(&item.flags, f));
        let bonuses = high + i32::from(base4) + i32::from(sust_all);

        if bonuses > 2 {
            t[BI_MULTIPLE_BONUSES] += bonuses;
        }

        /* HACK: Net-zero The borg will miss read acid damaged items such as
         * Leather Gloves [2,-2] and falsely assume they help his power.
         * this hack rewrites the bonus to an extremely negative value
         * thus encouraging him to remove the non-helpful-non-harmful but
         * heavy-none-the-less item.
         */
        if (item.art_idx == crate::borg_types::ArtIdx::NONE && item.ego_idx == crate::borg_types::EgoIdx::NONE)
            && item.ac >= 1
            && i32::from(item.to_a) + i32::from(item.ac) <= 0
        {
            item.to_a = -20;
        }

        /* Modify the base armor class */
        t[BI_ARMOR] += i32::from(item.ac);

        /* Apply the bonuses to armor class */
        t[BI_ARMOR] += i32::from(item.to_a);

        /* Do not apply "weapon" bonuses */
        if i == wield {
            continue;
        }

        /* Do not apply "bow" bonuses */
        if i == wield + 1 {
            continue;
        }

        /* Apply the bonuses to hit/damage */
        t[BI_TOHIT] += i32::from(item.to_h);
        t[BI_TODAM] += i32::from(item.to_d);
    }

    {
        let mut t = Traits(&mut kit.borg.trait_);

        kit.traits.equipment_light = t[BI_LIGHT];

        /* if the player has unlight count them as having light if they have none */
        if t[BI_CLASS] == CLASS_NECROMANCER && t[BI_LIGHT] <= 0 {
            t[BI_LIGHT] = 1;
        }

        if t[BI_CRSVULN] != 0 {
            t[BI_CRSAGRV] = 1;
            t[BI_ARMOR] -= 50;
        }
        let stat_base = if cfg!(feature = "vanilla-angband") { BI_CSTR } else { BI_ASTR };
        for (curse, penalty, stats) in [
            (BI_CRSDULL, 5, &[STAT_INT, STAT_WIS][..]),
            (BI_CRSSICK, 5, &[STAT_STR, STAT_DEX, STAT_CON][..]),
            (BI_CRSWEAK, 10, &[STAT_STR][..]),
            (BI_CRSCLUM, 10, &[STAT_DEX][..]),
        ] {
            if t[curse] != 0 {
                for &stat in stats {
                    t[stat_base + stat] -= penalty;
                }
            }
        }
        if t[BI_CRSSLOW] != 0 {
            t[BI_SPEED] -= 5;
        }
        if t[BI_CRSANNOY] != 0 {
            t[BI_SPEED] -= 10;
            t[BI_STL] -= 10;
            t[BI_CRSAGRV] = 1;
        }

        /* The borg needs to update his base stat points */
        /* Cheat the exact number from the game.  This number is available to
         * the player on the extra term window.
         */
        let stat_cur = p.stat_cur;

        /* Update "stats" */
        for i in 0..STAT_MAX {
            let mut add = t[BI_ASTR + i];

            /* Modify the stats for race/class */
            add += rb.r_adj[i as usize] + cb.c_adj[i as usize];

            /* Extract the new "use_stat" value for the stat */
            let use_ = i32::from(crate::knowledge::modify_stat_value(i32::from(stat_cur[i as usize]), add));

            let ind = if use_ <= 18 {
                /* Values: 3, ..., 17 */
                use_ - 3
            } else if use_ <= 18 + 219 {
                /* Ranges: 18/00-18/09, ..., 18/210-18/219 */
                15 + (use_ - 18) / 10
            } else {
                /* Range: 18/220+ */
                37
            };

            /* Save the index */
            t[BI_STR_INDEX + i] = if ind > 37 { 37 } else { ind };
            t[BI_STR + i] = use_;
            t[BI_CSTR + i] = i32::from(stat_cur[i as usize]);
        }

        t[BI_HP_ADJ] = i32::from(p.player_hp[(i32::from(p.lev) - 1) as usize])
            + BORG_ADJ_CON_MHP[t[BI_CON_INDEX] as usize] * t[BI_CLEVEL] / 100;
    }

    /* 'Mana' is actually the 'mana adjustment' */
    let spell_stat = borg_spell_stat(&st.game);
    if spell_stat >= 0 {
        let mut t = Traits(&mut kit.borg.trait_);
        let ind = t[BI_STR_INDEX + spell_stat as u32] as usize;
        t[BI_SP_ADJ] =
            (BORG_ADJ_MAG_MANA[ind] * (t[BI_CLEVEL] - cb.spell_first + 1)) / 2;
        t[BI_FAIL1] = BORG_ADJ_MAG_STAT[ind];
        t[BI_FAIL2] = BORG_ADJ_MAG_FAIL[ind];
    }

    let hold;
    {
        let mut t = Traits(&mut kit.borg.trait_);

        /* Bloating slows the player down (a little) */
        if t[BI_ISGORGED] != 0 {
            t[BI_SPEED] -= 10;
        }

        /* Actual Modifier Bonuses */
        t[BI_ARMOR] += BORG_ADJ_DEX_TA[t[BI_DEX_INDEX] as usize];
        t[BI_TODAM] += BORG_ADJ_STR_TD[t[BI_STR_INDEX] as usize];
        t[BI_TOHIT] += BORG_ADJ_DEX_TH[t[BI_DEX_INDEX] as usize];
        t[BI_TOHIT] += BORG_ADJ_STR_TH[t[BI_STR_INDEX] as usize];

        /* Obtain the "hold" value */
        hold = crate::knowledge::adj_str_hold(t[BI_STR_INDEX] as usize);

        /* digging */
        t[BI_DIG] += BORG_ADJ_STR_DIG[t[BI_STR_INDEX] as usize];
    }

    /* Examine the "current bow" */
    {
        let item_val = &st.item_val;
        let Kit { borg, items, .. } = &mut *kit;
        let item = &mut items[(wield + 1) as usize];
        let mut t = Traits(&mut borg.trait_);

        /* attacking with bare hands */
        if item.iqty == 0 || cursed_nonartifact(item) {
            item.ds = 0;
            item.dd = 0;
            item.to_d = 0;
            item.to_h = 0;
            item.weight = 0;
            item.ident = true;
            item.sval = 0;
        }

        /* Real bonuses */
        t[BI_BTOHIT] = i32::from(item.to_h);
        t[BI_BTODAM] = i32::from(item.to_d);
        t[BI_BID] = i32::from(item.ident);
        t[BI_SLING] = i32::from(i32::from(item.sval) == item_val.sv_sling);
        t[BI_BART] = i32::from(item.art_idx.0);

        let w10 = i32::from(item.weight) / 10;

        /* It is hard to carholdry a heavy bow */
        if hold < w10 {
            t[BI_HEAVYBOW] = 1;
            /* Hard to wield a heavy bow */
            t[BI_TOHIT] += 2 * (hold - w10);
        }

        /* Compute "extra shots" if needed */
        if item.iqty != 0 && hold >= w10 {
            let sval = i32::from(item.sval);
            /* Take note of required "tval" for missiles */
            let ammo = if sval == item_val.sv_sling {
                Some((TV_SHOT, 3, 2))
            } else if sval == item_val.sv_short_bow {
                Some((TV_ARROW, 4, 2))
            } else if sval == item_val.sv_long_bow {
                Some((TV_ARROW, 4, 3))
            } else if sval == item_val.sv_light_xbow {
                Some((TV_BOLT, 5, 3))
            } else if sval == item_val.sv_heavy_xbow {
                Some((TV_BOLT, 5, 4))
            } else {
                None
            };
            if let Some((tval, sides, power)) = ammo {
                t[BI_AMMO_TVAL] = tval as i32;
                t[BI_AMMO_SIDES] = sides;
                t[BI_AMMO_POWER] = power;
            }

            /* Add in extra power */
            t[BI_AMMO_POWER] += extra_might;

            /* Reward High Level Rangers using Bows */
            if st.game.has(PF_FAST_SHOT) {
                if t[BI_AMMO_TVAL] == TV_ARROW as i32 {
                    /* Extra shot at level 20 */
                    if t[BI_CLEVEL] >= 20 {
                        my_num_fire += 1;
                    }
                }

                /* Extra shot at level 40 */
                if t[BI_CLEVEL] >= 40 {
                    my_num_fire += 1;
                }

                t[BI_FAST_SHOTS] = 1;
            }

            /* Add in the "bonus shots" */
            my_num_fire += extra_shots;

            /* Require at least one shot */
            if my_num_fire < 1 {
                my_num_fire = 1;
            }
        }
        t[BI_SHOTS] = my_num_fire;
    }

    /* Examine the "main weapon" */
    let weapon = {
        let Kit { borg, items, .. } = &mut *kit;
        let item = &mut items[wield as usize];
        let mut t = Traits(&mut borg.trait_);

        /* attacking with bare hands */
        if item.iqty == 0 || cursed_nonartifact(item) {
            item.ds = 0;
            item.dd = 0;
            item.to_d = 0;
            item.to_h = 0;
            item.weight = 0;
            item.ident = true;
        }

        /* Real values */
        t[BI_WTOHIT] = i32::from(item.to_h);
        t[BI_WTODAM] = i32::from(item.to_d);
        t[BI_WID] = i32::from(item.ident);
        t[BI_WDD] = i32::from(item.dd);
        t[BI_WDS] = i32::from(item.ds);

        let w10 = i32::from(item.weight) / 10;

        /* It is hard to hold a heavy weapon */
        if hold < w10 {
            t[BI_HEAVYWEPON] = 1;

            /* Hard to wield a heavy weapon */
            t[BI_TOHIT] += 2 * (hold - w10);
        }
        *item
    };

    /* Normal weapons */
    if weapon.iqty != 0 && hold >= i32::from(weapon.weight) / 10 {
        /* calculate the number of blows */
        let blows = borg_calc_blows_as(&st.game, &kit.me(), &weapon);
        let mut t = Traits(&mut kit.borg.trait_);
        t[BI_BLOWS] = blows;

        /* Boost digging skill by weapon weight */
        t[BI_DIG] += i32::from(weapon.weight) / 10;
    }

    {
        /* Reward High Level Warriors with Res Fear */
        if st.game.has(PF_BRAVERY_30) {
            /* Resist fear at level 30 */
            if kit.borg.tr(BI_CLEVEL) >= 30 {
                Traits(&mut kit.borg.trait_)[BI_RFEAR] = 1;
            }
        }

        let disp = level_skill_as(&st.game, &kit.me(), SKILL_DISARM_PHYS);
        let dism = level_skill_as(&st.game, &kit.me(), SKILL_DISARM_MAGIC);
        let dev = level_skill_as(&st.game, &kit.me(), SKILL_DEVICE);
        let sav = level_skill_as(&st.game, &kit.me(), SKILL_SAVE);
        let stl = level_skill_as(&st.game, &kit.me(), SKILL_STEALTH);
        let srch = level_skill_as(&st.game, &kit.me(), SKILL_SEARCH);
        let thn = level_skill_as(&st.game, &kit.me(), SKILL_TO_HIT_MELEE);
        let thb = level_skill_as(&st.game, &kit.me(), SKILL_TO_HIT_BOW);
        let tht = level_skill_as(&st.game, &kit.me(), SKILL_TO_HIT_THROW);

        let mut t = Traits(&mut kit.borg.trait_);

        /* Affect Skill -- stealth (bonus one) */
        t[BI_STL] += 1;

        /* Affect Skill -- disarming (DEX and INT) */
        t[BI_DISP] += BORG_ADJ_DEX_DIS[t[BI_DEX_INDEX] as usize];
        t[BI_DISM] += BORG_ADJ_INT_DIS[t[BI_INT_INDEX] as usize];

        /* Affect Skill -- magic devices (INT) */
        t[BI_DEV] += BORG_ADJ_INT_DEV[t[BI_INT_INDEX] as usize];

        /* Affect Skill -- saving throw (WIS) */
        t[BI_SAV] += BORG_ADJ_WIS_SAV[t[BI_WIS_INDEX] as usize];

        /* Affect Skill -- disarming (Level, by Class) */
        t[BI_DISP] += disp;
        t[BI_DISM] += dism;

        /* Affect Skill -- magic devices (Level, by Class) */
        t[BI_DEV] += dev;

        /* Affect Skill -- saving throw (Level, by Class) */
        t[BI_SAV] += sav;

        /* Affect Skill -- stealth (Level, by Class) */
        t[BI_STL] += stl;

        /* Affect Skill -- search ability (Level, by Class) */
        t[BI_SRCH] += srch;

        /* Affect Skill -- combat (normal) (Level, by Class) */
        t[BI_THN] += thn;

        /* Affect Skill -- combat (shooting) (Level, by Class) */
        t[BI_THB] += thb;

        /* Affect Skill -- combat (throwing) (Level, by Class) */
        t[BI_THT] += tht;

        /* Limit Skill -- stealth from 0 to 30 */
        t[BI_STL] = t[BI_STL].clamp(0, 30);

        /* Limit Skill -- digging from 1 up */
        if t[BI_DIG] < 1 {
            t[BI_DIG] = 1;
        }

        /*** Some penalties to consider ***/

        /* Fear from spell or effect or flag */
        if t[BI_ISAFRAID] != 0 || t[BI_CRSFEAR] != 0 {
            t[BI_TOHIT] -= 20;
            t[BI_ARMOR] += 8;
            t[BI_DEV] = t[BI_DEV] * 95 / 100;
        }

        /* priest weapon penalty for non-blessed edged weapons */
        if st.game.has(PF_BLESS_WEAPON)
            && (u32::from(weapon.tval) == TV_HAFTED || of_has(&weapon.flags, OF_BLESSED))
        {
            /* Reduce the real bonuses */
            t[BI_TOHIT] += 2;
            t[BI_TODAM] += 2;
        }
    }

    /*** Count needed enchantment ***/
    let limit = st.core.cfg[BORG_ENCHANT_LIMIT as usize];

    /* Enchant all the equipment (weapons) */
    for i in wield..=wield + 1 {
        let item = kit.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip "unknown" items */
        if !item.ident {
            continue;
        }

        /* skip cursed non-artifacts */
        if cursed_nonartifact(&item) {
            continue;
        }

        /* Most classes store the enchants until they get
         * a 3x shooter (like a long bow).
         * --Important: Also look in borg7.c for the enchanting.
         * --We do not want the bow enchanted by mistake.
         */
        if i == wield + 1 /* bow */
            && kit.borg.tr(BI_AMMO_POWER) < 3 /* 3x shooter */
            && (item.art_idx == crate::borg_types::ArtIdx::NONE && item.ego_idx == crate::borg_types::EgoIdx::NONE)
        /* Not Ego or Artifact */
        {
            continue;
        }

        let (to_h, to_d) = (i32::from(item.to_h), i32::from(item.to_d));

        /* Enchant all weapons (to hit) */
        if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), ENCHANT_WEAPON, 65) || kit.borg.tr(BI_AENCH_SWEP) >= 1 {
            let mut t = Traits(&mut kit.borg.trait_);
            if to_h < limit {
                t[BI_NEED_ENCHANT_TO_H] += limit - to_h;
            }

            /* Enchant all weapons (to damage) */
            if to_d < limit {
                t[BI_NEED_ENCHANT_TO_D] += limit - to_d;
            }
        } else
        /* I don't have the spell or *enchant* */
        {
            let mut t = Traits(&mut kit.borg.trait_);
            if to_h < 8 {
                t[BI_NEED_ENCHANT_TO_H] += 8 - to_h;
            }

            /* Enchant all weapons (to damage) */
            if to_d < 8 {
                t[BI_NEED_ENCHANT_TO_D] += 8 - to_d;
            }
        }
    }

    /* Enchant all the equipment (armor) */
    for i in wield + 6..=wield + 11 {
        let item = kit.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip "unknown" items */
        if !item.ident {
            continue;
        }

        /* skip cursed non-artifacts */
        if cursed_nonartifact(&item) {
            continue;
        }

        let to_a = i32::from(item.to_a);

        /* Note need for enchantment */
        if borg_spell_legal_fail_as(&st.game, &st.magic, &kit.me(), ENCHANT_ARMOUR, 65) || kit.borg.tr(BI_AENCH_SARM) >= 1 {
            if to_a < limit {
                Traits(&mut kit.borg.trait_)[BI_NEED_ENCHANT_TO_A] += limit - to_a;
            }
        } else if to_a < 8 {
            Traits(&mut kit.borg.trait_)[BI_NEED_ENCHANT_TO_A] += 8 - to_a;
        }
    }

    /* Special way to handle See Inv */
    if kit.borg.see_inv >= 1 {
        Traits(&mut kit.borg.trait_)[BI_SINV] = 1;
    }
    if kit.borg.tr(BI_CDEPTH) == 0 /* only in town.  Allow him to recall down */
        && borg_spell_legal_as(&st.game, &st.magic, &kit.me(), SENSE_INVISIBLE)
    {
        Traits(&mut kit.borg.trait_)[BI_SINV] = 1;
    }

    {
        let mut t = Traits(&mut kit.borg.trait_);

        /* Very special handling of Free Action.
         * If the person has perfect Savings throw, he can be
         * considered ok on Free Action.  This can free up an
         * equipment slot.
         */
        if t[BI_SAV] >= 100 {
            t[BI_FRACT] = 1;
        }

        /* Special case for RBlindness.  Perfect saves and the
         * resistances for light and dark are good enough for RBlind
         */
        if t[BI_SAV] >= 100 && t[BI_RDARK] != 0 && t[BI_RLITE] != 0 {
            t[BI_RBLIND] = 1;
        }
    }

    /*** A vulnerability cancels the matching permanent resistance (0136) ***/
    /* The stock Borg has neither the cancellation nor the vulnerability
     * traits, so the danger's `BI_V*` terms stay off (#502) */
    if !cfg!(feature = "vanilla-angband") {
        let mut t = Traits(&mut kit.borg.trait_);
        /* A vulnerability (such as the burning up, chilled to the bone or
         * steelskin curse) takes away one level of the permanent resistance
         * to that element unless immune (calc_bonuses()), so a single
         * resistance and a vulnerability leave none, and a vulnerability with
         * no resistance leaves the player vulnerable (x4/3 damage,
         * adjust_dam()).  Temporary resistance is counted separately
         * (borg.temp). */
        if t[BI_CRSFVULN] != 0 && t[BI_IFIRE] == 0 {
            if t[BI_RFIRE] != 0 {
                t[BI_RFIRE] = 0;
            } else {
                t[BI_VFIRE] = 1;
            }
        }
        if t[BI_CRSCVULN] != 0 && t[BI_ICOLD] == 0 {
            if t[BI_RCOLD] != 0 {
                t[BI_RCOLD] = 0;
            } else {
                t[BI_VCOLD] = 1;
            }
        }
        if t[BI_CRSEVULN] != 0 && t[BI_IELEC] == 0 {
            if t[BI_RELEC] != 0 {
                t[BI_RELEC] = 0;
            } else {
                t[BI_VELEC] = 1;
            }
        }
        if t[BI_CRSAVULN] != 0 && t[BI_IACID] == 0 {
            if t[BI_RACID] != 0 {
                t[BI_RACID] = 0;
            } else {
                t[BI_VACID] = 1;
            }
        }
    }

    /*** Quiver needs to be evaluated ***/

    /* Ignore invalid missiles */
    for i in quiver_start()..quiver_end() {
        borg_notice_ammo(st, kit, crate::borg_types::Slot(i));
    }
}
