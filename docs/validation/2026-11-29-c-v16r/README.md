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
monster-health outcomes. The [independent review](https://github.com/diegoami/borg-rs/pull/112#issuecomment-7263430102)
records its separately reproduced checks.
