//! Port of `borg-flow-stairs.c`: flow (move) toward stairs.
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
//! The known up and down staircases (`track_less`, `track_more`) live in
//! `StairsState`. The flow itself is `borg_flow`.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use crate::borg_execute::{borg_record, Record};
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, DEMON_BANE, HASTE_SELF, HEROISM, MANA_CHANNEL, PROTECTION_FROM_EVIL,
    RAPID_REGENERATION, RESISTANCE, SMITE_EVIL, VENOM,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT,
    BI_MAXSP, BI_WB_POIS2, BI_WB_POIS3, BI_WS_EVIL,
};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::state::BorgState;
use crate::{borg_flow, borg_io, borg_magic};

/// A list of known stairs (`struct borg_track` as used for `track_less`
/// and `track_more`). C semantics: `size` entries are allocated (zeroed),
/// the first `num` are in use; `size == 0` and empty `Vec`s = freed.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct StairTrack {
    /// Number of stairs in use
    pub num: i16,
    /// Number of entries allocated
    pub size: i16,
    /// Their x coordinates (`size` entries)
    pub x: Vec<i32>,
    /// Their y coordinates (`size` entries)
    pub y: Vec<i32>,
}

impl StairTrack {
    /// `borg_init_track(track, size)`: `size` zeroed entries, none in use.
    pub(crate) fn init(&mut self, size: i16) {
        self.num = 0;
        self.size = size;
        self.x = vec![0; size as usize];
        self.y = vec![0; size as usize];
    }

    /// `borg_free_track(track)`.
    pub(crate) fn free(&mut self) {
        self.num = 0;
        self.size = 0;
        self.x = Vec::new();
        self.y = Vec::new();
    }

    /// `(track.y[i], track.x[i])`, for `i < track.num`.
    pub fn at(&self, i: usize) -> (i32, i32) {
        assert!(i < self.num as usize, "stair index past the list");
        (self.y[i], self.x[i])
    }
}

/// borg-flow-stairs.c globals.
#[derive(Default)]
pub struct StairsState {
    /// `track_less`: the "up" stairs
    pub less: StairTrack,
    /// `track_more`: the "down" stairs
    pub more: StairTrack,
}

/// Which stair list to enqueue.
#[derive(Clone, Copy)]
enum Which {
    Less,
    More,
}

fn track(st: &BorgState, which: Which) -> &StairTrack {
    match which {
        Which::Less => &st.stairs.less,
        Which::More => &st.stairs.more,
    }
}

/// The "Enqueue useful grids" loop: every stair of the list without a
/// monster parked on it, in list order.
fn enqueue_stairs(st: &BorgState, w: &mut crate::borg_flow::FlowWork, map: &mut crate::borg_flow::FlowMap, which: Which) {
    let mut i = 0;
    while i < i32::from(track(st, which).num) {
        let (y, x) = track(st, which).at(i as usize);

        /* Not if a monster is parked on the stair */
        if st.cave.grid(loc { x: x, y: y }).kill != 0 {
            i += 1;
            continue;
        }

        /* Enqueue the grid */
        borg_flow::borg_flow_enqueue_grid(st, w, map, loc { y: y, x: x });
        i += 1;
    }
}

/// Commit the flow and take one step (the common end of the three flows).
fn commit_and_step(st: &mut BorgState, map: &crate::borg_flow::FlowMap, who: &std::ffi::CStr, why: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Attempt to Commit the flow */
    if !borg_flow::borg_flow_commit(st, map, who, why) {
        return false;
    }

    /* Take one step */
    if !borg_flow::borg_flow_old(st, why, rng) {
        return false;
    }

    /* Success */
    true
}

/// Do a Stair-Flow. Look at how far away this grid is to my closest stair.
pub fn borg_flow_cost_stair(st: &BorgState, w: &mut crate::borg_flow::FlowWork, at: loc, b_stair: i32) -> i32 {
    let (y, x) = (at.y, at.x);
    /* Clear the flow codes */
    let mut map = borg_flow::borg_flow_clear(&st.flow, w);

    /* Paranoid */
    if b_stair == -1 {
        return 0;
    }

    /* Enqueue the player's grid (C reads any allocated entry) */
    let sy = st.stairs.less.y[b_stair as usize];
    let sx = st.stairs.less.x[b_stair as usize];
    borg_flow::borg_flow_enqueue_grid(st, w, &mut map, loc { y: sy, x: sx });

    /* Spread, but do NOT optimize */
    borg_flow::borg_flow_spread(st, w, &mut map, 250, false, false, false, Some(crate::borg_types::StairIdx(b_stair as u16)), false);

    /* Distance from the grid to the stair */
    let cost = i32::from(map.cost_at(loc { y: y, x: x }));

    /* if it is impossible to get to the stairs, go off leash */
    if cost == 255 {
        return 0;
    }

    cost
}

