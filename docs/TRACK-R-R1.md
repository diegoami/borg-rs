# Track R R1 validation

This document records the historical R1 gate. For the current typed-only
runtime, supported launch settings, and three-build replay setup, see
[the R9 validation guide](TRACK-R-R9.md#full-route).

[R1](https://github.com/diegoami/borg-rs/issues/119) uses the vanilla Rust
build from #114 at `a4ccd0db06a35f680074a6a0218f1c5ab18285bf`.
The reference arm is that exact Rust build. Passing this gate establishes
Rust-to-Rust equivalence over the tested inputs. Upstream C fidelity is
tracked in [the separate Zoo pilot](https://github.com/diegoami/borg-zoo/pull/873).
R2 preserves the donor's behavior. Keep the exact donor pin in the gate
until a separately validated donor is selected.

The first seam is `wall_like` in
[`borg_danger.rs`](../borg-rs/src/borg_danger.rs). The typed
[`Terrain` view](../borg-rs/src/track_r/assessment.rs) classifies the
existing grid byte at the boundary. The assessment is a pure predicate.
The callers retain their existing door, permanent wall, monster, and
vanilla ranged terrain checks.

- **Native** uses the frozen Rust donor.
- **Check** evaluates both predicates and uses the native decision.
- **Switch** uses the typed result and compares it with the native
  result. Both evaluations are pure.

At R1, the two candidate arms used one binary. Its default was `off`.
The R1 binary accepted `BORG_SHADOW=check` or `switch` and the headless
frontend accepted `-borg-shadow` for runners that cleared ambient settings.
A completed harness candidate run writes `track-r.json` beside its summary.
Only builds with the harness observer produce this receipt. It records the
mode, calls made in that start, mismatch count, and first mismatch.
The first mismatch also goes to stderr when it occurs.

The historical procedure built the frozen donor and candidate with
[`harness/vanilla/check.sh`](../harness/vanilla/check.sh) from their
respective checkouts. These commands illustrate the original three-arm
driver and require an R1 checkout.

```sh
python3 harness/track-r/check.py /tmp/donor /tmp/candidate /tmp/r1-smoke
python3 harness/track-r/check.py /tmp/donor /tmp/candidate /tmp/r1-zoo \
  --zoo-checkout /tmp/zoo
```

The Zoo checkout is pinned at `207efe2eddf6ea6fb6bf487dd87f08333222d502`.
Its adapter runs the frozen `classes-18` roster at an exact
100,000-turn cap per start. The driver supplies the per-child mode and
upstream data paths at the adapter's command boundary.
It retains all completed cell records and the raw attempt directories.
The gate pairs by suite, profile, and seed, checks all three arms for each
pair, and checks the number of examined directories against the planned Zoo
cells. The current CI layout is documented in the R9 guide.

The gate checks binary, donor, engine, toolchain, and configuration
identity. It requires matching raw keys, messages, and state, equivalent
deterministic summaries, the expected mode in each candidate receipt,
equal check and switch coverage, and zero mismatches. The report declares
suite-level coverage. Both modes must exercise the seam within the suite,
and even a start with zero calls needs a receipt. Rust tests compare the
donor and typed results for all 256 grid bytes. Negative controls exercise
a policy mismatch, missing streams or receipts, incorrect mode, missing
coverage or cells, and differing configuration or gameplay.
