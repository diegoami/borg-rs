//! The disposition rules for historical town-plan records.

use crate::borg_town_dispose::{Disposition, Freed, KitItem, Place};
use crate::borg_town_usefulness::value;

pub(crate) fn counted_keep(
    place: Place,
    carried: i64,
    target: i64,
    copies: i64,
    weight: i64,
) -> i64 {
    let utility = |stock: i64| value(weight, 1, target, stock.max(0));
    match place {
        Place::Pack => utility(carried) - utility(carried - copies),
        Place::Home => utility(carried + copies) - utility(carried),
    }
}

pub(crate) fn reserve_wound_cure(marginal: i64, cut: bool, other_cures: i32, weight: i64) -> i64 {
    if cut && other_cures < 1 { marginal.max(weight) } else { marginal }
}

pub(crate) fn poison_keep(on: bool, cures: i32, place: Place, qty: i32, weight: i64) -> i64 {
    let own = if place == Place::Pack { qty } else { 0 };
    if on && cures - own < 1 { weight } else { 0 }
}

/// Select ordered dispositions from stack observations and precomputed keep values.
pub(crate) fn dispose(
    kit: &[KitItem],
    values: &[i64],
    pack_free: i32,
    home_free: i32,
    weight_room: i64,
) -> (Vec<Disposition>, Freed) {
    let mut out = vec![Disposition::Keep; kit.len()];
    let mut freed = Freed::default();

    // The pack: keep, sell or drop.
    for (i, it) in kit.iter().enumerate().filter(|(_, it)| it.place == Place::Pack) {
        let keep = it.unknown || it.just_bought || (values[i] > 0 && !it.unknown_flavour);
        if keep {
            continue;
        }
        out[i] = if it.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
        freed.pack_slots += 1;
        freed.weight += i64::from(it.weight) * i64::from(it.qty);
        if out[i] == Disposition::Sell {
            freed.gold += it.proceeds;
        }
    }

    // The Home: a worthless stack is sold only when the sale pays gold
    // (owner, 2026-11-14) - under birth_no_selling it pays nothing, and the
    // Home is a free stash - or below, when the Home needs the slot.
    let worthless = |i: usize, it: &KitItem| values[i] <= 0 && !it.unknown && it.sell_shop >= 0;
    for (i, it) in kit.iter().enumerate().filter(|(_, it)| it.place == Place::Home) {
        if worthless(i, it) && it.proceeds > 0 {
            out[i] = Disposition::Sell;
            freed.home_slots += 1;
            freed.gold += it.proceeds;
        }
    }
    let mut home_free = home_free + freed.home_slots;
    // The worthless Home stacks still kept: sold to make room for a store.
    let mut spare: Vec<usize> = (0..kit.len())
        .filter(|&i| kit[i].place == Place::Home && out[i] == Disposition::Keep && worthless(i, &kit[i]))
        .collect();
    spare.reverse();

    // Over the allowance: store the kept stacks with the least value per
    // weight, while the Home has slots. Ties to the earlier slot.
    let mut over = -weight_room - freed.weight;
    if over > 0 {
        let mut kept: Vec<usize> = (0..kit.len())
            .filter(|&i| kit[i].place == Place::Pack && out[i] == Disposition::Keep && kit[i].weight > 0)
            .collect();
        kept.sort_by(|&a, &b| {
            let (wa, wb) = (i64::from(kit[a].weight) * i64::from(kit[a].qty), i64::from(kit[b].weight) * i64::from(kit[b].qty));
            (i128::from(values[a]) * i128::from(wb))
                .cmp(&(i128::from(values[b]) * i128::from(wa)))
                .then(kit[a].slot.cmp(&kit[b].slot))
        });
        for i in kept {
            if over <= 0 {
                break;
            }
            if home_free <= 0 {
                // Make room: sell a worthless Home stack, if there is one.
                let Some(j) = spare.pop() else { break };
                out[j] = Disposition::Sell;
                freed.home_slots += 1;
                freed.gold += kit[j].proceeds;
                home_free += 1;
            }
            out[i] = Disposition::Store;
            let w = i64::from(kit[i].weight) * i64::from(kit[i].qty);
            over -= w;
            freed.weight += w;
            freed.pack_slots += 1;
            freed.home_slots -= 1;
            home_free -= 1;
        }
    }

    // Take back the Home's valuable stacks, the most valuable first,
    // while the pack has slots (and the weight allows). Ties to the
    // earlier slot.
    let mut pack_free = pack_free + freed.pack_slots;
    let mut room = -over;
    let mut wanted: Vec<usize> = (0..kit.len())
        .filter(|&i| kit[i].place == Place::Home && out[i] == Disposition::Keep && values[i] > 0)
        .collect();
    wanted.sort_by(|&a, &b| values[b].cmp(&values[a]).then(kit[a].slot.cmp(&kit[b].slot)));
    for i in wanted {
        let w = i64::from(kit[i].weight) * i64::from(kit[i].qty);
        if pack_free <= 0 || w > room {
            continue;
        }
        out[i] = Disposition::Take;
        pack_free -= 1;
        room -= w;
        freed.pack_slots -= 1;
        freed.home_slots += 1;
        freed.weight -= w;
    }
    (out, freed)
}