/// Prepare to flee the level via stairs.
pub fn borg_flow_stair_both(st: &mut BorgState, why: i32, sneak: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_stair_both_map(st, w, sneak)) else {
        return false;
    };
    commit_and_step(st, &map, c"stairs", why, rng)
}

/// The map of [`borg_flow_stair_both`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_stair_both_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, sneak: bool) -> Option<crate::borg_flow::FlowMap> {
    /* None to flow to */
    if st.stairs.less.num == 0 && st.stairs.more.num == 0 {
        return None;
    }

    /* don't go down if hungry or low on food, unless fleeing a scary town */
    if !st.borg.goal.fleeing
        && !st.borg.mon.scary
        && st.stairs.less.num == 0
        && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP) * 15 / 10
        && (st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_FOOD) < 2)
    {
        return None;
    }

    /* Absolutely no diving if no light */
    if st.borg.tr(BI_LIGHT) == 0 && st.borg.tr(BI_CDEPTH) != 0 {
        return None;
    }

    /* Clear the flow codes */
    let mut map = borg_flow::borg_flow_clear(&st.flow, w);

    /* Enqueue useful grids */
    enqueue_stairs(st, w, &mut map, Which::Less);
    enqueue_stairs(st, w, &mut map, Which::More);

    /* Spread the flow */
    borg_flow::borg_flow_spread(st, w, &mut map, 250, false, false, false, None, sneak);

    Some(map)
}

/// When a stair flow writes its cost map and goal.
pub(crate) enum StairFlowCommit {
    Immediate,
    AtCheckEnd,
}

/// Prepare to flow towards "up" stairs.
pub(crate) fn borg_flow_stair_less(
    st: &mut BorgState, why: i32, sneak: bool, commit: StairFlowCommit, rng: &mut dyn crate::rng::Draw,
) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_stair_less_map(st, w, sneak)) else {
        return false;
    };
    match commit {
        StairFlowCommit::Immediate => commit_and_step(st, &map, c"up-stairs", why, rng),
        StairFlowCommit::AtCheckEnd => borg_flow::flow_start(st, &map, b"up-stairs", why, rng),
    }
}

/// The map of [`borg_flow_stair_less`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_stair_less_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, sneak: bool) -> Option<crate::borg_flow::FlowMap> {
    /* forced to go up */
    if st.game.opt(OPT_birth_force_descend) {
        return None;
    }

    /* None to flow to */
    if st.stairs.less.num == 0 {
        return None;
    }

    /* Clear the flow codes */
    let mut map = borg_flow::borg_flow_clear(&st.flow, w);

    /* Enqueue useful grids */
    enqueue_stairs(st, w, &mut map, Which::Less);

    if st.borg.tr(BI_CLEVEL) > 35 || st.borg.tr(BI_LIGHT) == 0 {
        /* Spread the flow */
        borg_flow::borg_flow_spread(st, w, &mut map, 250, true, false, false, None, sneak);
    } else {
        /* Spread the flow, No Optimize, Avoid */
        let avoid = !st.borg.status.desperate;
        borg_flow::borg_flow_spread(st, w, &mut map, 250, false, avoid, false, None, sneak);
    }

    Some(map)
}

