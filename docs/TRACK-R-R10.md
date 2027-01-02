# Track R R10 closeout

[R10](https://github.com/diegoami/borg-rs/issues/543) moves remaining
adapter policy into typed modules while keeping the order of engine
reads, draws, writes, and keys. The implementation checkpoint is the
[#675](https://github.com/diegoami/borg-rs/pull/675) merge,
`23ccff31f152015c7154f11417fbcbaf3bcf69ef`. Its Git tree matches the tested
PR head `cb66f5eeff0ba280f4309e1113cf4199350a7de1`. The
[review range](https://github.com/diegoami/borg-rs/compare/e0f489608813f32bd181455d31fdea59c291c2fa...23ccff31f152015c7154f11417fbcbaf3bcf69ef)
includes the separately reviewed [v19 carry](https://github.com/diegoami/borg-rs/pull/625)
and [pristine caution correction](https://github.com/diegoami/borg-rs/pull/633).

## Ownership by slice

| Slice | Typed ownership | Adapter responsibilities |
| --- | --- | --- |
| [R10.1](https://github.com/diegoami/borg-rs/issues/544) | Equipment and inventory trait updates, swap traits, and minimum preparation. [R10.1 evidence](TRACK-R-V17.md#r101-closeout-evidence) | Read and walk slots, enforce observation order, apply trait writes, and restore trial state. |
| [R10.2](https://github.com/diegoami/borg-rs/issues/545) | Buy and sell eligibility, stacking, and home trade. [Store rules](TRACK-R-V19.md#r102-store-eligibility) | Observe ware, gold, inventory, and shop state. Settle trade and order trial and restoration writes. |
| [R10.3](https://github.com/diegoami/borg-rs/issues/546) | Monster pursuit and classification, observation construction, floor item and monster tracking, and eviction. [Tracking rules](TRACK-R-V19.md#r103-tracking-and-pursuit) | Supply terrain, monster, and item observations. Maintain draw order and apply tracking writes. |
| [R10.4](https://github.com/diegoami/borg-rs/issues/547) | Spell readiness and failure, spread admission, and critical swap protection. [Ten function dispositions](TRACK-R-SOURCE.md#r104-function-dispositions) | Sequence prompts, input lifecycle, world updates, and live queries around rules. |
| [R10.5](https://github.com/diegoami/borg-rs/issues/548) | Projection geometry, cave light and view, item valuation and analysis, and home equipment, stock, and capabilities. [Pure helper rules](TRACK-R-V19.md#r105-line-of-sight-and-projection-stepping) | Observe live grids, objects, and player capabilities. Maintain scan order, output buffers, and updates. |

The full-route checker requires R10 entries at the gate or through
suite-specific checks. Its post-reference entries allow the frozen
shadow build to emit the older registry. Optional R10.5 helpers use
unit tests, comparison scripts, native fixtures, and paired replays as
described in the source notes.

## Repeating the adapter inventory

The script measures the Git checkout containing the script, regardless of
the working directory. Run the following from that checkout. Add `--functions` for file,
line, function, comparison, branch, and direct Track R call data.

```sh
python3 tools/adapter-triage.py e0f48960 23ccff31
```

| Reproducible measure | R10 start | Implementation checkpoint |
| --- | ---: | ---: |
| Adapter files | 73 | 73 |
| Raw adapter lines | 66,884 | 65,206 |
| Function bodies | 1,461 | 1,495 |
| Function body lines with tokens | 32,783 | 30,298 |
| Bodies with a direct Track R call | 430 | 488 |
| Body lines in those functions | 17,624 | 18,364 |
| Comparison-rich bodies with a direct Track R call | 157 | 166 |
| Comparison-rich bodies without a direct Track R call | 133 | 100 |
| Body lines in comparison-rich functions without a direct Track R call | 8,778 | 5,571 |

The scanner reads committed `borg-rs/src/borg*.rs` files. It excludes
comments, blank body lines, and items marked `#[test]`, `#[cfg(test)]`, or
`#[cfg(feature = "test-…")]` from function counts. It counts
`if`, `else`, and `match` tokens as branches and requires at least three
comparison tokens and three branch tokens for a comparison-rich body.
It recognizes written Track R paths, named imports, and glob-imported
public or crate-visible free functions declared in the selected module
at the measured revision. Re-exports through globs, receiver methods,
indirect calls, and macro-generated declarations require source inspection. Multiple branch tokens can describe one decision.

The original issue recorded 40,113 function-body lines, 29,613 lines in
policy adapters, 23,266 of those in functions with typed calls, 2,551
residual policy lines, 1,334 mixed policy lines, 1,455 plumbing lines,
7,141 support lines, and 1,617 pure helper lines. Those observations
used manual categories and the original script was unavailable. The
table above applies the committed scanner consistently to both revisions.
The scanner has no support or plumbing exclusion and does not measure
the mixed-policy class. At the baseline it counts 8,778 body lines in
comparison-rich functions without direct calls, including support code.
That is 6,227 more lines than #543's manually classified residual total.
The checkpoint count is 5,571 under the same syntax rule. The original
2,551 residual, 1,334 mixed, and 3,885 combined figures are historical
scope estimates. The ownership table records the disposition of that
scope.

## Paired Zoo and parity evidence

All 16 checks passed on the implementation head. Both Zoo jobs used
dataset pin `207efe2eddf6ea6fb6bf487dd87f08333222d502`.

| Gate | Evidence |
| --- | --- |
| Patched-v19 donor `2505941e` and implementation head | [Donor job](https://github.com/diegoami/borg-rs/actions/runs/53231077641/job/164844054908) · [Replay artifact](https://github.com/diegoami/borg-rs/actions/runs/53231077641/artifacts/18439597470) |
| Official Rust donor `a4ccd0db`, frozen shadow `562907eb`, and current full route | [R1 parity job](https://github.com/diegoami/borg-rs/actions/runs/53231077641/job/164844054707) · [Replay artifact](https://github.com/diegoami/borg-rs/actions/runs/53231077641/artifacts/18437659974) |
| Historical patched smoke, full, and options | [Track R workflow](https://github.com/diegoami/borg-rs/actions/runs/53231077641) |
| Stock Angband compatibility | [Vanilla parity job](https://github.com/diegoami/borg-rs/actions/runs/53231077737/job/164844055344) |

The patched-v19 job passed the `classes-18` and `classes-18-300k` suites,
with 18 matching donor and candidate pairs per suite. The gate checks
keys, messages, state, effective configuration, outcomes, and required
typed receipts. The R1 job passed both suites across the official
donor, frozen check and switch routes, and full candidate route. The
workflow retains replay artifacts for 90 days.

The [R10.1 review](https://github.com/diegoami/borg-rs/pull/618#pullrequestreview-6513885104)
accepted the first slice. The [independent whole-milestone review](https://github.com/diegoami/borg-rs/pull/676#issuecomment-8308886096)
verified the ownership, pins, and paired replay evidence. This inventory
includes the review follow-up.
