# track-p: the carry line

`track-p` is a borg-rs branch that carries patched-borg-c's fixes in the **v16
structure** of the Rust Borg and nothing else. It exists for the two
consumers that take borg-rs as a pinned source, [Track R](TRACK-R.md) and
Parametrized-Borg's `borg-core/`, so that a carry reaches them as a small
three-way refresh and not as a refresh across the Track O and O2 restructure
of `main`.

(The name is the owner's. It has no connection to Parametrized-Borg's own
"Track P", which names the thresholds of its vendored core.)

## Why a separate line

Carries are ported to `main`, which Track O and O2 restructured: the
executor, the game view, the split modules. A consumer that pins a v16-era
commit of borg-rs then meets the restructure in every refresh. Measured on
2026-12-06, re-vendoring Parametrized-Borg's `borg-core` (pinned at the v16
tag `62899a63`) with `scripts/borg-core-vendor.py refresh`:

| Refresh to | Files with conflicts | Conflict sections |
| --- | ---: | ---: |
| the v16 carry itself (its own handover) | 10 | 31 |
| `4.2.6-impact-v17`, the restructured `main` | 57 | 514 |
| `track-p` at the first v17 commit (`35141a8f`) | 15 | 34 |

The line keeps the carry small by being structure-stable: each carry is ported
once more in the old structure (a line-by-line translation of the C Borg), and
each consumer refreshes from it mechanically.

## Base

`a4ccd0db`: the v16 tag `62899a63` plus the vanilla-harness commits
([LINEAGE.md](LINEAGE.md), the donor of Tracks O and R). Chosen because Track R's
branch descends from it and because it has the `vanilla-angband` build and the
`vanilla-parity` job, so each carry keeps its stock-behaviour arm. Its cost to
Parametrized-Borg is 20 Rust files with 65 `vanilla-angband` sites (off by
default; `borg-core/Cargo.toml` must declare the feature) over the bare v16
tag. The base is not a tag; the line has no tag yet (tags are the owner's).

## Current checkpoint

The line carries patched-borg-c v18 and v19, including fixes 0155–0175
and the official Angband import at `df767401d`. The accepted runtime
at `2505941e18a5` is the patched donor used by Track O and Track R.
All 110 focused Rust scenarios passed and all 72 patched C/Rust parity
runs matched. [Carry report](adoption/c-v19r/README.md) ·
[Track O carry](https://github.com/diegoami/borg-rs/pull/624) ·
[Track R carry](https://github.com/diegoami/borg-rs/pull/625)

The pristine gate stays pinned to Angband `c14fa18b0`. The Track P
caution follow-up restores the stock rules for recall mana, stair distance,
retreat, and backing away. At `6e84271`, pristine smoke and all four
20,000-turn replays match the pinned C Borg on keys, messages, and game
state. The patched and pristine Rust suites each passed 303 tests, with
4 ignored. [Caution follow-up](https://github.com/diegoami/borg-rs/pull/626) ·
[Post-merge CI](https://github.com/diegoami/borg-rs/actions/runs/52003412598)

## Earlier v16 and v17 carries

- **C side:** `angband/` and `harness/borg.txt` are the `4.2.6-impact-v17`
  tree: official Angband `57ec343de`, the donor's patches 0151 to 0154, the
  donor's v17 `borg-flow-kill.c`. `a4ccd0db..v17` changes nothing in `angband/`
  but the carry, so it was taken whole.
- **Rust side**, ported by hand from the main-line commits:
  - 0151 recall rest while poisoned or cut (`borg_caution.rs`).
  - 0152 a repeat count of one before zap, use, aim and activate
    (`borg_item_use.rs`), the failure cancel (`borg.rs`), "Cancelled" and the
    messages that end the parse (`borg_messages.rs`).
  - 0153 weapon brands through the game's brand table (`BI_WB_*2`/`*3`,
    `brand_index`, racial acid, valuations, melee multipliers, the start-up
    check).
  - 0154 sprint, terror, stone skin and slow tracked beside haste, speed read
    from them, `borg.fake.fast`, the "You " pain guard, `borg_find_all_items`
    on a step. Not the official move of the monster messages (tracker #695).
  - The engine header mirror: `chest_trap.code` removed.
- 0146 to 0150 and the official `53a2faa` estimate are already in this
  structure from the v16 carry.
- The `vanilla-angband` build keeps the stock behaviour for each unit.

## Rules for the line

1. Carries only: no restructure, no refactor, no new features. A change that is
   not a donor carry or a correction the owner allowed goes to `main`.
2. Each carry is ported from the donor's C patch and checked against the same
   C oracle as `main` (`harness/suite.sh`, `harness/diff`: smoke, full, options).
3. A carry on `main` and on the line must play the same keys (the Track O gate
   on `main` compares the restructured Borg with a donor; once the line is the
   donor, that gate checks the two against each other).
4. Tags, merges into `main` and changes of a consumer's pin are the owner's.

## What the suites reach (review of #493)

The C/Rust suites are strong for 0152 (thousands of failed uses and "Cancelled"
messages), partial for 0151 (poison only) and 0154 (a few slow/speed-up
messages; no sprint, terror, stone skin or haste), and **do not reach 0153 at
all**: no run holds a branded weapon. For the melee side of 0153 the line
therefore uses `harness/native-checker` (the actual C `borg_thrust_damage_one`
against the Rust body, 3000 states on each of two seeds, with the strong brands
in the trait mask and three fault controls: removing the poison x2 clause, the
poison x3 clause or all x3 clauses is detected). That covers the melee
multiplier, not the trait derivation from the item or the power and swap
valuations; for those the acceptance checks are main's decision-level scenarios
(`docs/adoption/c-v17r` on `main`), to be run before a consumer refresh.

## v17 evidence and limits

The v17 evidence for Track P covers C/Rust parity and 298 unit tests in
each build profile. The v17 decision-level scenarios used Track O's
fixtures. [Track P v17 receipt](validation/2026-12-06-track-p-v17/README.md)
