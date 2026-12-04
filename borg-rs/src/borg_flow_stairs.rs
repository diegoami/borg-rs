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

use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, DEMON_BANE, HASTE_SELF, HEROISM, MANA_CHANNEL, PROTECTION_FROM_EVIL,
    RAPID_REGENERATION, RESISTANCE, SMITE_EVIL, VENOM,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT,
    BI_MAXSP, BI_WB_POIS, BI_WS_EVIL,
};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::state::BorgState;
use crate::track_r::{self, effects::Effect};
use crate::track_r::permanent_buffs::Rest;
use crate::track_r::stair_prep::{Check as PrepCheck, Prep, PrepOrder, Spells};
use crate::track_r::navigation::{StairEligibility, StairSpread, UpStairSearch};
use crate::{borg_flow, borg_io, borg_magic, engine};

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
fn enqueue_stairs(st: &mut BorgState, which: Which) {
    let mut i = 0;
    while i < i32::from(track(st, which).num) {
        let (y, x) = track(st, which).at(i as usize);

        /* Not if a monster is parked on the stair */
        if st.cave.grid(x, y).kill != 0 {
            i += 1;
            continue;
        }

        /* Enqueue the grid */
        borg_flow::borg_flow_enqueue_grid(st, y, x);
        i += 1;
    }
}

/// Commit the flow and take one step (the common end of the three flows).
fn commit_and_step(st: &mut BorgState, who: &std::ffi::CStr, why: i32) -> bool {
    /* Attempt to Commit the flow */
    if !borg_flow::borg_flow_commit(st, who, why) {
        return false;
    }

    /* Take one step */
    if !borg_flow::borg_flow_old(st, why) {
        return false;
    }

    /* Success */
    true
}

/// Do a Stair-Flow. Look at how far away this grid is to my closest stair.
pub fn borg_flow_cost_stair(st: &mut BorgState, y: i32, x: i32, b_stair: i32) -> i32 {
    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Paranoid */
    if b_stair == -1 {
        return 0;
    }

    /* Enqueue the player's grid (C reads any allocated entry) */
    let sy = st.stairs.less.y[b_stair as usize];
    let sx = st.stairs.less.x[b_stair as usize];
    borg_flow::borg_flow_enqueue_grid(st, sy, sx);

    /* Spread, but do NOT optimize */
    borg_flow::borg_flow_spread(st, 250, false, false, false, b_stair, false);

    /* Distance from the grid to the stair */
    let cost = i32::from(st.flow.cost_at(y, x));

    /* if it is impossible to get to the stairs, go off leash */
    if cost == 255 {
        return 0;
    }

    cost
}

fn native_stair_allowed(input: StairEligibility) -> bool {
    match input {
        StairEligibility::Either { up, down, fleeing, scary, avoidance, health, low_food, light, depth } => {
            if !up && !down {
                return false;
            }
            if !fleeing && !scary && !up && avoidance <= health * 15 / 10 && low_food {
                return false;
            }
            if !light && depth != 0 {
                return false;
            }
            true
        }
        StairEligibility::Up { available, forced_descent } => {
            if forced_descent {
                return false;
            }
            available
        }
        StairEligibility::DownFood { brave, depth, scary, low_food } => {
            !(!brave && depth != 0 && !scary && low_food)
        }
        StairEligibility::DownFinish { up, light, recalling } => {
            if up && !light {
                return false;
            }
            !recalling
        }
    }
}

fn low_on_food(st: &BorgState) -> bool {
    st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_FOOD) < 2
}

fn native_up_stair_search(input: UpStairSearch) -> StairSpread {
    if input.level > 35 || !input.light {
        StairSpread::Optimize
    } else if !input.desperate {
        StairSpread::AvoidUnknown
    } else {
        StairSpread::Explore
    }
}

/// Prepare to flee the level via stairs.
pub fn borg_flow_stair_both(st: &mut BorgState, why: i32, sneak: bool) -> bool {
    let input = StairEligibility::Either {
        up: st.stairs.less.num != 0,
        down: st.stairs.more.num != 0,
        fleeing: st.borg.goal.fleeing,
        scary: st.borg.mon.scary,
        avoidance: i32::from(st.borg.avoidance),
        health: st.borg.tr(BI_CURHP),
        low_food: low_on_food(st),
        light: st.borg.tr(BI_LIGHT) != 0,
        depth: st.borg.tr(BI_CDEPTH),
    };
    if !track_r::stair_allowed(input, native_stair_allowed) {
        return false;
    }

    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Enqueue useful grids */
    enqueue_stairs(st, Which::Less);
    enqueue_stairs(st, Which::More);

    /* Spread the flow */
    borg_flow::borg_flow_spread(st, 250, false, false, false, -1, sneak);

    commit_and_step(st, c"stairs", why)
}