/// Prepare to flow towards "down" stairs.
pub(crate) fn borg_flow_stair_more(
    st: &mut BorgState, why: i32, sneak: bool, brave: bool, commit: StairFlowCommit, rng: &mut dyn crate::rng::Draw,
) -> bool {
    /* None to flow to */
    if st.stairs.more.num == 0 {
        return false;
    }

    /* if there are no down stairs, don't filter use of up stairs */
    if st.stairs.less.num != 0 {
        /* not unless safe or brave */
        if !brave {
            let depth = st.borg.tr(BI_CDEPTH) + 1;
            if crate::borg_prepared::borg_prepared_c(st, depth).is_some() {
                return false;
            }
        }

        /* dont go down if hungry or low on food, unless fleeing a scary town */
        if !brave
            && st.borg.tr(BI_CDEPTH) != 0
            && !st.borg.mon.scary
            && (st.borg.tr(BI_ISWEAK) != 0
                || st.borg.tr(BI_ISHUNGRY) != 0
                || st.borg.tr(BI_FOOD) < 2)
        {
            return false;
        }

        /* If I need to sell crap, then don't go down */
        if crate::borg_trip::legacy_sale_hold(st) {
            return false;
        }

        /* No diving if no light */
        if st.borg.tr(BI_LIGHT) == 0 {
            return false;
        }
    }

    /* don't head for the stairs if you are recalling,  */
    /* even if you are fleeing. */
    if st.borg.goal.recalling != 0 {
        return false;
    }

    /* Clear the flow codes */
    let mut map = crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_clear(&st.flow, w));

    /* Enqueue useful grids */
    crate::borg_flow::with_work(st, |st, w| enqueue_stairs(st, w, &mut map, Which::More));

    /* Spread the flow */
    crate::borg_flow::with_work(st, |st, w| borg_flow::borg_flow_spread(st, w, &mut map, 250, true, false, false, None, sneak));

    match commit {
        StairFlowCommit::Immediate => commit_and_step(st, &map, c"down-stairs", why, rng),
        StairFlowCommit::AtCheckEnd => borg_flow::flow_start(st, &map, b"down-stairs", why, rng),
    }
}

/// Note a spell cast before leaving the level and keep from resting.
fn prep_cast(cmds: &crate::borg_execute::CommandLog, log: &crate::borg_io::NoteLog, what: &str, no_rest: i32) -> bool {
    borg_io::borg_note(log, what);
    borg_record(cmds, Record::NoRestPrep(no_rest));
    true
}

/// Cast spells before leaving the level.
pub fn borg_prep_leave_level_spells(st: &BorgState) -> bool {
    /* if we are running away, just run. */
    if st.borg.goal.fleeing {
        return false;
    }

    /* if we are low on mana, don't prep. */
    if st.borg.tr(BI_CURSP) < (st.borg.tr(BI_MAXSP) * 6) / 10 {
        return false;
    }

    /* Cast haste */
    if !st.borg.temp.fast && borg_magic::borg_spell_fail(st, HASTE_SELF, 15) {
        return prep_cast(&st.cmds, &st.log, "# Casting speed spell before leaving level.", 5000);
    }

    /* Cast resistance */
    let t = &st.borg.temp;
    let resists = i32::from(t.res_fire)
        + i32::from(t.res_acid)
        + i32::from(t.res_elec)
        + i32::from(t.res_cold);
    if resists < 3 && borg_magic::borg_spell_fail(st, RESISTANCE, 15) {
        return prep_cast(&st.cmds, &st.log, "# Casting Resistance spell before leaving level.", 21000);
    }

    /* Cast fastcast */
    if !st.borg.temp.fastcast && borg_magic::borg_spell_fail(st, MANA_CHANNEL, 15) {
        return prep_cast(&st.cmds, &st.log, "# Casting Mana Channel spell before leaving level.", 6000);
    }

    /* Cast Berserk Strength */
    if !st.borg.temp.berserk && borg_magic::borg_spell_fail(st, BERSERK_STRENGTH, 15) {
        return prep_cast(&st.cmds, &st.log, "# Casting Berserk Strength spell before leaving level.", 10000);
    }

    /* Cast heroism if above level it gives temp attribute */
    if !st.borg.temp.hero
        && borg_magic::borg_spell_fail(st, HEROISM, 15)
        && st.borg.tr(BI_CLEVEL) > borg_magic::borg_heroism_level(&Means::of(st))
    {
        return prep_cast(&st.cmds, &st.log, "# Casting Heroism spell before leaving level.", 3000);
    }

    /* Cast regen just before returning to dungeon */
    if !st.borg.temp.regen && borg_magic::borg_spell_fail(st, RAPID_REGENERATION, 15) {
        return prep_cast(&st.cmds, &st.log, "# Casting Regen before leaving level.", 6000);
    }

    /* Cast Smite Evil just before returning to dungeon */
    if !st.borg.temp.smite_evil
        && st.borg.tr(BI_WS_EVIL) == 0
        && borg_magic::borg_spell_fail(st, SMITE_EVIL, 15)
    {
        return prep_cast(&st.cmds, &st.log, "# Casting Smite Evil before leaving level.", 21000);
    }

    /* Cast Venom just before returning to dungeon */
    if !st.borg.temp.venom
        && st.borg.tr(BI_WB_POIS2) == 0
        && st.borg.tr(BI_WB_POIS3) == 0
        && borg_magic::borg_spell_fail(st, VENOM, 15)
    {
        return prep_cast(&st.cmds, &st.log, "# Casting Venom before leaving level.", 18000);
    }

    /* Cast PFE just before returning to dungeon */
    if !st.borg.temp.prot_from_evil && borg_magic::borg_spell_fail(st, PROTECTION_FROM_EVIL, 15) {
        /* C bug 27: wraps past clevel 32 */
        let no_rest = st.borg.tr(BI_CLEVEL) * 1000;
        return prep_cast(&st.cmds, &st.log, "# Casting PFE before leaving level.", no_rest);
    }

    /* Cast bless prep things */
    if !st.borg.temp.bless
        && (borg_magic::borg_spell_fail(st, BLESS, 15)
            || borg_magic::borg_spell_fail(st, DEMON_BANE, 15))
    {
        return prep_cast(&st.cmds, &st.log, "# Casting blessing before leaving level.", 11000);
    }
    false
}

