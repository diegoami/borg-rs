# Handover: v17 carry and the `track-p` line (2026-12-13)

State at hand-over. Everything below was checked in the session that did the work.

## Done

| Item | Where | Commit / ref |
|---|---|---|
| v17 carry (patches 0151-0154, official engine import `c14fa18b0..57ec343de`, donor v17 tree) | PR #467, merged into `main` | merge `44545ac5`, tag `4.2.6-impact-v17` (annotated, placed by the owner) |
| `track-p` carry line: the same v17 fixes in the v16 structure of the Rust Borg, base `a4ccd0db` | PR #493, merged into `track-p-base` | `b8aa847d`; line head at review `93ac288b`; runtime last changed in `d491c430` |
| Records | `docs/adoption/c-v17r/README.md`, `docs/TRACK-P.md`, `docs/releases/4.2.6-impact-v17.md`, `docs/adoption/status.json` (`v17r_port_record`, `track_p_line`), `docs/LINEAGE.md` | |
| Parametrized-Borg pin move: `borg-core/PIN` `597f39e8` to `d491c430` (0 conflicts, 5 source files, no change at its defaults; reviewed by GPT-6 Codex, two low findings addressed) | Parametrized-Borg PR 1789 into its `track-p`, task issue 1788 | merge `7c0e476b` (2026-12-14); its handover `docs/handover/2026-12-13-1788-pin-borg-core-d491c430.md`. It reaches their `main` only with their reviewed `track-p` promotion (their RULES 1) |
| Track R re-pin: `V17_DONOR` in `track-r.yml` and `docs/TRACK-R-V17.md` from `35141a8f` to `d491c430` (the C, data and engine trees are unchanged, so the other pins stay; reviewed by GPT-6 Codex, two P3 doc findings fixed) | PR #519 into `feature/track-r` | merge `a0c2e862` (2026-12-15); hosted Track R run `49543533857` on the final head (its `patched-parity (full)` job failed once on an `apt-get` 403 outage and passed on its single re-run). Consumer prompts that name `35141a8f` are stale |
| Receipts | `docs/validation/2026-12-05-c-v17r/`, `docs/validation/2026-12-06-track-p-v17/` | |

Checks (main line, Rust `9db759de719a9e31`, C `73ba660f9042ccd7`): C vs Rust smoke 3/3, full 45/45, options 24/24; vanilla gate 3/3; 381 unit tests; `check-no-c-borg.sh` OK; Track O gate passes locally.
Checks (`track-p` at `d491c430`, Rust `746dcdf1bfe071c0`, C `45a3079cd742e1d1`): smoke 3/3, full 45/45, options 24/24; vanilla gate 3/3; 298 unit tests; clippy `-D warnings` clean (both builds); native checker `spatial` pass on 3000 states on two seeds, three brand fault controls detected; keys, messages and state hashes identical to `4.2.6-impact-v17` on all 72 runs.

Reviews: #467 had three independent reviews (qualified pass). Two later commits (`dce9ae16`, `c2cfb911`) were merged without a separate review. #493 had five review passes; the line is clean.

## Not done (needs the owner or a follow-up session)

The Parametrized-Borg pin move and the Track R re-pin are done (table above). Open:

1. **Zoo session.** Add specimens `4.2.6-bbc-m17`, `4.2.6-rs-m17` and `4.2.6-rs-m17-c`, pilot on `classes-18` first (borg-zoo RULES 16). The owner decides the larger tiers. Not started.
2. **Tag form for the `track-p` line.** None chosen; the owner decides (CLAUDE.md: derived tags need explicit direction). Also decide whether to keep or delete `track-p-base`.
3. **Optional.** A GitHub release for `4.2.6-impact-v17` using `docs/releases/4.2.6-impact-v17.md` (no binaries). Run the Track O gate on PRs into `main` (the workflow triggers only on `feature/track-o*`). Add a clippy job to CI (`main` has about 265 existing clippy errors).
4. **Vanilla pin.** `harness/vanilla/upstream-commit` stays `c14fa18b0` on purpose: stock Borg at `57ec343de` holds official, partly defective forms of 0151-0154 (tracker #695). Moving it is an owner decision. The vanilla seed-42 divergence is tracker #506 (not caused by these PRs).
5. **Name collision.** "Track P" here (a carry line) and Parametrized-Borg's own "Track P" (calibration) are different things. Consider a pointer line in the Parametrized-Borg docs to `docs/TRACK-P.md`.
6. **Misplaced doc lines.** In `borg_trait.rs` on `track-p`, the two `///` lines about the `BI_*` ordering sit on the private helper `brand_name` instead of `PREFIX_PREF` (review of Parametrized-Borg PR 1789). A borg-rs fix; Parametrized-Borg takes it with its next pin move.

## Known limits of the evidence

- The parity suites never hold a branded weapon. 0153 is reached only by the native-checker melee differential and hand-verified valuations. 0154 and 0151 are barely reached by the suites.
- Decision-level scenarios exist only on the main line; on `track-p`, tests that queue keys link the engine, so 0152's key test could not be kept there.
- Per-mode checks do not apply: Rust has no munchkin/Lunal mode (borg-rs#60).

## Tips for the next session

- Unit tests link only in release: `cargo test --release --lib`.
- 0154: the monster-message block relocation (tracker #695) was deliberately not taken; only the "You " pain guard was ported.
- Do not modify patched-borg-c; do not post to official Angband.
