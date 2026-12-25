//! Port of `borg-prepared.c`: check how deep the borg is prepared to go.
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
//! In C the functions return a `const char *` reason (NULL when prepared).
//! Here they return `Option<Reason>`: a fixed text (a C string literal), a
//! formatted text (C: written into the one static `borg_prepared_buffer`,
//! so a later call overwrites it; `borg_prepared_c`/`borg_prepared_buf`
//! keep that, with the buffer in `PreparedState`) or the reason of a
//! depth/restock formula line (C: a pointer into the formulas).

use std::ffi::CStr;

use crate::borg_formulas::{borg_prepared_dynamic, borg_restock_dynamic, DepthLine};
use crate::borg_magic::{borg_spell_legal_fail, borg_spell_stat};
use crate::borg_headers::borg_h::{
    BORG_KILLS_UNIQUES, BORG_NO_DEEPER, BORG_PLAYS_RISKY, BORG_USES_DYNAMIC_CALCS,
};
use crate::borg_headers::borg_magic_h::TELEPORT_LEVEL;
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_ACLW, BI_ACSW, BI_AESCAPE, BI_AEZHEAL, BI_AFUEL, BI_AHEAL, BI_ALIFE, BI_APHASE,
    BI_ATELEPORT, BI_ATELEPORTLVL, BI_CDEPTH, BI_CLASS, BI_CON, BI_DEX, BI_DINV,
    BI_ESP, BI_FOOD, BI_FRACT, BI_KING, BI_LIGHT, BI_MAXCLEVEL, BI_MAXDEPTH, BI_MAXHP,
    BI_RACID, BI_RCOLD, BI_RECALL, BI_RELEC, BI_SHLIFE, BI_SINV, BI_SPEED, BI_SRACID,
    BI_SRBLIND, BI_SRCOLD, BI_SRCONF, BI_SRDIS, BI_SRELEC, BI_SRFIRE, BI_SRKAOS, BI_SRPOIS,
    BI_STR,
};
use crate::state::BorgState;
use crate::engine;
use crate::track_r;
use crate::track_r::minimum::{
    EarlyMinimum, LateMinimum, CLASS_NECROMANCER,
};
use crate::track_r::prepared::{PreparationCheck, Restock};

/// borg-prepared.c globals: track how many uniques are around at your
/// depth (set by `borg_update()`).
#[derive(Default)]
pub struct PreparedState {
    /// `borg_numb_live_unique`
    pub numb_live_unique: i32,
    /// `borg_first_living_unique` (a race index)
    pub first_living_unique: u32,
    /// `borg_depth_hunted_unique`
    pub depth_hunted_unique: i32,
    /// `borg_prepared_buffer`: the text up to its NUL (empty at start, as
    /// the zeroed C static)
    pub buffer: Vec<u8>,
}

/// `MAX_REASON`: the size of `borg_prepared_buffer`
const MAX_REASON: usize = 1024;

/// `strnfmt(borg_prepared_buffer, MAX_REASON, "%s", s)`: at most
/// `MAX_REASON - 1` bytes; a reader sees the text up to the first NUL.
fn write_buffer(st: &mut BorgState, s: &[u8]) {
    let s = &s[..s.len().min(MAX_REASON - 1)];
    let n = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    st.prepared.buffer = s[..n].to_vec();
}

/// The text C's `borg_prepared()`/`borg_restock()` return, copied out at
/// once: a formatted reason goes through `borg_prepared_buffer` as in C.
fn reason_c(st: &mut BorgState, r: Option<Reason>) -> Option<Vec<u8>> {
    Some(match r? {
        Reason::Formatted(s) => {
            write_buffer(st, &s);
            st.prepared.buffer.clone()
        }
        r => r.text(st).to_vec(),
    })
}

/// `borg_prepared(depth)` as C returns it (`None` for NULL), writing
/// `borg_prepared_buffer` as C does.
pub fn borg_prepared_c(st: &mut BorgState, depth: i32) -> Option<Vec<u8>> {
    let r = borg_prepared(st, depth);
    reason_c(st, r)
}

/// `borg_restock(depth)` as C returns it (as `borg_prepared_c`).
pub fn borg_restock_c(st: &mut BorgState, depth: i32) -> Option<Vec<u8>> {
    let r = borg_restock(st, depth);
    reason_c(st, r)
}

/// What C's `borg_prepared()` returned (when not NULL): a text that stays
/// as it is, or the static `borg_prepared_buffer`, whose text the next
/// formatted reason overwrites (read it with `prepared_buffer`).
pub enum PreparedC {
    /// A fixed text (literal or formula reason)
    Text(Vec<u8>),
    /// `borg_prepared_buffer`
    Buffer,
}

