# Track R patched-v17 checkpoint

The Track R roadmap records the acceptance and evidence for each donor. Patched-v17 is the default Rust profile. The interactive launcher, ordinary Cargo builds and native CMake builds select it. Use `cargo test --no-default-features` or `BORG_IMPL=rust BORG_RUST_PROFILE=patched-v16 harness/build.sh` for the historical v16 profile. The official Angband gate explicitly builds with `--no-default-features --features vanilla-angband`. The `vanilla-angband` feature takes precedence when both features are selected.

## Source pins

| Reference | Commit and scope |
| --- | --- |
| Patched C release | [`e08c901ee5fe2eeab41be66efe1809450437fc1c`](https://github.com/diegoami/patched-borg-c/commit/e08c901ee5fe2eeab41be66efe1809450437fc1c) (4.2.6-impact-v17) on Angband `57ec343debeb743092e1b58de48eaeb1255268b0` |
| Rust carry | [`d491c4301da812d721d1ef06f023ea88f2ac8e56`](https://github.com/diegoami/borg-rs/commit/d491c4301da812d721d1ef06f023ea88f2ac8e56) on `track-p`, based on historical donor `a4ccd0db`. It is the last commit of the line that changes the runtime. The first pin was the carry commit `35141a8f`; the commits between them (review fixes of borg-rs#493) change code only in `borg-rs/src` and the native checker, not in `angband/` or `harness/borg.txt`; the range also updates the Track P guide and receipts (three docs-only commits and the documentation of `d491c430`) |
| Corresponding C in Rust carry | `angband/src/borg` tree `e4bb7087f55d71f5398c2019044b433d3a325da0` over data tree `9c44699f8fc2177c4326692dd27311d260886272`, with Angband base `57ec343de` |
| Historical patched-v16 Track R | [`f792064e36991bb3ab3f38e9e051f475103c721c`](https://github.com/diegoami/borg-rs/commit/f792064e36991bb3ab3f38e9e051f475103c721c) with Rust donor `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` |
| Official Track R | Angband `c14fa18b0c94c29904ce834f243a5d2af1152935` with Rust donor `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` |

Track P carries the patched-C release in the v16 Rust structure. The two
donor roles come from that line: the historical v16 role from `a4ccd0db` and
the v17 role from the pinned carry commit. The carry's complete `angband/`
tree is `6e39b9385f6e607414a44b350aab8d48c8a1ffc5`. Track R applied only the
engine and data delta from `a4ccd0db` to `35141a8f`. The Track R engine
adapters, typed policies and v17 configuration remain in use. The v17 C
oracle comes from the pinned Track P checkout, which CI builds as the donor. [Track P carry](https://github.com/diegoami/borg-rs/blob/d491c4301da812d721d1ef06f023ea88f2ac8e56/docs/TRACK-P.md) · [Track P receipts](https://github.com/diegoami/borg-rs/tree/d491c4301da812d721d1ef06f023ea88f2ac8e56/docs/validation/2026-12-06-track-p-v17). The committed fixed-suite receipts there are historical: their manifests record the first v17 donor, `35141a8f` (Rust source hash `72d4322a9770ad7c`). `d491c430` builds as `746dcdf1bfe071c0`; its validation is [the hosted Track R run](https://github.com/diegoami/borg-rs/actions/runs/49265764907) of pull request 519 (donor and candidate match on 3/3 smoke, 45/45 full and 24/24 options)

**Reading the pins.** Three things that look like mismatches are intended.

- `angband/src/borg` in this repository (tree `4a221871fec1fabf6522235ca4037de172919e73`) is Track R's own typed C oracle and is deliberately not the donor's tree `e4bb7087`. The carry took the donor's engine and data, not its C Borg, which differs in 23 files. The donor's C Borg reaches the comparison only through the pinned donor worktree in CI. Copying the donor's `angband/src/borg` into Track R would replace the oracle and break the vanilla lane's no-C-Borg audit and the patched-v16 restoration.
- The patched C release's own `src/borg` tree (`ad37ef8c42fd05e12463a948fe3f86945ad5e4ba`, per the independent review of borg-rs#499) is not the `e4bb7087` row above. That row is the carry, which re-expresses the release in the v16 Rust structure, so about 10 of its 118 C Borg files differ from the release.
- The vanilla lane builds in a staging repository, so the `git_rev` in its hosted `BUILD_ID` lines is a synthetic commit that exists nowhere else. The donor's real identity is the `HEAD is now at` line of the same log and the recorded source hash.

The original accepted checkpoint used Rust `c99727ac991fe8878a583a4dd6850198cdce93b2`,
C tree `f4e2da36f8d04cd100ef6d2a5d6ab942f0f87b4d` and data tree
`8f9a9f46b0bd4a9c9fd75e21376545178bf9eeb1` on Angband `c14fa18b0`.
Its [C handoff](https://github.com/diegoami/patched-borg-c/blob/7335e91385b0edf9ab4022c2023b47e1acfadb36/docs/measurement/BORG-RS-CARRIES.md)
and committed [Rust carry receipts](https://github.com/diegoami/borg-rs/blob/c99727ac991fe8878a583a4dd6850198cdce93b2/docs/validation/2026-12-05-c-v17r/README.md)
remain the durable record. The checkpoint's
[replay receipts](https://github.com/diegoami/borg-rs/actions/runs/47649776934/artifacts/15988822768)
are a GitHub Actions artifact and expire 90 days after the run.

For the next carry, compare the last pinned Track P source, the next Track P
source and the current Track R rewrite. Check that the old pin is an ancestor
of the new one. Carry only the changed behaviors into the Track R seams by
hand, including any engine and data changes. Update the donor, engine and data
identities in CI together, refresh the historical engine patch if needed and
retain fresh fixed-suite, saved-replay and Zoo evidence.

## Behavior coverage

| Unit | Track R path and evidence |
| --- | --- |
| 0146–0150 | The patched path already gates backup-ring replacement on two occupied slots in `borg_item_wear.rs`, estimates tracked HP on the ten-segment bar and replaces active slots 1–254 in `borg_flow_kill.rs`, applies the zero-HP attack floor and sleeper threshold in `borg_fight_attack.rs`, and uses the corrected light-map bounds and geometry in `borg_cave_light.rs`. The current official comparison keeps its own historical behavior. |
| 0151 | `borg_caution.rs` observes poison and cuts before the rest-safety probe. `track_r/caution_lifecycle.rs` rejects rest if afflicted and enables the fallback heal only while fleeing with pending recall. The adapter retains the heal execution, rest note, queued `R500 Enter`, and shop-state write. Targeted unit cases cover afflictions and eligibility controls. The gate replays common healthy, poisoned and bleeding saves and verifies the healthy rest queue. |
| 0152 | `track_r/execution.rs` adds `0 1 Enter` before known-device command keys and keeps the two unknown attack commands bare. The `borg.rs` input adapter owns repeat cancellation. `borg_messages.rs` parses while the engine repeats, handles the cancellation and ends parsing after amnesia, knockout, paralysis and hallucination messages as in the donor. |
| 0153 | `track_r/weapon_brands.rs` maps engine indices to weak and strong equipment brands. The engine adapter verifies the table at startup, preserves raw missile indices and reads racial acid resistance from acid. Typed melee, equipment and swap scoring use their donor weights, and existing strong or weak poison suppresses Venom precast. Track R appends the strong brands at engine IDs 270–274 to preserve existing trait IDs. The Rust donor inserts them at engine IDs 215–219. Both project the strong brands to town-record IDs 270–274. The v17 replay must use the pinned donor's formula configuration with strength-specific names. |
| 0154 | The message and trait adapters collect haste, sprint, terror, slow and stone skin for the typed speed contribution. Player messages bypass the monster-pain suffix check. Threat assessment distinguishes a speed simulation from live haste. The manual step adapter refreshes items before notice. The monster-message block stays in its existing position, following the Rust carry's disposition of tracker #695. |


### R10.1 post-scan equipment attributes

`track_r/equipment_attributes.rs` applies unlight and curse penalties in order,
projects the stat indices, and computes HP and spell adjustments. The adapter
calls the engine for effective stat values and the casting stat. Patched
parity checks spell adjustments across each suite because some classes lack
a casting stat.

### R10.1 inventory ownership

| Rule | Typed owner |
| --- | --- |
| Ammunition counting and eligibility | `track_r/ammo_scan.rs` |
| Ammunition branding and enchantment demand | `track_r/ammo_enchantments.rs` |
| Food nutrition and cures | `track_r/inventory_food.rs` |
| Potion supplies and stat gains | `track_r/inventory_potions.rs` |
| Scroll supplies and Remove Hunger | `track_r/inventory_scrolls.rs` |
| Rod, wand, and staff counts | `track_r/inventory_devices.rs` |
| Book, fuel, and digging-tool counts | `track_r/inventory_pack_supplies.rs` |
| Spell and activation contributions | `track_r/inventory_capabilities.rs` |
| Oil ammunition and supply needs | `track_r/inventory_closeout.rs` |

Patched parity requires food coverage in each replay that emits a receipt. Scroll
and potion coverage is required across each suite because individual fixtures
can lack those item types. The full suite requires wand, staff, book, fuel,
and digger coverage. The options suite requires rod coverage. Patched replays
that emit a receipt also enter both capability groups and both closeout rules.
Receipts count entry calls. The donor tests compare ordered Rust operations
and pin the Rust transcription and C source independently. Adapter tests check
activation IDs, scroll quantities, oil additions to existing ammunition, and
the equipped light used to determine fuel needs.

### R10.1 trait notice closeout

`track_r/notice_closeout.rs` computes swap resistances, encumbrance and the game
ratio, and final-fight supply needs after the equipment and inventory scans.
The adapter supplies spell legality and refreshes the home during the notice
when maximum depth is at least 99. Patched parity requires calls to all three rules in
each replay that emits a receipt. These counts measure calls. The depth-99
branch is covered by unit tests, including the home refresh and supply totals.

`track_r/swap_item_flags.rs` applies item flags to candidate and selected weapon
and armour swaps. The adapter still selects items and handles trial state. Each
case in the patched full suite must record a swap flag call. The general
Track R gate also requires that call in the full arm across each comparison
suite. The pinned v17 C donor uses brand IDs 1–5 for weak brands and 6–10 for
strong brands, in poison, cold, fire, electricity, and acid order within each
group. The engine prepends each brand while parsing and fills the table from
index 1, so the resulting IDs reverse the order in `brand.txt`. The historical
vendored C blocks use element indices.

### R10.1 minimum preparation route

`track_r/minimum.rs` controls the static minimum preparation checks, including
the readiness reset, victory and town exits, and the transition from early to
late checks. The adapter queries the engine's casting stat after early checks
pass at depths above 20. These checks include fire resistance, two basic resists,
and strength. Smoke receipts count route calls. Unit tests cover the town and
victory exits and the transition to the late checks.

### R10.1 closeout evidence

Issue [#544](https://github.com/diegoami/borg-rs/issues/544) covers the trait
computation in the following entry points. The review range starts at
`e0f489608813f32bd181455d31fdea59c291c2fa` and ends at `38ca820b9366587b8c45206e74a0874be571acb7`.
The vendored Angband tree and donor pins are identical at both ends. See
the [full R10.1 diff](https://github.com/diegoami/borg-rs/compare/e0f489608813f32bd181455d31fdea59c291c2fa...38ca820b9366587b8c45206e74a0874be571acb7).

| Entry point | Policy covered by the extraction | Adapter responsibilities |
| --- | --- | --- |
| `borg_notice_equipment` | Racial and timed traits, activations, item contributions, modifiers, curses, defences, armour, post-scan attributes, bow calculations, main-weapon trait writes, and equipment closeout | Read engine and item data, preserve slot order, apply trait writes, and compute weapon blows in `borg_calc_blows` |
| `borg_notice_ammo` | Ammunition counting, eligibility, branding, and enchantment demand | Read the pack or quiver item and apply the ordered writes |
| `borg_notice_inventory` and `notice_pack_item` | Item supply counts, spell and activation capabilities, oil ammunition, and supply closeout | Walk inventory slots, maintain item and identification counts, dispatch item types, and perform live queries |
| `borg_notice` | Swap resistances, encumbrance, pace, and final-fight supply needs | Order the player, equipment, inventory, and swap refreshes and refresh the home when requested |
| `SwapFlags::note` | Item flags and bonuses for candidate and selected swaps | Select items and restore trial state |
| `borg_prepared_aux` | Static minimum route, readiness, and early and late requirements | Supply trait observations, write readiness, and query the casting stat on the late route |

The 40 new rule entries use matching names in the Rust `Entry` registry, the
checker registry, and `POST_REFERENCE_ENTRIES`. The checker uses the
post-reference set to require those entries in full-route receipts while
accepting receipts from the older frozen shadow. The
[Track R workflow](../.github/workflows/track-r.yml) enforces coverage at the
fixture or suite level for rules such as ammunition enchantment, inventory
supplies and spell adjustments, which the checker exempts from its general
coverage requirement. The warrior smoke case requires zero calls to the
spell-adjustment rule.

The checkpoint passed all 16 checks on `1c445a3617e77371b00e94da1f6cdbd337e92bf6`.
The merge commit has the same source tree as that head.

| Comparison | Evidence |
| --- | --- |
| Historical patched smoke, full, and options | [Track R workflow](https://github.com/diegoami/borg-rs/actions/runs/51870677480) |
| Default patched-v17 donor and paired Zoo | [Job](https://github.com/diegoami/borg-rs/actions/runs/51870677480/job/160366879158) · [Replay evidence](https://github.com/diegoami/borg-rs/actions/runs/51870677480/artifacts/17883326408) |
| Official donor, frozen shadow, and current full route on both Zoo suites | [Job](https://github.com/diegoami/borg-rs/actions/runs/51870677480/job/160366879149) · [Replay evidence](https://github.com/diegoami/borg-rs/actions/runs/51870677480/artifacts/17882159586) |
| Stock Angband compatibility | [Vanilla parity job](https://github.com/diegoami/borg-rs/actions/runs/51870677444/job/160366879162) |

R1 uses the official Rust donor listed above and frozen shadow
`562907ebe6c43066f2b6555041a443269f8e28c1`. Both Zoo jobs use dataset pin
`207efe2eddf6ea6fb6bf487dd87f08333222d502`.
They compare the `classes-18` pilot and the `classes-18-300k` suite. The pinned
v17 check uses 18 paired starts per suite and compares keys, messages, state,
effective configuration, and outcomes. Replay receipts report rule calls.
The replay artifacts expire after 90 days.
Conditional paths such as depth-99 home refresh and late casting-stat checks
also have targeted unit tests.

The [independent review](https://github.com/diegoami/borg-rs/pull/618#pullrequestreview-6513885104)
passed the milestone and confirmed that the weapon blows formula matches the C
oracle. Other adapter decisions include the impact flag write, class-skill
scaling, the recall-depth constant, and casting-stat indexing. The review
also identified gaps in direct unit coverage for casting-stat index zero,
curse writes before stat projection, and the final equipment slot. Hosted
replay checks cover curse/stat ordering and the scan window.

### R10.2 store eligibility

`store_buy_eligibility.rs` owns the ammunition and book restrictions,
black-market exceptions and gold tiers, scumming eligibility and purchase
history guard. `store_sell_eligibility.rs` owns the sale checks for shop
acceptance, identification, mana supply, artifacts and purchase history.
The adapters supply live observations, emit the buy-back note and record
the money-scum target.

The Track R checker pins the two C functions and the independent test
transcriptions. The Rust suite compares decisions and the order of engine
queries and tests trait reads, history and target writes through the same
adapter functions used in play. The full route must reach both rules in the
checker. The historical patched full suite also requires both call counts.

The native comparison uses `BORG_IMPL=rust harness/build.sh` in `build/rust`. The build records the profile reported by `angband --borg-profile`. The historical v16 harness build stages its original engine and data in `build/engines/patched-v16` and writes the binary to `build/rust-v16`. To replay v16, pass `BORG_IMPL=rust ANGBAND_BIN="$PWD/build/rust-v16/game/angband"` and use the binary’s bundled data. The pinned official build records its explicit profile from the vanilla CMake adapter. CI compares the effective configuration of each run, and the v17 stock file is byte-identical to the pinned Rust donor's configuration.

The launcher copies `harness/borg-patched-v17.txt` when a user has no `borg.txt`. Existing files are read in place. In old formulas, an unsuffixed weapon-brand name such as `wep brand cold` matches either strength once. Use `cold2` and `cold3` in strength-specific formulas.

The fixed suites and the paired Zoo runs require receipts for the typed scoring and observation paths changed in 0152–0154. The fixed suites additionally require device failure coverage. Typed unit tests check each strong brand's trait projection, overlapping speed effects and the repeat-cancellation response. The bleeding recall save checks the activation prefix in a replay. The warrior smoke run verifies the common repeat-cancellation path on a failed lock pick and checks the Escape, cancellation message and Space order. The sprint save, with strong-cold Ringil equipped, verifies the sprint, slow and expiry phases through engine input. The device replay covers activation failure and success with the v17 prefix. It does not force a device failure with more than one repetition remaining.

Full acceptance requires ordered gameplay and effects, targeted cases exercising the changed paths, the patched suites, wider Zoo replay and independent review on one exact candidate. [Roadmap](https://github.com/diegoami/borg-rs/issues/115)
