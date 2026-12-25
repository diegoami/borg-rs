# The Track O architecture of the Rust Borg

This document describes the shape of the Rust Borg (`borg-rs/src`) after
Track O and Track O2. It explains what each part is for, how it improves on
the donor (the C Borg's structure, ported line for line), and how to use the
parts to extend and improve the Borg. The step-by-step history and the exact
measures are in [TRACK-O.md](TRACK-O.md) and [TRACK-O2.md](TRACK-O2.md); this
document is the map.

**In one paragraph.** The Borg still makes the decisions the C Borg makes, in
the same order, with the same results: Track O changed no game. What changed
is where things happen:
- the engine is read at one boundary, and decisions read what it saw;
- decisions are named checks in ordered tables;
- a decision says what to do as a typed command, and one executor turns
  commands into keys and writes an action's records;
- scoring reads narrow views and never mutates the live state to try
  something;
- randomness and screen actions are passed in.

As a result, most of the Borg's decision code can be read on its own, tested
without the engine, and changed in one place.

## 1. What the donor looked like

The C Borg, and the Rust port before Track O, worked like this:

- **One global state, written from everywhere.** 646 functions took
  `&mut BorgState`. Any function could change anything, so understanding a
  decision meant reading everything it called.
- **Keys queued anywhere.** 374 places queued raw keystrokes
  (`borg_keypress`). A decision and the keys that carried it out were mixed
  together, and the same action was spelled in keys in many places.
- **Scoring by doing.** Attack and defence functions both scored and acted,
  switched by a global `simulating` flag (86 uses). A score could not be
  computed without the code that would act.
- **Trying by mutating.** To value an item or a loadout, the Borg swapped it
  into the live inventory, recomputed its traits (`borg_notice`), scored, and
  swapped back. A missed restore left marks on the live state (borg-rs#264).
- **The engine everywhere.** 1,011 engine references in the Borg's own
  files. Every decision depended on the running game, so nothing could be
  tested without it.
- **A global random generator** (33 uses of the engine's global: draws and
  saves and restores of its state) and
  screen actions (redraws, pauses) made in the middle of decisions.
- **Bare integers** for slots, directions, item and monster indices and grid
  positions. Nothing told a pack slot from a store slot or a race index from
  a kind index.
- **Large modules**: 18 files over 1,500 lines.

## 2. The architecture now

### 2.1 The loop of one Borg entry

Each time the game asks the Borg for a key (`generate_keypress`,
`borg-rs/src/borg.rs`):

```
engine ──► boundary reads ──► update phase ──► think: ordered check table ──► executor ──► keys ──► engine
           (game view,         (borg_update,     check 1 → check 2 → …         (CommandLog:
            knowledge,          notice, items)   first check that acts ends     commands and
            GameRng, Screen)                     the think                      records, in order)
```

1. **The engine boundary** (`engine.rs`, the only `unsafe` code that talks to
   the game) reads the live game values into the game view (`st.game`), and
   hands the think a generator (`engine::GameRng`) and a screen
   (`engine::GameScreen`).
2. **The update phase** (`borg_update`, the notices, the item scans) brings
   the Borg's own records up to date. It is the part that writes what the
   Borg believes about the world.
3. **The think** runs ordered tables of named checks. The top-level table,
   `THINK_CHECKS` in `borg_think.rs` (16 checks), runs the update phase of
   step 2 (`notice`, `update`, `power`, ...) and then hands over to the
   store table or the dungeon table: `STORE_CHECKS` in `borg_think_store.rs`
   (10 checks) or `DUNGEON_CHECKS` in `borg_think_dungeon.rs` (105 checks).
   The first check that acts ends the think.
4. **A check decides** and states its action as a `Command` (or several),
   plus any `Record`s of the action, in the command log (`st.cmds`).
5. **The executor** (`borg_execute.rs`) turns each command into the exact
   keys the donor queued. It also writes the records after the check that
   made them, before anything else reads the state.

### 2.2 The state and who may write it

`BorgState` (`state.rs`) is split into named parts: `borg` (the player
record, goals, timers), `items`, `cave`, `flow`, `kills`, `takes`, `danger`,
`home`, `store`, `magic`, `think`, `game` (the game view), `cmds` (the
command log), `log` (the note log) and others.

- **Who writes what is recorded.** `docs/track-o/mut-functions.md` lists
  every function that takes `&mut BorgState`, grouped by why: update,
  executor and key queue, engine boundary, set-up, ^Z commands, and decision.
  `docs/track-o/modules.md` gives, per module, the state it owns, writes and
  reads, the views it uses, what it reads of the game, and whether it draws
  or acts on the screen. Both are generated (`mutlist.py`, `modules.py`), and
  CI fails if they are out of date.
- **Notes need no write access.** `borg_note(&st.log, …)` appends to a note
  sink through a shared reference, so logging no longer forces `&mut`.
- **The flow's work is lent exclusively (Track O3, O17).** The buffers and
  caches a flow is built with (the danger caches of the grids a flow has
  looked at, the latest flow map, the queue's first entry, the temporary grid
  list) are a `FlowWork` (`borg_flow.rs`, `st.work`). A function that builds a
  flow takes `&BorgState` and `&mut FlowWork`; `with_work` lends the work
  from `&BorgState` through the scratch slot's `RefCell`, and a read of
  `st.work` during the loan panics. A flow decision is split into its map
  (`borg_flow_vein_map`, ..., on `&BorgState` and the work) and its commit.
- **An action's goal change is a record (Track O3, O18).** Using an item
  clears the shop goals, and a retreat or back-away step aims the goal at
  the grid and forgets the flow. The donor made those changes right after it
  queued the action's keys; they are now `Record::Goal`s handed to the
  executor with the action, which writes them after the check, as O13b's
  action records. So eating, quaffing, reading, refuelling, decursing,
  enchanting, recharging and the buffs that use them, and the dungeon checks
  that call only those (`Run::Reads`, `Run::ReadsDraws`), take `&BorgState`.
  O19 does the same for the flags an action sets: trying an unknown item, the
  anti-bounce count, the sea of runes a terrain spell spoils, a new glyph, the
  turn of a Cure Critical Wounds potion, the panel shift and the rest
  preparation of a buff (`Record::TryingUnknown`, `Bounce`, `NeedsNewSea`,
  ...).
  O20 does it for a fight: an attack or defence perform hands its
  write-back of the target streaks, its target list, the goal's aim, the
  targeted location and its shooting flag to the executor
  (`Record::FightTargets`, `SuccessfulTarget`, `TempList`, `TargetLoc`), so
  the performs and `borg_target` take `&BorgState`; the one value a perform
  read back (the targeted location, for the spell-path log) is returned to it.
  A purchase or sale in a store does the same with its bookkeeping (the
  bought and sold lists, the shop goal, `in_shop`, the money-scum reset:
  `Record::Bought`, `Sold`, `InShop`, `MoneyScumOff`). A genocide
  notes each monster it removes at once and hands the forgetting to the
  executor (`Record::ForgetKill`, `NastiesBanished`), so the notes keep
  their order in the message log; Banish Evil forgets each one at once,
  because its next note's danger reads the grids the booted monsters held.
  O21 starts on the key queue: the direction a command will ask for
  (`borg_queue_direction`) is a record written with the command's keys, and
  a step of a flow (`borg_play_step`) returns the goal aim, goal clear,
  and any object to forget in a `Step`. On the immediate path,
  `borg_flow_old` applies those writes at once so the rest of the check
  can read them. A check that only continues its flow and ends
  (`dungeon_continue_*`) records the same writes through `flow_continue`.
- **Starting a flow at the end of a check.** The recovery check and the
  standalone vein, monster, object, direct digging, and shop-entry checks return
  immediately after attempting the first step. `flow_start` selects that
  step from the candidate costs and goal kind. It records an owned cost
  snapshot and the goal kind ahead of the step's records. An unreachable
  map is rejected before the commit. If the commit succeeds and the step fails, the
  executor still installs the map and then clears the goal in donor order.
  The flow and step notes are emitted during the check. When the Borg is
  already at the shop entrance, the check queues a stay-in-place command.
  The low-light check tries a flow to permanently lit grids after its
  other escape attempts. The glow targets are local to that flow.
  The standalone exploration checks defer methods 3 and 5, their final
  attempts. Methods 1, 2, and 4 commit immediately before a possible
  fallback.
  The return-to-stair and stair-hugging checks defer their final up-stair
  flows. The broke-in-town, flee-level, leave-level-goal, and power-dive
  checks defer their final down-stair flows. All six checks emit any success notes
  before returning.
  The vault and brave checks commit vein, monster, and object flows
  immediately. Each can try
  several flows within one check. A later attempt can read the goal or
  replace the committed map before the executor runs.
- **Secret-door search.** The standalone checks record a new search target
  before attempting the first step. On arrival, the executor clears the
  target and increments search counts even though the check returns false.
  The brave check applies both updates immediately so its fallback sees them.
  A room illumination or detection queues its "SELF:" message for the
  update phase (`borg_react`) through the executor (`react_after_check`,
  `Record::SelfMessage`); lights, darkness, wizard light and detections
  record their time stamps (`Record::Stamp`).

### 2.3 The engine boundary: game view, knowledge, generator, screen

- **Game view** (`game_view.rs`, `st.game`). What decision code used to ask
  the engine is read once at the boundary, and read again at each point where
  the game may run (inside `engine.rs`: the private `lend`, through which
  every engine call that can run the game passes, and `option_set`). A
  decision reads `st.game`
  and sees exactly what the donor's engine call returned at that moment.
- **Knowledge table** (`knowledge.rs`). The game's static facts (constants,
  direction tables, monster races, object kinds and bases) are copied once
  when the Borg starts. The pure game formulas (`distance`, `flag_has`, …)
  live here too, so code that uses them does not depend on the engine.
- **Generator** (`rng.rs`). A function that draws takes `rng: &mut dyn Draw`.
  In play this is `engine::GameRng`, which keeps the donor's draws, in number
  and order. In tests it is `QuickRng`.
- **Screen** (`screen.rs`). The dungeon think's redraws and viewing pauses
  are requests to a `Screen` it is given. In play it is `GameScreen`; in tests
  a recorder.

Decision code no longer contains any `engine::` reference outside named
exceptions (`engine_in_borg` is 0). It can be linked against stub engine
symbols (`engine_free.rs`) that abort if a test path calls the engine.
`harness/track-o/engine_free.py` regenerates the stubs from debug and release
links with default features and the Track O read diagnostic. CI checks the
list against a fresh regeneration.

### 2.4 Checks: the think as a table

A think is an ordered list of `Check { name, run }` (`borg_think.rs`). The
name is stable: traces and tests can use it. The `Run` variant says what a
check needs:

| `Run` | Signature | Meaning |
|---|---|---|
| `Reads` | `fn(&BorgState) -> bool` | reads the state; acts only through the executor |
| `ReadsShows` | `fn(&BorgState, &mut dyn Screen) -> bool` | as `Reads`, and may act on the screen |
| `ReadsDraws` | `fn(&BorgState, &mut dyn Draw) -> bool` | as `Reads`, and draws from the generator (O18, `dungeon_twitchy`) |
| `Decides` | `fn(&BorgState) -> Decision` | reads, and returns the changes to the Borg's records it decided |
| `Plain`, `Draws`, `Shows`, `Both` | `fn(&mut BorgState, …)` | still writes the state directly (the donor's shape), with a generator and/or screen if needed |

The table applies a `Decides` check's changes the moment it returns, and
after every check it writes the records of the actions taken. A check's
signature therefore says what it can touch.

### 2.5 Decisions, changes and goal transitions

- **`Decision`** (`borg_decision.rs`): whether a check acted, plus a list of
  `Change`s. Each change is named after the donor's assignment it replaces:
  `NoRetreat(n)`, `TryingUnknown(on)`, `InShop(on)`, `ShopNum(n)`,
  `ResetLevel`, `Goal(GoalChange)` and a few others.
- **A `Change` or a `Record`?** Some fields can be written both ways: the
  goal (`Change::Goal` and `Record::Goal`, the same `GoalChange`), the
  anti-bounce count (`Change::CountBounce`, `Record::Bounce`) and
  `trying_unknown` (`Change::TryingUnknown`, `Record::TryingUnknown`). They
  write the same field; they differ in *when*. A `Decides` check's changes
  are applied the moment it returns, inside `Run::call`; records are applied
  after the check, with its commands (§2.7). Use a `Change` for what a
  check decides without acting, and a `Record` for what follows an action
  the check takes through the executor.
- **Goals** (`borg_goal.rs`): the goal record changes only through named
  transitions (`forget`, `set_less`, `set_fleeing`, `set_leaving`,
  `leaving_fleeing`, …). The ratchet allows no direct `goal.*` write outside
  them.
- **Flows** return their map instead of leaving shared scratch state for the
  next caller.

### 2.6 Scoring on views, not on the live state

- **`Me`** (`borg_danger.rs`): the records the danger and power computations
  read about the Borg itself: player record, traits, items, swaps and home
  counts. `Me::of(st)` views the live records. A score passes a modified copy
  (`with_traits`, `with_borg`, `with_tp_other`) where the donor set a flag on
  the live state, computed, and restored it.
- **`Means`** (`borg_danger.rs`): what the Borg is, carries, and can cast or
  activate. The spell, item and slot checks take it.
- **`Kit`** (`borg_trait.rs`): a loadout (player record, items, swaps,
  traits, home counts). `borg_notice` computes into a `Kit`, and a wear, swap,
  junk or best-stuff trial computes on a copy holding the candidate loadout.
  The live inventory is not touched.
- **`Trials`** (`borg_trait.rs`): a sequence of trials on candidate loadouts
  for the store code, where item changes are interleaved. The store trials
  still keep two donor restore defects (borg-rs#462; see §6).
- **Score, then perform.** Attack and defence are split into a scoring
  function on `&BorgState` (or a view) and a perform function that acts
  through the executor (it queues its command itself) and returns the
  action's result. There is no `simulating` flag any more.

`kitcheck.py` checks that loadout and view computations read only their
loadout and views, never the live records behind them.

### 2.7 Commands, records and the executor

- **`Command`** (`borg_execute.rs`): one thing the Borg tells the game, in
  its own terms. For example `Quaff(Slot)`, `Read(Slot)`, `Aim(Slot)`,
  `Wear(Slot)`, `TakeOff(Slot)`, walking, casting, buying, selling, `GoUp`,
  `GoDown`, `RestMode`, inscriptions and prompt answers. Each command queues
  exactly the keys the donor queued at the call site it replaced.
- **`Record`**: what the Borg notes about an action it took. For example a
  spell's cast count, the no-rest-prep timer after a preparation, the
  see-invisible timer after a detection. The donor wrote these at the call
  site; now `borg_record` hands them to the executor, which writes them in
  order with the commands. A `Record` and a `Decision`'s `Change` can
  write the same field; §2.5 says which to use.
- **`CommandLog`** (`st.cmds`): a decision only needs `&BorgState` to add
  commands and records. The log is applied before anything reads or clears
  the key queue, and before control returns to the engine.

Only the executor and `borg_io.rs` (which owns the key queue) queue keys
(`keypress` is 0 outside one named exception).

### 2.8 Types instead of integers

`borg_types.rs` defines:
- the item list's slots: `Slot`, `StockSlot` (a shop's or the Home's stock),
  `EquipSlot`;
- directions: `Dir`;
- game indices: `RaceIdx`, `KindIdx`, `PlayerRaceIdx`, `KillIdx`, `BookIdx`,
  `StairIdx`, `SpellIdx`, `EffectIdx`, `BrandIdx`, `ShopIdx`, `TraitIdx`,
  `ConfigIdx`, `MonSpellIdx`.

`borg.rs` defines a goal's pack item, `GoalItem`, which is `Option<Slot>`
where the donor used -1.

Grid positions are passed as a `loc`, not as `y`/`x` pairs. Payloads whose
meaning depends on another field are enums, such as a formula's `ValueSec`;
the message tables' entries are typed structs (`ReadMessage`,
`SpellMessage`). The compiler now catches
passing a race where a kind is expected, or a stock slot where a pack slot
is expected.

### 2.9 Modules

No module is over 1,500 lines except named ones, counting a file without
its test modules (as the ratchet's `long_modules` does; `borg_store_sell.rs`
is 1,515 lines on disk with its tests). Large modules were split
into part files (`borg-rs/src/<stem>/<stem>_<part>.rs`) along the check table
and the score/perform split, with no function body changed. For example
`borg_think_dungeon/` holds the checks, `borg_danger/` the kill, physical and
spell dangers, and `borg_trait/` the notice, equipment and inventory parts.

## 3. What keeps it this way

The architecture is enforced, not only described:

- **The gate** (`harness/track-o/check.py`, `patched.py`). Every Track O
  change was run against the frozen donor on:
  - the vanilla lanes: smoke, saved controls, formula, money, town plan,
    death, vault and the Zoo class suites;
  - the patched lanes: smoke, full and options.

  It had to be identical on keys, messages, state and saves. A negative
  control proves each lane catches a one-key change. The gate runs on pull
  requests into the Track O branches, not on pull requests into `main`
  (`.github/workflows/track-o.yml`): after Track O, a change that is meant
  to change play is measured in the zoo instead (§5). The ratchet job does
  run on pull requests into `main`.
- **The ratchet** (`harness/track-o/ratchet.py`, `baseline.json`). It is a
  set of exact measures (keypress, simulating, notice, goal writes,
  note-with-state, `fn_mut_state`, `fn_ref_state`, `engine_in_borg`,
  `engine_rng`, `raw_ints`, `grid_pairs`, `action_records`, `long_modules`).
  None may rise. Each remaining instance is a named exception with a written
  reason, and an exception that excepts nothing fails the check.
  - Functions, struct fields and trait declarations are found by a Rust
    parser (`harness/track-o/items/`, built on `syn`).
  - The ratchet also runs on the tree merged with the branch it will meet
    (`merged.sh`).
- **The records.** `mut-functions.md`, `ref-functions.md` and `modules.md`
  are regenerated and checked in CI.
- **Engine-free tests** (`cargo test --release`). Danger, caution, attack
  choice, power, the check table, flows and pathing, store buying and
  selling, the town planner and item use run on a test state
  (`test_state.rs`) and test tables (`test_tables.rs`, generated from the
  game's sources and checked current), with no engine linked.

## 4. Why this is an improvement

| Concern | Donor | Now |
|---|---|---|
| Find what the Borg does next | read `borg_think_dungeon`'s long `if … return` chain | read `DUNGEON_CHECKS`: 105 named entries in order |
| Know what a function can change | anything (646 `&mut BorgState`) | its signature: `Reads`/`Decides` checks and views cannot write; the 467 `&mut` functions are listed with reasons (349 of them outside the ratchet's named exceptions; 614 and 473 at the end of Track O2) |
| Change how an action is typed | every call site that spelled its keys (374) | one `Command` arm in the executor |
| Compute a score | run the acting code with `simulating` set | call a scoring function on `&BorgState` or a view |
| Value an item or loadout | swap it into the live inventory and restore it | wear, swap, junk and best-stuff trials compute on a `Kit` copy and leave the live inventory untouched; the store trials still keep two donor restore defects (§6) |
| Test a decision | only by playing the game | engine-free unit tests on a constructed state; 387 tests in `borg-rs/src` |
| Reproduce a run | the engine's global generator | a passed generator with the same draws; `QuickRng` in tests |
| Catch mixed-up indices | by reading | by the compiler (typed indices) |
| Notice an architecture regression | by review | CI: the ratchet, kitcheck, the records |
| Trust a refactor | hope | the gate: identical games on every lane |

The value is in what this enables. A change to strategy can now be made in
one check, scored by one function, tested without the game, and compared in
the zoo, instead of being threaded through a shared global state.

## 5. How to extend and improve the Borg

Track O kept play identical on purpose. A change that **improves** play does
change games, so it is made on a line that allows that (`main` with your
direction, a family variant, or Track R), and measured in borg-zoo rather
than against the donor. Inside the new shape, these are the patterns to
follow.

**Add or change a behaviour (a new check).**
1. Write it as a `Reads` or `Decides` check: `fn(&BorgState) -> bool` or
   `-> Decision`. Read the live game through `st.game` and the knowledge
   table, and the Borg through `Me`/`Means`.
2. Act only through `borg_execute(&st.cmds, Command::…)`. Note the action's
   records with `borg_record`, and return goal and record changes as
   `Change`s.
3. Insert it into `DUNGEON_CHECKS` (or `STORE_CHECKS`, or `THINK_CHECKS` for
   something that runs before both) at the place where it should take
   priority, with a stable name.
4. Test it engine-free: build a state with `test_state.rs`, run the check,
   and assert on the commands (`CommandLog::recorded`) and the returned
   decision.

**Add a new action.** Add a `Command` variant and its key sequence in
`borg_execute.rs`. Prompts and menus are answered there too. Decision code
never queues keys.

**Change a scoring rule or a threshold.** Change the pure scoring function
(danger, power, attack and defence scores). These take `Me`, `Means` or a
`Kit`, so a test can pin the score on a constructed state before and after.
For the named-parameter approach (thresholds as settings), see Track P in
borg-reborn-rs (its `PLAN.md` and the `track-p` branch).

**Value an item, a purchase or a loadout.** Build a `Kit` (or use `Trials`
in the store code) and compute on it. Never write the live inventory to try
something.

**Change goals.** Add or use a transition on the goal record (`borg_goal.rs`)
and return it as `Change::Goal`. Do not assign `goal.*` fields directly.

**Use new game information.** For a static fact, add it to the knowledge
table (`knowledge.rs`) and to the test tables. For a live value, add a field
to the game view (`game_view.rs`), read at the boundary in `engine.rs`.

**Draw randomness or act on the screen.** Take `rng: &mut dyn Draw` or
`screen: &mut dyn Screen` as a parameter.
- A check that only reads and acts on the screen is a `ReadsShows` check,
  `fn(&BorgState, &mut dyn Screen) -> bool` (for example
  `dungeon_viewing_delay`). It does not raise the ratchet.
- A check that only reads and draws from the generator is a `ReadsDraws`
  check, `fn(&BorgState, &mut dyn Draw) -> bool` (O18, `dungeon_twitchy`).
  A check that draws and still writes the state directly is a `Draws` check
  and takes `&mut BorgState`.
- The check functions are named exceptions in `baseline.json`, matched by
  the function's name (not the check's label) and file: `dungeon_*` in
  `borg_think_dungeon/borg_think_dungeon_checks_first.rs` and
  `..._checks_then.rs`, `store_*` in `borg_think_store.rs`, `think_*` in
  `borg_think.rs`. Those exceptions cover `fn_mut_state`; a check that moves
  to a reading kind (`Reads`, `ReadsShows`, `ReadsDraws`) then counts in
  `fn_ref_state` and needs a named `fn_ref_state` exception of its own (the
  `fn_ref_state`-for-`fn_mut_state` trade does not cover it). Name the
  function that way, or the ratchet fails.

**Keep the ratchet green.** If a measure rises, the change either moves code
back into the old shape (fix it), or has a real reason (add a named exception
in `baseline.json` with that reason). Regenerate the records with
`mutlist.py`, `reflist.py` and `modules.py`.

**Measure.** Run the change and its control in borg-zoo, paired by start: a
pilot on `classes-18`, then a larger tier on your call. The engine-free tests
show that a decision is computed as intended; the zoo shows whether the Borg
plays better.

## 6. What is not finished

- **Many functions still decide and act in one step.** The update/decide/act
  split (O11) was applied only where the gate showed play unchanged.
  At O3 closeout, the generated inventory lists 247 decision functions
  taking `&mut BorgState` (`Plain`, `Draws`, `Shows` and `Both` checks and
  their callees), out of 441 raw `&mut` functions. The ratchet counts 340
  after named exceptions. The [Track O4 proposal](TRACK-O4.md) groups the
  next conversions around preparedness, level transitions, and decisions
  that refresh or trial a loadout.
- **Store trials** keep the donor's two restore defects (borg-rs#462). The
  fix, draft borg-rs#465, changes play (5 of 10 saved starts) and is parked
  by your decision until a line that may change play takes it, with a zoo
  comparison.
- **The read check's limits** (TRACK-O2.md). It does not follow the pack's
  order, rune knowledge, kind awareness or monster groups, and it cannot see
  a read that writes and restores within itself. The gate lanes cover these.
- **Macros.** The ratchet's parser does not look inside macro bodies:
  - for `raw_ints`, a position in a `macro_rules!` body counts, so the
    measure fails closed;
  - in the other measures only a whole-file rule covers such a position.

  The Borg has three `macro_rules!` definitions, with no measured position in
  them.

## 7. Where to read further

- [TRACK-O.md](TRACK-O.md): steps O0–O9, the ratchet's exact definitions, the
  rules.
- [TRACK-O2.md](TRACK-O2.md): steps O10–O16 and every follow-up, with the
  numbers.
- [TRACK-O3.md](TRACK-O3.md): steps O17–O21 and the final promotion.
- [LINEAGE.md](LINEAGE.md): tracks, donors and tags.
- [track-o/mut-functions.md](track-o/mut-functions.md),
  [track-o/ref-functions.md](track-o/ref-functions.md),
  [track-o/modules.md](track-o/modules.md): the generated records.
- `harness/track-o/`: the gate, the ratchet and its tools.
