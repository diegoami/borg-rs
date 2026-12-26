//! Flows to recover, to mineral veins, spastic searching, shop entrances, light and vaults.
//!
//! Moved from `borg_flow_misc.rs` (Track O2, O14), no body changed.

use crate::headers::z_type_h::loc;
use crate::borg_danger::Means;
use super::*;

/// Attempt to flow to a safe grid in order to rest up properly.  Following a
/// battle, a borg needs to heal up. He will attempt to heal up right where the
/// fight was, but if he cannot, then he needs to retreat a bit. This will help
/// him find a good safe place to hide.
pub fn borg_flow_recover(st: &BorgState, dist: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_recover_map(st, w, dist)) else {
        return false;
    };
    crate::borg_flow::flow_start(st, &map, b"Recover Grid", GOAL_RECOVER, rng)
}

/// The map of [`borg_flow_recover`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_recover_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, dist: i32) -> Option<crate::borg_flow::FlowMap> {
    let b = &st.borg;

    /* Sometimes we loop on this */
    if b.antibounce_count > 500 {
        return None;
    }

    /* No retreating and recovering when low level */
    if b.tr(BI_CLEVEL) <= 5 {
        return None;
    }

    /* Mana for spell casters */
    if borg_primarily_caster(&st.game) {
        if b.tr(BI_CURHP) > b.tr(BI_MAXHP) / 3
            && (b.tr(BI_CURSP) > b.tr(BI_MAXSP) / 4 || b.tr(BI_MAXSP) == 0)
            /* Non spell casters? */
            && b.tr(BI_ISCUT) == 0
            && b.tr(BI_ISSTUN) == 0
            && b.tr(BI_ISHEAVYSTUN) == 0
            && b.tr(BI_ISAFRAID) == 0
        {
            return None;
        }
    } else
    /* Non Spell Casters */
    {
        /* do I need to recover some? */
        if b.tr(BI_CURHP) > b.tr(BI_MAXHP) / 3
            && b.tr(BI_ISCUT) == 0
            && b.tr(BI_ISSTUN) == 0
            && b.tr(BI_ISHEAVYSTUN) == 0
            && b.tr(BI_ISAFRAID) == 0
        {
            return None;
        }
    }

    /* If Fleeing, then do not rest */
    if b.goal.fleeing {
        return None;
    }

    /* No need if hungry */
    if b.tr(BI_ISHUNGRY) != 0 {
        return None;
    }

    /* Nothing found */
    w.temp_n = 0;

    /* Scan some known Grids
     * Favor the following types of grids:
     * 1. Happy grids
     */

    /* look at grids within 20 grids of me */
    let mut y = st.borg.c.y - 25;
    while y < st.borg.c.y + 25 {
        let mut x = st.borg.c.x - 25;
        while x < st.borg.c.x + 25 {
            if recover_grid_ok(st, loc { y: y, x: x }) {
                /* Careful -- Remember it */
                w.temp_push(loc { y: y, x: x });
            }
            x += 1;
        }
        y += 1;
    }

    /* Nothing to kill */
    if w.temp_n == 0 {
        return None;
    }

    /* Clear the flow codes */
    let mut map = borg_flow_clear(&st.flow, w);

    /* Look through the good grids */
    enqueue_temp(st, w, &mut map);

    /* Spread the flow */
    borg_flow_spread(st, w, &mut map, dist, false, true, false, None, false);

    Some(map)
}

