# v17R parity receipts

Raw diff logs, manifests and per-log SHA-256 tables of the C/Rust harness
runs for the [v17R carry](../../adoption/c-v17r/README.md). Both roles were
built from the same checkout, so both link the same engine.

## The result for this carry (imported engine `57ec343de`)

The files in this directory are at the head's runtime sources: Rust
`9db759de719a9e31`, C `73ba660f9042ccd7`, which `harness/identity.sh`
reproduces from the committed tree. Commits after `dce9ae16` change only
documents. That commit moved the clearing of the "Cancelled" message into the
executor, so that the Track O gate passes. The C Borg carries the donor patches 0151 to 0154 and the donor's
v17 `borg-flow-kill.c`.

| Suite | Matching C/Rust runs | Manifests | Comparison | Per-log SHA-256 |
| --- | ---: | --- | --- | --- |
| Smoke | 3/3 | [C](c-smoke.manifest), [Rust](rust-smoke.manifest) | [Diff](smoke-diff.log) | [Hashes](smoke-log-sha256.tsv) |
| Full | 45/45 | [C](c-full.manifest), [Rust](rust-full.manifest) | [Diff](full-diff.log) | [Hashes](full-log-sha256.tsv) |
| Options | 24/24 | [C](c-options.manifest), [Rust](rust-options.manifest) | [Diff](options-diff.log) | [Hashes](options-log-sha256.tsv) |

Each comparison covers the keypress, message and state logs (216 log pairs).
The [link audit](no-c-borg.log) found no C Borg code in the Rust binary.

CI on `dce9ae16`: `test`, `tools`, `recorder`, `town-capability-coverage` and
`vanilla-parity` pass, and so does GitGuardian. The Track O gate
(`.github/workflows/track-o.yml`, which only triggers on `feature/track-o*`
branches) was run locally and passes: ratchet (keypress 0), kitcheck, mutlist,
reflist, modules, test_tables and its 50 unit tests.
`vanilla-parity` runs `harness/vanilla/check.sh` against the pristine
upstream at the vanilla pin, which stays `c14fa18b0`.

Unit tests: `cargo test --release --lib` passes 381 (4 ignored) in the default
and the `vanilla-angband` builds.

## Earlier runs, kept for the record

| Directory | Source | What it shows |
| --- | --- | --- |
| [before-track-o-fix](before-track-o-fix/) | Rust `1710bbfd0e04b94a`, engine `57ec343de` (`c33b7a27` to `d9eaddeb`) | smoke 3/3, full 45/45, options 24/24, at the sources the first two re-reviews of the imported engine pinned. The Track O ratchet failed there (keypress 1); the next run is after the fix. |
| [before-main-merge](before-main-merge/) | Rust `333abced5086241c`, engine `c14fa18b0`, before main's Track O2 was merged | smoke 3/3, full 45/45, options 24/24; also the head smoke re-run after the review fixes (`97e0f706…`, 3/3), the vanilla smoke gate and the link audit. The first full run of the 0151 to 0154 port matched 39/45: the Rust executor had put the repeat count on the attack's unknown-wand try, which the C carry leaves bare. Fixed to match C. |
| [after-main-merge](after-main-merge/) | Rust `a5044a42ccb8d7bd`, engine `c14fa18b0`, main merged (`53de917`) | smoke 3/3, full 45/45, options 24/24 |

## Not run

The donor's native C fixtures, the classes, deep and config suites, the
X11/recording build, and the Windows and SDL2 frontends.
