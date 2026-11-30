# Track R R1 validation

[R1](https://github.com/diegoami/borg-rs/issues/119) uses the vanilla Rust
build from #114 at `a4ccd0db06a35f680074a6a0218f1c5ab18285bf`.
The original C/Rust parity evidence is tracked in
[the Zoo pilot](https://github.com/diegoami/borg-zoo/pull/873).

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

The two candidate arms use one binary. The default is `off`.
`BORG_SHADOW=check` or `switch` enables the gate, and the headless
frontend accepts `-borg-shadow` for runners that clear ambient settings.
A completed candidate run writes `track-r.json` beside its summary.
It records the mode, coverage, mismatch count, and first mismatch.
The first mismatch also goes to stderr when it occurs.

Build the frozen donor and candidate with
[`harness/vanilla/check.sh`](../harness/vanilla/check.sh) from their
respective checkouts, using the same tools. From the candidate checkout,
pass those gate output directories and a fresh results path to the
three-arm driver.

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

The gate checks binary, donor, engine, toolchain, and configuration
identity. It requires matching raw keys, messages, and state, equivalent
deterministic summaries, the expected mode in each candidate receipt,
equal check and switch coverage, and zero mismatches. Both modes must
exercise the seam across the suite. A cell with no calls still needs a
receipt. Rust tests compare the donor and typed results for all 256 grid
bytes. Negative controls exercise a policy mismatch, missing streams,
incorrect mode, missing coverage, differing configuration and gameplay.
