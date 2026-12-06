//! Replaying a recorded town session: its states, plans, steps and actions.
//!
//! Moved from `borg_town_record.rs` (Track O2, O14), no body changed.

use super::*;

/// A state the usefulness function can read: the traits, the power, and
/// the settings with the twelve town settings from `params`.
pub(super) fn state_of(traits: &[i32], power: i64, params: &[i64; PARAMS], carried: &[(u8, i32)]) -> BorgState {
    let mut st = BorgState::default();
    st.items.items = carried
        .iter()
        .map(|&(tval, qty)| {
            let mut it = crate::borg_item::blank_item();
            it.tval = tval;
            it.iqty = qty.clamp(0, 255) as u8;
            it
        })
        .collect();
    st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
    for (i, &p) in params.iter().enumerate() {
        st.core.cfg[BORG_TOWN_PLAN as usize + i] = p as i32;
    }
    let mut t = vec![0; BI_MAX as usize];
    t[..traits.len().min(BI_MAX as usize)].copy_from_slice(&traits[..traits.len().min(BI_MAX as usize)]);
    st.borg.trait_ = t;
    st.borg.power = power as i32;
    st
}

pub(super) fn plan_entry(g: &Group, option: usize) -> PlanEntry {
    let c = &g.options[option];
    let (key_kind, key) = match g.key {
        GroupKey::Class(k) => (0, i64::from(k)),
        GroupKey::Need(n) => (2, i64::from(n)),
        GroupKey::Slot(s) => (1, i64::from(s)),
    };
    PlanEntry {
        key_kind,
        key,
        option,
        copies: c.picks.iter().map(|&(_, k)| k).sum(),
        cost: c.cost,
        value: c.value,
        slots: c.slots,
    }
}

/// The runner-up: of the options that would raise a group above what the
/// solve chose, the one adding the most value; ties to less gold, then the
/// earlier group, then the lower option.
pub(super) fn runner_up(groups: &[Group], s: &Solution) -> Option<PlanEntry> {
    let mut best: Option<(usize, usize, (i64, i64))> = None;
    for (g, &o) in s.chosen.iter().enumerate() {
        let cur = &groups[g].options[o];
        for (j, alt) in groups[g].options.iter().enumerate() {
            let gain = alt.value - cur.value;
            if gain <= 0 {
                continue;
            }
            let key = (gain, -(alt.cost - cur.cost));
            if best.is_none_or(|(_, _, k)| key > k) {
                best = Some((g, j, key));
            }
        }
    }
    best.map(|(g, j, _)| plan_entry(&groups[g], j))
}