/// The tests of one grid of `borg_flow_recover()`'s scan, in C's order.
pub(super) fn recover_grid_ok(st: &BorgState, at: loc) -> bool {
    let (y, x) = (at.y, at.x);
    /* Stay in bounds */
    if !st.game.in_bounds(loc { x: x, y: y }) {
        return false;
    }

    /* Skip my own grid */
    if y == st.borg.c.y && x == st.borg.c.x {
        return false;
    }

    /* Skip grids that are too close to me */
    if crate::knowledge::distance(st.borg.c, loc { x, y }) < 7 {
        return false;
    }

    /* Is this grid a happy grid? */
    if !borg_happy_grid_bold(st, loc { y: y, x: x }) {
        return false;
    }

    /* Can't rest on a wall grid. */
    /* HACK depends on FEAT order, kinda evil */
    let feat = u32::from(st.cave.grid(loc { x: x, y: y }).feat);
    if feat >= FEAT_SECRET && feat != FEAT_PASS_RUBBLE {
        return false;
    }

    /* Can I rest on that one? */
    if !borg_check_rest(st, at) {
        return false;
    }
    if cfg!(feature = "vanilla-angband") {
        return true;
    }

    // Candidate danger must allow healing, mana recovery, or rod recharging.
    use crate::borg_headers::borg_magic_h::RECHARGING;
    use crate::borg_recover::rod_charging;

    let danger = borg_danger(st, at, 1, true, false);
    let avoidance = i32::from(st.borg.avoidance);
    if danger > avoidance / 4 {
        return false;
    }
    let means = Means::of(st);
    let healing = st.item_val.kv_rod_healing as usize;
    let recall = st.item_val.kv_rod_recall as usize;
    if ((st.borg.has[healing] != 0 && rod_charging(&means, st.item_val.sv_rod_healing))
        || (st.borg.has[recall] != 0 && rod_charging(&means, st.item_val.sv_rod_recall)))
        && !crate::borg_magic::borg_spell_okay(&means, RECHARGING)
    {
        return true;
    }
    if danger <= i32::from(st.danger.fear_region[(at.y / 11) as usize][(at.x / 11) as usize]) {
        return true;
    }
    st.borg.tr(BI_MAXSP) != 0
        && (st.borg.tr(BI_CLEVEL) <= 40 || st.borg.tr(BI_CDEPTH) >= 85)
        && st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) * 8 / 10
        && danger < avoidance / 10
}

/// Prepare to "flow" towards mineral veins with treasure
pub fn borg_flow_vein(st: &mut BorgState, viewable: bool, nearness: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_vein_map(st, w, viewable, nearness)) else {
        return false;
    };
    commit_and_step(st, &map, c"vein", GOAL_TAKE, rng)
}

/// Start a vein flow as the final attempt in a dungeon check.
pub(crate) fn flow_vein_at_check_end(st: &BorgState, viewable: bool, nearness: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_vein_map(st, w, viewable, nearness)) else {
        return false;
    };
    crate::borg_flow::flow_start(st, &map, b"vein", GOAL_TAKE, rng)
}

/// The map of [`borg_flow_vein`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_vein_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, viewable: bool, nearness: i32) -> Option<crate::borg_flow::FlowMap> {
    let leash = borg_get_leash(&st.borg, true);

    /* Efficiency -- Nothing to take */
    if st.flow_misc.track_vein.num == 0 {
        return None;
    }

    /* Not needed if rich */
    if st.borg.tr(BI_GOLD) >= 100000 {
        return None;
    }

    /* Require digger, capacity, or skill to dig  */
    /* note, if twitchy we will try digging out magma */
    let mut min_feat = FEAT_QUARTZ_K as u8;
    if st.borg.times_twitch > 21 {
        min_feat = FEAT_MAGMA_K as u8;
    }
    if !borg_can_dig(&Means::of(st), true, min_feat) {
        return None;
    }

    /* Nothing yet */
    w.temp_n = 0;

    /* Check distance away from stairs, used later */
    let b_stair = farthest_up_stair(&st.borg, &st.stairs);

    /* Scan the vein list */
    let mut i = 0;
    while i < i32::from(st.flow_misc.track_vein.num) {
        /* Access the location */
        let x = st.flow_misc.track_vein.x[i as usize];
        let y = st.flow_misc.track_vein.y[i as usize];
        i += 1;

        /* Get the grid */
        let ag = *st.cave.grid(loc { x: x, y: y });

        /* Require line of sight if requested */
        if viewable && ag.info & BORG_VIEW == 0 {
            continue;
        }

        if !cfg!(feature = "vanilla-angband") && !borg_can_dig(&Means::of(st), true, ag.feat) {
            continue;
        }

        /* Clear the flow codes (the map is not used here; the clearing
         * wipes the danger flags and is the latest map, as in C) */
        let _map = borg_flow_clear(&st.flow, w);

        /* obtain the number of steps from this take to the stairs */
        if nearness > 5 && st.borg.tr(BI_CLEVEL) < 20 {
            let cost = borg_flow_cost_stair(st, w, loc { y: y, x: x }, b_stair);

            /* Check the distance to stair for this proposed grid, unless i am
             * looking for very close items (leash) */
            if cost > leash {
                continue;
            }
        }
        /* Careful -- Remember it */
        w.temp_push(loc { y: y, x: x });
    }

    /* Nothing to mine */
    if w.temp_n == 0 {
        return None;
    }

    /* Clear the flow codes */
    let mut map = borg_flow_clear(&st.flow, w);

    /* Look for something to take */
    enqueue_temp(st, w, &mut map);

    /* Spread the flow */
    /* if we are not flowing toward items that we can see, make sure they */
    /* are at least easily reachable.  The second flag is weather or not  */
    /* to avoid unkown squares.  This was for performance. */
    borg_flow_spread(st, w, &mut map, nearness, true, !viewable, false, None, false);

    Some(map)
}