/// `borg_prepared(depth)`, keeping C's pointer semantics (see
/// `PreparedC`). Writes `borg_prepared_buffer` as C does.
pub fn borg_prepared_buf(st: &mut BorgState, depth: i32) -> Option<PreparedC> {
    let r = borg_prepared(st, depth)?;
    Some(match r {
        Reason::Formatted(s) => {
            write_buffer(st, &s);
            PreparedC::Buffer
        }
        r => PreparedC::Text(r.text(st).to_vec()),
    })
}

/// The text `borg_prepared_buffer` holds now.
pub fn prepared_buffer(st: &BorgState) -> Vec<u8> {
    st.prepared.buffer.clone()
}

/// Why the Borg is not prepared (or must restock).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A fixed text (a string literal in C).
    Text(&'static str),
    /// A text C formats into its static `borg_prepared_buffer`
    /// (`MAX_REASON` = 1024 bytes).
    Formatted(Vec<u8>),
    /// The reason of `st.formulas.depth[i]` (`borg_prepared_dynamic()`).
    Depth(usize),
    /// The reason of `st.formulas.restock[i]` (`borg_restock_dynamic()`).
    Restock(usize),
}

impl Reason {
    /// The text of the reason, as C would print it.
    pub fn text<'a>(&'a self, st: &'a BorgState) -> &'a [u8] {
        match self {
            Reason::Text(s) => s.as_bytes(),
            Reason::Formatted(s) => s,
            Reason::Depth(i) => st.formulas.depth[*i].reason.to_bytes(),
            Reason::Restock(i) => st.formulas.restock[*i].reason.to_bytes(),
        }
    }
}

/// The index of the formula line whose reason `r` is (`r` comes from
/// `borg_prepared_dynamic()`/`borg_restock_dynamic()` on these lines).
fn line_index(lines: &[DepthLine], r: *const CStr) -> usize {
    lines
        .iter()
        .position(|d| core::ptr::eq(d.reason.as_c_str(), r))
        .expect("formula reason comes from a formula line")
}

/// Determine if the Borg meets the "minimum" requirements for a level
/// (`borg_prepared_aux`).
fn borg_prepared_aux(st: &mut BorgState, depth: i32) -> Option<&'static str> {
    minimum_with_spell_stat(st, depth, borg_spell_stat)
}

fn minimum_with_spell_stat(
    st: &mut BorgState,
    depth: i32,
    spell_stat: impl FnOnce() -> i32,
) -> Option<&'static str> {
    track_r::minimum_route(
        st,
        depth,
        |st| st.borg.ready_morgoth,
        |st, value| st.borg.ready_morgoth = value,
        |st| st.borg.tr(BI_KING) != 0,
        |st| read_early_minimum(st, depth),
        |st, risky| read_late_minimum(st, depth, risky, spell_stat),
    )
}

fn read_early_minimum(st: &BorgState, depth: i32) -> EarlyMinimum {
    let b = &st.borg;
    let risky = st.cfg(BORG_PLAYS_RISKY) != 0;
    EarlyMinimum {
        depth,
        current_depth: b.tr(BI_CDEPTH),
        class: b.tr(BI_CLASS),
        level: b.tr(BI_MAXCLEVEL),
        hp: b.tr(BI_MAXHP),
        risky,
        light: b.tr(BI_LIGHT),
        food: b.tr(BI_FOOD),
        fuel: b.tr(BI_AFUEL),
        cure_light: b.tr(BI_ACLW),
        cure_serious: b.tr(BI_ACSW),
        cure_critical: b.tr(BI_ACCW),
        recall: b.tr(BI_RECALL),
        teleport: b.tr(BI_ATELEPORT),
        escape: b.tr(BI_AESCAPE),
        see_invisible: b.tr(BI_SINV) != 0,
        detect_invisible: b.tr(BI_DINV) != 0,
        telepathy: b.tr(BI_ESP) != 0,
        free_action: b.tr(BI_FRACT) != 0,
        fire: b.tr(BI_SRFIRE) != 0,
        acid: b.tr(BI_RACID),
        cold: b.tr(BI_RCOLD),
        electricity: b.tr(BI_RELEC),
        strength: b.tr(BI_STR),
    }
}

