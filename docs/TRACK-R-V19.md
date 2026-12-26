# Track R patched-v19 donor candidate

The patched donor is the Track P runtime commit `2505941e18a5b1fe0079eb5567d1682ac78f8000`. The previous patched-v17 donor `d491c4301da812d721d1ef06f023ea88f2ac8e56` is its ancestor. The pristine comparison uses Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. The carry imports official Angband `df767401d73577d5164d635fe8203eb5c95d0470` for the default build.

| Patched donor input | Tree |
| --- | --- |
| Vendored Angband | `c33dd9367f4682c0a7929151690bfc09626a2c75` |
| Patched C Borg | `a5be417720cb98deae75bccc989bc7b76ceb7199` |
| Engine data | `2e0c69ee7848c6958da8958e4d679875fc84e10f` |

Track R uses the same engine data and imports the changes outside its own `angband/src/borg`. The donor's C build supplies the patched oracle in CI. The candidate's C build supplies matching engine objects for the Rust link audit. The default launcher selects `patched-v19`. Use `BORG_IMPL=rust BORG_RUST_PROFILE=patched-v17 harness/build.sh` for the previous profile, or substitute `patched-v16` for the earlier profile. The historical builds use the corresponding staged engine and data. For new user profiles, the launcher uses the same stock configuration as the v17 carry, which is byte-identical to the v19 donor configuration.

Track R applies the changed policies through its assessment, navigation, recovery, room lighting, equipment and dungeon adapters. The v19 comparison retains fixed-suite C/Rust parity on the donor, fixed-suite Rust replays on the candidate, ordinary smoke, saved recall and sprint replays, and the pinned Zoo comparison. Promotion requires that evidence and independent review. [Track R v17 checkpoint](TRACK-R-V17.md) · [Track R CI](../.github/workflows/track-r.yml)