/// Prepare to flow towards "up" stairs.
pub fn borg_flow_stair_less(st: &mut BorgState, why: i32, sneak: bool) -> bool {
    let input = StairEligibility::Up {
        available: st.stairs.less.num != 0,
        forced_descent: engine::player_opt(OPT_birth_force_descend),
    };
    if !track_r::stair_allowed(input, native_stair_allowed) {
        return false;
    }

    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Enqueue useful grids */
    enqueue_stairs(st, Which::Less);

    let observation = UpStairSearch {
        level: st.borg.tr(BI_CLEVEL),
        light: st.borg.tr(BI_LIGHT) != 0,
        desperate: st.borg.status.desperate,
    };
    let spread = track_r::up_stair_search(observation, native_up_stair_search);
    borg_flow::borg_flow_spread(
        st, 250, spread == StairSpread::Optimize, spread == StairSpread::AvoidUnknown, false, -1, sneak,
    );

    commit_and_step(st, c"up-stairs", why)
}

/// Prepare to flow towards "down" stairs.
pub fn borg_flow_stair_more(st: &mut BorgState, why: i32, sneak: bool, brave: bool) -> bool {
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

        let input = StairEligibility::DownFood {
            brave,
            depth: st.borg.tr(BI_CDEPTH),
            scary: st.borg.mon.scary,
            low_food: low_on_food(st),
        };
        if !track_r::stair_allowed(input, native_stair_allowed) {
            return false;
        }

        /* If I need to sell crap, then don't go down */
        if crate::borg_trip::legacy_sale_hold(st) {
            return false;
        }
    }

    let input = StairEligibility::DownFinish {
        up: st.stairs.less.num != 0,
        light: st.borg.tr(BI_LIGHT) != 0,
        recalling: st.borg.goal.recalling != 0,
    };
    if !track_r::stair_allowed(input, native_stair_allowed) {
        return false;
    }

    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Enqueue useful grids */
    enqueue_stairs(st, Which::More);

    /* Spread the flow */
    borg_flow::borg_flow_spread(st, 250, true, false, false, -1, sneak);

    commit_and_step(st, c"down-stairs", why)
}

const NATIVE_PREP_ORDER: PrepOrder = PrepOrder(&[
    Prep::Speed, Prep::Resistance, Prep::FastCast, Prep::Berserk, Prep::Heroism,
    Prep::Regeneration, Prep::SmiteEvil, Prep::Venom, Prep::ProtectionFromEvil, Prep::Bless,
]);

fn needed_for_departure(st: &BorgState, prep: Prep) -> bool {
    let t = &st.borg.temp;
    let active = match prep {
        Prep::Speed => t.fast,
        Prep::FastCast => t.fastcast,
        Prep::Berserk => t.berserk,
        Prep::Heroism => t.hero,
        Prep::Regeneration => t.regen,
        Prep::SmiteEvil => t.smite_evil || st.borg.tr(BI_WS_EVIL) != 0,
        Prep::Venom => t.venom || st.borg.tr(BI_WB_POIS) != 0,
        Prep::ProtectionFromEvil => t.prot_from_evil,
        Prep::Bless => t.bless,
        Prep::Resistance => {
            return track_r::stair_prep_check(
                PrepCheck::Resistance {
                    fire: t.res_fire, acid: t.res_acid, electricity: t.res_elec, cold: t.res_cold,
                },
                || {
                    i32::from(t.res_fire) + i32::from(t.res_acid)
                        + i32::from(t.res_elec) + i32::from(t.res_cold) < 3
                },
            );
        }
    };
    track_r::stair_prep_check(PrepCheck::NewEffect { active }, || !active)
}

fn departure_spells(prep: Prep) -> Spells {
    let native = || match prep {
        Prep::Speed => Spells(HASTE_SELF, None),
        Prep::Resistance => Spells(RESISTANCE, None),
        Prep::FastCast => Spells(MANA_CHANNEL, None),
        Prep::Berserk => Spells(BERSERK_STRENGTH, None),
        Prep::Heroism => Spells(HEROISM, None),
        Prep::Regeneration => Spells(RAPID_REGENERATION, None),
        Prep::SmiteEvil => Spells(SMITE_EVIL, None),
        Prep::Venom => Spells(VENOM, None),
        Prep::ProtectionFromEvil => Spells(PROTECTION_FROM_EVIL, None),
        Prep::Bless => Spells(BLESS, Some(DEMON_BANE)),
    };
    track_r::stair_prep_spells(prep, native)
}