/// The secret door "value" of a reachable floor grid for
/// `borg_flow_spastic()`, or `None` when the grid is skipped. `nb` are the
/// 8 grids around it in `ddx_ddd` order; `xtra` is the grid's own search
/// count.
pub(super) fn spastic_value(borg: &crate::borg::Borg, nb: &[BorgGrid; 8], xtra: u8, cost: i32, bored: bool) -> Option<i32> {
    /* Count possible door locations */
    let wall = nb[..4].iter().filter(|g| u32::from(g.feat) >= FEAT_GRANITE).count();

    /* No possible secret doors */
    if wall < 1 {
        return None;
    }

    /* Count supporting evidence for secret doors */
    let mut supp = 0;
    for g in &nb[..4] {
        let f = u32::from(g.feat);

        /* Rubble */
        if f == FEAT_RUBBLE {
            continue;
        }

        /* Walls, Doors */
        if (FEAT_SECRET..=FEAT_GRANITE).contains(&f)
            || (f == FEAT_OPEN || f == FEAT_BROKEN)
            || f == FEAT_CLOSED
        {
            supp += 1;
        }
    }

    /* Count supporting evidence for secret doors */
    let mut diag = 0;
    for g in &nb[4..] {
        let f = u32::from(g.feat);

        /* Rubble */
        if f == FEAT_RUBBLE {
            continue;
        }

        /* Walls */
        if f >= FEAT_SECRET {
            diag += 1;
        }
    }

    /* No possible secret doors */
    if diag < 2 {
        return None;
    }

    /* Count monsters */
    let monsters = nb.iter().filter(|g| g.kill != 0).count();

    /* No search near monsters */
    if monsters >= 1 {
        return None;
    }

    /* Tweak -- Reward walls, punish visitation, distance, time on level
     * (the candidate grid's own search count: better-borg-c milestone8
     * patch 0089) */
    let mut v = (supp * 500) + (diag * 100) - (i32::from(xtra) * 40) - (cost * 2)
        - borg_timer(&borg, borg.time.level);

    /* Punish low level and searching too much */
    v -= (50 - borg.tr(BI_CLEVEL)) * 5;

    /* The grid is not searchable */
    if v <= 0 {
        return None;
    }

    /* Tweak -- Minimal interest until bored */
    if !bored && v < 1500 {
        return None;
    }

    Some(v)
}

/// Search for secret doors within a check that can continue afterward.
pub fn borg_flow_spastic(st: &mut BorgState, bored: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    match spastic_plan(st, bored) {
        Some(SpasticPlan::Arrived(at)) => {
            finish_spastic_search(&mut st.flow_misc, &mut st.cave, at);
            false
        }
        Some(SpasticPlan::Travel(at, map)) => {
            set_spastic_target(&mut st.flow_misc, at);
            commit_and_step(st, &map, c"spastic", GOAL_XTRA, rng)
        }
        None => false,
    }
}

/// Search for secret doors as the final attempt in a dungeon check.
pub(crate) fn flow_spastic_at_check_end(st: &BorgState, bored: bool, rng: &mut dyn crate::rng::Draw) -> bool {
    match spastic_plan(st, bored) {
        Some(SpasticPlan::Arrived(at)) => {
            borg_record(&st.cmds, Record::SpasticSearch(at));
            false
        }
        Some(SpasticPlan::Travel(at, map)) => {
            borg_record(&st.cmds, Record::SpasticTarget(at));
            crate::borg_flow::flow_start(st, &map, b"spastic", GOAL_XTRA, rng)
        }
        None => false,
    }
}

