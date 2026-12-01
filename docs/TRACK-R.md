# Track R — rewrite the Rust Borg

Track R re-expresses the behavior of a pinned Rust Borg in the
[Reborn layered architecture](https://github.com/diegoami/borg-reborn-rs/blob/main/docs/architecture/reborn-layers.md).
The upstream C comparison measures the Rust donor's fidelity. Track R
measures the rewrite against that exact Rust donor.

The [GitHub epic](https://github.com/diegoami/borg-rs/issues/115) tracks
implementation issues, dependencies, and milestone exit criteria.

[Reborn Track R](https://github.com/diegoami/borg-reborn-rs/issues/217)
started with a read-only view of native state and a pure danger helper
behind a shadow check. Its accepted
[R4.5 run](https://github.com/diegoami/borg-reborn-rs/pull/1286) compared
the pinned Rust reference with the candidate in check and switch modes.
Both modes matched all 45 starts. The
[R5 gate](https://github.com/diegoami/borg-reborn-rs/issues/1449) also
requires coverage by policy entry and keeps evidence from failed cells.

## Donor paths

| Upstream checkpoint | Rust donor in Borg-rs | Track R checkpoint |
| --- | --- | --- |
| [Patched Borg milestones](https://github.com/diegoami/patched-borg-c) | Borg-rs impact milestones, `4.2.6-impact-vN` | Track R Borg-rs milestones |
| [Angband releases or snapshots](https://github.com/angband/angband) | Borg-rs Angband references, `angband-reference/<upstream-tag>` | Track R Angband references |

Use the upstream tag and SHA, exact Rust donor commit, and exact rewrite
commit to identify a checkpoint. Record its architecture milestone, build
and settings identities, C/Rust evidence for the donor, and Rust/Track R
evidence for the rewrite. Both paths use the rewrite milestones below. One
donor can support several architecture milestones, and later donors can
inherit the rewrite after it is checked again against the new pin.

Proposed Track R tag forms are `track-r/impact-vN/<checkpoint>` and
`track-r/angband-reference/<upstream-tag>/<checkpoint>`. A checkpoint name
such as `r1` identifies the approved rewrite for the recorded donor. A
later revision on the same upstream pin needs its own checkpoint name.

## R0 — record the first donor

The first Track R donor is [Borg-rs #114](https://github.com/diegoami/borg-rs/pull/114)
at Rust commit `a4ccd0db06a35f680074a6a0218f1c5ab18285bf`. It uses
Angband `4.2.6-297-gc14fa18b0` at
`c14fa18b0c94c29904ce834f243a5d2af1152935`. This is the starting pin for
`feature/track-r`. Record later donors as separate entries with their
own evidence and keep the original comparison reproducible. The patched
path has no selected Track R donor yet.

## Accepted R5 checkpoint

The first donor completed R1 through R5. The accepted rewrite is
`4ef1f659c90feb57ae8f8780b5f9404e1183c426` on `feature/track-r`, with the
same source tree as the independently reviewed head
`0b1a949f68b0dcf2ce917e0f3fa9de8db71b00bb`. Across 138 replay runs,
both candidate modes matched the pinned Rust donor and exercised all 93
audited decision entries. [Accepted PR](https://github.com/diegoami/borg-rs/pull/192) ·
[R5 milestone](https://github.com/diegoami/borg-rs/milestone/12) ·
[Retained receipts](https://github.com/diegoami/borg-rs/actions/runs/46558129723/artifacts/15445746082)

### Vanilla parity follow-up

The three opening smoke cases match C. The
[Zoo pilot](https://github.com/diegoami/borg-zoo/pull/873) repeated 18/18 C
starts and matched Rust to C on 3/18. The first key difference is Human
Necromancer seed `300036923` at turn 151. This is a baseline difference
for Track R and an open parity finding for Borg-rs.

1. Use the recorded attack choices and their shared prefix to locate the
   first differing input or policy decision. Resolve the pilot findings
   under the vanilla parity track.
   Keep each useful first-divergence replay as a regression case.
2. Rerun the stock `classes-18` pilot, then qualify a pinned longer-run
   cohort with all nine classes and saved continuations for combat,
   escape, town and stairs. Use the same inputs within each comparison,
   repeat C and require Rust to match keys, messages, game state and
   deterministic summary fields. Retain the complete results and build
   and configuration identities.
3. Review the exact Rust commit and evidence before publishing a
   vanilla-parity reference. The current evidence covers stock play.
   A checkpoint covering munchkin, lunal or self-lunal also needs passing
   C/Rust evidence with the relevant mode enabled.

The accepted R5 checkpoint remains available as the baseline for #114. A
later vanilla donor or patched milestone gets its own upstream and Rust
pins, together with a fresh Track R comparison before publishing its
checkpoint.

## R1 — prove the architecture boundary

Start with a typed, read-only view over the current `BorgState` and a
small assessment function. Use the existing `wall_like` terrain
predicate in `borg-rs/src/borg_danger.rs` as the first seam, following
[Reborn's R1 precedent](https://github.com/diegoami/borg-reborn-rs/pull/261).
Keep the caller's vanilla terrain conditions and native distance and
movement logic intact. Exercise every terrain value the predicate
distinguishes and prove an injected mismatch fails the gate.

- **Native reference** runs the frozen Rust donor for this checkpoint.
- **Check** runs the candidate policy on the same decision inputs and
  records differences. The native decision supplies the result and effects.
- **Switch** returns the rewritten result at the ported seam. Unported
  decisions continue through the native code.

Build the candidate once for both modes. Require actual coverage and
zero shadow mismatches for each ported entry, plus identical gameplay
streams and deterministic summaries against the donor. For later mutable
seams, verify ordered dependency calls, RNG draws, state changes, and
queued keys. The harness must apply engine effects once. Use constructed
cases for rare branches and keep recordings of the first divergence.

## Rewrite order

| Milestone | Scope |
| --- | --- |
| R2 | Fight or flee. Port danger, caution, escape and recovery into the assessment and decision layers. |
| R3 | Port attack and defence with the donor's candidate ordering, scoring and tie-breaking. |
| R4 | Port item use, equipment evaluation and town decisions. |
| R5 | Port flows, stairs and dungeon priorities. Introduce typed modes, goals and budgets as equivalents of the donor's decisions. |

Keep the donor's perception and engine boundary during the parity rewrite.
Record named parameters with their original values and units. Evaluate
independent perception or policy changes in separately measured Zoo comparisons.

Routine tasks integrate into `feature/track-r` as their automated parity
and coverage gates pass. Request independent review at R1 for the
architecture and gate, at R3 for combat including R2, and at R5 for the
complete rewrite including R4. Each review gets a pinned donor and
candidate, source mapping, coverage, and exact CI and Zoo evidence.
Run the three-arm smoke check before the wider Zoo comparison. Resolve
review findings before accepting a checkpoint. Promotion to the default
build is a separate decision.