fn read_late_minimum(
    st: &BorgState,
    depth: i32,
    risky: bool,
    spell_stat: impl FnOnce() -> i32,
) -> LateMinimum {
    let b = &st.borg;
    // Only the deeper checks consult the engine's casting stat.
    let spell_stat = spell_stat();
    let casting_stat = (spell_stat != -1).then(|| b.trait_[(BI_STR as i32 + spell_stat) as usize]);
    LateMinimum {
        depth,
        class: b.tr(BI_CLASS),
        level: b.tr(BI_MAXCLEVEL),
        risky,
        hp: b.tr(BI_MAXHP),
        casting_stat,
        strength: b.tr(BI_STR),
        dexterity: b.tr(BI_DEX),
        constitution: b.tr(BI_CON),
        cold: b.tr(BI_SRCOLD) != 0,
        electricity: b.tr(BI_SRELEC) != 0,
        acid: b.tr(BI_SRACID) != 0,
        poison: b.tr(BI_SRPOIS) != 0,
        confusion: b.tr(BI_SRCONF) != 0,
        blindness: b.tr(BI_SRBLIND) != 0,
        chaos: b.tr(BI_SRKAOS) != 0,
        disenchantment: b.tr(BI_SRDIS) != 0,
        teleport: b.tr(BI_ATELEPORT),
        escape: b.tr(BI_AESCAPE),
        cure_serious: b.tr(BI_ACSW),
        cure_critical: b.tr(BI_ACCW),
        heal: b.tr(BI_AHEAL),
        extra_heal: b.tr(BI_AEZHEAL),
        speed: b.tr(BI_SPEED),
        hold_life: b.tr(BI_SHLIFE) != 0,
        telepathy: b.tr(BI_ESP) != 0,
    }
}

/// Determine if the Borg is "prepared" for the given level
/// (`borg_prepared`).
///
/// This routine does not help him decide how to get ready for the
/// given level, so it must work closely with "borg_power()".
///
/// Note that we ignore any "town fear", and we allow fear of one
/// level up to and including the relevant depth.
///
/// Returns the reason you are not prepared.
pub fn borg_prepared(st: &mut BorgState, depth: i32) -> Option<Reason> {
    let check = |input| track_r::preparation_check(input);
    // Town and First level
    if depth == 1 {
        return None;
    }

    if st.cfg(BORG_USES_DYNAMIC_CALCS) != 0 {
        // use the base restock so special checks can be done
        if let Some(reason) = borg_restock(st, depth) {
            return Some(reason);
        }

        let r: Option<*const CStr> = borg_prepared_dynamic(st, depth).map(|r| r as *const CStr);
        if let Some(r) = r {
            return Some(Reason::Depth(line_index(&st.formulas.depth, r)));
        }
    } else {
        // Not prepared if I need to restock
        if let Some(reason) = borg_restock(st, depth) {
            return Some(reason);
        }

        // *** Require his Clevel to be greater than or equal to Depth
        if check(PreparationCheck::LevelMismatch { level: st.borg.tr(BI_MAXCLEVEL), depth }) {
            return Some(Reason::Text("Clevel < depth"));
        }

        // Must meet minimal requirements
        if depth <= 99 {
            if let Some(reason) = borg_prepared_aux(st, depth) {
                return Some(Reason::Text(reason));
            }
        }

        // Not if No_Deeper is set
        if check(PreparationCheck::DepthLimit { depth, limit: st.cfg(BORG_NO_DEEPER) }) {
            return Some(Reason::Formatted(format!("No deeper {}.", st.cfg(BORG_NO_DEEPER)).into_bytes()));
        }
    }

    // Once Morgoth is dead
    if st.borg.tr(BI_KING) != 0 {
        return None;
    }

    // Always okay from town (C returns `reason`, which is NULL here)
    if st.borg.tr(BI_CDEPTH) == 0 {
        return None;
    }

    // Scum on depth 80-81 for some *heal* potions
    let home = &st.home;
    if check(PreparationCheck::RefreshHome {
        depth,
        home: i32::from(home.num_ezheal) + i32::from(home.num_life),
        extra_heal: st.borg.tr(BI_AEZHEAL),
        life: st.borg.tr(BI_ALIFE),
    }) {
        // Must know exact number of Potions  in home
        crate::borg_home_notice::borg_notice_home(st, None, false);

        let home = &st.home;
        return Some(Reason::Formatted(format!(
            "Scumming *Heal* potions ({} to go).",
            10 - i32::from(home.num_ezheal)
        ).into_bytes()));
    }

    // Scum on depth 80-81 for lots of *Heal* potions preparatory for Endgame
    if check(PreparationCheck::FinalReserve { depth, deepest: st.borg.tr(BI_MAXDEPTH) }) {
        // Must know exact number of Potions  in home
        crate::borg_home_notice::borg_notice_home(st, None, false);

        // Scum for 30
        let home = &st.home;
        let heals = i32::from(home.num_ezheal_true)
            + st.borg.tr(BI_AEZHEAL)
            + i32::from(home.num_life_true)
            + st.borg.tr(BI_ALIFE);
        if heals < 30 {
            return Some(Reason::Formatted(format!(
                "Scumming *Heal* potions ({} to go).",
                30 - heals
            ).into_bytes()));
        }

        // Return to town to get your stock from the home
        if check(PreparationCheck::CollectHomeReserve {
            carried: st.borg.tr(BI_AEZHEAL) + st.borg.tr(BI_ALIFE),
            total: heals,
            home_extra_heal: i32::from(home.num_ezheal_true),
            deepest: st.borg.tr(BI_MAXDEPTH),
        }) {
            return Some(Reason::Formatted(format!(
                "Collect from house ({} potions).",
                i32::from(home.num_ezheal_true) + i32::from(home.num_life_true)
            ).into_bytes()));
        }
    }

    let pr = &st.prepared;

    // Check to make sure the borg does not go below where 3 living
    // uniques are.
    if st.borg.tr(BI_MAXDEPTH) <= 98 {
        if !check(PreparationCheck::HuntUnique {
            depth,
            hunted_depth: pr.depth_hunted_unique,
            living: pr.numb_live_unique,
            enabled: st.cfg(BORG_KILLS_UNIQUES) != 0,
        }) {
            return None;
        }

        // Reset our description for not diving
        let name = engine::race_name(pr.first_living_unique as usize);
        return Some(Reason::Formatted([b"Must kill ", name, b"."].concat()));
    } else if st.borg.tr(BI_MAXDEPTH) >= 98 && depth >= 98 {
        // check to make sure the borg does not go to level 100
        // unless all the uniques are dead.

        // -1 is unknown.
        st.borg.ready_morgoth = -1;

        // is only Morgoth alive?
        let pr = &st.prepared;
        if check(PreparationCheck::OnlyMorgoth {
            living: pr.numb_live_unique,
            first_is_morgoth: pr.first_living_unique == st.borg.id.morgoth,
        }) {
            if depth >= 99 {
                st.borg.ready_morgoth = 1;
            }
            return None;
        }

        // Under special cases allow the borg to dive to 99 then quickly
        // get his butt to dlevel 98
        if check(PreparationCheck::TryLevelTeleport { deepest: st.borg.tr(BI_MAXDEPTH), depth })
            // Teleport Level spell or scroll
            && (borg_spell_legal_fail(st, TELEPORT_LEVEL, 20) || st.borg.tr(BI_ATELEPORTLVL) >= 1)
        {
            return None;
        }

        // Access the living unique obtained from borg_update()
        let name = engine::race_name(st.prepared.first_living_unique as usize);
        return Some(Reason::Formatted([name, b" still alive!"].concat()));
    }
    None
}