enum SpasticPlan {
    Arrived(loc),
    Travel(loc, crate::borg_flow::FlowMap),
}

pub(crate) fn set_spastic_target(misc: &mut FlowMiscState, at: loc) {
    misc.spastic_x = at.x as u8;
    misc.spastic_y = at.y as u8;
}

pub(crate) fn finish_spastic_search(misc: &mut FlowMiscState, cave: &mut crate::borg_cave::CaveState, at: loc) {
    set_spastic_target(misc, loc { x: 0, y: 0 });
    for i in 0..9 {
        let x = at.x + i32::from(crate::knowledge::ddx_ddd(i));
        let y = at.y + i32::from(crate::knowledge::ddy_ddd(i));
        let ag = cave.grid_mut(loc { x, y });
        if ag.xtra < 100 {
            ag.xtra += 5;
        }
    }
}

fn spastic_plan(st: &BorgState, bored: bool) -> Option<SpasticPlan> {
    let mut b_x = st.borg.c.x;
    let mut b_y = st.borg.c.y;
    let mut b_v = -1;

    /* Not in town */
    if st.borg.tr(BI_CDEPTH) == 0 {
        return None;
    }

    /* Not if starving */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return None;
    }

    /* Not if hopeless unless twitchy */
    if borg_timer(&st.borg, st.borg.time.level) > 3000 && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP) {
        return None;
    }

    /* Not bored */
    if !bored {
        /* Look around for danger */
        let p = borg_danger(st, st.borg.c, 1, true, false);

        /* Avoid searching when in danger */
        if p > i32::from(st.borg.avoidance) / 4 {
            return None;
        }
    }

    /* Check distance away from stairs, used later */
    let b_stair = farthest_up_stair(&st.borg, &st.stairs);

    /* We have arrived */
    if i32::from(st.flow_misc.spastic_x) == st.borg.c.x
        && i32::from(st.flow_misc.spastic_y) == st.borg.c.y
    {
        let (cx, cy) = (st.borg.c.x, st.borg.c.y);
        let xtra = st.cave.grid(loc { x: cx, y: cy }).xtra;

        /* Take note */
        borg_note(&st.log, &format!("# Spastic Searching at ({cx},{cy})...value:{xtra}"));

        return Some(SpasticPlan::Arrived(st.borg.c));
    }

    /* Reverse flow, not optimized: it starts at the borg's own grid (cost 0)
     * and an optimized spread stops before reaching any other grid. */
    let map = crate::borg_flow::with_work(st, |st, w| borg_flow_reverse(st, w, 250, cfg!(feature = "vanilla-angband"), false, false, None, false));

    let panel_hgt = borg_panel_hgt(&st.game);
    let panel_wid = borg_panel_wid(&st.game);
    let clevel = st.borg.tr(BI_CLEVEL);

    /* Scan the entire map */
    for y in 1..AUTO_MAX_Y - 1 {
        for x in 1..AUTO_MAX_X - 1 {
            /* Acquire the grid */
            let ag = *st.cave.grid(loc { x: x, y: y });

            /* Skip unknown grids */
            if u32::from(ag.feat) == FEAT_NONE {
                continue;
            }

            /* Skip trap grids */
            if ag.trap {
                continue;
            }

            /* Skip walls/doors */
            if !borg_cave_floor_grid(&ag) {
                continue;
            }

            /* Acquire the cost */
            let cost = i32::from(map.cost_at(loc { y: y, x: x }));

            /* Skip "unreachable" grids */
            if cost >= 250 {
                continue;
            }

            /* Skip grids that are really far away.  He probably
             * won't find anything and it takes lots of turns
             */
            if cost >= 25 && clevel < 30 {
                continue;
            }
            if cost >= 50 {
                continue;
            }

            /* Tweak -- Limit total searches */
            if ag.xtra >= 50 {
                continue;
            }
            if i32::from(ag.xtra) >= clevel {
                continue;
            }

            /* Limit initial searches until bored */
            if !bored && ag.xtra > 5 {
                continue;
            }

            /* Avoid searching detected sectors */
            if st.update.detect(Detect::Door, loc { y: y / panel_hgt, x: x / panel_wid }) {
                continue;
            }

            /* Skip ones that make me wander too far unless twitchy (Leash)*/
            if b_stair != -1 && clevel < 15 && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP) {
                let (sy, sx) = (st.stairs.less.y[b_stair as usize], st.stairs.less.x[b_stair as usize]);

                /* Check the distance of this grid to the stair */
                let j = borg_distance(loc { y: sy, x: sx }, loc { y: y, x: x });
                /* Distance of me to the stairs */
                let b_j = borg_distance(st.borg.c, loc { y: sy, x: sx });

                /* skip far away grids while I am close to stair*/
                if b_j <= clevel * 3 + 9 && j >= clevel * 3 + 9 {
                    continue;
                }

                /* If really low level don't do this much */
                if clevel <= 3 && b_j <= clevel + 9 && j >= clevel + 9 {
                    continue;
                }

                /* Do not Venture too far from stair */
                if clevel <= 3 && j >= clevel + 5 {
                    continue;
                }

                /* Do not Venture too far from stair */
                if clevel <= 10 && j >= clevel + 9 {
                    continue;
                }
            }

            /* Extract adjacent locations */
            let mut nb = [BorgGrid::default(); 8];
            for (i, g) in nb.iter_mut().enumerate() {
                /* Extract the location */
                let xx = x + i32::from(crate::knowledge::ddx_ddd(i));
                let yy = y + i32::from(crate::knowledge::ddy_ddd(i));

                /* Get the grid contents */
                *g = *st.cave.grid(loc { x: xx, y: yy });
            }

            let Some(v) = spastic_value(&st.borg, &nb, /* (stock reads the last neighbour's count, 0089, #502) */ if cfg!(feature = "vanilla-angband") { nb[7].xtra } else { ag.xtra }, cost, bored) else {
                continue;
            };

            /* Track "best" grid */
            if b_v >= 0 && v < b_v {
                continue;
            }

            /* Save the data */
            b_v = v;
            b_x = x;
            b_y = y;
        }
    }

    /* Clear the flow codes */
    let at = loc { y: b_y, x: b_x };
    crate::borg_flow::with_work(st, |st, w| {
        let mut map = borg_flow_clear(&st.flow, w);
        if b_v < 0 {
            return None;
        }
        borg_flow_enqueue_grid(st, w, &mut map, at);
        borg_flow_spread(st, w, &mut map, 250, true, false, false, None, false);
        Some(SpasticPlan::Travel(at, map))
    })
}

