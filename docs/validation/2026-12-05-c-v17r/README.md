# v17R parity receipts

Raw diff logs, manifests and per-log SHA-256 tables of the C/Rust harness
runs for the [v17R port](../../adoption/c-v17r/README.md). Both roles were
built from the same checkout. The C oracle contains the donor patches
0151-0154 (`source_sha256` `5bdbd785fd3ff278`, unchanged throughout).

The three tables below are at the Rust source `333abced5086241c`, the runtime
source of `8b3aba2` (the commits up to `e0db540` after it change only
documents). The head of the branch has the Rust source `97e0f7067874ec08`
(commit `716c1ce`, the review fixes); only smoke was re-run there, in the
row "Smoke at the head" below.

| Suite | Matching C/Rust runs | Manifests | Comparison | Per-log SHA-256 |
| --- | ---: | --- | --- | --- |
| Smoke | 3/3 | [C](c-smoke.manifest), [Rust](rust-smoke.manifest) | [Diff](smoke-diff.log) | [Hashes](smoke-log-sha256.tsv) |
| Full | 45/45 | [C](c-full.manifest), [Rust](rust-full.manifest) | [Diff](full-diff.log) | [Hashes](full-log-sha256.tsv) |
| Options | 24/24 | [C](c-options.manifest), [Rust](rust-options.manifest) | [Diff](options-diff.log) | [Hashes](options-log-sha256.tsv) |
| Smoke at the head | 3/3 | [C](c-smoke-head.manifest), [Rust](rust-smoke-head.manifest) | [Diff](smoke-head-diff.log) | [Hashes](smoke-head-log-sha256.tsv) |

Each comparison covers the keypress, message and state logs.

After the review of PR 467, commit `716c1ce` gated two vanilla-only
branches (the 0148 sleeper test and the 0153 brand-table check). The patched
build's behaviour is unchanged, but its Rust source hash is now
`97e0f7067874ec08`. Smoke was re-run at that source and matched 3/3 (the
"Smoke at the head" row; the C role is unchanged). Full and options were not
re-run at it. The vanilla-only edits are checked by unit tests in both builds
(377 pass) and by the CI `vanilla-parity` job.

History of the full suite: the first run, with the repeat count on every
aim in the Rust executor, matched 39/45; the six differences were all the
bare `a` of the unknown-wand try (see the adoption record). The suite matched
45/45 at `94b5836` and again at `8b3aba2` (the Rust source above).

The [link audit](no-c-borg.log) found no C Borg code in the Rust binary.
The [vanilla smoke gate](vanilla-smoke-gate.log) (`harness/vanilla/check.sh`):
the stock C Borg at `c14fa18b0` was reproducible (3/3 twice) and matched the
frozen reference's identity, and the `vanilla-angband` Rust build matched the
stock C Borg in 3/3 smoke runs.

Unit tests: `cargo test --release --lib` passes 377 (4 ignored) in the default
and the `vanilla-angband` builds. Not run: the donor's native C fixtures, the
classes, deep, config and other suites, the X11/recording build, and the
Windows and SDL2 frontends.