/// Determine if the Borg is out of "crucial" supplies (`borg_restock`).
///
/// Note that we ignore "restock" issues for the first several turns
/// on each level, to prevent repeated "level bouncing".
pub fn borg_restock(st: &mut BorgState, depth: i32) -> Option<Reason> {
    // We are now looking at our preparedness
    if -1 == st.borg.ready_morgoth {
        st.borg.ready_morgoth = 0;
    }

    if st.cfg(BORG_USES_DYNAMIC_CALCS) != 0 {
        let r: Option<*const CStr> = borg_restock_dynamic(st, depth).map(|r| r as *const CStr);
        return r.map(|r| Reason::Restock(line_index(&st.formulas.restock, r)));
    }

    let b = &st.borg;
    let stock = Restock {
        depth,
        level: b.tr(BI_MAXCLEVEL),
        necromancer: b.tr(BI_CLASS) == CLASS_NECROMANCER,
        light: b.tr(BI_LIGHT),
        fuel: b.tr(BI_AFUEL),
        food: b.tr(BI_FOOD),
        phase: b.tr(BI_APHASE),
        cure_light: b.tr(BI_ACLW),
        cure_serious: b.tr(BI_ACSW),
        cure_critical: b.tr(BI_ACCW),
        teleport: b.tr(BI_ATELEPORT),
        escape: b.tr(BI_AESCAPE),
        teleport_level: b.tr(BI_ATELEPORTLVL),
        heal: b.tr(BI_AHEAL),
        extra_heal: b.tr(BI_AEZHEAL),
        healing_rods: b.has.get(st.item_val.kv_rod_healing as usize).copied(),
        now: b.time.now,
        level_entered: b.time.level,
    };
    track_r::restock(stock).map(Reason::Text)
}

