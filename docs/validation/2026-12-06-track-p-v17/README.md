# track-p v17 parity receipts

Raw diff logs, manifests and per-log SHA-256 tables of the C/Rust harness runs
for the [track-p carry line](../../TRACK-P.md) at its first v17 state. Both
roles were built from the same checkout, so both link the same engine
(official `57ec343de`).

Sources: Rust `746dcdf1bfe071c0`, C `45a3079cd742e1d1` (commit `d491c430`, the
fixes of the first review of #493), as `harness/identity.sh` reproduces them from the
committed tree (later commits change only documents). The first state of the
line (`35141a8f`, Rust `72d4322a9770ad7c`) had the same results; its files are in
[first-state](first-state/). The review fixes changed the vanilla build's brand
trait names, clippy casts and the start-up brand check, so parity and the
vanilla gate were run again. The C hash differs from `main`'s v17 receipt (`73ba660f…`) because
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

Unit tests: `cargo test --release --lib` passes 298 (4 ignored) in the default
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

## The line against main

`TRACK-P.md` requires the line and `main` to play the same keys. Comparing the
per-log SHA-256 tables of this receipt with those of `main`'s v17 receipt
([docs/validation/2026-12-05-c-v17r](https://github.com/diegoami/borg-rs/tree/main/docs/validation/2026-12-05-c-v17r),
Rust `9db759de719a9e31` on the restructured `main`): for all 72 runs of the three
suites, `keys.log`, `messages.log` and `state.log` hash the same on both trees,
for the Rust role and for the C role (216 log pairs each way). This is the
same reach as the parity suites themselves (no branded weapon, no sprint,
terror or stone skin), so it shows the restructure and the line agree where the
suites look, not beyond.

To check it, from a clone with `origin/main` fetched:

```sh
for s in smoke full options; do
  cmp <(git show origin/main:docs/validation/2026-12-05-c-v17r/$s-log-sha256.tsv | sort) \
      <(sort docs/validation/2026-12-06-track-p-v17/$s-log-sha256.tsv) && echo "$s identical"
done
```

## Native checker (review of #493)

`harness/native-checker` (actual C `borg_thrust_damage_one` against the Rust
body, not run by CI) was already broken on this line (it could not find
`monster_damage_cap`); the extractor now takes that helper. Its trait mask and
generator now cover the strong brands (bits 16 to 20). 3000 states on each of
two seeds PASS; removing the poison x2 clause, the poison x3 clause or all x3
clauses from the Rust is detected ([log](native-checker-spatial.log)). This is
the only C/Rust differential that reaches 0153 (the three fault controls are `harness/native-checker/brand_controls.py`), and only for the melee
multiplier: the parity suites above never hold a branded weapon.

## Hand-verified, not mechanically checked

0153's trait derivation from an item, its power values (`borg_power.rs`), swap
valuations (`borg_trait_swap.rs`) and log display (`borg_log.rs`) are checked by
reading, constant by constant, against the donor's C (patched build) and the stock
C at `c14fa18b0` (vanilla build); the native checker does not extract those
modules. The final review of #493 did that reading and found them equal.

## Limits

Decision-level scenarios of the main-line carry (engine-free fixtures, stock
values as "before") need Track O's fixtures and are not on this line. The
donor's native C fixtures, the classes, deep and config suites, the X11 and
recording build, and the Windows and SDL2 frontends were not run.
