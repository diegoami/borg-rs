# patched-borg-c v16/v17 carries: the Rust port

This record covers the port brief for the verified C Borg fixes in
`docs/measurement/BORG-RS-CARRIES.md` of
[patched-borg-c](https://github.com/diegoami/patched-borg-c). The reference
is frozen at tag `4.2.6-impact-v17` (`e08c901ee5fe2eeab41be66efe1809450437fc1c`,
official base `57ec343`). The v16 window is `4.2.6-impact-v16` (`9a360134`,
official base `c14fa18b0`). The units are patches `0146`–`0154` of
`patches/series.json`.

The work is on branch `claude/fervent-faraday-2yw0q9`, started from main
`b2c42db` and merged with main after Track O2 (`53de917`). It includes the
engine import (below), so it is the full v17 carry, not a subset. It is **not**
an accepted milestone and has no tag yet: the tag goes on the merge commit
of PR #467 (`docs/LINEAGE.md`), by the owner.

## Owner decision: the C oracle target is changed

The brief says a change that makes the Rust Borg diverge from a pinned
pristine C Borg needs the owner's explicit change of target. This branch makes
four of the nine units change Borg behaviour (0151, 0152, 0153, 0154), so the
**vendored C Borg under `angband/src/borg/` was changed with the donor's own
patches** (`0151`–`0154`, applied unmodified), and `harness/borg.txt` was
updated with the 0153 trait names, to keep the C/Rust parity gate meaningful.

**On 2026-12-05 the owner answered "Accept the new C target, keep the
carries".** The C oracle with patches 0151–0154 is the target of this carry
and the Rust carries stay. This is the owner's decision on the target only:
the branch is not yet reviewed, not merged, and has no tag (a derived or
milestone tag still needs the owner's direction, CLAUDE.md). The pristine
baseline remains in git history: main at `b2c42db`, tag `4.2.6-impact-v10`,
and the stored oracles under `harness/reference/`, which were not refreshed
(they come from the v13R C build, see its README). No C Borg object is in the
Rust binary (`harness/check-no-c-borg.sh`).

## Engine import (official `c14fa18b0..57ec343de`)

The first state of this branch carried only the Borg fixes and left the engine
at `c14fa18b0`; the owner asked for the engine import too. It was done the way
v16R did it, from the official source rather than the donor's tree:

* The official diff `c14fa18b0..57ec343de` for `src/` and `lib/` without
  `src/borg` (20 commits, 34 files) applies to `angband/` unchanged. After it,
  `angband/lib` is identical to the donor's v17, and `angband/src` outside
  `src/borg` differs from it only in borg-rs's own fork files (replay and
  harness hooks, the cure-all fix, store, `z-rand` and the others in
  FORK-CORRECTIONS).
* `src/borg` follows the donor, not the official tree: the donor kept its
  patched Borg through the import and carries the official Borg commits as
  patches. Merging the donor's v16 to v17 changes file by file into borg-rs's
  `src/borg` leaves `borg-flow-kill.c` as the only file that was not already
  equal (the donor retired carry 0102 for the upstream text of `380ab30`;
  behaviour-neutral by the donor's own matrix) and `borg.txt`, where borg-rs
  keeps its removed-modes text. After that, `src/borg` equals the donor's v17
  except in borg-rs's local fork deltas.
* Rust: every changed engine header was compared as a token stream with
  comments stripped. The only code changes are the removed `chest_trap.code`
  field (mirrored in `headers/object_h.rs`; nothing in Rust reads that struct's
  fields), the removed `OPT_PAGE_BIRTH` (unused in Rust) and a moved typedef.
  Engine behaviour that changes: monster hit-point regeneration is rewritten
  with the same result and now also teaches the player the regeneration flag;
  the lore text for the frightened flag; the artifact activation message; the
  chest trap `code:` data lines are gone. Both Borgs link the same engine, so
  C/Rust parity is unaffected by construction and is re-measured below.
* **The vanilla pin stays at `c14fa18b0`.** `harness/vanilla/check.sh` builds
  the stock Borg and the vanilla Rust Borg against a pristine upstream checkout
  at `harness/vanilla/upstream-commit`. The stock Borg at `57ec343de` is not the
  one at `c14fa18b0`: it holds the official forms of 0151 to 0154 (including
  `2512255`'s move of the monster messages into the Word of Destruction
  handler, tracker #695), and the vanilla build, which keeps the pre-fix
  behaviours, would not match it. Moving the pin therefore means making the
  vanilla build reproduce that Borg, including the defect. That is a separate
  decision and is not made here.
* The stored oracles in `harness/reference/` are not refreshed (they come from
  the v13R C build); fresh C and Rust runs are compared, as for v16R.

## The units, in the brief's order

"Result" is what the Rust Borg had: **present** (the defect was there, now
fixed), **already correct** (carried before this work, shown by a scenario),
or **not applicable**. Nothing was found not applicable. Each scenario runs
the Borg's own decision code on recorded game facts (`test_state`, no engine
stubs for the decision); the "before" values come from the stock Borg, which
the `vanilla-angband` build keeps, or from the fix disabled, as noted.

| Unit | Official / source | Rust result | Scenario and values (after; before) |
| --- | --- | --- | --- |
| 0148 zero-HP attack score | [tracker #662](https://github.com/diegoami/neo-angband-tracker/issues/662), PR #681; consumer [#558](https://github.com/diegoami/patched-borg-c/issues/558) | already correct (v16R) | `attacks_on_a_monster_at_zero_hit_points_score`: missile of 5 at a 0 hp eye scores 4 (0); equal damage and hp 5 (10, counted a kill); 4 hp: 10 (10); 11 hp control 5 (5). Melee on the 0 hp eye acts (no attack); the 11 hp control acts in both. `a_dangerous_sleeper_is_left_…`: damage 5 at 5 hp is left alone in the carry (-999); the stock build is not observed there (its fixture monster has no danger, so it scores the kill bonus alone, 10). |
| 0147 tracked health | official [`53a2faa`](https://github.com/angband/angband/commit/53a2faa393850935de35be94076f63741494f55c); [tracker #662](https://github.com/diegoami/neo-angband-tracker/issues/662); consumer [#555](https://github.com/diegoami/patched-borg-c/issues/555) | already correct: borg-rs's C and Rust Borgs already use the official ten-segment estimate (the carry was retired upstream as byte-identical to `53a2faa`) | `tracked_health_matches_reference`, now including the C record's 1-of-12 case: power 1, injury 90 (power 0, injury 92). |
| 0149 kill table slots | [tracker #656](https://github.com/diegoami/neo-angband-tracker/issues/656); consumer [#557](https://github.com/diegoami/patched-borg-c/issues/557) | already correct (v16R) for the patched Borg; the stock build was not stock (see below) | `a_full_table_steals_inside_the_active_slots`: with the draw pinned at each end, slots 1 and 254 (2 and 255). |
| 0150 light map | [tracker #644](https://github.com/diegoami/neo-angband-tracker/issues/644), [#660](https://github.com/diegoami/neo-angband-tracker/pull/660), official [#6872](https://github.com/angband/angband/pull/6872); consumer [#561](https://github.com/diegoami/patched-borg-c/issues/561) | already correct (v16R) | `the_light_map_matches_the_engines`: floor grids that differ from the engine's personal light, torch/lantern/bright light: (0,0) each; stock (10,0), (20,6), (0,14) as (Borg only, engine only). `a_wall_keeps_the_grid_behind_it_dark`; `a_necromancers_unlight_keeps_its_radius` (9 grids at light 1, 1 at 0). |
| 0151 recall rest | official [`f514618`](https://github.com/angband/angband/commit/f5146180785e286e175eab3e2e897086b16bc06e) (diegoami); consumer [#576](https://github.com/diegoami/patched-borg-c/issues/576) | **present, ported** | `recall_wait_rests_only_when_not_poisoned_or_cut`: poisoned or cut, calm or fleeing, no cure: does not rest (rests); healthy rests (rests); with a cure in the pack it acts. Control `recall_wait_with_a_monster_beside_the_borg_does_not_rest`. Fail-before shown by disabling the fix: the poisoned calm case rested. |
| 0152 no-repeat device commands | official [`9e4fdff`](https://github.com/angband/angband/commit/9e4fdff22be2e803850bccc43e28460b743ff080) (Adam Goodman); consumer [#578](https://github.com/diegoami/patched-borg-c/issues/578) | **present, ported** | `device_commands_carry_a_repeat_count_of_one`: zap, use, aim and activate queue `0 1 Enter` first (5 keys; 2 before); the other item commands are unchanged. Also ported: the message parser and the failure-cancel path of the patch. |
| 0153 weapon brands | official [`d6649b9`](https://github.com/angband/angband/commit/d6649b9fcce5963d326c4383d57e783dcb32a604) (Adam Goodman); consumer [#580](https://github.com/diegoami/patched-borg-c/issues/580) | **present, ported** | `a_dagger_with_one_brand_holds_exactly_that_brand_trait` over the game's brand table: 11 of 11 right; before 10 of 10 branded cases misread (weak poison read as electricity, cold as fire, fire as cold, electricity as poison, acid as nothing, every strong brand as nothing), control right. `the_brand_table_is_the_games` ties the mapping to `brand.txt`. Also fixes C bug 48's `BI_RACID`. |
| 0154 haste handling | official [`2512255`](https://github.com/angband/angband/commit/25122558fc599061ec23787cfa28802039896b08) (Adam Goodman); "You " guard [tracker #647](https://github.com/diegoami/neo-angband-tracker/issues/647); relocation reported as [tracker #695](https://github.com/diegoami/neo-angband-tracker/issues/695); consumer [#582](https://github.com/diegoami/patched-borg-c/issues/582) | **present, ported; the relocation is not taken** | `speed_trait_follows_the_temporary_effect`: (speed during, speed after the end message, flag left set) for none, haste, sprint, terror, slow, stone skin. After: (110,110,no), (120,110,no), (120,110,no), (120,110,no), (100,110,no), (105,110,no). Stock: (110,110,no), (120,110,**yes**), (120,110,**yes**), (115,110,**yes**), (110,110,no), (110,110,no). Without the guard: haste stays 120 and slow stays 100 for good. `a_you_message_is_not_a_monsters_pain`. |
| 0146 backup ring prompt | [tracker #683](https://github.com/diegoami/neo-angband-tracker/issues/683); consumer [#553](https://github.com/diegoami/patched-borg-c/issues/553) | already correct (v16R) | `the_ring_choice_is_asked_only_with_both_ring_slots_full`: asked only with both slots full (stock: asked for any ring); a non-ring backup and the -1 sentinel never ask. |

Notes on how the units were ported:

* **Order and provenance.** C patches `0151`–`0154` were applied unmodified to
  `angband/src/borg/` and carried to the Rust Borg in the same commit. The
  commit messages name the C carry, the consumer issue, the source-tracker
  issue where the ledger has one and the official commit with its author.
  `0153` has **no** source-tracker issue (an earlier commit message wrongly
  named #662 for it; the ledger says "found by the consumer audit").
* **0154 and tracker #695.** The monster-message block was not moved into the
  Word of Destruction handler. The "You " guard on the pain messages is ported
  with the speed handling, so "You feel yourself slow down." and "speed up."
  reach the effect handlers. The Rust Borg also did not parse the sprint,
  terror, stone skin and slow messages; those were added after the haste pair
  as in the C patch. The new `TEMP_SPEED_EFFECTS` entry for "Your skin turns
  to stone." returns before the shield entry, as in C, so the shield flag is
  set by the trait sync (`TMD_STONESKIN`) rather than by that message.
* **Danger.** The pretended haste is `borg.fake.fast`; a sprint counts as
  already fast. The no-op `q <= 10` to `q < 10` in the danger floor is
  mirrored for text parity.
* **0152 sibling not carried.** `borg_attack_aux_wand_bolt_unknown` and
  `borg_attack_aux_rod_bolt_unknown` send the bare `a` and `z` in the C carry
  and in the official commit. The first Rust port put the repeat count on every
  aim and the full parity run caught 6 of 45 runs diverging at exactly that
  keypress; the Rust Borg now sends the bare keys there (`ZapUnknown`,
  `AimUnknown`). Those two attack paths still repeat a failed use. That is a
  sibling the carry does not cover, left as the carry has it.
* **Vanilla build.** The `vanilla-angband` build keeps the stock behaviour
  for every changed branch. Four branches carried earlier or added here were
  not stock and are now gated: 0149's slot draw, 0146's ring prompt, 0148's
  sleeping-monster check (`d < power` in the stock Borg, `d <= power` in the
  carry) and 0153's brand-table check at start-up (the stock Borg has none,
  and a failed check would stop the Borg). The 0148 vanilla scenario cannot
  observe the sleeper branch: the stock hit-chance formula gives the fixture
  monster no danger, so the branch is not entered there (review finding 1);
  that arm of the test was dropped rather than left to look like coverage.
  Since #498 (#496) the vanilla build also keeps the stock names of the five
  weak brand traits (`wep brand acid`, `elec`, `fire`, `cold`, `poison`), the
  names of the stock Borg's trait table; the stock `borg.txt`'s dynamic
  formulas use the first four. The five strong (x3)
  traits keep their v17R names, which no stock formula uses. If the vanilla
  pin moves, these five names follow the stock Borg's.
* **Brand-table check, C versus Rust.** The C oracle's start-up check loops to
  `BORG_BRAND_MAX` whatever `z_info->brand_max` is and prints a note per
  constant; the Rust check clamps to the smaller table and prints one generic
  note. This is deliberate and safer, but a difference between the two roles
  in that failure mode.
* **Brand valuations are inconsistent in the donor, and kept.** `borg-power.c`
  values fire2/cold2/pois2 at 4/4/6 and the x3 brands at 5/6/5/5/7, while
  `borg-trait-swap.c` values the same traits at 3/3/3 and 5/6/4/4/4. Both roles
  agree, so parity is unaffected; the Rust Borg now has the same inconsistency.
* **Native spatial checker.** `harness/native-checker` was only kept compiling
  (`BI_WB_*` renamed to `BI_WB_*2` in `native_spatial.c` and `spatial.rs`). Its
  fixture never sets the five x3 brand traits, so the strong-brand path has no
  native C/Rust differential coverage, and no workflow runs the checker. The
  strong brands are covered by the decision-level unit test; whether any
  full or options run carries a strong-branded weapon was not checked.
* **Fixture drift (not changed).** `harness/adoption/*/fixtures/*/borg.txt`
  still use the old brand trait names; those fixtures are historical and were
  not rewritten. The town-record schema stays at 11; the new brand traits
  occupy IDs 270–274 (`borg_town_traits.rs`).

## Per-mode configuration

The Rust Borg retired the munchkin and Lunal modes (borg-rs#60), so it has one
profile, the unrestricted or normal-only one, and a Rust scenario cannot be
run per mode. The C oracle still has the modes and none of the changed code
is gated by one except as follows. In the C Borg the sleeping-monster check
of 0148, `d <= kill->power`, also has `!borg.munchkin_mode`: a munchkin-only
configuration cannot reach that changed branch, and the Rust Borg, with no
munchkin mode, always can. Every other changed branch (0146, 0147, 0149,
0150, 0151, 0152, 0153, 0154) has no mode gate and is reachable in the
unrestricted, munchkin/Lunal-only and normal-only configurations alike; the
Rust scenarios exercise the one profile Rust has.

## Validation

* Unit tests: 381 passed, 4 ignored, in the default build and the
  `--features vanilla-angband` build (`cargo test --release --lib`; the debug
  profile does not link the engine-free stubs for the new tests).
* C/Rust parity at the imported engine, same checkout for both roles,
  `harness/suite.sh` and `harness/diff`: smoke 3/3, full 45/45 and options 24/24
  identical on keys, messages and state, at Rust source `9db759de719a9e31` and C
  source `73ba660f9042ccd7`. The earlier runs (before and after merging main,
  on the old engine) are kept in the
  [validation receipt](../../validation/2026-12-05-c-v17r/README.md).
* CI on the head: all five jobs pass, `vanilla-parity` included, against the
  unchanged vanilla pin.
* Track O: the gate of `.github/workflows/track-o.yml` passes locally (ratchet,
  kitcheck, mutlist, reflist, modules, test_tables, unit tests). The workflow
  only triggers on `feature/track-o*` branches, so PR CI does not run it. The
  first state of this branch failed the ratchet (a direct `borg_keypress` in
  `generate_keypress`); the clearing of the "Cancelled" message is now a
  `Command::ClearMessage` for the executor.

## Not claimed

These are decision-level scenarios. Survival, depth and per-mode play effect
are not measured. The native C fixtures of the donor (`tools/verify-*.py`) were
not run here; the Rust values above are Rust-side observations, chosen to
show the same decisions as the C record, not the C record's numbers. The
0152 failure-cancel path, the "Cancelled" and the knocked-out/amnesia message
changes are ported from the patch but have no scenario of their own; the
parity suites exercise them as far as the harness reaches them. The Rust
build with X11 and recording enabled, and the Windows and SDL2 frontends, were
not built here.