/// Prepare to "flow" towards a specific shop entry
pub fn borg_flow_shop_entry(st: &BorgState, i: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    /* Must be in town */
    if st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    /* Obtain the location */
    let x = st.flow_misc.track_shop_x[i as usize];
    let y = st.flow_misc.track_shop_y[i as usize];

    /* Ignore shop with unset (zero) coordinates */
    if x == 0 || y == 0 {
        return false;
    }

    /* Re-enter a shop if needed */
    if x == st.borg.c.x && y == st.borg.c.y {
        /* Note */
        borg_note(&st.log, "# Re-entering a shop");

        /* Enter the store */
        borg_execute(&st.cmds, Command::StayInPlace);

        /* Success */
        return true;
    }

    let map = crate::borg_flow::with_work(st, |st, w| {
        let mut map = borg_flow_clear(&st.flow, w);
        borg_flow_enqueue_grid(st, w, &mut map, loc { x, y });
        borg_flow_spread(st, w, &mut map, 250, true, false, false, None, false);
        map
    });
    let name = crate::knowledge::store_feat_name(i as usize);
    crate::borg_flow::flow_start(st, &map, &name, GOAL_MISC, rng)
}

/// Start a flow towards permanent light as the last attempt in the low-light check.
pub fn borg_flow_light(st: &BorgState, why: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let (screen_hgt, screen_wid) = screen_hgt_wid(&st.game);
    let (w_x, w_y) = (st.core.w_x, st.core.w_y);
    let mut glow = Vec::new();

    // Keep the donor's row-major scan and target limit.
    'panel: for y in w_y..(w_y + screen_hgt).min(AUTO_MAX_Y) {
        for x in w_x..(w_x + screen_wid).min(AUTO_MAX_X) {
            let at = loc { x, y };
            if st.cave.grid(at).info & BORG_GLOW != 0 {
                glow.push(at);
                if glow.len() == AUTO_LIGHT_MAX {
                    break 'panel;
                }
            }
        }
    }
    if glow.is_empty() {
        return false;
    }

    let map = crate::borg_flow::with_work(st, |st, work| {
        let mut map = borg_flow_clear(&st.flow, work);
        for at in glow {
            borg_flow_enqueue_grid(st, work, &mut map, at);
        }
        borg_flow_spread(st, work, &mut map, 250, true, false, false, None, false);
        map
    });
    crate::borg_flow::flow_start(st, &map, b"a lighted area", why, rng)
}

