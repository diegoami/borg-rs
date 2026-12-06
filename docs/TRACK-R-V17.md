# Track R patched-v17 checkpoint

The Track R roadmap records the acceptance and evidence for each donor. This is the staged patched-v17 port. The Cargo feature `patched-v17` selects the staged profile accepted in #475. The default patched-v16 profile and the independent official Angband profile continue to use their existing replay gates. The `vanilla-angband` feature takes precedence.

## Source pins

| Reference | Commit and scope |
| --- | --- |
| Patched C release | [`e08c901ee5fe2eeab41be66efe1809450437fc1c`](https://github.com/diegoami/patched-borg-c/commit/e08c901ee5fe2eeab41be66efe1809450437fc1c) (4.2.6-impact-v17) on Angband `57ec343debeb743092e1b58de48eaeb1255268b0` |
| Rust carry | [`c99727ac991fe8878a583a4dd6850198cdce93b2`](https://github.com/diegoami/borg-rs/commit/c99727ac991fe8878a583a4dd6850198cdce93b2) (borg-rs #467) |
| Corresponding C in Rust carry | `angband/src/borg` tree `f4e2da36f8d04cd100ef6d2a5d6ab942f0f87b4d` over data tree `8f9a9f46b0bd4a9c9fd75e21376545178bf9eeb1` |
| Historical patched-v16 Track R | [`f792064e36991bb3ab3f38e9e051f475103c721c`](https://github.com/diegoami/borg-rs/commit/f792064e36991bb3ab3f38e9e051f475103c721c) with Rust donor `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` |
| Official Track R | Angband `c14fa18b0c94c29904ce834f243a5d2af1152935` with Rust donor `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` |

The patched-C release feeds the borg-rs Rust carry and then Track R. The official Angband lineage runs separately through its historical Rust donor. The Rust carry repeats smoke at its corrected runtime source. Its archived full and options results use the earlier source identity. The accepted checkpoint compared the completed Track R candidate with the selected Rust pin and its matching C oracle. [C handoff](https://github.com/diegoami/patched-borg-c/blob/7335e91385b0edf9ab4022c2023b47e1acfadb36/docs/measurement/BORG-RS-CARRIES.md) · [Rust carry receipts](https://github.com/diegoami/borg-rs/blob/c99727ac991fe8878a583a4dd6850198cdce93b2/docs/validation/2026-12-05-c-v17r/README.md)

## Behavior coverage

| Unit | Track R path and evidence |
| --- | --- |
| 0146–0150 | The patched path already gates backup-ring replacement on two occupied slots in `borg_item_wear.rs`, estimates tracked HP on the ten-segment bar and replaces active slots 1–254 in `borg_flow_kill.rs`, applies the zero-HP attack floor and sleeper threshold in `borg_fight_attack.rs`, and uses the corrected light-map bounds and geometry in `borg_cave_light.rs`. The current official comparison keeps its own historical behavior. |
| 0151 | `borg_caution.rs` observes poison and cuts before the rest-safety probe. `track_r/caution_lifecycle.rs` rejects rest if afflicted and enables the fallback heal only while fleeing with pending recall. The adapter retains the heal execution, rest note, queued `R500 Enter`, and shop-state write. Targeted unit cases cover afflictions and eligibility controls. The gate replays common healthy, poisoned and bleeding saves and verifies the healthy rest queue. |
| 0152 | `track_r/execution.rs` adds `0 1 Enter` before known-device command keys and keeps the two unknown attack commands bare. The `borg.rs` input adapter owns repeat cancellation. `borg_messages.rs` parses while the engine repeats, handles the cancellation and ends parsing after amnesia, knockout, paralysis and hallucination messages as in the donor. |
| 0153 | `track_r/weapon_brands.rs` maps engine indices to weak and strong equipment brands. The engine adapter verifies the table at startup, preserves raw missile indices and reads racial acid resistance from acid. Typed melee, equipment and swap scoring use their donor weights, and existing strong or weak poison suppresses Venom precast. Track R appends the strong brands at engine IDs 270–274 to preserve existing trait IDs. The Rust donor inserts them at engine IDs 215–219. Both project the strong brands to town-record IDs 270–274. The v17 replay must use the pinned donor's formula configuration with strength-specific names. |
| 0154 | The message and trait adapters collect haste, sprint, terror, slow and stone skin for the typed speed contribution. Player messages bypass the monster-pain suffix check. Threat assessment distinguishes a speed simulation from live haste. The manual step adapter refreshes items before notice. The monster-message block stays in its existing position, following the Rust carry's disposition of tracker #695. |

The staged native comparison builds with `BORG_IMPL=rust BORG_PATCHED_V17=1 harness/build.sh`, using the separate `build/rust-v17` directory. CI passes the pinned donor's `harness/borg.txt` as `BORG_CONFIG_FILE` for the Track R replay and compares the effective configuration of each run.

The fixed suites and the paired Zoo runs require receipts for the typed scoring and observation paths changed in 0152–0154. The fixed suites additionally require device failure coverage. Typed unit tests check each strong brand's trait projection, overlapping speed effects and the repeat-cancellation response. The bleeding recall save checks the activation prefix in a replay. The warrior smoke run verifies the common repeat-cancellation path on a failed lock pick and checks the Escape, cancellation message and Space order. The sprint save, with strong-cold Ringil equipped, verifies the sprint, slow and expiry phases through engine input. The device replay covers activation failure and success with the v17 prefix. It does not force a device failure with more than one repetition remaining.

Full acceptance requires ordered gameplay and effects, targeted cases exercising the changed paths, the patched suites, wider Zoo replay and independent review on one exact candidate. [Roadmap](https://github.com/diegoami/borg-rs/issues/115)
