# v16R parity and link receipts

Runtime commit `207c1cb5454040357606d1d4c4420cde9d8f1124` has the same
harness input hashes as the scratch builds used here. The manifests
identify the scratch checkout's parent `d75e17a` and mark the applied
runtime changes as dirty. They retain the source, binary, suite, and
configuration hashes.

| Suite | Matching C/Rust runs | Manifests | Comparison | Per-log SHA-256 |
| --- | ---: | --- | --- | --- |
| Smoke | 3/3 | [C](c-smoke.manifest), [Rust](rust-smoke.manifest) | [Diff](smoke-diff.log) | [Hashes](smoke-log-sha256.tsv) |
| Full | 45/45 | [C](c-full.manifest), [Rust](rust-full.manifest) | [Diff](full-diff.log) | [Hashes](full-log-sha256.tsv) |
| Options | 24/24 | [C](c-options.manifest), [Rust](rust-options.manifest) | [Diff](options-diff.log) | [Hashes](options-log-sha256.tsv) |

The tables fingerprint the raw keypress, message, and state logs from
both implementations. The [link audit](no-c-borg-final.log) matched all
154 engine objects byte for byte and reproduced the Rust binary by
relinking. It found zero C Borg objects in the Rust build.

The [native results](native-fixtures.log) include 966 passing unit
checks and 5 passing frontend checks. The targeted fixtures used
borg-rs candidate headers and native objects.
Their source kits came from patched-borg-c, neo-angband-tracker and
angband-scenarios. The [adoption record](../../adoption/c-v16r/README.md)
records the native ring, lighting, stair, rebirth, monster-slot, and
monster-health outcomes. The re-review independently matched all 216
gameplay log hashes and reproduced the native fixture checks.
[Re-review on PR #112](https://github.com/diegoami/borg-rs/pull/112#issuecomment-7264258240)

## Native fixture source pins

| Checks | Inputs |
| --- | --- |
| Ring layouts and light geometry | `tools/backup-ring-scenario.c` and `tools/lightmap-geometry-scenario.c` at [patched-borg-c `86ffcb7f`](https://github.com/diegoami/patched-borg-c/tree/86ffcb7f5854886724948fc08d5d25f8ee4224c6/tools) |
| Stair and rebirth | `stairphase-34` and `rebirthkey-52` kits at the same [patched-borg-c pin](https://github.com/diegoami/patched-borg-c/tree/86ffcb7f5854886724948fc08d5d25f8ee4224c6/docs/audit/c-reports). The pinned `tools/verify-retire-c14fa18.py` defines the historical overlays. Compile the kit and overlays using the candidate's `angband/src` headers. |
| Monster slots | [neo-angband-tracker `e7a766b3`](https://github.com/diegoami/neo-angband-tracker/tree/e7a766b34f8d696d3cb879e81d3f1a855b81c8c9/docs/audit/c-reports/killslot-656) and the before-carry `borg-flow-kill.c` from patched-borg-c `b378656d9` |
| Health-bar and zero-HP scoring | [angband-scenarios `42292ec1`](https://github.com/diegoami/angband-scenarios/tree/42292ec145c7a7c1b1358ef42a28c7369c84382e/killpower-662) and [neo-angband-tracker profile `753c2969`](https://github.com/diegoami/neo-angband-tracker/blob/753c2969f1c4fd445561332e5d2666bac7326112/docs/audit/c-reports/killpower-662/profile/borg.txt). Historical overlays take `borg-flow-kill.c` from patched-borg-c `490e8aca0` and `borg-fight-attack.c` from `631b0fabf`. |