/// `borg_init_flow_stairs()`: 16 entries for each list.
pub fn borg_init_flow_stairs(st: &mut BorgState) {
    /* Track "up" stairs */
    st.stairs.less.init(16);

    /* Track "down" stairs */
    st.stairs.more.init(16);
}

/// `borg_free_flow_stairs()`.
pub fn borg_free_flow_stairs(st: &mut BorgState) {
    st.stairs.more.free();
    st.stairs.less.free();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_free_keep_c_sizes() {
        let mut t = StairTrack::default();
        t.init(16);
        assert_eq!((t.num, t.size, t.x.len(), t.y.len()), (0, 16, 16, 16));
        assert!(t.x.iter().chain(&t.y).all(|&v| v == 0));
        t.num = 1;
        t.x[0] = 5;
        t.y[0] = 7;
        assert_eq!(t.at(0), (7, 5));
        t.free();
        assert_eq!(t, StairTrack::default());
    }

    #[test]
    fn down_stair_eligibility_is_the_same_for_both_commit_modes() {
        use crate::borg_execute::Command;
        use crate::borg_types::Dir;
        use crate::borg_headers::borg_h::BORG_USES_DYNAMIC_CALCS;
        use crate::borg_headers::borg_trait_h::BI_GOLD;
        use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
        use crate::rng::QuickRng;

        const GOAL_FLEE: i32 = 7;

        let flow_goal = |st: &BorgState| (st.borg.goal.type_0, st.borg.goal.g, st.borg.goal.rising);
        let down_stair = loc { x: 51, y: 30 };
        for case in [
            "eligible", "unprepared", "weak", "hungry", "low food", "sale hold",
            "sale refresh restores light", "sale refresh clears light", "dark", "recalling",
        ] {
            let mut immediate = None;
            for mode in [StairFlowCommit::Immediate, StairFlowCommit::AtCheckEnd] {
                let mut st = crate::test_state::warrior_in_a_room();
                st.stairs.less.num = 1;
                st.stairs.less.x[0] = 45;
                st.stairs.less.y[0] = 30;
                st.cave.grid_mut(loc { x: 45, y: 30 }).feat = FEAT_LESS as u8;
                st.stairs.more.num = 1;
                st.stairs.more.x[0] = down_stair.x;
                st.stairs.more.y[0] = down_stair.y;
                st.cave.grid_mut(down_stair).feat = FEAT_MORE as u8;

                // Empty dynamic formulas allow the next depth. The static
                // restock check rejects this warrior, who lacks Phase Door.
                st.core.cfg[BORG_USES_DYNAMIC_CALCS as usize] = i32::from(case != "unprepared");
                st.borg.trait_[BI_FOOD as usize] = 3;
                // Keep inventory trials from recomputing the fixture's traits
                // unless this case is testing the sale hold itself.
                if !case.starts_with("sale ") {
                    st.borg.trait_[BI_GOLD as usize] = 25_000;
                }
                match case {
                    "weak" => st.borg.trait_[BI_ISWEAK as usize] = 1,
                    "hungry" => st.borg.trait_[BI_ISHUNGRY as usize] = 1,
                    "low food" => st.borg.trait_[BI_FOOD as usize] = 1,
                    "sale hold" => {
                        for slot in 0..13 {
                            crate::test_state::carry(&mut st, slot, crate::test_tables::KIND_CLW, 10, "Cure Light Wounds");
                            st.items.items[slot].value = 1000;
                        }
                        crate::test_state::snapshot(&mut st);
                        crate::test_state::think_before_dungeon(&mut st);
                        assert!(crate::borg_trip::legacy_sale_hold(&mut st));
                        // The sale trial recomputes food from the pack.
                        st.borg.trait_[BI_FOOD as usize] = 3;
                    }
                    "sale refresh restores light" | "sale refresh clears light" => {
                        use crate::test_tables::{KIND_CLW, SV_POTION_CLW};

                        st.item_val.sv_potion_cure_light = i32::from(SV_POTION_CLW);
                        crate::test_state::carry(&mut st, 0, KIND_CLW, 3, "Cure Light Wounds");
                        st.items.items[0].value = 1000;
                        if case == "sale refresh clears light" {
                            let light = crate::borg_item::inven_wield() as usize + 5;
                            st.items.items[light] = crate::borg_item::blank_item();
                        }
                        crate::test_state::snapshot(&mut st);
                        crate::test_state::think_before_dungeon(&mut st);
                        let lit = case == "sale refresh restores light";
                        assert_eq!(st.borg.tr(BI_LIGHT) > 0, lit, "{case}");
                        // The sale count returns below the hold threshold. Its
                        // restoring notice still changes the following light guard.
                        st.borg.trait_[BI_LIGHT as usize] = if lit { 0 } else { 2 };
                        st.borg.trait_[BI_FOOD as usize] = 3;
                    }
                    "dark" => st.borg.trait_[BI_LIGHT as usize] = 0,
                    "recalling" => st.borg.goal.recalling = 1,
                    _ => {}
                }

                let mut rng = QuickRng { value: 0 };
                let expected = matches!(case, "eligible" | "sale refresh restores light");
                let notes = st.log.pending().len();
                let costs_before = st.flow.data_flow.clone();
                let goal_before = flow_goal(&st);
                let first_before = st.work.get().first();
                let deferred = matches!(mode, StairFlowCommit::AtCheckEnd);
                assert_eq!(
                    borg_flow_stair_more(&mut st, GOAL_FLEE, false, false, mode, &mut rng),
                    expected, "{case}",
                );
                if case.starts_with("sale refresh") {
                    assert_eq!(st.borg.tr(BI_LIGHT) > 0, expected, "{case}");
                    assert_eq!(st.items.items[0].iqty, 3, "{case}");
                }
                if !expected {
                    assert!(st.cmds.records().is_empty(), "{case}");
                    assert!(st.cmds.recorded().is_empty(), "{case}");
                    assert_eq!(st.log.pending().len(), notes, "{case}");
                    assert_eq!(st.flow.data_flow, costs_before, "{case}");
                    assert_eq!(flow_goal(&st), goal_before, "{case}");
                    assert_eq!(st.work.get().first(), first_before, "{case}");
                    assert_eq!(rng.value, 0, "{case}");
                    continue;
                }

                if deferred {
                    assert_eq!(st.flow.data_flow, costs_before);
                    assert!(matches!(st.cmds.records().first(),
                        Some(Record::FlowCommit { costs, kind })
                            if *kind == GOAL_FLEE as i16 && costs[30][51] == 0
                    ));
                }
                crate::borg_execute::apply_records(&mut st);
                assert_eq!((st.flow.data_flow[30][50], st.flow.data_flow[30][51]), (1, 0));
                assert_eq!(st.flow.data_flow[30][45], 255);
                assert_eq!(st.borg.goal.type_0, GOAL_FLEE as i16);
                assert_eq!(st.borg.goal.g, down_stair);
                assert_eq!(st.work.get().first(), (30, 51));
                assert_eq!(st.cmds.recorded(), [Command::Move(Dir(6))]);

                let outcome = (
                    st.flow.data_flow.clone(), flow_goal(&st), st.cmds.recorded(),
                    st.log.pending(), rng.value,
                );
                if let Some(immediate) = &immediate {
                    assert_eq!(&outcome, immediate);
                } else {
                    immediate = Some(outcome);
                }
            }
        }
    }

    #[test]
    #[should_panic]
    fn at_past_num_panics() {
        let mut t = StairTrack::default();
        t.init(16);
        t.at(0);
    }
}
