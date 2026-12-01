# The harness reference corpora

`harness/reference/` holds the C oracle for the harness suites and the
frozen evidence of past investigations. It is **not** one uniform set: the
suites' oracles are refreshed when the C build changes, while the
investigation corpora are records of one past run and are never rewritten.

## Vanilla Angband references

The upstream C Borg smoke corpus is indexed by the full Angband commit.
The first reference is [`4.2.6-297-gc14fa18b0`](angband/c14fa18b0c94c29904ce834f243a5d2af1152935).
The [vanilla parity guide](../../docs/ANGBAND-REFERENCE.md) describes the gate.

## The standing suite oracles

These are the corpora that `harness/diff` compares a suite run against.

| dir | suite | C build that made it | notes |
|---|---|---|---|
| `smoke` | `harness/suites/smoke` | the v12R C build (see below) | 3 runs |
| `full` | `harness/suites/full` | the v12R C build | 45 runs |
| `classes` | `harness/suites/classes` | the v12R C build | 16 runs |
| `config` | `harness/suites/config` | the v12R C build | 7 runs |
| `config-six` | `harness/suites/config-six` | the v12R C build | the six review runs of `config`, without the 1,000,000-turn case |
| `options` | `harness/suites/options` | the v12R C build | 25 runs |
| `deep` | `harness/suites/deep` | the v12R C build | 9 runs of 1,000,000 turns |

Each of the five refreshed dirs holds, per run, `keys.log.xz`,
`messages.log.xz`, `state.log.xz`, `summary.json` and `config.txt`, and at
the top the manifest of the C suite run that made it, `timing.txt` and the
`DONE` marker.

**The v12R C build** is the C Borg of the consumer's milestone 12
(`better-borg-c` `4e1b912cbf6d2b8a0243b19ebddfb2d26e7509f2`, tag
`4.2.6-impact-v12`) on the imported engine `42cd156ac`, with borg-rs's own
fork corrections and harness hooks. The five refreshed oracles above were
made from that build with the documented method (`docs/harness.md`, "Suites
and reference logs"): the C build ran the suite **twice**, the two passes were
identical on `keys.log`, `messages.log`, `state.log` and `summary.json`
(apart from `wall_seconds`), and one pass was stored as `.xz` logs plus
`summary.json`, `config.txt`, `timing.txt`, the manifest and the `DONE`
marker. The record is
[docs/validation/2026-11-13-c-v12r](../../docs/validation/2026-11-13-c-v12r/README.md),
and the digests of every stored file are in its `oracle-digests.json`.

Before this refresh the suite oracles were the M1/M4-era recordings, made
on the `e473720ed` engine with the M1 Borg. They stopped describing the C
Borg after the milestone 2 carry and stopped being reproducible after the
milestone 12 import, which changed engine behaviour: the new C build
matched 0/45 of the old `full` oracle. The previous recordings are kept in
the repository's history (they were not deleted, only superseded).

**`options` and `deep` were refreshed last (2026-11-14, on the owner's
machine).** They were the last two M1/M4-era recordings after the first
refresh: on the imported engine the Borg acts in about 80,000 of an
`options` run's 100,000 turns instead of about 14,000, and in the sandbox
where the other five oracles were made each active run writes gigabytes to
a network filesystem, so a two-pass refresh was not affordable there. On
the owner's machine, with local disk and more cores, each C pass cost
about four minutes (`options`, 25 runs, JOBS=13) and about six minutes
(`deep`, 9 runs, JOBS=9), and the same method was applied: the two passes
were identical in both suites, one pass was stored, pass 2 was re-checked
against the stored oracle, and the Rust role matches both oracles -
**25/25** and **9/9** identical on keys, messages and state.

**All seven oracles were re-made again on 2026-11-14 (later the same
day)**, when the owner turned the munchkin-by-class start off in
`harness/borg.txt` (`borg_munchkin_by_class = FALSE`, after
`borg_munchkin_start = FALSE`): no class takes the munchkin start any
more unless a suite run forces it with the `munchkin` flag. The key
streams of the Warrior/Druid/Ranger-flavoured runs changed, so the whole
standing corpus was re-recorded from the same v12R C build with the
two-pass method, and the Rust role ran every suite: **111/111 runs
identical** in all three columns (two C passes, pass 2 vs the stored
oracle, Rust vs the oracle). The record is
[docs/validation/2026-11-14-munchkin-off](../../docs/validation/2026-11-14-munchkin-off/README.md);
its `oracle-digests.json` covers all 576 stored files. That receipt also
records a labelling quirk: the `deep` suite's run names predate a
class-list change, so `deep-7-ranger` births a Warrior and
`deep-8-blackguard` a Ranger.

**And once more the same day for v13R**: the milestone-13 carry (patches
0119-0137, record
[docs/validation/2026-11-14-c-v13r](../../docs/validation/2026-11-14-c-v13r/README.md))
changes the C Borg sources, so the corpus was re-made again from the v13R
C build with the same method and the same result - **111/111** in all
three columns. Against the munchkin-off corpus, 104 of the 111 runs are
byte-identical (the v13 branches never fire there); the 7 that changed
are listed in that receipt.

## The frozen investigation corpora

These are records of one past investigation, not live oracles. They are
kept as they are: rewriting them would destroy the evidence they are.
They were made on the `e473720ed` engine and describe the C Borg and engine
of their time.

`captured-rogue`, `crash-fixes` (+ `-26a96be`, `-bd184cc`), `endgame`,
`extended` (+ `-26a96be`), `glyph-construction`, `glyph-recognition`,
`lunal-investigation`, `natural`, `normal-live`, `synthetic-tactics` (+ `-345`,
`-glyph-295`), and `better-borg-c/m2-2675d198e4c3fcb1c69ee63ef25a2b6ac27ab96f`
(the milestone 2 corpus).

All seven standing suite oracles are now the v12R C build, made with the
two-pass method; none is left on the old engine.

## Using an oracle

    BORG_IMPL=rust harness/suite.sh full
    harness/diff --suite full --expect-impl rust harness/out/rust/full harness/reference/full

A reference dir with no build identity in its manifest is compared by
content only. A reference that keeps the manifest of the C suite run that
made it (as the refreshed oracles do) is treated as a compressed C
suite output: the diff prints that C build's identity and checks it
(`BORG_IMPL=c`, no override, `impl_check=ok`, `build_check=ok`, the binary
unchanged during the run), and the `DONE` marker is required.
