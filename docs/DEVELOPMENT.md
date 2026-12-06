# Developing borg-rs

The Rust crate in [borg-rs/](../borg-rs/) builds a static library. Angband’s
CMake build links it into the game under [angband/](../angband/).
The [Python tools](../tools/) launch games and manage recordings.
Run the commands below from the repository root.

## Build and test a change

```sh
cargo test --release --manifest-path borg-rs/Cargo.toml
./run-rust-borg.sh --build-only
```

The second command builds the working tree and checks the linked Borg
implementation. It writes `build/play-rust/game/angband`. Run
`./run-rust-borg.sh` to launch it with X11. The named recording launcher
builds a frozen runtime from committed HEAD. The
[CI workflow](../.github/workflows/rust-test.yml) also exercises recording,
Python tooling and town-policy fixtures.

For a same-checkout smoke comparison, build both harness roles, run the
same suite, then compare their outputs.

```sh
BORG_IMPL=c harness/build.sh
BORG_IMPL=rust harness/build.sh
BORG_IMPL=c harness/suite.sh smoke
BORG_IMPL=rust harness/suite.sh smoke
harness/diff --suite smoke harness/out/c/smoke harness/out/rust/smoke
```

## Development and parity tracks

[LINEAGE.md](LINEAGE.md) maps every milestone tag to its C Borg and engine, the two builds of one source (patched and vanilla) and the track donors.

| Track | What to compare | Recorded scope |
| --- | --- | --- |
| Patched C parity | Rust and the pinned patched C Borg with the same engine, data and settings | The [v17R carry](adoption/c-v17r/README.md) imports Angband `57ec343de` (the [v16R carry](adoption/c-v16r/README.md) imported `c14fa18b0`). The [v17R receipt](validation/2026-12-05-c-v17r/README.md) and the [v16R receipt](validation/2026-11-29-c-v16r/README.md) record matching keys, messages and state in smoke, full and options runs. |
| Vanilla Angband parity | Rust and stock upstream C on the same starts | For donor [#114](https://github.com/diegoami/borg-rs/pull/114), all three opening smoke cases match. The wider pilot matched 3 of 18 starts. The [follow-up](TRACK-R.md#vanilla-parity-follow-up) describes the first difference and criteria for publishing a reference. |
| Borg family | A strategy variant and its declared control | The [registry](FAMILY.md) records the impact-v10 base, configuration and evidence for each experiment. |
| Track R | A rewrite and its exact Rust donor | At the first [accepted R5 checkpoint](TRACK-R.md#accepted-r5-checkpoint), check and switch modes matched the donor across 138 replay runs. |

## Where to find evidence

- [Harness guide](harness.md) and [reference catalogue](../harness/reference/README.md) describe suite inputs, manifests and the origins of the stored logs.
- [Adoption index](adoption/status.json), [validation receipts](validation/) and [release notes](releases/) identify the pins and results for each carry.
- [Known C bugs](c-bugs.md) and [fork corrections](FORK-CORRECTIONS.md) explain which behaviours a parity comparison should reproduce.
- [Recorder integration](ANGBAND-RECORDER.md) and [toolkit qualification](TOOLKIT-IMPLEMENTATION.md) cover the native recording dependency and verification scope.
- [Status history](STATUS.md), [M3 porting notes](PROGRESS.md) and the [M4/M5 review](REVIEW.md) preserve earlier decisions and their original test results.
