//! Spell and equipment contributions to inventory readiness.
//! The corresponding C rules are in `angband/src/borg/borg-trait.c:2626-2832`.

use super::equipment_traits::Write;
use crate::borg_headers::borg_magic_h::*;
use crate::borg_headers::borg_trait_h::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Activation {
    Enlightenment,
    Clairvoyance,
    DetectAll,
    Mapping,
    Light,
    Illumination,
    Protevil,
    StaffHoly,
    Glyph,
    EnchantWeapon,
    EnchantTohit,
    EnchantTodam,
    Firebrand,
    EnchantArmor,
    EnchantArmor2,
    StoneToMud,
    Recall,
    TelePhase,
    TeleLong,
    Haste,
    Haste1,
    Haste2,
    CureLight,
    CureSerious,
    CureCritical,
    CureFull,
    CureFull2,
    CureNonorlybig,
    Heal1,
    Heal2,
    Heal3,
    RestoreExp,
    RestoreStLev,
    RestoreLife,
    Recharge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Probe {
    Spell(borg_spells),
    SpellFailure(borg_spells, i32),
    Activation(Activation),
    HolyStaff,
    DiggingRing,
    FinalDepth,
}

struct Rule {
    any: &'static [Probe],
    fallback: Option<[Probe; 2]>,
    writes: &'static [Write],
}

impl Rule {
    const fn when_any(any: &'static [Probe], writes: &'static [Write]) -> Self {
        Self {
            any,
            fallback: None,
            writes,
        }
    }

    const fn with_fallback(
        any: &'static [Probe],
        fallback: [Probe; 2],
        writes: &'static [Write],
    ) -> Self {
        Self {
            any,
            fallback: Some(fallback),
            writes,
        }
    }
}

const UTILITY: &[Rule] = &[
    Rule::when_any(
        &[
            Probe::SpellFailure(REMOVE_HUNGER, 80),
            Probe::SpellFailure(HERBAL_CURING, 80),
        ],
        &[Write::Add(BI_FOOD, 1000)],
    ),
    Rule::when_any(&[Probe::Spell(IDENTIFY_RUNE)], &[Write::Add(BI_AID, 1000)]),
    Rule::when_any(
        &[
            Probe::Spell(FIND_TRAPS_DOORS_STAIRS),
            Probe::Spell(DETECTION),
        ],
        &[Write::Set(BI_ADETTRAP, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Spell(REVEAL_MONSTERS),
            Probe::Spell(DETECT_LIFE),
            Probe::Spell(DETECT_EVIL),
            Probe::Spell(READ_MINDS),
            Probe::Spell(DETECT_MONSTERS),
            Probe::Spell(SEEK_BATTLE),
        ],
        &[Write::Set(BI_ADETEVIL, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Spell(DETECTION),
            Probe::Activation(Activation::Enlightenment),
            Probe::Activation(Activation::Clairvoyance),
        ],
        &[
            Write::Set(BI_ADETDOOR, 1000),
            Write::Set(BI_ADETTRAP, 1000),
            Write::Set(BI_ADETEVIL, 1000),
        ],
    ),
    Rule::when_any(&[Probe::Spell(SENSE_INVISIBLE)], &[Write::Set(BI_DINV, 1)]),
    Rule::when_any(
        &[
            Probe::Spell(SENSE_SURROUNDINGS),
            Probe::Activation(Activation::DetectAll),
            Probe::Activation(Activation::Mapping),
        ],
        &[
            Write::Set(BI_ADETDOOR, 1000),
            Write::Set(BI_ADETTRAP, 1000),
            Write::Set(BI_AMAGICMAP, 1000),
        ],
    ),
    Rule::when_any(
        &[
            Probe::Spell(LIGHT_ROOM),
            Probe::Activation(Activation::Light),
            Probe::Activation(Activation::Illumination),
            Probe::Spell(CALL_LIGHT),
        ],
        &[Write::Add(BI_ALITE, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Spell(PROTECTION_FROM_EVIL),
            Probe::Activation(Activation::Protevil),
            Probe::HolyStaff,
            Probe::Activation(Activation::StaffHoly),
        ],
        &[Write::Add(BI_APFE, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Spell(GLYPH_OF_WARDING),
            Probe::Activation(Activation::Glyph),
        ],
        &[Write::Add(BI_AGLYPH, 1000)],
    ),
    Rule::when_any(
        &[Probe::Spell(FIND_TRAPS_DOORS_STAIRS)],
        &[Write::Set(BI_ADETDOOR, 1000), Write::Set(BI_ADETTRAP, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::SpellFailure(ENCHANT_WEAPON, 65),
            Probe::Activation(Activation::EnchantWeapon),
        ],
        &[
            Write::Add(BI_AENCH_TOH, 1000),
            Write::Add(BI_AENCH_TOD, 1000),
            Write::Add(BI_AENCH_SWEP, 1000),
        ],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::EnchantTohit)],
        &[Write::Add(BI_AENCH_TOH, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::EnchantTodam)],
        &[Write::Add(BI_AENCH_TOD, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Activation(Activation::Firebrand),
            Probe::SpellFailure(BRAND_AMMUNITION, 65),
        ],
        &[Write::Add(BI_ABRAND, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::SpellFailure(ENCHANT_ARMOUR, 65),
            Probe::Activation(Activation::EnchantArmor),
            Probe::Activation(Activation::EnchantArmor2),
        ],
        &[
            Write::Add(BI_AENCH_ARM, 1000),
            Write::Add(BI_AENCH_SARM, 1000),
        ],
    ),
    Rule::when_any(
        &[
            Probe::SpellFailure(TURN_STONE_TO_MUD, 40),
            Probe::Activation(Activation::StoneToMud),
            Probe::DiggingRing,
        ],
        &[Write::Add(BI_ADIGGER, 1)],
    ),
];

const SAFETY: &[Rule] = &[
    Rule::with_fallback(
        &[Probe::SpellFailure(WORD_OF_RECALL, 40)],
        [Probe::FinalDepth, Probe::Spell(WORD_OF_RECALL)],
        &[Write::Add(BI_RECALL, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::Recall)],
        &[Write::Add(BI_RECALL, 1)],
    ),
    Rule::when_any(
        &[Probe::SpellFailure(TELEPORT_LEVEL, 20)],
        &[Write::Add(BI_ATELEPORTLVL, 1000)],
    ),
    Rule::when_any(
        &[Probe::SpellFailure(PHASE_DOOR, 3)],
        &[Write::Add(BI_APHASE, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::TelePhase)],
        &[Write::Add(BI_APHASE, 1)],
    ),
    Rule::when_any(
        &[
            Probe::SpellFailure(TELEPORT_SELF, 1),
            Probe::SpellFailure(PORTAL, 1),
            Probe::SpellFailure(SHADOW_SHIFT, 1),
            Probe::SpellFailure(DIMENSION_DOOR, 1),
        ],
        &[Write::Add(BI_ATELEPORT, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::TeleLong)],
        &[Write::Add(BI_AESCAPE, 1), Write::Add(BI_ATELEPORT, 1)],
    ),
    Rule::when_any(
        &[Probe::SpellFailure(TELEPORT_OTHER, 40)],
        &[Write::Add(BI_ATPORTOTHER, 1000)],
    ),
    Rule::when_any(&[Probe::Spell(HOLY_WORD)], &[Write::Add(BI_AHWORD, 1000)]),
    Rule::when_any(
        &[
            Probe::Spell(HASTE_SELF),
            Probe::Activation(Activation::Haste),
            Probe::Activation(Activation::Haste1),
            Probe::Activation(Activation::Haste2),
        ],
        &[Write::Add(BI_ASPEED, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::CureLight)],
        &[Write::Add(BI_ACLW, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::CureSerious)],
        &[Write::Add(BI_ACSW, 1000)],
    ),
    Rule::when_any(
        &[Probe::Activation(Activation::CureCritical)],
        &[Write::Add(BI_ACCW, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Activation(Activation::CureFull),
            Probe::Activation(Activation::CureFull2),
            Probe::Activation(Activation::CureNonorlybig),
            Probe::Activation(Activation::Heal1),
            Probe::Activation(Activation::Heal2),
            Probe::Activation(Activation::Heal3),
            Probe::Spell(HEALING),
        ],
        &[Write::Add(BI_AHEAL, 1000)],
    ),
    Rule::when_any(
        &[
            Probe::Activation(Activation::CureNonorlybig),
            Probe::Activation(Activation::RestoreExp),
            Probe::Activation(Activation::RestoreStLev),
            Probe::Activation(Activation::RestoreLife),
        ],
        &[Write::Set(BI_HASFIXEXP, 1)],
    ),
    Rule::when_any(
        &[
            Probe::Spell(REMEMBRANCE),
            Probe::Activation(Activation::CureNonorlybig),
            Probe::Activation(Activation::RestoreExp),
            Probe::Activation(Activation::RestoreStLev),
            Probe::Activation(Activation::RestoreLife),
        ],
        &[Write::Set(BI_HLIFE, 1)],
    ),
    Rule::when_any(
        &[
            Probe::Activation(Activation::Recharge),
            Probe::Spell(RECHARGING),
        ],
        &[Write::Add(BI_ARECHARGE, 1000)],
    ),
];

fn apply<S>(
    rules: &[Rule],
    state: &mut S,
    mut check: impl FnMut(&mut S, Probe) -> bool,
    mut write: impl FnMut(&mut S, Write),
) {
    for rule in rules {
        if rule.any.iter().any(|probe| check(state, *probe))
            || rule
                .fallback
                .is_some_and(|[first, second]| check(state, first) && check(state, second))
        {
            for change in rule.writes {
                write(state, *change);
            }
        }
    }
}

pub(super) fn utility<S>(
    state: &mut S,
    check: impl FnMut(&mut S, Probe) -> bool,
    write: impl FnMut(&mut S, Write),
) {
    apply(UTILITY, state, check, write);
}

pub(super) fn safety<S>(
    state: &mut S,
    check: impl FnMut(&mut S, Probe) -> bool,
    write: impl FnMut(&mut S, Write),
) {
    apply(SAFETY, state, check, write);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        Probe(Probe),
        Write(Write),
    }

    // The ordered inline Rust rules at 5dc99c63, with queries traced.
    fn donor(mut check: impl FnMut(Probe) -> bool, mut write: impl FnMut(Write)) {
        if check(Probe::SpellFailure(REMOVE_HUNGER, 80))
            || check(Probe::SpellFailure(HERBAL_CURING, 80))
        {
            write(Write::Add(BI_FOOD, 1000));
        }
        if check(Probe::Spell(IDENTIFY_RUNE)) {
            write(Write::Add(BI_AID, 1000));
        }
        if check(Probe::Spell(FIND_TRAPS_DOORS_STAIRS)) || check(Probe::Spell(DETECTION)) {
            write(Write::Set(BI_ADETTRAP, 1000));
        }
        if check(Probe::Spell(REVEAL_MONSTERS))
            || check(Probe::Spell(DETECT_LIFE))
            || check(Probe::Spell(DETECT_EVIL))
            || check(Probe::Spell(READ_MINDS))
            || check(Probe::Spell(DETECT_MONSTERS))
            || check(Probe::Spell(SEEK_BATTLE))
        {
            write(Write::Set(BI_ADETEVIL, 1000));
        }
        if check(Probe::Spell(DETECTION))
            || check(Probe::Activation(Activation::Enlightenment))
            || check(Probe::Activation(Activation::Clairvoyance))
        {
            write(Write::Set(BI_ADETDOOR, 1000));
            write(Write::Set(BI_ADETTRAP, 1000));
            write(Write::Set(BI_ADETEVIL, 1000));
        }
        if check(Probe::Spell(SENSE_INVISIBLE)) {
            write(Write::Set(BI_DINV, 1));
        }
        if check(Probe::Spell(SENSE_SURROUNDINGS))
            || check(Probe::Activation(Activation::DetectAll))
            || check(Probe::Activation(Activation::Mapping))
        {
            write(Write::Set(BI_ADETDOOR, 1000));
            write(Write::Set(BI_ADETTRAP, 1000));
            write(Write::Set(BI_AMAGICMAP, 1000));
        }
        if check(Probe::Spell(LIGHT_ROOM))
            || check(Probe::Activation(Activation::Light))
            || check(Probe::Activation(Activation::Illumination))
            || check(Probe::Spell(CALL_LIGHT))
        {
            write(Write::Add(BI_ALITE, 1000));
        }
        if check(Probe::Spell(PROTECTION_FROM_EVIL))
            || check(Probe::Activation(Activation::Protevil))
            || check(Probe::HolyStaff)
            || check(Probe::Activation(Activation::StaffHoly))
        {
            write(Write::Add(BI_APFE, 1000));
        }
        if check(Probe::Spell(GLYPH_OF_WARDING)) || check(Probe::Activation(Activation::Glyph)) {
            write(Write::Add(BI_AGLYPH, 1000));
        }
        if check(Probe::Spell(FIND_TRAPS_DOORS_STAIRS)) {
            write(Write::Set(BI_ADETDOOR, 1000));
            write(Write::Set(BI_ADETTRAP, 1000));
        }
        if check(Probe::SpellFailure(ENCHANT_WEAPON, 65))
            || check(Probe::Activation(Activation::EnchantWeapon))
        {
            write(Write::Add(BI_AENCH_TOH, 1000));
            write(Write::Add(BI_AENCH_TOD, 1000));
            write(Write::Add(BI_AENCH_SWEP, 1000));
        }
        if check(Probe::Activation(Activation::EnchantTohit)) {
            write(Write::Add(BI_AENCH_TOH, 1000));
        }
        if check(Probe::Activation(Activation::EnchantTodam)) {
            write(Write::Add(BI_AENCH_TOD, 1000));
        }
        if check(Probe::Activation(Activation::Firebrand))
            || check(Probe::SpellFailure(BRAND_AMMUNITION, 65))
        {
            write(Write::Add(BI_ABRAND, 1000));
        }
        if check(Probe::SpellFailure(ENCHANT_ARMOUR, 65))
            || check(Probe::Activation(Activation::EnchantArmor))
            || check(Probe::Activation(Activation::EnchantArmor2))
        {
            write(Write::Add(BI_AENCH_ARM, 1000));
            write(Write::Add(BI_AENCH_SARM, 1000));
        }
        if check(Probe::SpellFailure(TURN_STONE_TO_MUD, 40))
            || check(Probe::Activation(Activation::StoneToMud))
            || check(Probe::DiggingRing)
        {
            write(Write::Add(BI_ADIGGER, 1));
        }
        if check(Probe::SpellFailure(WORD_OF_RECALL, 40))
            || (check(Probe::FinalDepth) && check(Probe::Spell(WORD_OF_RECALL)))
        {
            write(Write::Add(BI_RECALL, 1000));
        }
        if check(Probe::Activation(Activation::Recall)) {
            write(Write::Add(BI_RECALL, 1));
        }
        if check(Probe::SpellFailure(TELEPORT_LEVEL, 20)) {
            write(Write::Add(BI_ATELEPORTLVL, 1000));
        }
        if check(Probe::SpellFailure(PHASE_DOOR, 3)) {
            write(Write::Add(BI_APHASE, 1000));
        }
        if check(Probe::Activation(Activation::TelePhase)) {
            write(Write::Add(BI_APHASE, 1));
        }
        if check(Probe::SpellFailure(TELEPORT_SELF, 1))
            || check(Probe::SpellFailure(PORTAL, 1))
            || check(Probe::SpellFailure(SHADOW_SHIFT, 1))
            || check(Probe::SpellFailure(DIMENSION_DOOR, 1))
        {
            write(Write::Add(BI_ATELEPORT, 1000));
        }
        if check(Probe::Activation(Activation::TeleLong)) {
            write(Write::Add(BI_AESCAPE, 1));
            write(Write::Add(BI_ATELEPORT, 1));
        }
        if check(Probe::SpellFailure(TELEPORT_OTHER, 40)) {
            write(Write::Add(BI_ATPORTOTHER, 1000));
        }
        if check(Probe::Spell(HOLY_WORD)) {
            write(Write::Add(BI_AHWORD, 1000));
        }
        if check(Probe::Spell(HASTE_SELF))
            || check(Probe::Activation(Activation::Haste))
            || check(Probe::Activation(Activation::Haste1))
            || check(Probe::Activation(Activation::Haste2))
        {
            write(Write::Add(BI_ASPEED, 1000));
        }
        if check(Probe::Activation(Activation::CureLight)) {
            write(Write::Add(BI_ACLW, 1000));
        }
        if check(Probe::Activation(Activation::CureSerious)) {
            write(Write::Add(BI_ACSW, 1000));
        }
        if check(Probe::Activation(Activation::CureCritical)) {
            write(Write::Add(BI_ACCW, 1000));
        }
        if check(Probe::Activation(Activation::CureFull))
            || check(Probe::Activation(Activation::CureFull2))
            || check(Probe::Activation(Activation::CureNonorlybig))
            || check(Probe::Activation(Activation::Heal1))
            || check(Probe::Activation(Activation::Heal2))
            || check(Probe::Activation(Activation::Heal3))
            || check(Probe::Spell(HEALING))
        {
            write(Write::Add(BI_AHEAL, 1000));
        }
        if check(Probe::Activation(Activation::CureNonorlybig))
            || check(Probe::Activation(Activation::RestoreExp))
            || check(Probe::Activation(Activation::RestoreStLev))
            || check(Probe::Activation(Activation::RestoreLife))
        {
            write(Write::Set(BI_HASFIXEXP, 1));
        }
        if check(Probe::Spell(REMEMBRANCE))
            || check(Probe::Activation(Activation::CureNonorlybig))
            || check(Probe::Activation(Activation::RestoreExp))
            || check(Probe::Activation(Activation::RestoreStLev))
            || check(Probe::Activation(Activation::RestoreLife))
        {
            write(Write::Set(BI_HLIFE, 1));
        }
        if check(Probe::Activation(Activation::Recharge)) || check(Probe::Spell(RECHARGING)) {
            write(Write::Add(BI_ARECHARGE, 1000));
        }
    }

    fn trace(seed: u64, mode: Option<bool>, original: bool) -> Vec<Event> {
        let events = RefCell::new(Vec::new());
        let rng = Cell::new(seed);
        let check = |probe| {
            events.borrow_mut().push(Event::Probe(probe));
            let x = rng.get().wrapping_mul(6364136223846793005).wrapping_add(1);
            rng.set(x);
            mode.unwrap_or(x >> 63 != 0)
        };
        let write = |write| events.borrow_mut().push(Event::Write(write));
        if original {
            donor(check, write);
        } else {
            crate::track_r::inventory_utility_capabilities(
                &mut (),
                |_, probe| check(probe),
                |_, change| write(change),
            );
            crate::track_r::inventory_safety_capabilities(
                &mut (),
                |_, probe| check(probe),
                |_, change| write(change),
            );
        }
        events.into_inner()
    }

    #[test]
    fn inventory_capabilities_match_inline_queries_and_writes() {
        for mode in [Some(false), Some(true)] {
            assert_eq!(trace(0, mode, true), trace(0, mode, false));
        }
        for seed in 0..2048 {
            assert_eq!(
                trace(seed, None, true),
                trace(seed, None, false),
                "inventory capability trace {seed}"
            );
        }
    }

    #[test]
    fn recall_only_checks_basic_spell_legality_at_the_final_depth() {
        for at_depth in [false, true] {
            let mut queries = Vec::new();
            let mut changes = Vec::new();
            safety(
                &mut (),
                |_, probe| {
                    queries.push(probe);
                    matches!(probe, Probe::Spell(WORD_OF_RECALL))
                        || (at_depth && probe == Probe::FinalDepth)
                },
                |_, write| changes.push(write),
            );
            assert_eq!(queries.contains(&Probe::Spell(WORD_OF_RECALL)), at_depth);
            assert_eq!(
                changes,
                if at_depth {
                    vec![Write::Add(BI_RECALL, 1000)]
                } else {
                    vec![]
                }
            );
        }
    }
}
