# patched-borg-c v16 carry candidate

The v16 candidate starts from borg-rs main at
`d75e17a5ae743114c9b745934d36721800216f45`, which includes the
[accepted v15 carry](../c-v15r/README.md). It targets the native v16 product
snapshot `83e3827614c5812889e7fd79e1154f64352c7452`. The v16 package merge
`86ffcb7f5854886724948fc08d5d25f8ee4224c6` has the same runtime tree.
The upstream review approved the pinned runtime. Its follow-up corrected
the reproduction instructions and kept the same runtime tree.
[Native package](https://github.com/diegoami/patched-borg-c/blob/86ffcb7f5854886724948fc08d5d25f8ee4224c6/docs/measurement/IMPACT-MILESTONE16.md)
· [Native approval](https://github.com/diegoami/patched-borg-c/issues/563#issuecomment-7265884508)
· [Upstream documentation follow-up](https://github.com/diegoami/patched-borg-c/pull/565)

| Unit | Reconciliation in borg-rs |
| --- | --- |
| Official Angband import | Update the vendored engine and game data from `574b618c3` to `c14fa18b0`. Synchronize Rust's constants struct and game-event declarations with the changed C headers. |
| 0100 | The upstream stair-escape control flow replaces the local carry. The Rust short-circuit expressions already give stairs the same priority over Phase Door. Keep the Deep Descent distinction between starvation and immediate escape. |
| 0123 | Retain birth-menu letter selection for race and class. Use Angband's random-name command in both Borgs. |
| 0146 | Supply the ring replacement key only when both ring slots are occupied. The [local ring guard](../../FORK-CORRECTIONS.md#backup-ring-item-lookup-in-the-v16-carry) protects the new item lookup when the swap index is negative. |
| 0147 | Estimate tracked HP and injury from the same ten segments used by the game health bar. |
| 0148 | Floor the non-unique damage cap at two, and require damage above the estimated HP for the kill bonus on a bolt. |
| 0149 | When every tracking slot is occupied, select a victim from active slots 1–254. |
| 0150 | Use the engine's distance and the Borg's line of sight for the light map. Respect the Necromancer unlight radius, map edges, sight range, and list capacity. The new scan supersedes the west-only correction in 0081. |

The carry applies the donor's runtime diff from the v15 tag under
`angband/` and retains borg-rs's own build, recorder, and strategy code.
[Donor runtime comparison](https://github.com/diegoami/patched-borg-c/compare/4.2.6-impact-v15...83e3827614c5812889e7fd79e1154f64352c7452)

## Validation

The [validation receipt](../../validation/2026-11-29-c-v16r/README.md)
contains the harness manifests, comparisons, per-log hashes, and link
audit. The original native fixtures were built against the borg-rs
candidate headers and linked with its native C build. The fixtures and
historical overlay sources came from patched-borg-c and its source
repositories.

The Linux C and Rust harness binaries were built from the same engine and
game data as the candidate. The link audit found zero C Borg objects in
the Rust binary, matched all 154 engine objects byte for byte, and
reproduced the Rust binary by relinking. A C/Rust ABI probe matched the
size and alignment of the constants struct, the new and next field
offsets, the event data size, and the new and shifted event values.

- C and Rust produced identical keypress, message, and state logs across
  all 72 runs in the smoke (3), full (45), and options (24) suites,
  including the two respawn cases. Both builds used the checked-in
  harness configuration.
- Rust release tests passed with 296 passed and 4 ignored. Release
  Clippy passed with warnings denied. The new health test covers the
  health-bar thresholds and the zero-HP case.
- The native C gate passed 966 unit checks and 5 test-frontend checks.
  The donor's native ring fixture passed all 12 layout and profile
  combinations. The lighting fixture passed all six geometries,
  including the map edge, wall obstruction, and Necromancer unlight.
- The stair and reincarnation fixtures reproduced all 40 case and profile
  combinations with the before, carried, and candidate implementations.
  The fixture source and historical overlays were built against the
  candidate headers to match its player option layout.
- The full monster table fixture verified slots 1 and 254 and the
  unchanged ordinary-allocation control in the source profile and the
  four explicit mode profiles.
- The saved monster-health fixtures matched all 150 expected outcomes
  for the health-bar change and all 150 for the zero-HP scoring follow-up.
  Each comparison used the candidate engine and a historical Borg object
  overlay to isolate the change.
- The Rust release configuration with X11 and recording enabled
  built successfully. Runtime checks used the Linux harness and native
  test frontend. The Windows and SDL2 frontends were outside this run.

The harness builds were made from a scratch checkout with the candidate
runtime applied. The candidate and scratch checkout produced matching
source hashes.

| Build | Source SHA-256 | Binary SHA-256 |
| --- | --- | --- |
| C | `5054a676c2034382e44062a4af4c3a10f31c11b99be82def2212282c68bf474d` | `2380af92b53d1d3bcbc9a54349f28fea71aa93839a645eca57ae21fd1c697e27` |
| Rust | `69731fc148043398c2a941babe614c6aaef8ed5ce70b46a0d5be9bd5a4668f13` | `4bc390e81adea0e3a0e4369a51e50426a7ab505dc4a794dac17effd4ed9cdae5` |

## Independent review

The borg-rs review approved `4b032bc` with corrections. The reviewer
reproduced all 72 parity runs, the native test gates, the link audit, and
the release patch. The documentation follow-up records the evidence,
fixture provenance, v16 candidate status, and local ring guard.
[Independent review on PR #112](https://github.com/diegoami/borg-rs/pull/112#issuecomment-7263430102)

The re-review approved `694ef9e` and closed F1–F4. The reviewer reproduced
all 216 recorded gameplay log hashes and independently rebuilt and ran
the native fixtures against the candidate's headers and native objects.
[Re-review on PR #112](https://github.com/diegoami/borg-rs/pull/112#issuecomment-7264258240)