/// Prepare to flow towards a vault grid which can be excavated
pub fn borg_flow_vault(st: &mut BorgState, nearness: i32, rng: &mut dyn crate::rng::Draw) -> bool {
    let Some(map) = crate::borg_flow::with_work(st, |st, w| borg_flow_vault_map(st, w, nearness)) else {
        return false;
    };
    commit_and_step(st, &map, c"vault excavation", GOAL_VAULT, rng)
}

/// The map of [`borg_flow_vault`] (Track O3, O17): `None` where the donor
/// returned false before its commit.
fn borg_flow_vault_map(st: &BorgState, w: &mut crate::borg_flow::FlowWork, nearness: i32) -> Option<crate::borg_flow::FlowMap> {
    /* reset counters */
    w.temp_n = 0;

    /* no need if no vault on level */
    if !st.borg.status.vault {
        return None;
    }

    /* no need if we can't dig at least quartz */
    if !borg_can_dig(&Means::of(st), false, FEAT_QUARTZ as u8) {
        return None;
    }

    let can_dig_hard = borg_can_dig(&Means::of(st), false, FEAT_GRANITE as u8);

    let (screen_hgt, screen_wid) = screen_hgt_wid(&st.game);
    let (w_x, w_y) = (st.core.w_x, st.core.w_y);

    /* build the array -- Scan screen (a large terminal can show more than
     * the map) */
    for y in w_y..(w_y + screen_hgt).min(AUTO_MAX_Y) {
        for x in w_x..(w_x + screen_wid).min(AUTO_MAX_X) {
            /* only bother with near ones */
            if crate::knowledge::distance(st.borg.c, loc { x, y }) > nearness {
                continue;
            }

            let feat = u32::from(st.cave.grid(loc { x: x, y: y }).feat);

            /* only deal with excavatable walls */
            if feat != FEAT_RUBBLE
                && feat != FEAT_QUARTZ
                && feat != FEAT_MAGMA
                && feat != FEAT_QUARTZ_K
                && feat != FEAT_MAGMA_K
            {
                /* only deal with granite if we are good diggers */
                if !can_dig_hard || feat != FEAT_GRANITE {
                    continue;
                }
            }

            /* Examine grids adjacent to this grid to see if there is a perma
             * wall adjacent (C bug 39: the grid is listed once per wall) */
            for i in 0..8 {
                let b_x = x + i32::from(crate::knowledge::ddx_ddd(i));
                let b_y = y + i32::from(crate::knowledge::ddy_ddd(i));

                /* Bounds check */
                if !st.game.in_bounds_fully(loc { x: b_x, y: b_y }) {
                    continue;
                }

                /* Not a perma, and not our spot. */
                if u32::from(st.cave.grid(loc { x: b_x, y: b_y }).feat) != FEAT_PERM {
                    continue;
                }

                /* keep count */
                w.temp_push(loc { y: y, x: x });
            }
        }
    }

    /* None to flow to */
    if w.temp_n == 0 {
        return None;
    }

    /* Examine each ones (C bug 39: the flow is not cleared first, so it
     * spreads over the map the last flow left) */
    let mut map = crate::borg_flow::FlowMap::resume(w);
    enqueue_temp(st, w, &mut map);

    /* Spread the flow */
    borg_flow_spread(st, w, &mut map, 250, true, false, false, None, false);

    Some(map)
}
