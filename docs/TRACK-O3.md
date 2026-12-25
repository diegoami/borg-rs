# Track O3: decision functions off `&mut BorgState`

The [O3 milestone](https://github.com/diegoami/borg-rs/milestone/18) is
closed. [#601](https://github.com/diegoami/borg-rs/pull/601) promoted the
grouped follow-ups, and [#603](https://github.com/diegoami/borg-rs/pull/603)
completed the review follow-ups. At `f62c1496` on `main`, the ratchet counts
340 mutable-state functions after exceptions, and the generated inventory
counts 247 mutable decision functions out of 441 raw mutable functions.
The [Track O4 proposal](TRACK-O4.md) starts from that snapshot.

Track O3 continues [Track O2](TRACK-O2.md), promoted to `main` by
[#533](https://github.com/diegoami/borg-rs/pull/533). It takes the first item of
[TRACK-O-ARCHITECTURE.md](TRACK-O-ARCHITECTURE.md) §6, *What is not finished*:
many functions still decide and act in one step on `&mut BorgState`. Epic:
[#535](https://github.com/diegoami/borg-rs/issues/535). Owner direction
(2026-12-16): open Track O3, start with the flow scratch.

## Donor, branch and rules

| Item | Value |
| --- | --- |
| Donor | Unchanged from Track O2: `main` at `efb6a2d0c8d7839aada9dac740f1ae3fb820bae5` (`harness/track-o/check.py`, `DONOR`). Every Track O2 change played identically to it, so Track O3 starts from a tree that plays as the donor. |
| Integration branch | `feature/track-o3`, created from `main` at `7a64e0aaaad22fb444564ad0565fa4185c671eb9` (the promotion #533) |
| Task branches | `task/track-o3-<step>-<short-name>`, from `feature/track-o3`, merged back by pull request when the gate and the ratchet pass |
| Label and milestone | `track:O`, "Track O3" |
| Promotion | A review pull request `feature/track-o3` → `main` after each step; the owner names the reviewer and approves each merge into `main` |

Track O's rules apply unchanged: the Borg plays exactly as the donor on every
gate lane (vanilla and patched), and the ratchet's measures may only fall.
`fn_ref_state` may rise by as much as `fn_mut_state` falls in the same change
(`TRADES` in `ratchet.py`): a function that stops writing moves from one to the
other. Track R stays separate.

## Where it starts

`docs/track-o/mut-functions.md` at `7a64e0aa` lists 614 functions that take
`&mut BorgState`, 418 of them decision functions. Of those 418:

- 225 write nothing themselves: they take `&mut` because a function they call
  does;
- the others write flow scratch (the temporary grid list, the know/icky
  danger caches, the latest flow map), goals (68 functions), Borg and think
  flags (about 60), and records (kills, takes, cave marks, store and home);
- about 175 also call update-phase code (`borg_notice`, `borg_power`, the kill
  updates, `borg_react`) or queue keys directly (`borg_queue_direction`).

## Steps

Estimates come from a fixed point over the record's call graph (the record
resolves a call by name, so they are approximate).

| Step | What | Decision functions off `&mut` (cumulative, estimate) |
| --- | --- | --- |
| [O17](https://github.com/diegoami/borg-rs/issues/536) | **Flow scratch.** The flow code's work buffers move to a work object passed beside `&BorgState`. | ~56 |
| [O18](https://github.com/diegoami/borg-rs/issues/537) | **Goals and flow commits** return `Change`s. | ~114 |
| [O19](https://github.com/diegoami/borg-rs/issues/538) | **Borg and think flags** return `Change`s. | ~152 |
| [O20](https://github.com/diegoami/borg-rs/issues/539) | **The remaining direct writes**, where deferring them keeps play and the message order. | ~243 |
| [O21](https://github.com/diegoami/borg-rs/issues/540) | **Update calls and key queueing inside decisions**, case by case. | the rest, where play allows |

A function whose write is read back later in the same function, or whose
deferral would change the order of the game's messages, stays `&mut` with a
reason, as in O11 and O13b.

## O17: the flow's work

**What moved.** The flow globals that are work, not belief, left `FlowState`
and `DangerState` for a `FlowWork` (`borg_flow.rs`), held in `st.work`:

- the danger caches `data_know` and `data_icky`, and the wipe request
  (`borg_danger_wipe`, until now `st.danger.wipe`);
- the latest flow map and the queue's first entry;
- the temporary grid list (`temp_n`, `temp_x`, `temp_y`).

The committed flow (`data_flow`), the constant map (`data_hard`) and the step
and door tracks stay in `st.flow`: they are what the Borg follows and
remembers.

**How it is passed.** A function that builds a flow takes `&BorgState` and
`&mut FlowWork`. A caller that holds `&mut BorgState` lends the work with
`with_work(st, |st, w| ...)`, which takes it out of the state for the call and
puts it back. While it is lent, `st.work` is empty and any read of it panics,
so a function cannot see a stale copy. Code inside a loan holds only
`&BorgState`, so it cannot reach a function that reads the work through the
state mutably. The update phase, the kill and take records and the attack code
that reads the target list reach the work through `st.work.get()` and
`get_mut()`.

**What changed shape.**
- The flow builders: `borg_flow_clear` (on `&FlowState`), `borg_flow_enqueue_grid`,
  `borg_flow_spread`, `borg_flow_reverse`, `borg_flow_cost_stair`,
  `borg_flow_far_from_stairs(_dist)`, the stair and temp-list enqueues, the
  dark flows' region scan, analysis and borders, and the take and scum
  selections.
- The flow decisions whose only write before their commit is the work are
  split into a map and a commit: `borg_flow_dark_1` to `_5`, `borg_flow_kill`,
  `dig_to_direct`, `borg_flow_recover`, `borg_flow_vein`, `borg_flow_vault`,
  `borg_flow_stair_both` and `borg_flow_stair_less`. `NAME_map(st, w, ...)`
  returns `Option<FlowMap>` (`None` where the donor returned false before its
  commit), and `NAME` commits it and steps, as before. Order is unchanged:
  nothing happens between the map and the commit. PR #585 later moved the
  method 3 and 5 wrappers into `borg_flow_dark`, where the standalone
  checks can defer their final commit.
- Left as they were, because they write other state before their commit (O18
  to O20): `borg_flow_glyph`, `borg_flow_kill_aim`, `dig_to`,
  `borg_flow_kill_corridor`, `borg_flow_spastic`, `borg_flow_light`,
  `borg_flow_stair_more` (it asks `borg_prepared_c` and the trip's sale hold),
  `borg_flow_shop_entry` (it returns early with success).

**Not moved: the targeting state.** `successful_target` and `target_closest`
were listed under O17 in #536, but they are not scratch. An attack sets
`successful_target` after it fires, the game's messages update it, and later
turns read it: it is an action's record. It goes with the records in O19/O20.

**Result.** `fn_mut_state` 473 → 453. `fn_ref_state` 221 → 236: the functions
that stopped writing the state trade from one measure to the other (`TRADES`),
and the 12 new map functions are named exceptions (`*_map` in the four flow
files), because they are new functions, not functions that stopped writing.
Decision functions in `mut-functions.md`: 418 → 398 (614 → 594 raw). The
module records list the flow work as `st.work` (`modules.py`: a `&mut
FlowWork` parameter or a `with_work` loan).

## O18: an action's goal change is a record

**What the step found.** Most goal writes in decision code are not a
decision's result returned at its end. They follow an action: the donor queued
the keys of an item use, then cleared the shop goals (`borg_goal.shop =
borg_goal.ware = borg_goal.item = -1`), and a retreat step aimed the goal at
the next grid and forgot the flow. Those are an action's records, so O18 uses
O13b's mechanism instead of returning a `Decision` from every caller:

- `Record::Goal(GoalChange)` (`borg_execute.rs`) hands the change to the
  executor with the action's keys. The executor writes it after the check,
  with the other records (`apply_records`), or before the keys are queued
  (`apply_commands`).
- `GoalChange` gains `ClearShop`, `AimX` and `AimY`.
- `Run::ReadsDraws` is a reading check that draws from the generator, for the
  twitch check.

**What changed shape.**
- The leaves: `borg_quaff_potion`, `borg_read_scroll`, `borg_eat`,
  `borg_refuel_lantern`, `retreat`, `back_away` and `borg_twitchy` record the
  goal change after their action and take `&BorgState`. The twitch loop keeps
  the grid it tries in a local and records it with the step. Retreat and
  back-away print the grid they aim at from that local, as the donor printed it
  from the goal.
- `borg_quaff_unknown`, `borg_read_unknown` and `borg_eat_unknown` record the
  goal change too. At this step they still set `trying_unknown`, so they
  stayed `&mut`; O19 made that a record and they now only read
  (`borg_eat_unknown` takes the parts it reads).
- The functions that took `&mut` only to call those: the buffs and resists
  (`borg_defend_aux_*`, `borg_perma_aux*`, `borg_perma_spell`), decursing,
  enchanting, recharging, `borg_use_things`, `borg_test_stuff`,
  `borg_eat_food_any`, `borg_consume`, `borg_recall`, `borg_teleport_off_level`,
  `borg_maintain_light`, `borg_wear_recharge`. Also 10 dungeon checks, which
  move from `Run::Plain` to `Run::Reads` (`dungeon_twitchy` to
  `Run::ReadsDraws`).
- The functions were found by flipping each decision function to `&BorgState`
  and keeping those the compiler accepts (a fixed point).

**Why play is unchanged.** Between the donor's write and the end of the check,
nothing reads the goal. Each leaf's write was its last statement before it
returned true. A scan of every call site of the converted leaves found none
that reads the goal after a successful action before it returns. The gate
checks it.

**Not done here.**
- Goal writes that are a decision's result, not an action's record (the
  caution's flee and leave goals, the store think's shop goals, the flow
  commits, the kill and take goals). They sit in functions that also write
  other state, and the flow commit is followed by a step that reads the goal
  it set (`borg_flow_old` compares `goal.type`). They move with O19 to O21.
- `clear_goal_after_move` and the message parser's goal writes are
  update-phase code.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 453 | 418 |
| `fn_ref_state` | 236 | 271 |
| Decision functions in `mut-functions.md` | 398 | 353 |
| Raw `&mut` functions | 594 | 549 |

The 10 dungeon checks that now read were excepted from `fn_mut_state` (O2's
`dungeon_*` rule), so their move does not lower it. They are named
`fn_ref_state` exceptions.

## O19: the flags an action sets are records

**What moved.** O19 uses O18's mechanism for the Borg's flags. Where the donor
set a flag next to an action, the decision now hands the flag to the executor
as a `Record` (`borg_execute.rs`), and the executor writes it after the check:

| Record | The donor's write | Where |
| --- | --- | --- |
| `TryingUnknown` | `borg.trying_unknown = true` | quaffing, reading, eating or using an unknown item |
| `Bounce` | `borg.antibounce_count++` (an `int16_t`) | wearing, taking off, dumping the quiver (one `Decides` check in `borg_think.rs` still counts it through O11's `Change::CountBounce`, the same increment; a new path should use this record) |
| `NeedsNewSea` | `borg_needs_new_sea = true` | door creation, earthquake, destruction, teleport level |
| `NearBreeder` | `borg.near.breeder = true` | door creation |
| `TrackGlyph(loc)` | the new glyph in `track_glyph` | a glyph of warding (the decision checks room and notes it, as before) |
| `LastQuaff(turn)` | `when_last_quaff = turn` | `borg_quaff_crit` |
| `ShiftedPanel(turn)`, `PanelFound` | `borg.when_shift_panel`, `borg.need_shift_panel = false` | the panel shifts |
| `NoRestPrep` (O13b's) | `borg.no_rest_prep` | Bless and Speed |

**Bless and Speed.** O13b excepted Bless and Speed because the donor sets
`no_rest_prep` before it tries the blessings, so the write does not follow an
action. Its reason noted that a record would apply at the same point (after
the check), so O19 records it and removes the two `action_records`
exceptions.

**What changed shape.** The defenses that write only those flags take
`&BorgState`:
- `borg_defend_aux_bless`, `_speed`, `_glyph`, `_create_door`, `_earthquake`,
  `_destruction`, `_teleportlevel` and `borg_defend_panel_shift`;
- the unknown-item uses, `borg_quaff_crit` and `borg_dump_quiver`;
- `buy_time_for_recall`, and the check `dungeon_dump_quiver` (`Run::Reads`).

`borg_eat_unknown` and `shift_as_precaution` now take only the parts they read
(the item list, the note log, the command log and the clock).

**Why play is unchanged.** Every reader of these flags runs in a later check or
a later think:
- the sea and glyph flows;
- `dungeon_clear_trying_unknown`;
- the anti-bounce checks;
- the panel shift's own test;
- the rest checks.

After a defense acts, `borg_defend` returns at once. After an item use acts,
its caller returns. The gate checks it.

**Not done here.** These flag writes sit in functions that also write other
state, or are a decision's result. They move with O20:
- the caution's escapes and stairs (`borg.escapes`, `stair_more`/`stair_less`);
- the store's `in_shop`;
- `ready_morgoth`;
- `borg.time` marks and `think.*`;
- the remaining writes of O19's own flags, in decisions O19 did not
  convert (#551 re-review, R2):

  | write | where (Rust) | the donor |
  | --- | --- | --- |
  | `trying_unknown = true` (the unknown wand, the unknown rod) | `borg_fight_attack/borg_fight_attack_device.rs:228`, `:235` (records since O20) | `borg-fight-attack.c:2964`, `:3039` |
  | `antibounce_count++` | `borg_store_buy.rs:755` (`purchase_done`, `:748`) | `borg-store-buy.c:1202` |
  | `antibounce_count++` | `borg_store_sell.rs:1225` | `borg-store-sell.c:1145` |
  | `needs_new_sea = true` | `borg_flow_glyph.rs:131` | `borg-flow-glyph.c:99` |
  | `near.breeder = true` | `borg_think_dungeon/borg_think_dungeon_brave.rs:284` | `borg-think-dungeon.c:1210` |

  (Lines at O19's head, `3552edb1`.)

  The `TryingUnknown` row above covers the item uses only; the attack's
  unknown wand and rod are among these.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 418 | 400 |
| `fn_ref_state` | 271 | 287 |
| Decision functions in `mut-functions.md` | 353 | 334 |
| Raw `&mut` functions | 549 | 530 |

`dungeon_dump_quiver` is a named `fn_ref_state` exception, as O18's checks are.

## O20a: the fight's writes are records

**What moved.** The attack and defence performs repeat their score (the
donor's second pass), then act. The score's write-back
(`FightScratch::end_performing`) and the performs' own flags now go to the
executor as records (`borg_execute.rs`), written after the check:

| Record | The donor's write | Where |
| --- | --- | --- |
| `FightTargets { successful, closest }` | `successful_target`, `target_closest` written back after the repeated score | `end_performing` |
| `SuccessfulTarget(n)` | `successful_target = -1` (or `-2` for missiles) | every perform that aims |
| `TempList(list)` | the target list left in `borg_temp_*` | the Teleport Other defences (and their reset) |
| `Goal(Waiting(on))`, `Goal(Aim(g))` | `goal.waiting`, `goal.g = g` | `end_performing`; the rest attack waits for a monster |
| `Goal(AimX)`, `Goal(AimY)` | `goal.g` set to the grid attacked | the melee and class attacks |
| `TargetLoc(t)` | `borg_target_loc = t` | `borg_target` |
| `TryingUnknown` | `borg.trying_unknown = true` | the unknown wand and rod (re-review R2) |

**What reads them before the executor.** Nothing in the check, except in
two places, which now carry the value instead of reading it back:
- the melee and class attacks aim the goal and read it back
  (`goal.g`) to name the monster and pick the direction; they keep the grid
  in a local, as O18's retreat does;
- the Teleport Other defences log the spell's path from
  `borg_target_loc` right after targeting. `end_performing` returns the
  last location it targeted, and `borg_log_spellpath` takes it (falling
  back to the recorded location when the repeated score targeted nothing).

The performs read nothing else of these fields after `end_performing`:
the item and spell uses they call (`borg_spell`, `borg_aim_wand`,
`borg_zap_rod`, `borg_activate_item`, ...) do not read the goal, the
targets or the target list. The fields' other readers are the message
parser (the next turn), the flows (later checks) and the scores of the
next fight.

**What changed shape.** `borg_target`, `end_performing`, 20 attack
performs (`borg_attack_aux_*`: rest, thrust, launch, object, the spell,
staff and dispels, the rod, wand, ring, dragon, activation and unknown
bolts, crush, trance, vampire strike, whirlwind, leap into battle, maim
foe, Holcolleth), the two Teleport Other defences, the Morgoth light
defence and `borg_dimension_door` take `&BorgState` (26 functions).

**Not done here.**
- `end_scoring` stays immediate: `borg_attack` and `borg_defend` score,
  write back, then perform, and the perform's repeated score reads the
  written-back `successful_target`. A record would apply after the
  perform.
- `borg_attack_aux_spell_bolt_reserve_score` raises the mana on the live
  state to score (a named exception since O3), so it and its perform stay
  `&mut`; `attack_perform` stays `&mut` because its best-of move scores
  and writes back (`end_scoring`) before it performs.
- The other direct writes of #539 (the store, the caution, the light and
  detection marks, the flow commits) are O20's next slices; the store's
  anti-bounce counts, the glyph flow's `needs_new_sea` and the breeder flag
  sit in functions that write other state too.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 400 | 374 |
| `fn_ref_state` | 287 | 313 |
| Decision functions in `mut-functions.md` | 334 | 308 |
| Raw `&mut` functions | 530 | 504 |

## O20b: a purchase's and a sale's bookkeeping are records

**What moved.** A purchase or sale in a store, and money scumming in town,
end with bookkeeping the donor wrote right after it queued the keys. They
are records now:

| Record | The donor's write | Where |
| --- | --- | --- |
| `Bought(Deal)`, `Sold(Deal)` | the item's `pval`, `tval`, `sval` and the shop in `bought_item_*` / `sold_item_*` (the list wraps at 9) | `buy_selected`, `sell_selected` |
| `Goal(ClearShop)` | `goal.shop = goal.ware = goal.item = -1` | `purchase_done`, `sell_selected` |
| `Bounce` | `antibounce_count++` | the same (the store writes of re-review R2) |
| `InShop(false)` | `borg.in_shop = false` | the same, and `borg_money_scum` |
| `MoneyScumOff` | `BORG_MONEY_SCUM_AMOUNT = 0` after a dear purchase | `reset_money_scum` |
| `BounceSet(1)`, `LevelClock(1)`, `Goal(Aim(g))` | `antibounce_count = 1`, `time.level = 1`, the twitch's grid | `borg_money_scum` |

**What reads them before the executor.** Nothing in the check: a purchase
or sale returns `true` at once, and the store think returns with it. The
one path that returns `false` after writing (a ware that vanished,
`purchase_done` on the paranoid path) ends the store think's check too, so
the next check reads the goal after the executor. The money-scum note
printed the amount it had just set; it prints 0, the value it set.

The live town planner confirms a purchase between checks, when it settles
the last action (`confirm_purchase`, `borg_town_live.rs`). That path still
writes directly, so nothing it writes waits for a check's end.

**What changed shape.** `buy_selected`, `sell_selected`,
`borg_think_shop_buy`, `borg_think_shop_sell`, `take_selected_for_sale`,
`sell_one_selected`, `borg_money_scum`, `purchase_done`,
`remember_purchase` and `reset_money_scum` no longer take
`&mut BorgState`. The four helpers take only the parts they use: the
command log, the note log, the settings.

**Not done here.** The store think (`borg_think_store`) and the town
planner's executor still write other state (`in_shop` on entry, the
planner's pending actions). The glyph flow's `needs_new_sea` and the
breeder flag remain direct writes in functions that write other state.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 374 | 364 |
| `fn_ref_state` | 313 | 320 |
| Decision functions in `mut-functions.md` | 308 | 299 |
| Raw `&mut` functions | 504 | 494 |

## O20c: a banishment's forgotten monsters are records

*Partly reverted.* This section describes O20c as #558 left it. Since the
#564 review (#565), Banish Evil forgets each booted monster at once again,
in `boot_evil`, and it and the defence dispatcher take `&mut BorgState`;
the `forgotten` list below is gone. The other four removals are as
described. See the correction further down and "The #564 review's fixes".

**What moved.** Mass genocide, genocide, the genocide of nasties, banish
evil and the Morgoth banishment forget the monsters they remove
(`borg_delete_kill`). The forgetting writes the kill records, the grid,
the goal, the multiplier clock and the danger wipe; it is a record now
(`Record::ForgetKill(i)`), and the nasties' count is too
(`Record::NastiesBanished(b)`).

`borg_delete_kill` notes "# Forgetting a monster ..." and that note
reaches the game's message log, which the gate compares. O13b kept these
performs `&mut` for that reason. The note is now split from the
forgetting: the decision writes the note at the call
(`forget_after_check`: `note_forgetting`, then the record), and the
executor forgets without a note (`forget_kill`). The notes keep the
donor's order; `borg_delete_kill` itself is the note and `forget_kill`, as
before, for the update code.

**What reads them before the executor (as #558 left it).** In the genocides and the Morgoth
banishment, nothing: the monsters are forgotten after the cast, and the
perform, `borg_defend`, and its callers (`borg_caution`, the brave think)
return at once. Banish evil forgets each booted monster before it notes the
next one and before it casts. Its next note reads the grid the forgetting
cleared and the danger of the kill there. The perform keeps the monsters it
booted (`forgotten`); `banish_note` reads a booted monster's grid as empty,
and a booted kill's danger as 0, which is what the donor's blank record
gave (`borg_danger_one_kill` returns 0 for a blank kill before it reads
anything else). The cast reads neither.

**Corrected after the #564 review: Banish Evil forgets at once again.** The
paragraph above missed one read. The danger a note reports also reads the
monsters on the grids around the next monster: a fast monster can move
one grid and then attack, but not into a grid another monster holds. In a
corridor, a monster booted earlier but still recorded blocks the only grid
from which the next one reaches the Borg, so the note's danger differs
from the donor's (the reviewer measured 0 against 4), and so does
`messages.log`. Banish Evil and the defence dispatcher are `&mut` again,
with the donor's immediate `borg_delete_kill` and named exceptions; the
other four removals forget after the cast and keep their records. A test
(`banish_evil_forgets_a_booted_monster_before_the_next_note`) shows the
dependency.

**What changed shape (as #558 left it).** The five performs and
`borg_calculate_defense_effectiveness` take `&BorgState`. The three
`action_records` exceptions for them are removed. `forget_kill` takes the
parts it writes. `borg_defend` stays `&mut`: its scoring writes back
(`end_scoring`), and its Resistance refresh writes and reads the attack
flag around a danger check.

**What stays, and why.** After O20c, the compiler names what blocks each
decision function still on `&mut BorgState` (every one flipped to
`&BorgState` at once, `cargo check`). The groups:

| Group | Examples | Why it stays (for now) |
| --- | --- | --- |
| Update calls inside a decision | `borg_notice`, `kit.notice`, `borg_power`, `borg_update`, `borg_react`, the store trials' `finish`/`end`, `borg_notice_store` | O21: the decision reads what the update wrote |
| Key queueing and engine calls | `borg_queue_direction`, `engine::msg`, `borg_flush`, `screen.redraw`, `flush_notes` | O21 |
| Written, then read in the same check | the caution's leaving and fleeing goals and `stair_less`/`stair_more`; the escape's pretended full mana for its last casts; the kill flow's `digging`, read by the flow spread; `ready_morgoth`, which the preparedness checks reset and the caution reads after them | read back, as O11 and O13b allow |
| Flow commits | `flow_commit`, `borg_flow_old`, `with_work` | the commit is read by the step taken in the same call |
| Store and home copies | `ware_mut`, `home_ware`, `restore_ware`, `slot` | the store trials change the copies and read them back |
| Records the update code also keeps | `borg_delete_take` (walked onto), `borg_count_death`, `borg_near_monster_type` | shared with the update path; next slice if the order allows |

**Result (as #558 left it).**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 364 | 358 |
| `fn_ref_state` | 320 | 326 |
| Decision functions in `mut-functions.md` | 299 | 293 |
| Raw `&mut` functions | 494 | 488 |

## O21a: a step's writes and its queued direction

**What moved.** `borg_queue_direction` remembered the direction the game
would ask for after a command, and that it is expected. It is a record now
(`Record::QueueDirection`), written with the command's keys. Nothing reads
it before the game asks: the prompt catcher reads it while the keys play,
after the executor wrote it. `borg_flush` applies the pending commands
before it forgets the direction, so a flush in the same check forgets it
as the donor's did.

With that, a flow's step (`borg_play_step`) and its parts
(`close_breeder_door`, `step_take`, `step_closed_door`) record what they
change:

| Record | The donor's write | Where |
| --- | --- | --- |
| `QueueDirection(dir)` | `borg_queued_direction`, `borg_confirm_target` | disarm, open, close, the bolt at oneself |
| `Goal(Aim(g))`, `Goal(Less(false))` | `goal.g` when closing a breeder door; `goal.less` on the up stair | `close_breeder_door`, `borg_play_step` |
| `TrackDoor(g)` | a closed breeder door joins `track_door` (the decision checks it is new and there is room, and notes it) | `close_breeder_door` |
| `Orbed(t)` | `take->orbed = true` for the object and those in the blast | `step_take` |
| `TrapGone(g)` | `ag->trap = false` after a disarm or Disable Traps | `borg_play_step` |
| `VeinsForgotten`, `ClosedDoorsForgotten` | `track_vein.num = 0`, `track_closed.num = 0` | digging and melting; opening a door |
| `AlterUsed`, `NoAlterUsed` | `need_alter = false`, `no_alter = false` | the alter and walk commands |
| `InShop(false)` | `borg.in_shop = false` | a plain step |

**What the step returns.** A step that is not taken leaves the check going
on, and three of its writes are read again: in the same check,
`borg_flow_old` reads the goal's kind for its anti-summon mark and the
brave check reads the object list (`take_select`); in a later check of the
same think, the twitchy flow (`borg_twitchy`) starts from the goal's grid,
which a record would also have served (#559 review, N1). So the step
returns them (`Step`: the grid it aimed at, whether it forgot the goal, the
object to forget), and `borg_flow_old`, still `&mut`, writes them as soon
as the step returns, taken or not, in the donor's order. The object's
forgetting notes what it forgets, so it stays where the donor's was in
the message log; the ratchet's `action_records` exception moves from
`step_take` to `borg_flow_old`. The Disable Traps activation targeted the
goal's grid just aimed at; it targets that grid directly.

A taken step returns true through `borg_flow_old` and every caller of it
returns at once, so its records are written before the next check.

**What changed shape.** `borg_play_step`, `close_breeder_door`,
`step_take`, `step_closed_door` and `borg_queue_direction` no longer take
`&mut BorgState`. `borg_flow_old` stays `&mut`: it writes what the step
returns and forgets the goal when no step is taken.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 358 | 353 |
| `fn_ref_state` | 326 | 330 |
| Decision functions in `mut-functions.md` | 293 | 289 |
| Raw `&mut` functions | 488 | 483 |

## O21b: a continued flow records its step

**What moved.** Fourteen checks of the dungeon think only continue the flow
they committed earlier and end (`dungeon_continue_*`: take, kill, vault,
misc, dark, xtra, bore, digging, recover). They called `borg_flow_old`,
which takes a step down the flow and, when no step is taken, marks the
anti-summon spot and cancels the goal, all at once. They call
`flow_continue` now, which records all of it, in the donor's order:

| Record | The donor's write |
| --- | --- |
| `Goal(Aim(g))`, `Goal(Forget)` | the step's aim and a forgotten goal (`Step`), and the cancelled goal |
| `ForgetTake(i)` | `borg_delete_take` after its note, which is written at the call |
| `Antisummon(t)` | `borg.time.antisummon = borg_t` on the anti-summon grid |
| the step's own records (O21a) | the door track, the trap, `in_shop`, ... |

`borg_flow_old` and `flow_continue` share their decision
(`continue_flow`, on `&BorgState`): which step to take, and, when none is
taken, whether the Borg stands on the grid it dug to, with the goal's kind
as the step left it (a forgotten object wipes a take goal, and a step that
cannot dig forgets the goal). `borg_flow_old` stays `&mut` and applies the
decision at once, for the callers that go on in the same check: the
brave check reads the object list after a failed flow (#559 review), and
a flow commits and steps in one call.

`borg_delete_take` is split like `borg_delete_kill` (O20c): its note
(`note_forgetting_take`) and the forgetting (`forget_take`, which takes the
grid, the object list and the Borg).

**What reads them before the executor.** Nothing: each of the fourteen
checks returns what `flow_continue` returns, and the table writes the
records before the next check (`Run::call`). The checks are
`Run::ReadsDraws` now. A test (`a_continued_flow_records_what_borg_flow_old_writes`)
runs both forms on the same state and compares the answer, the goal's kind
and grid, the anti-summon time, `in_shop`, the object list, the Borg's notes
and the commands after the executor, for five cases: another flow's goal;
no step at all on the anti-summon grid (the mark is set); a step into a
wall the Borg cannot dig, on that grid (the step forgets the goal, so the
mark is not set); a step onto the floor; and a step onto an object (both
notes in order, the take goal wiped, the object forgotten). The cases
follow the #560 review (S1, N2); the wall case fails if the goal's kind is
read before the step.

**Review nits of #559.** The `Step` comment, this file's O21a section and
the architecture document now say which reads are in the same check (the
goal's kind, the object list) and which in a later one (the goal's grid,
read by `borg_twitchy`); the `Step` field no longer names a
`borg_goal_forget` that does not exist.

**Result.** The fourteen checks were already excepted from `fn_mut_state`
as a think's checks, so it stays at 353; they and the two new functions
are named `fn_ref_state` exceptions (330, 39 excepted).

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 353 | 353 |
| `fn_ref_state` (after exceptions) | 330 | 330 |
| Decision functions in `mut-functions.md` | 289 | 275 |
| Raw `&mut` functions | 483 | 469 |

## O21c: a light or detection records its self-message

**What moved.** A room illumination or a detection queues a "SELF:"
message (`borg_react`) so that the update phase reacts to it on the next
turn, when the game has shown whether it worked. A light, darkness, wizard
light or detection stamps the time it was used (darkness and wizard light
only stamp), and a wall detection trusts the game's map again. All of it
is recorded now (#561 review):

| Record | The donor's write |
| --- | --- |
| `SelfMessage(text)` | `borg_react`'s queue (`borg_msg_*`) |
| `Stamp(which, t)` | `borg.time.call_light`, `wizard_light`, `detect_traps`, `detect_doors`, `detect_walls`, `detect_evil`, `detect_obj` |
| `MapTrusted` | `BORG_IGNORE_MAP` cleared on every grid after a wall detection |

`react_after_check` is `borg_react` for a decision: it writes the notes
("# Ignoring messages.", the verbose "> Reacting Msg (...)") at the call,
and checks the queue's room at the call: a queue with no free entry notes
"too many messages", one without the bytes for the text notes "too much
messages", where `borg_react` did, and no self-message is recorded; the
action's stamps and, for a wall detection, the map's trust are still
recorded. Nothing pushes a message
between the decision and the executor: the game's messages are read in the
update phase. `borg_react` itself stays for the message parser.

**What reads them before the executor.** Nothing: every light and
detection returns true at once, and its callers return too
(`dungeon_check_light`, the brave check's door search, the rest in
`borg_recover`). The stamps are read only by the next decision's timers.

**What changed shape.** `borg_check_light`, `borg_check_light_only`,
`borg_check_dark_only`, `check_light_for_doors` and the check
`dungeon_check_light` (`Run::Reads` now) take `&BorgState`.
`borg_think_dungeon_light` records its light and darkness the same way,
and stays `&mut` (it wears equipment and flows). A test
(`a_decisions_self_message_is_queued_after_the_check`) checks the message
and the stamp are written by the executor, and that a full queue notes at
the call and queues nothing.

**Result.**

| Measure | Before | After |
| --- | --- | --- |
| `fn_mut_state` | 353 | 349 |
| `fn_ref_state` | 330 | 334 |
| Decision functions in `mut-functions.md` | 275 | 270 |
| Raw `&mut` functions | 469 | 464 |

## O21 closed: what stays, and why

O21 ends with O21c (#561) and this note, on the owner's decision; the
#561 review's two nits are fixed here (the O21c wording above; the
full-queue test asserts that the executor notes nothing more).

After O17 to O21, the decision functions still on `&mut BorgState` are held
by these groups (the compiler names each one's blockers when every
decision function is flipped to `&BorgState` at once):

| Group | Functions it holds (estimate) | Why it stays |
| --- | --- | --- |
| The flow core: building a map, committing it and taking its first step | about 50 (the `borg_flow_*` flows and the checks that start them) | The flow's work is lent only from `&mut BorgState` (`with_work`, O17); the commit writes the flow and the goal, and the step reads them in the same call; when a step is not taken, the same check may read the goal's kind again. Moving them is a design step of its own: lend the work from `&BorgState`, and let a flow that ends its check return its commit and step as records (as `flow_continue` does, O21b) |
| Preparedness queries | about 18 | `borg_prepared` and `borg_restock` write `ready_morgoth`, the reason buffer and the home counts as they answer; the caution reads `ready_morgoth` after them in the same check |
| Update calls inside a decision | the trials, `borg_notice`, `borg_power`, the think's own steps | the decision reads what the update wrote |
| Written, then read in the same check | the caution's goals and stairs, the escape's pretended full mana, `digging`, the store copies | read back, as O11 and O13b allow |

## Track O3 result

| Measure | Start of O3 (main `7a64e0aa`) | End of O3 |
| --- | --- | --- |
| `fn_mut_state` | 473 | 349 |
| Decision functions in `mut-functions.md` | 418 | 273 |
| Raw `&mut` functions | 614 | 467 |

## The #564 review's fixes

The milestone review of #564 (GPT-6 via Codex) found:

- **Blocker: Banish Evil's notes.** Fixed as described under O20c above:
  Banish Evil forgets at once again.
- **Should fix: a continued flow's record order.** `flow_continue`
  recorded the step's aim after the step's own records (the queued
  direction, the trap, the target), where the donor aimed first. The final
  values were the same (the fields differ), but the order was not the
  donor's. The aim is now recorded where the step's records start
  (`CommandLog::mark` and `record_at`); no aimed path records anything
  before its aim. A test
  (`a_continued_flow_records_the_aim_before_the_steps_writes`) asserts the
  sequence on a disarm, and fails with the old order.
- **Nit:** the ratchet exception names `continue_flow` and `flow_continue`
  instead of the `*continue*` glob.

`fn_mut_state` stays at 349 (Banish Evil and the dispatcher are named
exceptions); `fn_ref_state` 334 → 332, decision functions 270 → 272, raw
`&mut` 464 → 466.

The re-review (GPT-6 via Codex, pass with nits) asked for two more things,
done in a follow-up PR:

- this file's O20c text is marked as #558's original result where Banish
  Evil has since been reverted;
- the corridor test drives Banish Evil itself. Its boot loop is
  `boot_evil` now, and the test
  (`banish_evil_forgets_a_booted_monster_before_the_next_note`) makes both
  test races evil, boots them, and asserts that the spider's forgetting is
  noted before the dog's notes and that the dog's "Booted." danger is the
  one with the spider gone. With a deferred forgetting the dog's danger
  reads 0 and the test fails. `boot_evil` is a named exception like
  Banish Evil (`fn_mut_state` 349, decision functions 273, raw `&mut`
  467).
