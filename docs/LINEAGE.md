# Where borg-rs comes from: sources, milestones, tags and tracks

This page answers one question for every borg-rs commit that matters: **which
C Borg and which Angband engine does it reproduce, and what was it checked
against?** The commits, tags and records it cites are the source of truth.
For each milestone's decisions, see [STATUS.md](STATUS.md) and the
[adoption records](adoption/). For the pins, see
[adoption/status.json](adoption/status.json).

## The three sources

| Source | What it gives borg-rs | Where it lives here |
| --- | --- | --- |
| **Angband** ([angband/angband](https://github.com/angband/angband)) | The game engine and its data, and the C Borg bundled with it (`src/borg/`). This is the *stock* or *vanilla* Borg. | The vendored engine in `angband/` (a subtree, moved by "official import" carries), with borg-rs's harness hooks and [fork corrections](FORK-CORRECTIONS.md). For the vanilla check, `harness/vanilla/upstream-commit` pins a pristine upstream checkout. |
| **patched-borg-c** ([diegoami/patched-borg-c](https://github.com/diegoami/patched-borg-c), called **better-borg-c** until v15) | The *patched* C Borg: the stock C Borg with numbered fix units. Its milestones are tagged `4.2.6-impact-vN` in that repository. | Each carried milestone is ported to Rust here, and its C side goes into `angband/src/borg/`. Records are in `docs/adoption/c-*`. |
| **borg-rs** | The Rust Borg: from M1 to M5, a faithful port of the stock C Borg; from impact v2 on, a port of the patched C Borg. The family variants and Tracks O and R are built from it. | `borg-rs/` |

**The common mistake.** Since impact v2, a borg-rs `4.2.6-impact-vN` tag reproduces the **patched** C Borg at patched-borg-c's milestone N, on the engine that milestone imported. It does not reproduce the stock C Borg of that Angband commit. The default build differs from stock Angband's Borg wherever a fix unit changed play. To compare with stock Angband, use the vanilla build described [below](#one-source-two-builds).

## Milestones and tags

Tag names in borg-rs reuse the patched C milestone numbers. A tag in borg-rs and the tag of the same name in patched-borg-c are different commits in different repositories.

| borg-rs tag | borg-rs commit | C Borg it reproduces | Engine (`angband/`) |
| --- | --- | --- | --- |
| `m1-harness` | `c8066c52` | stock C Borg in Angband `e473720ed` (deterministic C harness) | `e473720ed` |
| `m2-c2rust` | `00898f58` | same (c2rust translation) | `e473720ed` |
| `m3` | `74fc8793` | same (safe Rust port, key-identical) | `e473720ed` |
| `m4` | `3923a21e` | same (wider parity evidence) | `e473720ed` |
| `m5` | `02032274` | same, plus owner-accepted corrections | `e473720ed` |
| `4.2.6-impact-v2` | `38321518` | better-borg-c milestone 2 `2675d198e` | `e473720ed` |
| `4.2.6-impact-v3` | `3211e91c` | better-borg-c milestone 3 `702f091f6` | `e473720ed` |
| `4.2.6-impact-v4` | `d3e94d3e` | better-borg-c milestone 4 `70993393a`, plus the cure-all engine correction | `e473720ed` |
| `4.2.6-impact-v5` | `6b58a464` | better-borg-c milestone 5 `5384f12ed` | `e473720ed` |
| `4.2.6-impact-v6` | `e5cb263e` | better-borg-c milestone 6 `b3c825c97` | `e473720ed` |
| `4.2.6-impact-v7` | `ce27f5ed` | better-borg-c milestone 7 `3573d741e` | `e473720ed` |
| `4.2.6-impact-v8` | `286215c5` | better-borg-c milestone 8 `017e038e8` | `e473720ed` |
| `4.2.6-impact-v9` | `8a7579d1` | better-borg-c milestone 9 `33207fbee` | `e473720ed` |
| `4.2.6-impact-v10` | `399c9079` | better-borg-c milestone 10 `6944d88e8`: the base of the Borg family | `e473720ed` |
| `4.2.6-impact-v11` | `0f98f85b` | better-borg-c milestone 11 `39268ca8a` (v11R) | `e473720ed` |
| `4.2.6-impact-v12` | `e6d13fc9` | better-borg-c milestone 12 `4e1b912cb` (v12R) | `42cd156ac` |
| `4.2.6-impact-v13` | `5dcc1db9` | better-borg-c milestone 13 `9ccb2aaee` (v13R) | `42cd156ac` |
| (no v14 tag) | | better-borg-c v14 `cdfb6d477`, folded into v15R | |
| `4.2.6-impact-v15` | `007e3a1b` | better-borg-c v15 `646ebfc2a` (v15R) | `574b618c3` |
| `4.2.6-impact-v16` | `62899a63` | patched-borg-c v16, native snapshot `83e38276` (package `86ffcb7f`) | `c14fa18b0` (`4.2.6-297-gc14fa18b0`) |
| `4.2.6-impact-v17` | (to be placed on the merge of PR #467) | patched-borg-c v17 `e08c901e` (v17R): patches 0151 to 0154 carried, 0146 to 0150 shown present, 0102 retired for the upstream text | `57ec343de` |

Two other tags mark family experiments, not carries: `4.2.6-rs-town-v11` (`0e0439aa`, the no-store negative baseline) and `4.2.6-rs-town-trip-m13-v1` (`1443c2d1`, the town and trip integration on M13). The family's own tag form is `4.2.6-impact-v10-<variant>` ([FAMILY.md](FAMILY.md)); none has been placed yet.

Each carry's evidence is in its record: [c-m2](adoption/c-m2/README.md) to [c-m10](adoption/c-m10/README.md), [c-v11r](adoption/c-v11r/README.md), [c-v12r](adoption/c-v12r/README.md), [c-v13r](adoption/c-v13r/README.md), [c-v15r](adoption/c-v15r/README.md), [c-v16r](adoption/c-v16r/README.md) and [c-v17r](adoption/c-v17r/README.md). The receipts are under [validation/](validation/).

## One source, two builds

Since the vanilla harness (commits `b2c9e990` to `a4ccd0db`), one borg-rs source builds two Borgs:

| Build | How | Plays like | Engine | Checked against |
| --- | --- | --- | --- | --- |
| **default (patched)** | `BORG_IMPL=rust harness/build.sh`, or the release build | the patched C Borg of the last carry (v17) | the vendored `angband/` (`57ec343de` with borg-rs's corrections and hooks) | the C suites (`harness/reference/smoke`, `full`, `options` …) and the v17R receipt ([validation/2026-12-05-c-v17r](validation/2026-12-05-c-v17r/README.md)) |
| **vanilla** | `harness/vanilla/check.sh` (`--features vanilla-angband`) | the stock C Borg of upstream Angband | a pristine upstream checkout at `harness/vanilla/upstream-commit` (`c14fa18b0`) | `harness/reference/angband/c14fa18b0…/smoke` ([ANGBAND-REFERENCE.md](ANGBAND-REFERENCE.md)) |

Since v17R the two builds use different engines: the default build the vendored `57ec343de`, the vanilla check the pristine `c14fa18b0`. The Rust Borg's engine headers match the vendored engine; the one difference to `c14fa18b0` (the chest trap `code` field) is not read by the Rust Borg. The pin moves only on its own decision: the stock Borg at `57ec343de` now holds the official forms of the v17 fixes (including the Word of Destruction relocation of the monster messages), which the vanilla build does not reproduce.

The code differs between the two builds only at `cfg(feature = "vanilla-angband")` sites. A check on one build says nothing about the code that only the other build runs.

The v19 carry candidate uses the Track P runtime `2505941e18a5b1fe0079eb5567d1682ac78f8000` for the Track O patched comparison and the vendored Angband tree `c33dd9367f4682c0a7929151690bfc09626a2c75` for the default build. This tree incorporates upstream Angband `df767401d73577d5164d635fe8203eb5c95d0470` and matches `2505941e18a5:angband`. The vanilla comparison continues to use the Rust checkpoint `efb6a2d0c8d7839aada9dac740f1ae3fb820bae5` and pristine Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. The patched pin is declared in [the patched comparison driver](../harness/track-o/patched.py).

## The track donors

| Track | Donor | What it is | Gate |
| --- | --- | --- | --- |
| Borg family | `4.2.6-impact-v10` | the accepted M10 snapshot | each variant against its control ([FAMILY.md](FAMILY.md)) |
| [Track R](TRACK-R.md) (`feature/track-r`) | `a4ccd0db` ([#114](https://github.com/diegoami/borg-rs/pull/114)) | see below | the rewrite against the donor on the vanilla path; "the patched path has no Track R donor yet" |
| [Track O](TRACK-O.md) (`feature/track-o`) | `a4ccd0db`, frozen | see below | the candidate against the donor, lane by lane (below) |
| [Track O2](TRACK-O2.md) (`feature/track-o2`) | `efb6a2d0`, frozen (since #489; `985f99a7` before) | `main` after the promotion #488, which plays v17R, #498, #500 and #505 (`985f99a7` was `main` after Track O's promotion #417, the patched v16 Borg) | Track O's vanilla lanes plus the patched lanes (O10), and the ratchet on the merged tree (#489) |

**The donor `a4ccd0db` is `4.2.6-impact-v16` plus five commits.** One documents the tracks (`e0ce9ff8`). Four add the vanilla harness (`b2c9e990`, `dd1ffa9b`, `c5886425`, `a4ccd0db`), and with it the `vanilla-angband` code paths. So the donor's default build plays the patched v16 Borg, and its vanilla build plays the stock Borg of Angband `c14fa18b0`. `main` holds `e0ce9ff8`, but not the four harness commits.

## Track O: what it changed

Track O restructured the Rust Borg in place, without changing how it plays ([TRACK-O.md](TRACK-O.md), epic [#228](https://github.com/diegoami/borg-rs/issues/228)).

| Step | Change |
| --- | --- |
| O0 | The frame: the branch, the two-arm gate, its negative control, the ratchet |
| O1 | Commands: decision code builds a `Command`; one executor queues the donor's keys |
| O2 | The check table: each think's ordered checks become a named table |
| O3 | Score and perform: no `simulating` flag; scoring takes `&BorgState` |
| O4 | Traits from a loadout: trials compute traits from a candidate loadout instead of swapping the live inventory |
| O5 | Goals and flows: goal changes are named transitions; flows return their maps |
| O6 | Who writes what: a note sink; `&mut BorgState` narrowed to the update phase, the executor and a named list |
| O7 | Engine reads: static facts from a knowledge table; live reads through a game view read at the engine boundary, on first use |
| O8 | Explicit randomness: draws go through a generator passed in (`GameRng`) |
| O9 | Engine-free tests (danger, caution, attack, power, the check table) and generated module records |

The ratchet, donor → final: keypress 374 → 0, simulating 86 → 0, notice 52 → 0, goal writes 200 → 0, notes with state 354 → 0, engine calls in the Borg 1011 → 0, engine random draws 33 → 0, `&mut BorgState` functions 646 → 511 (the named list in [track-o/mut-functions.md](track-o/mut-functions.md)). Each 0 is after the named exceptions in `harness/track-o/baseline.json`.

**What the Track O gate plays.** Every lane (smoke, saved controls, formula, money, town plan, death, vault, the negative control, and Zoo `classes-18` and `classes-18-300k`) builds the donor and the candidate with `harness/vanilla/check.sh`, so it plays the **vanilla** build. The default (patched) build was compared separately before promotion. On 2026-12-04 the donor `a4ccd0db` and the candidate `61bcde66` were each built with `BORG_IMPL=rust harness/build.sh`, and each ran the patched suites `smoke`, `full` and `options`. `harness/diff` found **72 of 72 runs identical** in keys, messages and state (smoke 3/3, full 45/45, options 24/24). This was a local run, recorded on [#228](https://github.com/diegoami/borg-rs/issues/228). It is not a CI lane.

## Before comparing two Borgs

1. Name the build: default (patched) or vanilla.
2. Name its C counterpart: a patched-borg-c / better-borg-c milestone commit, or an upstream Angband commit.
3. Name the engine: the vendored `angband/` at that tag, or the pristine upstream pin.
4. Use the matching reference: `harness/reference/<suite>` for the patched build, `harness/reference/angband/<sha>/` for the vanilla build.
