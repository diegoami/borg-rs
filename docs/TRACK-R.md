# Track R — rewrite the vanilla Rust Borg

Track R will re-express the behavior of an accepted vanilla-parity Rust Borg
in the [Reborn layered architecture](https://github.com/diegoami/borg-reborn-rs/blob/main/docs/architecture/reborn-layers.md).
The upstream C Borg establishes the fidelity of the Rust donor. Track R
then uses that exact Rust build as its reference. An Angband update or a
new Rust donor gets its own validation before the reference moves. A frozen
donor lets subsystem work continue between upstream updates.

[Reborn Track R](https://github.com/diegoami/borg-reborn-rs/issues/217)
started with a read-only view of native state and a pure danger helper
behind a shadow check. Its accepted
[R4.5 run](https://github.com/diegoami/borg-reborn-rs/pull/1286) compared
the pinned Rust reference with the candidate in check and switch modes.
Both modes matched all 45 starts. The
[R5 gate](https://github.com/diegoami/borg-reborn-rs/issues/1449) also
requires coverage by policy entry and keeps evidence from failed cells.

## R0 — qualify and freeze the donor

The first candidate is [Borg-rs #114](https://github.com/diegoami/borg-rs/pull/114)
on Angband `4.2.6-297-gc14fa18b0`
(`c14fa18b0c94c29904ce834f243a5d2af1152935`). The three opening smoke
cases match. The [Zoo pilot](https://github.com/diegoami/borg-zoo/pull/873)
repeated 18/18 C starts and matched Rust to C on 3/18. The first key
difference is Human Necromancer seed `300036923` at turn 151. Use the
recorded attack choices and their shared prefix to reproduce the first
difference and locate the earliest differing input or policy decision.

1. Resolve the pilot differences under the existing vanilla parity track.
   Keep each useful first-divergence replay as a regression case.
2. Rerun the stock `classes-18` pilot, then qualify a pinned longer-run
   cohort with all nine classes and saved continuations for combat,
   escape, town and stairs. Use the same inputs within each comparison,
   repeat C and require Rust to match keys, messages, game state and
   deterministic summary fields. Retain the complete results and build
   and configuration identities.
3. Review and accept the exact Rust commit and scope before creating
   `feature/track-r` from it. The first donor gate covers stock play.
   Munchkin, lunal and self-lunal are outside #114's support. A checkpoint
   claiming fidelity for those modes also needs passing C/Rust evidence
   with each mode enabled.

## R1 — prove the architecture boundary

Start with a typed, read-only view over the current `BorgState` and a
small assessment function. Use the existing `wall_like` terrain
predicate in `borg-rs/src/borg_danger.rs` as the first seam, following
[Reborn's R1 precedent](https://github.com/diegoami/borg-reborn-rs/pull/261).
Keep the caller's vanilla terrain conditions and native distance and
movement logic intact. Exercise every terrain value the predicate
distinguishes and prove an injected mismatch fails the gate.

- **Native reference** runs the frozen vanilla Rust donor.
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

Each milestone needs an independent review of the pinned reference,
candidate, source mapping and coverage. Run the three-arm smoke check
before the wider Zoo comparison. Owner acceptance applies to the reviewed
Track R checkpoint. Promotion to the default build is a separate decision.