fn record_departure_buff(st: &mut BorgState, prep: Prep) {
    let (note, native): (&str, fn() -> Rest) = match prep {
        Prep::Speed => ("# Casting speed spell before leaving level.", || Rest::Fixed(5000)),
        Prep::Resistance => ("# Casting Resistance spell before leaving level.", || Rest::Fixed(21000)),
        Prep::FastCast => ("# Casting Mana Channel spell before leaving level.", || Rest::Fixed(6000)),
        Prep::Berserk => ("# Casting Berserk Strength spell before leaving level.", || Rest::Fixed(10000)),
        Prep::Heroism => ("# Casting Heroism spell before leaving level.", || Rest::Fixed(3000)),
        Prep::Regeneration => ("# Casting Regen before leaving level.", || Rest::Fixed(6000)),
        Prep::SmiteEvil => ("# Casting Smite Evil before leaving level.", || Rest::Fixed(21000)),
        Prep::Venom => ("# Casting Venom before leaving level.", || Rest::Fixed(18000)),
        Prep::ProtectionFromEvil => ("# Casting PFE before leaving level.", || Rest::PerLevel),
        Prep::Bless => ("# Casting blessing before leaving level.", || Rest::Fixed(11000)),
    };
    let previous = st.borg.no_rest_prep;
    let rest = track_r::stair_prep_rest(prep, native);
    let no_rest = match rest {
        Rest::NoChange => previous,
        Rest::Fixed(turns) => turns,
        Rest::PerLevel => st.borg.tr(BI_CLEVEL) * 1000,
    };
    borg_io::borg_note(st, note);
    st.borg.no_rest_prep = no_rest;
    track_r::observe(Effect::StairPrep { prep, completed: true, previous, no_rest });
}

/// Cast spells before leaving the level.
pub fn borg_prep_leave_level_spells(st: &mut BorgState) -> bool {
    let fleeing = st.borg.goal.fleeing;
    let (mana, maximum) = if fleeing { (0, 0) } else { (st.borg.tr(BI_CURSP), st.borg.tr(BI_MAXSP)) };
    if !track_r::stair_prep_check(
        PrepCheck::Ready { fleeing, mana, maximum },
        || !fleeing && mana >= (maximum * 6) / 10,
    ) {
        return false;
    }

    let fail = track_r::stair_prep_failure(|| 15);
    for &prep in track_r::stair_prep_order(|| NATIVE_PREP_ORDER).0 {
        if !needed_for_departure(st, prep) {
            continue;
        }
        let Spells(first, second) = departure_spells(prep);
        if !borg_magic::borg_spell_fail(st, first, fail)
            && !second.is_some_and(|spell| borg_magic::borg_spell_fail(st, spell, fail))
        {
            continue;
        }

        // Heroism may already be queued when the tier check fails.
        if prep == Prep::Heroism {
            let level = st.borg.tr(BI_CLEVEL);
            let threshold = borg_magic::borg_heroism_level(st);
            if !track_r::stair_prep_check(
                PrepCheck::Heroism { post_cast_level: level, threshold },
                || level > threshold,
            ) {
                let no_rest = st.borg.no_rest_prep;
                track_r::observe(Effect::StairPrep { prep, completed: false, previous: no_rest, no_rest });
                continue;
            }
        }

        record_departure_buff(st, prep);
        return true;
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
    fn track_r_routes_respect_food_light_and_recall() {
        let cases = [
            (StairEligibility::Either {
                up: false, down: true, fleeing: false, scary: false, avoidance: 15,
                health: 10, low_food: true, light: true, depth: 1,
            }, false),
            (StairEligibility::Either {
                up: false, down: true, fleeing: false, scary: false, avoidance: 16,
                health: 10, low_food: true, light: true, depth: 1,
            }, true),
            (StairEligibility::Up { available: true, forced_descent: true }, false),
            (StairEligibility::DownFood { brave: true, depth: 1, scary: false, low_food: true }, true),
            (StairEligibility::DownFinish { up: true, light: false, recalling: false }, false),
            (StairEligibility::DownFinish { up: false, light: false, recalling: false }, true),
            (StairEligibility::DownFinish { up: false, light: true, recalling: true }, false),
        ];
        for (input, expected) in cases {
            assert_eq!(native_stair_allowed(input), expected);
            assert_eq!(input.allowed(), expected);
        }
    }

    #[test]
    fn track_r_up_stair_search_switches_at_level_36() {
        let input = UpStairSearch { level: 35, light: true, desperate: false };
        let cases = [
            (input, StairSpread::AvoidUnknown),
            (UpStairSearch { level: 36, ..input }, StairSpread::Optimize),
            (UpStairSearch { light: false, ..input }, StairSpread::Optimize),
            (UpStairSearch { desperate: true, ..input }, StairSpread::Explore),
        ];
        for (input, expected) in cases {
            assert_eq!(native_up_stair_search(input), expected);
            assert_eq!(input.spread(), expected);
        }
    }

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
    #[should_panic]
    fn at_past_num_panics() {
        let mut t = StairTrack::default();
        t.init(16);
        t.at(0);
    }
}