/// One plan step: the groups, the solve, the ranked plan and the runner-up.
pub fn step(input: &StepInput) -> StepOutput {
    let mut st = state_of(input.traits, input.power, &input.params, input.carried);
    let mut trip = Trip::of(&st);
    trip.cure_spell = input.cure_spell;
    let weights = Weights::of(&st.core.cfg);

    // Stage 1 (owner, 2026-11-14: two stages): the dispositions of the
    // pack and the Home, and what they free.
    let mut utility = crate::borg_town_utility::Utility::of(&st, input.kit, input.cure_spell);
    utility.capability = input.capability.cloned();
    if input.utility && input.revision >= 9 {
        for purchase in &input.urgent {
            let c = &input.candidates[purchase.candidate];
            if c.shop == crate::borg_types::ShopIdx::HOME {
                if let Some(k) = input.kit.iter().find(|k| k.place == Place::Home && k.slot == c.slot) {
                    let one = KitItem { qty: 1, ..*k };
                    if let Some(m) = &mut utility.capability { m.change_home(&one, -1); }
                    if let Ok(n) = usize::try_from(k.need) {
                        if let Some(v) = utility.home.get_mut(n) { *v = (*v - k.reduction).max(0); }
                    }
                }
            }
            if let Some(m) = &mut utility.capability {
                for (id, units) in m.units(i64::from(c.shop), c.slot, 1) { m.curves[id][3] += units; }
            }
            if let Some(f) = input.facts.iter().find(|f| f.shop == c.shop && f.slot == c.slot) {
                utility.add(f.need, f.reduction);
                if purchase.needs.contains(&Need::Poison) && f.need != crate::borg_town_utility::index(Need::Poison) as i8 {
                    utility.add(crate::borg_town_utility::index(Need::Poison) as i8, crate::borg_town_utility::UNIT);
                }
            }
        }
    }
    let (dispositions, freed) = if input.utility {
        crate::borg_town_utility::dispositions(input, &mut utility, &st.borg)
    } else { dispose(
        input.kit,
        &st.borg, &st.items,
        &trip,
        &weights,
        input.limits.pack_slots,
        input.home_slots,
        input.limits.weight,
    ) };
    // What they change in the needs the purchases see: a stack that leaves
    // the pack takes its copies out of its need, one taken from the Home
    // brings them in.
    for (it, d) in input.kit.iter().zip(&dispositions) {
        let sign = match (it.place, d) {
            (Place::Pack, Disposition::Store | Disposition::Sell | Disposition::Drop) => -1,
            (Place::Home, Disposition::Take) => 1,
            _ => 0,
        };
        if sign != 0 && !input.utility {
            apply_need(&mut st, it.need, it.reduction, it.qty, sign);
        }
    }
    if input.utility && input.revision < 9 {
        for purchase in &input.urgent {
            let c = &input.candidates[purchase.candidate];
            if let Some(m) = &mut utility.capability {
                for (id, units) in m.units(i64::from(c.shop), c.slot, 1) { m.curves[id][3] += units; }
            }
            if let Some(f) = input.facts.iter().find(|f| f.shop == c.shop && f.slot == c.slot) {
                utility.add(f.need, f.reduction);
                if purchase.needs.contains(&Need::Poison) && f.need != crate::borg_town_utility::index(Need::Poison) as i8 {
                    utility.add(crate::borg_town_utility::index(Need::Poison) as i8, crate::borg_town_utility::UNIT);
                }
            }
        }
    }
    // Stage 2: the purchases, with what the dispositions freed.
    let limits = Limits {
        gold: input.limits.gold + freed.gold,
        pack_slots: input.limits.pack_slots + freed.pack_slots,
        weight: input.limits.weight + freed.weight,
    };
    let st = st;
    let facts: BTreeMap<(crate::borg_types::ShopIdx, crate::borg_types::StockSlot), &WareFact> = input.facts.iter().map(|f| ((f.shop, f.slot), f)).collect();
    let tryon: BTreeMap<(crate::borg_types::ShopIdx, crate::borg_types::StockSlot), &TryOn> = input.tryon.iter().map(|t| ((t.shop, t.slot), t)).collect();
    let mut candidates = input.candidates.clone();
    if input.utility {
        for c in &mut candidates {
            if input.revision >= 9 && c.shop == crate::borg_types::ShopIdx::HOME { c.qty = 0; }
            if !tryon.contains_key(&(c.shop, c.slot)) && input.kit.iter().zip(&dispositions).any(|(it, d)|
                it.place == Place::Pack && it.kind == c.kind && *d != Disposition::Keep) {
                c.slots_cost = 1;
            }
        }
    }
    let stock = Stock { candidates, ..Stock::default() };
    let budget = Budget {
        gold: limits.gold,
        pack_slots: limits.pack_slots,
        home_slots: 0,
        weight: limits.weight,
        urgent: input.urgent.clone(),
        unmet: Vec::new(),
    };
    let caution = weights.caution;
    // Buy to identify (owner, 2026-11-14): a learnable ware - an unaware
    // kind, or unknown runes - is worth the knowledge weight for its first
    // copy; a second copy teaches nothing. Each unknown kind is worth the
    // whole weight on its own.
    let knowledge_bit = 1u8 << Need::ALL.iter().position(|&n| n == Need::Knowledge).unwrap_or(5);
    let learn = |c: &Candidate, n: i32| -> i64 {
        match facts.get(&(c.shop, c.slot)) {
            Some(f) if f.serves & knowledge_bit != 0 && n >= 1 => if input.utility { weights.knowledge * crate::borg_town_utility::UNIT } else { weights.knowledge },
            _ => 0,
        }
    };
    let groups = groups(
        &stock,
        &budget,
        caution,
        // A wearable's try-on gain is power points; the power need's curve
        // prices it on the same scale as every other need.
        |c| {
            tryon.get(&(c.shop, c.slot)).map(|t| {
                (t.eq_slot, if input.utility { utility.power(t.value)
                    + utility.capability.as_ref().map_or(0, |m| m.ware(c.shop, c.slot, 1))
                    + learn(c, 1) } else { usefulness(Need::Power, t.value, 1, &st.borg, &st.items, &trip, &weights) + learn(c, 1) })
            })
        },
        |c, n| {
            let need = if let Some(model) = &utility.capability { model.ware(c.shop, c.slot, n) } else if input.utility { crate::borg_town_utility::purchase_value(&utility, facts.get(&(c.shop, c.slot)), n) } else { match facts.get(&(c.shop, c.slot)) {
                Some(f) if f.need >= 0 => {
                    usefulness(Need::ALL[f.need as usize], f.reduction, i64::from(n), &st.borg, &st.items, &trip, &weights)
                }
                _ => 0,
            } };
            need + learn(c, n)
        },
    );
    let groups = if let Some(p) = utility.capability.as_ref().and_then(|m| m.packing.as_ref()) {
        p.bound(groups, &stock.candidates)
    } else { groups };
    let groups = if let Some(model) = &utility.capability {
        crate::borg_town_capability::shared_groups(groups, input, &stock.candidates, model, &limits,
            (utility.space_weight, i64::from(st.borg.tr(crate::borg_headers::borg_trait_h::BI_CARRY)).max(2) / 2, weights.knowledge))
    } else if input.utility { crate::borg_town_utility::shared_groups(groups, input, &stock.candidates, &utility, &limits, &st) } else { groups };
    let solution = if input.utility { crate::borg_town_solve::solve_cash(&groups, &limits, utility.gold_weight) } else { solve(&groups, &limits) };
    let plan = solution.ranked(&groups).into_iter().map(|(g, o)| plan_entry(&groups[g], o)).collect();
    let flags = [
        (solution.optimal, flag::OPTIMAL),
        (solution.gold_exact, flag::GOLD_EXACT),
        (solution.slots_met, flag::SLOTS_MET),
        (solution.weight_met, flag::WEIGHT_MET),
        (solution.weight_repaired, flag::WEIGHT_REPAIRED),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .fold(0, |m, (_, b)| m | b);
    let solve_row = [solution.value, solution.bound, solution.lambda, flags];
    let displaced = runner_up(&groups, &solution);
    StepOutput { groups, solution, plan, solve: solve_row, displaced, dispositions, freed }
}

/// Add (`sign` 1) or remove (`sign` -1) `qty` copies' worth of a need in a
/// step's state copy: light sources to the carried lights, food to
/// `BI_FOOD`, wound cures to `BI_ACLW`, poison cures to `BI_ACUREPOIS`,
/// Phase Door to `BI_APHASE`. Other needs carry nothing countable.
pub fn apply_need(st: &mut BorgState, need: i8, reduction: i64, qty: i32, sign: i32) {
    use crate::borg_headers::borg_trait_h::{BI_ACLW, BI_ACUREPOIS, BI_APHASE, BI_FOOD, BI_RECALL};
    use crate::headers::list_tvals_h::TV_LIGHT;
    let n = sign * qty;
    let at = |st: &mut BorgState, t: u32, d: i32| {
        if let Some(v) = st.borg.trait_.get_mut(t as usize) {
            *v = (*v + d).max(0);
        }
    };
    match need {
        0 if sign > 0 => {
            let mut it = crate::borg_item::blank_item();
            it.tval = TV_LIGHT as u8;
            it.iqty = qty.clamp(0, 255) as u8;
            st.items.items.push(it);
        }
        0 => {
            let mut left = qty;
            for it in st.items.items.iter_mut().filter(|it| u32::from(it.tval) == TV_LIGHT) {
                let take = left.min(i32::from(it.iqty));
                it.iqty -= take as u8;
                left -= take;
            }
        }
        1 => at(st, BI_FOOD, n * reduction as i32),
        2 => at(st, BI_ACLW, n),
        3 => at(st, BI_ACUREPOIS, n),
        4 => at(st, BI_APHASE, n),
        7 => at(st, BI_RECALL, n),
        _ => {}
    }
}

/// The step's action: the urgent needs first (B3, Part A), then the first ranked
/// option of the plan, else leave. Returns `(paction, act, for, urgent need)`,
/// `act` = `[shop, slot, copies, price]`; a purchase takes its cheapest
/// ware first, as the cost table does.
pub fn first_action(
    candidates: &[Candidate],
    urgent: &[UrgentPurchase],
    out: &StepOutput,
    facts: &[WareFact],
    kit: &[KitItem],
) -> (i64, [i64; 4], i64, bool) {
    first_action_with_room(candidates, urgent, out, facts, kit, None, None)
}

/// Respect a full Home's prerequisite: free a Home slot before depositing.
/// Historical shadow records retain their original order through first_action.
pub fn first_executable_action(
    candidates: &[Candidate], urgent: &[UrgentPurchase], out: &StepOutput,
    facts: &[WareFact], kit: &[KitItem], home_slots: i32, pack_slots: i32,
) -> (i64, [i64; 4], i64, bool) {
    first_action_with_room(candidates, urgent, out, facts, kit, Some(home_slots), Some(pack_slots))
}

pub(super) fn first_action_with_room(
    candidates: &[Candidate], urgent: &[UrgentPurchase], out: &StepOutput,
    facts: &[WareFact], kit: &[KitItem], home_slots: Option<i32>, pack_slots: Option<i32>,
) -> (i64, [i64; 4], i64, bool) {
    let need_of = |c: &Candidate| {
        facts.iter().find(|f| f.shop == c.shop && f.slot == c.slot).map_or(-1, |f| i64::from(f.need))
    };
    // A blocked new stack must not hide a later emergency that joins stock
    // already carried. Historical shadow selection has no pack-room filter.
    let feasible_urgent = urgent.iter().find(|f| pack_slots.is_none_or(|n| n >= candidates[f.candidate].slots_cost));
    let blocked_urgent = !urgent.is_empty() && feasible_urgent.is_none();
    if let Some(f) = feasible_urgent {
        let c = &candidates[f.candidate];
        let need = f.needs.first().and_then(|n| Need::ALL.iter().position(|x| x == n)).map_or(-1, |i| i as i64);
        return (if c.shop == crate::borg_types::ShopIdx::HOME { action::TAKE_HOME } else { action::BUY }, [i64::from(c.shop), i64::from(c.slot), 1, i64::from(c.price)], need, true);
    }
    // The dispositions before the purchases, in the order that frees room
    // first: the pack's sales and drops, then its stores, then the Home's
    // sales, then what comes back from the Home.
    let order = if home_slots.is_some_and(|n| n <= 0) { [
        (Place::Pack, Disposition::Sell),
        (Place::Pack, Disposition::Drop),
        (Place::Home, Disposition::Sell),
        (Place::Pack, Disposition::Store),
        (Place::Home, Disposition::Take),
    ] } else { [
        (Place::Pack, Disposition::Sell),
        (Place::Pack, Disposition::Drop),
        (Place::Pack, Disposition::Store),
        (Place::Home, Disposition::Sell),
        (Place::Home, Disposition::Take),
    ] };
    for (place, d) in order {
        if let Some((k, _)) = kit.iter().zip(&out.dispositions).find(|(k, &x)| k.place == place && x == d
            && !(place == Place::Pack && d == Disposition::Store && home_slots.is_some_and(|n| n <= 0))
            && !(place == Place::Home && pack_slots.is_some_and(|n| n <= 0) && !k.joins_pack)) {
            let (code, at) = match (place, d) {
                (Place::Pack, Disposition::Sell) => (action::SELL, i64::from(k.sell_shop)),
                (Place::Pack, Disposition::Drop) => (action::DROP, -1),
                (Place::Pack, Disposition::Store) => (action::STORE, 7),
                (Place::Home, Disposition::Sell) => (action::SELL_HOME, i64::from(k.sell_shop)),
                _ => (action::TAKE_HOME, 7),
            };
            return (code, [at, i64::from(k.slot), i64::from(k.qty), k.proceeds], i64::from(k.need), false);
        }
    }
    if blocked_urgent { return (action::LEAVE, [-1; 4], -1, false); }
    if let Some(&(g, o)) = out.solution.ranked(&out.groups).first() {
        if let Some(&(i, copies)) = out.groups[g].options[o].picks.first() {
            let c = &candidates[i];
            return (
                action::BUY,
                [i64::from(c.shop), i64::from(c.slot), i64::from(copies), i64::from(c.price)],
                need_of(c),
                false,
            );
        }
    }
    (action::LEAVE, [-1, -1, -1, -1], -1, false)
}

/// Replay a v4 line: rebuild the step's inputs from the line alone and run
/// it. The caller compares the output with the record's `plan`, `solve`
/// and `displaced` ([`replays`] does).
#[cfg_attr(not(test), expect(dead_code))]
pub fn replay(line: &str) -> Result<(PlanRecord, StepOutput), String> {
    let (rec, parts) = replay_parts(line)?;
    let out = step(&parts.input(&rec));
    Ok((rec, out))
}

/// Rebuild a step's inputs from a v4 line alone.
pub fn replay_parts(line: &str) -> Result<(PlanRecord, ReplayParts), String> {
    let j = Json::parse(line)?;
    let rec = PlanRecord::from_json(&j)?;

    // v2's shops: [shop, [[slot, tval, sval, quantity, price, flags], ...]].
    let mut shop_rows: BTreeMap<(u8, u8), Vec<i64>> = BTreeMap::new();
    for s in j.get("shops")?.arr()? {
        let s = s.arr()?;
        let shop = s.first().ok_or("an empty shop")?.int()? as u8;
        for w in s.get(1).ok_or("a shop without wares")?.arr()? {
            let w = w.ints()?;
            shop_rows.insert((shop, *w.first().ok_or("an empty ware")? as u8), w);
        }
    }
    // The candidates, in the producer's (shop, slot) order.
    let mut facts = rec.wares.clone();
    facts.sort_by_key(|f| (f.shop, f.slot));
    let candidates: Vec<Candidate> = facts
        .iter()
        .map(|f| {
            let w = shop_rows.get(&(f.shop.0, f.slot.0)).ok_or(format!("ware {}:{} not in shops", f.shop, f.slot))?;
            match w[..] {
                [_, tval, sval, qty, price, _] => Ok(Candidate {
                    shop: f.shop,
                    slot: f.slot,
                    kind: f.kind,
                    tval: tval as u8,
                    sval: sval as u8,
                    price: price as i32,
                    qty: rec.capability.as_ref().and_then(|m| m.available.iter().find(|r| r[0]==i64::from(f.shop) && r[1]==i64::from(f.slot))).map_or(qty as i32, |r| r[2] as i32),
                    weight: f.weight,
                    slots_cost: f.slots_cost,
                    stack_count: 0,
                    class: f.class,
                }),
                _ => Err("a v2 ware has 6 fields".to_string()),
            }
        })
        .collect::<Result<_, String>>()?;
    let index: BTreeMap<(crate::borg_types::ShopIdx, crate::borg_types::StockSlot), usize> =
        candidates.iter().enumerate().map(|(i, c)| ((c.shop, c.slot), i)).collect();
    let urgent_buys = rec
        .urgent
        .iter()
        .map(|&(s, sl, n)| {
            let candidate = *index.get(&(s, sl)).ok_or("an urgent ware not in wares")?;
            let needs = Need::ALL.iter().enumerate().filter(|(b, _)| n & (1 << b) != 0).map(|(_, &x)| x).collect();
            Ok(UrgentPurchase { candidate, needs })
        })
        .collect::<Result<_, String>>()?;

    // v2's traits, sparse.
    let mut traits = vec![0i32; BI_MAX as usize];
    for t in j.get("traits")?.arr()? {
        if let [i, v] = t.ints()?[..] {
            // Versions 4..10 froze the M12 projection. Version 11 keeps
            // those IDs and appends M13 traits, independently of engine IDs.
            if rec.schema < 11 && i >= 265 { continue; }
            if let Some(slot) = crate::borg_town_traits::engine_index(i as usize).and_then(|n| traits.get_mut(n)) {
                *slot = v as i32;
            }
        }
    }

    // v2's pack and equipment: [slot, tval, sval, quantity, value, flags].
    let mut carried = Vec::new();
    for key in ["pack", "equip"] {
        for it in j.get(key)?.arr()? {
            if let [_, tval, _, qty, ..] = it.ints()?[..] {
                carried.push((tval as u8, qty as i32));
            }
        }
    }

    let limits = Limits { gold: rec.limits[0], pack_slots: rec.limits[1] as i32, weight: rec.limits[3] };
    let parts = ReplayParts {
        candidates,
        urgent: urgent_buys,
        traits,
        carried,
        limits,
        tryon: rec.tryon.clone(),
        power: rec.power,
    };
    Ok((rec, parts))
}

/// Does a v4 line replay to its own plan, solve and runner-up?
#[cfg_attr(not(test), expect(dead_code))]
pub fn replays(line: &str) -> Result<bool, String> {
    let (rec, out) = replay(line)?;
    let dispose: Vec<u8> = out.dispositions.iter().map(|&d| dispose_code(d)).collect();
    Ok(rec.plan == out.plan && rec.solve == out.solve && rec.displaced == out.displaced && rec.dispose == dispose)
}
