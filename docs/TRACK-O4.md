# Track O4 — narrow the remaining decision writes

**Status:** O22–O24 merged into `main` in
[#617](https://github.com/diegoami/borg-rs/pull/617).
[Milestone 20](https://github.com/diegoami/borg-rs/milestone/20) is closed.
These steps follow O21 in [Track O3](TRACK-O3.md). Step O4 in
[the original Track O plan](TRACK-O.md#steps) covers loadout views.

The proposal started from `main` at `f62c149689ad93b575c00ab2ac4642910d6a359e`
([#603](https://github.com/diegoami/borg-rs/pull/603)). The starting
ratchet counts were 340 `fn_mut_state` and 339 `fn_ref_state` after named
exceptions. At promotion they were 332 and 346. The
[generated inventory](track-o/mut-functions.md) went from 441 to 433
functions taking `&mut BorgState`. Decisions and their callees accounted
for 247 of the starting functions and 239 at promotion.

## Closeout

| Batch | Merged review | Result |
| --- | --- | --- |
| O22 | [#607](https://github.com/diegoami/borg-rs/pull/607) | Restock and preparedness evaluate borrowed inputs and publish readiness and reasons at the existing call boundaries. |
| O23 | [#611](https://github.com/diegoami/borg-rs/pull/611) | Selected checks record stair requests. The check runner applies the records before the next check, and callers keep immediate flow commits when a fallback reads their results. |
| O24 | [#614](https://github.com/diegoami/borg-rs/pull/614) | Trial power scans the trial loadout, then publishes readiness and formatted reasons. Tests pin the inclusive depth limit and exact score bonus. |

The promotion follow-up tests pin restock refusal ahead of a matching
depth refusal and the power-dive guard's use of the leave-level check's
up-stair request. All 16 jobs in the
[integration gate](https://github.com/diegoami/borg-rs/actions/runs/51870067735)
passed at `f8a78ad00117fee5be15420e943a8ee6c0dc6e8e`, including the vanilla
and patched negative controls. The merge commit
`7cc70526f7b5f26bfa38820e71097d0cbf91d9d4` has the same tree as that candidate.

## Original review plan

| Batch | Scope | What the review should establish |
| --- | --- | --- |
| **O22 — Preparedness and restocking** | Start with `borg_restock_as` and its wrapper. Then narrow `borg_prepared_as` and its reason adapters where they share the same state dependencies. Use the existing `Me`, `Kit`, and `Reason` boundaries. Keep readiness updates, home refresh, and reason-buffer writes visible to their callers at the same points. | Static and dynamic branches give the same answer and reason bytes. `ready_morgoth`, home counts, and repeated formatted-reason calls have the same effects and ordering. |
| **O23 — Caution and level transitions** | Use the O22 interfaces in selected caution, leave-level, and stair checks. Group conversions that share the same readiness, goal, or flow dependency. Use the existing `Change` and `Record` paths where the check can defer the write. | Pin the order of readiness reads, flow attempts, fallback decisions, and messages. Keep immediate commits where a later attempt reads the committed map or goal. Cover both accepted and refused movement and the checks that fall through. |
| **O24 — Decisions that refresh or trial a loadout** | Audit the remaining decision-time calls to notice, power, and inventory or store trials. Convert callers that can use an existing `Kit`, `Trials`, or scoring view with the same inputs and write-back timing. Record why a caller retains mutable access when its later steps depend on live writes. | Compare candidate scores, chosen actions, inventory and trait restoration, and bookkeeping order. Preserve the existing donor behavior around store restore defects and keep the behavior-changing [#465](https://github.com/diegoami/borg-rs/pull/465) outside this proposal. |

**Start with restock.** It isolates the first readiness write before the
broader preparedness path reaches home inventory and formatted reasons. Put
the characterization tests first in the O22 review, then narrow the
implementation in separate commits. Compare a static refusal, a dynamic
formula refusal, and a successful restock check. Extend the fixtures for
preparedness to pin repeated formatted calls and the patched and vanilla
callers' different handling of the shared reason buffer. The leave-level
caller in `borg_think_dungeon_util.rs` exercises both forms.

Aim for one review PR per batch, organized into commits for characterization,
conversion, and any caller changes. Split a batch if a second independent
state dependency makes the parity evidence hard to isolate. Treat 247 as the
inventory to triage, with the milestone scoped to the conversions these
batches can demonstrate. Record the dependencies that still require mutation
at closeout.

## O24 loadout boundary

The depth scan uses the trial's loadout and home counts, carrying readiness
between queries. The power adapter publishes the resulting readiness and any
formatted refusal to the live state before it returns the score. The live
power entry also installs its refreshed home counts. Trial callers keep
their home counts in the kit until their existing restoring notice or
write-back.

The store loops still need live write access for notice side effects and
for the restoring notice that updates the inventory marks and traits.
For example, the sale hold can refresh the traits that later guards read
in the same check. Keep those calls and their write-back in place.

## Donor parity and acceptance

- Keep the Track O3 frozen donor at
  `efb6a2d0c8d7839aada9dac740f1ae3fb820bae5`. Record that SHA and the exact
  candidate SHA in each review. Preserve keys, message bytes and order,
  state, saves, RNG draws, and the ordering of effectful engine calls.
- Use `feature/track-o4` from the plan merge on `main` at `ea0c069c`
  and `task/track-o4-*` branches. Both run the Track O workflow, including
  its base comparison and merged-tree checks, before the first code batch.
  Verify that the gate runs on task pushes and PRs into the integration
  branch. The promotion PR into `main` skips the frozen-donor play matrix.
- Run the full existing vanilla and patched parity matrix, including the
  negative controls, on each batch head. For rewritten paths, cite the lane
  and evidence that it reaches the path. Add focused engine-free
  differential or characterization tests wherever lane reach is missing.
- Run the Track O ratchet, generated-inventory checks, read diagnostics,
  and engine-free suites. Report the before and after counts and explain any
  named exceptions. Apply the existing `fn_ref_state` trade only against
  reductions in `fn_mut_state`.
- At closeout, run the full gate on the exact integration head and verify
  the merged tree against `main`. Bundle the accepted batches into one
  promotion PR with the receipts, parity reach, ratchet deltas, and remaining
  mutable boundaries. The owner chooses the reviewer and approves the merge
  into `main`.

## Sale-hold follow-up

Start with the sale hold shared by the leave-level, power-dive, and down-stair
checks. [`legacy_sale_hold`](../borg-rs/src/borg_trip.rs) checks the depth,
character level, and gold before calling
[`borg_count_sell`](../borg-rs/src/borg_store_sell.rs). The count removes
items in trials, recomputes notice and power, and restores live records.
For example, the down-stair path reads light after the sale hold returns.
The inventory loop also has a vanilla early return for a valuable unidentified
item without another copy.

[#620](https://github.com/diegoami/borg-rs/pull/620) characterized the skipped
gate, completed count, and vanilla early return. Its down-stair fixtures
also pin how refreshed light affects the next guard.
[#622](https://github.com/diegoami/borg-rs/pull/622) moved per-slot eligibility
into a function that borrows the current trial view. Each slot still sees
the preceding trial's notice writes and traits. The loop retains the
quantity changes, notice and power evaluation, and live write-back.
The filter test pins the price boundary and vanilla's early zero return
when an unidentified singleton also matches the needed-item filter.
