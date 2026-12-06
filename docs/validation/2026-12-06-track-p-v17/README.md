# track-p v17 parity receipts

Raw diff logs, manifests and per-log SHA-256 tables of the C/Rust harness runs
for the [track-p carry line](../../TRACK-P.md) at its first v17 state. Both
roles were built from the same checkout, so both link the same engine
(official `57ec343de`).

Sources: Rust `72d4322a9770ad7c`, C `45a3079cd742e1d1`, as `harness/identity.sh`
reproduces them from the committed tree (commits after `35141a8f` change only
documents). The C hash differs from `main`'s v17 receipt (`73ba660f…`) because
the line has the pre-Track-O harness hooks around the same `angband/` tree.

| Suite | Matching C/Rust runs | Manifests | Comparison | Per-log SHA-256 |
| --- | ---: | --- | --- | --- |
| Smoke | 3/3 | [C](c-smoke.manifest), [Rust](rust-smoke.manifest) | [Diff](smoke-diff.log) | [Hashes](smoke-log-sha256.tsv) |
| Full | 45/45 | [C](c-full.manifest), [Rust](rust-full.manifest) | [Diff](full-diff.log) | [Hashes](full-log-sha256.tsv) |
| Options | 24/24 | [C](c-options.manifest), [Rust](rust-options.manifest) | [Diff](options-diff.log) | [Hashes](options-log-sha256.tsv) |

Each comparison covers the keypress, message and state logs (216 log pairs).
The [link audit](no-c-borg.log) found no C Borg code in the Rust binary.

The [vanilla smoke gate](vanilla-smoke-gate.log) (`harness/vanilla/check.sh`, run
locally on the committed tree) matches the stock C Borg at `c14fa18b0` with the
`vanilla-angband` Rust build in 3/3 runs, and its link audit finds no C Borg
code. The vanilla pin is unchanged; the Rust engine header mirror differs from
`c14fa18b0` by `chest_trap.code`, which no Rust code reads.

Unit tests: `cargo test --release --lib` passes 297 (4 ignored) in the default
and the `vanilla-angband` builds.

## Parametrized-Borg refresh, measured

`scripts/borg-core-vendor.py refresh <rev> --repo <borg-rs clone>` in a scratch
copy of Parametrized-Borg (`borg-core/PIN` = the v16 tag `62899a63`), nothing
committed there:

| Refresh to | Files with conflicts | Conflict sections |
| --- | ---: | ---: |
| `4.2.6-impact-v17` (`44545ac5`, restructured main) | 57 | 514 |
| `track-p` `35141a8f` | 15 | 34 |

The v16 carry's own refresh was 10 files and 31 sections.

## Limits

Decision-level scenarios of the main-line carry (engine-free fixtures, stock
values as "before") need Track O's fixtures and are not on this line. The
donor's native C fixtures, the classes, deep and config suites, the X11 and
recording build, and the Windows and SDL2 frontends were not run.