/// Does the Borg need to go back to town (`borg_must_return_to_town`)?
pub fn borg_must_return_to_town(st: &mut BorgState) -> Option<Reason> {
    let depth = st.borg.tr(BI_CDEPTH);
    if !track_r::preparation_check(
        PreparationCheck::ReturnIfShort {
            depth,
            now: st.borg.time.now,
            level_entered: st.borg.time.level,
        },
    ) {
        return None;
    }

    // need to return to town if restock is needed
    borg_restock(st, depth)
}

#[cfg(test)]
mod minimum_tests {
    use super::*;
    use crate::borg_headers::{borg_h::BORG_MAX_SETTINGS, borg_trait_h::BI_MAX};

    #[test]
    fn minimum_adapter_reads_the_casting_stat_only_after_early_checks() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.core.cfg = vec![0; BORG_MAX_SETTINGS as usize];
        st.borg.ready_morgoth = -1;
        let unexpected = || panic!("casting stat read before late minimum checks");
        assert_eq!(minimum_with_spell_stat(&mut st, 0, unexpected), None);
        assert_eq!(st.borg.ready_morgoth, 0);
        st.borg.trait_[BI_KING as usize] = 1;
        assert_eq!(minimum_with_spell_stat(&mut st, 21, unexpected), None);
        assert_eq!(st.borg.ready_morgoth, 1);
        st.borg.trait_[BI_KING as usize] = 0;
        assert_eq!(minimum_with_spell_stat(&mut st, 21, unexpected), Some("1 Lite"));

        for (id, value) in [
            (BI_LIGHT, 2), (BI_FOOD, 5), (BI_MAXCLEVEL, 50), (BI_MAXHP, 500),
            (BI_RECALL, 1), (BI_ATELEPORT, 2), (BI_SINV, 1), (BI_FRACT, 1),
            (BI_SRFIRE, 1), (BI_RACID, 1), (BI_RCOLD, 1), (BI_STR, 10),
            (BI_DEX, 9), (BI_CON, 10),
        ] {
            st.borg.trait_[id as usize] = value;
        }
        st.borg.trait_[BI_FRACT as usize] = 0;
        assert_eq!(minimum_with_spell_stat(&mut st, 19, unexpected), None);
        assert_eq!(minimum_with_spell_stat(&mut st, 20, unexpected), Some("free action"));
        st.borg.trait_[BI_FRACT as usize] = 1;

        st.borg.trait_[BI_SRFIRE as usize] = 0;
        assert_eq!(minimum_with_spell_stat(&mut st, 20, unexpected), None);
        assert_eq!(minimum_with_spell_stat(&mut st, 21, unexpected), Some("resist fire"));
        st.borg.trait_[BI_SRFIRE as usize] = 1;

        st.borg.trait_[BI_STR as usize + 1] = 6;
        assert_eq!(minimum_with_spell_stat(&mut st, 20, unexpected), None);
        assert_eq!(minimum_with_spell_stat(&mut st, 21, || 1), Some("low spell stat"));
        assert_eq!(minimum_with_spell_stat(&mut st, 21, || -1), None);
        st.borg.trait_[BI_STR as usize + 1] = 7;
        assert_eq!(minimum_with_spell_stat(&mut st, 21, || 1), None);

        st.borg.trait_[BI_DEX as usize] = 6;
        assert_eq!(minimum_with_spell_stat(&mut st, 26, || -1), Some("low DEX"));
        st.borg.trait_[BI_DEX as usize] = 9;
        st.borg.trait_[BI_CON as usize] = 6;
        assert_eq!(minimum_with_spell_stat(&mut st, 26, || -1), Some("low CON"));
        st.borg.trait_[BI_CON as usize] = 10;

        st.borg.trait_[BI_SRELEC as usize] = 1;
        assert_eq!(minimum_with_spell_stat(&mut st, 25, || -1), None);
        assert_eq!(minimum_with_spell_stat(&mut st, 26, || -1), Some("resist cold"));
        st.borg.trait_[BI_SRCOLD as usize] = 1;
        assert_eq!(minimum_with_spell_stat(&mut st, 26, || -1), Some("resist acid"));
        st.borg.trait_[BI_SRACID as usize] = 1;
        st.borg.trait_[BI_ATELEPORT as usize] = 6;
        assert_eq!(minimum_with_spell_stat(&mut st, 26, || -1), None);
    }
}
