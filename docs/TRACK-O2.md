# Track O2: continue restructuring the Rust Borg in place

Track O2 continues [Track O](TRACK-O.md), which was promoted to `main` by
[#417](https://github.com/diegoami/borg-rs/pull/417). It keeps Track O's
purpose: the Borg plays exactly as before, and its code becomes easier to read,
test and change. Epic: [#425](https://github.com/diegoami/borg-rs/issues/425).
Owner direction (2026-12-04): all seven steps, starting with O10, with Track R
kept separate. The owner added O13b on 2026-12-04, after O11.

## Donor, branch and rules

| Item | Value |
| --- | --- |
| Donor | `main` at `5ffdfd45a631427e104a7bad6f7b023b5c5455d4`, the promotion #488, the vanilla brand names #498 (#496) and the vanilla caution #500 (#497), frozen (`harness/track-o/check.py`, `DONOR`; owner decision 2026-12-07, #489). It plays v17R (#467) in the default build and the stock Borg of Angband `c14fa18b0` in the vanilla build ([LINEAGE.md](LINEAGE.md)). The first donor, until #489, was `main` at `985f99a70ac2dcc9585912130bb2e4f35c0b9737`, the promotion of Track O, which played the patched v16 Borg in the default build. `feature/track-o2` took in `main` (v17R) in the same pull request. |
| Integration branch | `feature/track-o2`, created from the donor |
| Task branches | `task/track-o2-<step>-<short-name>`, from `feature/track-o2`, merged back by pull request |
| Label and milestone | `track:O`, "Track O2" |

Track O's rules 1 to 6 apply unchanged, including the owner's reading of rule 1
on engine calls with an effect. Track R stays separate: neither branch takes the
other's commits.

## The gate

Track O's gate, with one addition:

- **The vanilla lanes** (`harness/track-o/check.py`): smoke, saved controls,
  formula, money, town plan, death, vault, the negative control, and the Zoo
  `classes-18` and `classes-18-300k` suites. Both arms are built with
  `harness/vanilla/check.sh`.
- **The patched lanes** (`harness/track-o/patched.py`, O10). Both arms are
  built with `BORG_IMPL=rust harness/build.sh`, the default build that releases
  ship. Each arm runs the patched suites `smoke`, `full` and `options`, and
  `harness/diff` must find every run identical on keys, messages and state. A
  negative control changes one key in the candidate, and the lane must catch
  it.

A pull request merges into `feature/track-o2` when both sets of lanes and the
ratchet pass.

**The merged tree (#489).** The ratchet and its unit tests also run on the
branch merged, in memory, with the branch it will meet
(`harness/track-o/merged.sh`): a Track O2 branch with `main`, and a pull request
into `main` with `main`, then `feature/track-o2`. #487 was a change that passed
on both branches and failed only once they were merged. For `main` and pull
requests into it the workflow runs the ratchet, the merged tree and the
engine-free tests, but not the play lanes: `main` may change how the Borg plays
(a carry), and C/Rust parity is its check (`rust-test`).

## The ratchet

Track O's measures and `harness/track-o/baseline.json`, starting from the values
at the donor. O12 adds `fn_ref_state` to the ratcheted measures, and O13 adds a
measure of bare integers used for slots, directions and indices; #433 adds
the grid positions passed as integer pairs.

| Measure | Exact definition | Value when added |
| --- | --- | --- |
| `fn_ref_state` (O12) | A function item with a body whose signature contains `&BorgState` and not `&mut BorgState` (a `&mut BorgState` function with a callback typed `fn(&BorgState)` is not counted: the completion review found one counted, so the value fell from 261 to 260). | 479 |
| `raw_ints` (O13) | A parameter, field or binding named `slot`, `*_slot`, `item`, `*_item`, `dir`, `*_dir`, `direction`, `book`, or as an item or monster index (`i_idx`, `item_idx`, `k_idx`, `kidx`, `m_idx`, `midx`, `r_idx`, `ridx`, `kill_idx`, `summoner_idx`, `stair_idx`, `t_idx`, `take_idx`), or since #468 `hole`, `shop`, `ware`, `art_idx`, `ego_idx` or `first_living_unique`, typed as a bare integer (`i8` to `u128`, `isize`, `usize`); since #468 also a function named `*_slot` or `*_idx` (or its `_as` form) that returns a bare integer or an `Option` of one; since #482 any name `*_idx` or `*_index`, and a function named `*_index`, `*_raw` or `raw`; since the #488 review also the donor's own `sidx`, `bidx` and `cidx`. Names without an underscore (`idx`, `index` alone) are not counted. `engine.rs` is excluded: it names the engine's own integers. The Borg's types are in `borg-rs/src/borg_types.rs`. | 88; under #482's pattern the head of #468 (`4ef0e5d8`) counts 22, all named exceptions |
| `action_records` (O13b) | An assignment (`=`, `+=`, `-=`) to `no_rest_prep` or `see_inv`, or to a `.times` count, and a call of `borg_delete_kill` or `borg_delete_take`, outside `borg_execute.rs`. The executor writes an action's records from the decision's `Record`s (`borg_record`); the writes that are not an action's record (time passing, the game's messages, set-up, trials) are named exceptions, and so are the decisions that delete the kill and take records they act on: a deletion notes what it forgets, and the notes reach the game's message log, which the gate compares, in the donor's order. | 0 (38 excepted); 37 after O15 removed a test's exception |
| `long_modules` (O14) | A source file over 1,500 lines, counted once. A long module is split into parts, `borg-rs/src/<stem>/<stem>_<part>.rs`, by `harness/track-o/split.py` under the plans in `harness/track-o/plans/o14/` (no function body changes). The records (`mut-functions.md`, `ref-functions.md`, `modules.md`, kitcheck) count a part as part of its module. `engine.rs`, the engine boundary, is a named exception. | 0 (1 excepted); 18 modules over 1,500 lines before the split. Since O15 a file's test modules are not counted: `borg_store_sell.rs` is 1,506 lines with its tests |
| `grid_pairs` (#433) | A grid position passed to a function item as two integer parameters, one position per pair: a parameter whose name has `y` next to one with the same name and `x`, in either order (`y`/`x`, `x`/`y`, `y1`/`x1`, `q_y`/`q_x`), both typed as bare integers, either of them `mut`. An offset (`dy`/`dx`) is not a position. `engine.rs` is excluded: it names the engine's coordinates. A `loc` would carry the pair. | 84 at the donor under the original pattern (`y`/`x` order, no `mut`); 112 with the `x`/`y` and `mut` extension (#470) |

**Test code is not measured (O15).** The ratchet measures the code that plays. Every measure skips the `#[cfg(test)] mod tests` blocks and the test-only files (`engine_free.rs`, `test_state.rs`, `test_tables.rs`), as `mutlist.py` and `modules.py` already skipped test modules; `long_modules` counts a file's lines without its test modules. Without this, the O15 tests and their helpers raised `fn_mut_state` and put `borg_store_sell.rs` over 1,500 lines. The change moved the counts from `fn_mut_state` 475, `fn_ref_state` 262, `raw_ints` 84 to 473, 261 and 80. It also left 46 exceptions matching nothing, which O15 removed: 15 for functions in test modules, 25 parent-file copies of exceptions that O14's split moved to the part files, and 6 that were already unused (`borg_io.rs` `flush` and `flush_all`, which take `&BorgState`; `borg_think.rs` `think_clock` and `borg_update_messages.rs` under `engine_in_borg`; `borg_commands_grid.rs` under `notice`; `test_caution`, a test). Since #437 the ratchet fails on an exception that excepts nothing: a dead rule is a silent allowance, which a later change could fill without the count rising.

**A function that stops writing (O13b).** When a function no longer writes the state, it moves from `fn_mut_state` to `fn_ref_state` if what it reads is a helper that takes the whole state (`borg_spell`, the item helpers; #432). So `fn_ref_state` may rise by as much as `fn_mut_state` falls in the same change (`TRADES` in `ratchet.py`). The baseline records both values.

**The means view (#432).** The spell checks (`borg_spell_okay_fail` and the other `borg_spell_*` checks), `borg_equips_item` and `borg_slot` built `Me::of(st)` from the whole state, so about 100 functions handed the state to them alone. They now take `&Means` (`borg_danger.rs`): references to the records that say what the Borg is, what it carries and what it can cast or activate (`borg`, `traits`, `items`, `trait_swap`, `home`, `game`, `magic`, `item_val`, `act`), named as `BorgState` names them, with `m.me()` for the `Me` view. The map, the monsters, the command log and the notes are not in it. `harness/track-o/means.py` moved 40 functions, the three hubs and the checks that read only those records, and rewrote their 241 callers to pass `&Means::of(st)`; the compiler checks that no moved body reads anything else. `fn_ref_state` fell from 260 to 221. The functions the remaining callers hand the state to are not means checks: `borg_spell` and `borg_spell_fail` cast (they append to the command log), and `borg_danger` and `borg_danger_one_kill` read the map and the monsters. `modules.md` counts a read through `Means` (`m.borg`) as a read of the same part and names the view.

**Race and kind indices (#433).** A monster race and an object kind are `RaceIdx` and `KindIdx` (`borg_types.rs`), the game's `ridx` and `kidx` as `u16`, with `ix()` for a table index. The knowledge table's race and kind lookups take them (`race`, `race_flag_has`, `kind`, `kind_name`, ...), as do the game view's `kind_aware`, `kind_effect_values` and `can_browse`. The kill record's `r_idx`, the take record's `kidx` and a live monster's `ridx` hold them, and so do the helpers that take a race (`rf_has`, `is_ghost`, `borg_best_mult`, `borg_new_kill`, ...). The engine boundary converts the engine's `unsigned int` once. A count over races (`for i in 1..r_max`) wraps its counter where it reads the table. The Borg's notes of named monsters (`st.borg.id.morgoth`, ...) stay `u32` because they are compared with the engine's values, and the player's race (`PlayerRace.ridx`, `player_race`) is a different table and is left as it is. `raw_ints` fell from 80 to 43, and to 41 with the directions (#450).

**Item-list slots (#433).** The item list is read by `Slot` (`items[slot]`: `Index<Slot>` for the list, `Slot::ix` for a raw index). The goal's pack item is a `GoalItem`, an `Option<Slot>` where the donor stored -1, and a new goal names slot 0, as the donor's zeroed record did. `GoalItem::raw` gives the donor's integer for the town records. The donor's `goal.ware = goal.item` in `clear_shop`, the light module and the sale is `copy_item_into_ware`. The helpers `note_desc`, `wear_trial`, `borg_notice_ammo`, `restore_from_safe` and `learning_key` take a `Slot`. `borg_wield_slot` returns an `Option<Slot>` (`None` for the donor's -1), and so do the locals that hold its result (`b_slot` in the recharge, `slot` in the buy trials); a caller that indexes the trial kit with the donor's integer unwraps it once. Still open: the town planner's record fields, which name a slot of a shop's or the Home's stock as well as of the pack.

**Monster and kill indices (#433).** A monster by the game's index is `MonIdx` (`mon->midx`, 0 for none), a kill record by its place in the Borg's kill list is `KillIdx` (`borg_types.rs`). The kill record's `m_idx`, a live monster's `midx`, `cave_monster` and `square_monster_midx` take `MonIdx`; the engine boundary wraps the engine's integer once. The summoner the Borg can corridor against (`near.summoner_idx`) is an `Option<KillIdx>`, `None` where the donor stored -1; its default names kill 0, as the donor's zeroed record did before the first scan. The Banishment notes take a `KillIdx`. `raw_ints` fell from 41 to 36 alone, and to 29 with the item-list slots.

**Town planner slots (#433).** The planner's records name a slot of a list other than the Borg's equipment: a shop's ware, a Home stack or a pack stack, as the record's shop or place says. That slot is a `StockSlot` (`borg_types.rs`, the game's `u8`): the ware facts, the try-ons, the candidates, the stacks, the kit items, the urgent purchases, the maps keyed by shop and slot, and the capability model's `units`, `ware` and `mask`. A try-on's equipment position, counted from `inven_wield`, is an `EquipSlot`, and so is the solver's group of wearables for one position (`GroupKey::Slot`). The record files keep the same integers. Still open: the live layer's sale and buy stamps and the JSON dump's item rows, which take a `usize` index into whichever list they print, and `decision_action`, which reads the goal's raw values. `raw_ints` fell from 34 to 25 alone, and to 18 with the wield slot and the monster and kill indices.

**The last raw indices (#457).** The live layer's stamp is generic over where the item was: a `SaleStamp` holds the pack `Slot` offered for sale, an `OfferStamp` the shop's `StockSlot` bought, and `buy_rejected` takes a `StockSlot`. The JSON dump prints an item row from a `Row` (`Item(Slot)` or `Ware(StockSlot)`), and `decision_action` reads the goal's `GoalItem`. A note's ware origin and the shadow's kit fact take a `StockSlot`. `raw_ints` is 0. A 0 is a statement about the measure's name list: no parameter, field or binding under those names is a bare integer. It does not scan return types, and raw indices under other names remain: the pack hole with the donor's -1 (`borg_first_empty_inventory_slot`, `hole: i32`), the goal's `shop` and `ware`, `PreparedState`'s unique race indices and `BorgItem`'s `art_idx` and `ego_idx` (#468, from the #466 review).

**The raw indices outside the name list (#468).** The pack hole is an `Option<Slot>`: `borg_first_empty_inventory_slot(_as)` returns `None` where the donor returned -1, and each caller's -1 check is a `let ... else` in its place; so is `borg_slot(_as)`'s result, the pack slot of a kind. A shop is a `ShopIdx` (`borg_types.rs`, the game's store index, `ShopIdx::HOME` the Home): the goal's shop is an `Option<ShopIdx>` and its ware an `Option<StockSlot>`, `None` for the donor's -1, and `shop_raw`/`ware_raw` give the donor's integers where the goal is compared with the shop the Borg is in or printed. The shop override, the live layer's stamps, the dump, the town planner's records and candidates, the note origin and the sale quote take a `ShopIdx`. An item's artifact and ego indices are `ArtIdx` and `EgoIdx`, the game's `u8` with 0 for none, as `MonIdx` keeps the game's 0. `PreparedState.first_living_unique` is a `RaceIdx`; the unique count and the hunted depth stay integers. The measure's name list adds these names and now scans the return type of index functions: under it the donor of #468 (`9fc31e79`) counts 32, and the head 0.

**Raw accessors and every index name (#482, from the #479 review).** The #468 pattern read only the names in its list and functions named `*_slot` or `*_idx`, so it did not see the accessors that hand out the donor's raw integers (`GoalItem::raw`, `BorgGoal::shop_raw`, `BorgGoal::ware_raw`), nor an index under one of the names its list did not have. `raw_ints` now counts any name `*_idx` or `*_index` and a function named `*_index`, `*_raw` or `raw`. At `4ef0e5d8` that is 22 positions, and each is a named exception with its reason: the three accessors, which give the donor's integer where the typed record is compared with the game's or printed; the formula engine's positions in its own tables (`range_index`, `calculation_index`, `get_value_index`); a position in a list or an ordinal (`line_index`, `need_index`, `last_index`); the object-kind mapping of the record files (`record_index`, `engine_index`); and two raw game-table indices, `BorgItem.activ_idx` and `BorgMagic.effect_index`, which were left for #483. A field is named by a new exception form, `Struct.field` (docs/TRACK-O.md). The count stays 0. The change touches only the measure: no play code changed.

**Activations and spell effects (#483).** An activation is an `ActIdx` (`borg_types.rs`, the game's `i32` index, `ActIdx::NONE` the game's 0): `BorgItem.activ_idx`, every id of the activation table (`ActivationIds`, which `borg_findact` fills, `NONE` for a name it cannot find, as the donor's 0), the item-use checks (`borg_activate_item`, `borg_equips_item(_as)`), the attack moves and the activation drivers, and the power bonus chain (`activation_bonus`). `ix()` indexes the Borg's activation counts as the donor's `as usize` did. The formula engine's `activation(...)` value keeps the raw integer, as an index into those counts. A spell's first effect is an `EffectIdx` (the game's `u16`), and the aim test (`effect_aim`) takes one. The two `Struct.field` exceptions are gone: `raw_ints` is 0 with 20 exceptions.

**Class, book and spell indices (#488 review).** The #482 names need an underscore, so they missed the donor's own `sidx`, `bidx` and `cidx`. `raw_ints` now names them, and the five positions they found are typed: a class is a `ClassIdx` (`PlayerClass.cidx`, `knowledge::class`), a class spell's index a `SpellIdx` (`ClassSpell.sidx`, `GameView::spell_flags`, the magic table), and its book the existing `BookIdx` (`ClassSpell.bidx`). `ix()` indexes as the donor's `as usize`; the class trait, the spell ratings and the class menu read the game's integer (`.0`). The formula parser's exception names its three functions (`calculate`, `get_value_index`, `calculate_from_value`) instead of the whole file; the other two formula files keep a whole-file rule, and its reason says why (a trait's default method, and a trait method declaration, that no function rule can name). Bare `idx` and `index` names are still not counted (the review's table: 16 parameters and fields, mostly positions); `raw_ints` 0 is a statement about the names the measure lists.

**The trial methods in the loadout check (#466 review).** `Kit::notice` and `Kit::power` run on a candidate loadout but take it as `&mut self` and are reached by method dispatch, which kitcheck's call graph does not follow, so they were not checked. kitcheck now names them as view roots: a live read of the loadout's own fields in them (`st.borg.tr`, `st.items`, `Me::of(st)`, `Means::of(st)`, ...) fails it. `Trials::notice` and `Trials::power` are not roots: they build the candidate, from the live records before the first trial notice as the donor's live records were, and dispatch to `Kit`'s.

**Books, stairs and the player race (#433).** A spell book by its place in the class's book list is a `BookIdx` (the magic table's `book`, the class's `book` and `book_spell`, the spell-entry lookups and the `^Z` spell list's prompt). The up staircase a flow starts from is an `Option<StairIdx>` (`borg_flow_spread`, `borg_flow_reverse`), `None` where the donor passed -1. The player's race is a `PlayerRaceIdx`, a different table from the monster races of `RaceIdx` (`PlayerRace.ridx`, `player_race`). `raw_ints` fell from 34 to 24 alone, and to 8 with the other #433 changes.

**Grid positions (#457).** A function that takes a grid position takes a `loc` (`at`, `c`, `t`, ... as the donor's names were `y`/`x`, `cy`/`cx`, `ty`/`tx`), not two integers. This covers the projection and line-of-sight tests (`borg_los`, `borg_projectable` and its variants), the distance and motion helpers, the flow's costs, queue and data grids, the step and dig helpers, the danger and fear sums (`borg_danger`, `borg_danger_one_kill`, `borg_fear_grid`, `borg_fear_regional`, ...), the cave's light and view, the escape tests, the bolt and arc launches, the kill and take records, the detection marks and the panel test. Each body starts by naming the pair as before (`let (y, x) = (at.y, at.x);`), so the arithmetic is the donor's. The angle table is read by a grid's offset from the arc's origin (`get_angle_to_grid(d)`), and centres the offset on the table itself. `grid_pairs` fell from 84 to 0. The #466 review found that the measure missed a `mut` parameter and the `x, y` order, which the cave grid accessors (`CaveState::grid`, `grid_mut`), the game view's squares and bounds checks, the log's screen writes and 24 other functions used: 28 pairs. They take a `loc` too, opened as `let (x, y) = (at.x, at.y);`; each call builds the `loc` with its arguments in their written order (`loc { x: A, y: B }`). `grid_pairs` counts both orders and `mut` parameters, and is 0.

**Lining up a shot only scores (#251).** `borg_has_distance_attack` (`borg_flow_kill_aim`) asked whether Magic Missile, Nether Bolt or a launcher would score. In the donor it scored or acted (cast, targeted, fired) depending on the `simulate` flag the last fight decision left, and Track O kept that by reading the flag there. It now only scores. Nothing else read the flag, so `TraitState.simulate` and the fight drivers' writes of it are gone. Every gate lane stays identical to the donor. Off the lanes play can change: where the donor's last fight decision left the flag clear (`borg_perma_spell` sets it before four early returns; `borg_attack` and `borg_defend` return with it set when nothing scores, and clear it before performing), the donor's aim check cast, targeted or fired, and the Borg now only checks.

**Exact restores after a trial (#264).** The donor's equipment trials restored a changed slot from the safety inventory (`safe_items`, the last full read) and emptied the hole by its quantity only, leaving the moved item's other fields there. Track O kept those marks on the live inventory to keep play identical. The equipment trials, the junk trials and the best-stuff search now leave the live inventory as it was, and the search restores a slot to what it held before the trial. Every gate lane stays identical to the donor, and the records show these trials no longer write `st.items`. Off the lanes play can change in two ways. A later read of a restored or emptied slot within the same think now sees the current item instead of the stale one. And the best-stuff search (`borg_best_stuff_aux`) evaluates the later candidates for a slot against what the slot held, not the safety inventory's item: when the safety inventory is older than the live one (an equipment slot's `ident` flag, say), the search can choose a different loadout. The store trials keep the same marks on their trial inventory (#462).

## The read check (O16)

Rule 1 lets a read of the game move only if it has no effect. The diagnostic build `--features track-o-read-check` (never shipped; `read_checked` and `game_fingerprint` in `borg-rs/src/engine.rs`) checks every read of the game view, a square or an object:

- **The generator.** The read runs in the simple mode on a sentinel value; any draw changes it.
- **The state, followed through its pointers (O16, #412).** The player, its upkeep, timed effects and gear (each object with its brands, slays and curses, and the player's knowledge of it); the stores and their stock (and known stock); the level and the player's memory of it (each square with its flags, the noise and scent maps, the objects and the monsters); the game turn. The two maps are hashed on each read kind's first 64 reads and every 64th after, because hashing them on every read made the runs time out. A systematic effect (one a kind of read has whenever it runs) is caught; a one-off effect on the level between two sampled reads, overwritten before the next, may not be.
- **What a read could only show.** The message log (its length and newest message) and the main term's screen, cursor and key queue.
- **`Rand_simple`.** Its seed is a static inside the function, which the check cannot read. Its only caller is `file_get_savefile`, reached only by `savefile_save`, so the check hashes the save file's size and modification time: a read that saved would change them.

What it does not follow (the completion review, #425): the order of the pack and quiver (`upkeep->inven`, `upkeep->quiver`: their objects are the gear list, which is hashed, but not their order), the player's rune knowledge (`player->obj_k`), the kinds' awareness (`k_info[].aware`), and the level's monster groups. A read that changed only these would be reported clean. It compares the state before and after each read, so a read that wrote and restored state within itself would not be reported either. The gate lanes, which compare keys, messages, state and saves with the donor, are the check for these.

What it still does not see, and why that is safe: **uninitialized padding** is hashed as it is, so a read that copied a struct over itself could be reported without an effect, but nothing it writes is missed; **output that leaves the game** (standard output, a log file) is not hashed: `PRICE_DEBUG`, the pricing log the issue names, is not defined in any of our builds, so `price_item` writes nothing.

**Result (O16).** The instrumented build ran every local gate lane (smoke 4/4, saved 10/10, formula 2/2, money 1/1, town 2/2, death 1/1, vault 1/1), all identical to the donor, with no read reported as having an effect. A single run reads up to 524,288 squares. The instrumented runs take up to forty times as long, so the saved lane needs a run timeout above the gate's 120 seconds (one start took longer); the Zoo lanes run without the feature.

## Steps

| Step | Change | Exit criteria |
| --- | --- | --- |
| [O10](https://github.com/diegoami/borg-rs/issues/418) | **A gate lane for the patched build.** | The patched lanes run on every Track O2 pull request, and their negative control fails. |
| [O11](https://github.com/diegoami/borg-rs/issues/419) | **Update, decide, act.** Move the Borg's own state writes out of decision code where the donor interleaves them, wherever the gate shows that play is unchanged. | The functions that take `&mut BorgState` (680 at the donor, counted in `docs/track-o/mut-functions.md`, check-table functions included) fall, and each remaining entry says why it must write. The ratcheted `fn_mut_state` (511) does not count the check-table functions under the table exceptions. |
| [O12](https://github.com/diegoami/borg-rs/issues/420) | **Narrow views.** Scoring and decision functions take the views they use (`Me`, `Kit`, the game view, specific records) instead of `&BorgState`. | `fn_ref_state` is ratcheted, and each remaining function on it is named with a reason (`docs/track-o/ref-functions.md`, generated by `harness/track-o/reflist.py`). |
| [O13](https://github.com/diegoami/borg-rs/issues/421) | **Borg types.** Slots, directions, item and monster indices, and grid positions become named types; `Command` uses them. | `Command` and the check table take no bare integer for these. A ratchet measure counts the rest. |
| [O13b](https://github.com/diegoami/borg-rs/issues/429) | **Act, then record.** An action's records (`no_rest_prep` after a prep spell, a spell's cast count, kill and take records deleted on sight) move out of decision code; the executor writes them from the `Command` it executed. After O13, so the records use the typed commands; before O14, so each function moves once. | Action records are written only by the executor, or by named exceptions with a reason. The `&mut BorgState` list falls by every function that took it only for those records. |
| [O14](https://github.com/diegoami/borg-rs/issues/422) | **Split the large modules** along the check table and the score/perform split. No function body changes. | No Borg module is over 1,500 lines, except named ones. The module records are regenerated. |
| [O15](https://github.com/diegoami/borg-rs/issues/423) | **More engine-free tests:** flows and pathing, store buying and selling, the town planner, item use. | Each area has engine-free tests whose expected values are derived. |
| [O16](https://github.com/diegoami/borg-rs/issues/424) | **The recorded limits:** the read check's coverage (#412) and hidden writes in the module records (#413). | #412 and #413 are closed. |

## Reviews and completion

The owner chooses the reviewer. Track O2 is complete when every exit criterion
holds on one commit of `feature/track-o2` that passes the full gate. Promotion
to `main` is a separate owner decision.

## Out of scope

As in Track O: any change to how the Borg plays (fixes included), modes, goals
with budgets, and renaming for its own sake.

One exception, by owner decision (2026-12-05): the donor-defect fixes for
#251 and #264 (#463, #464). The owner asked for both issues to be worked on,
and confirmed during the #466 review that this admits them; the decision is
recorded on #264 (comment 7444308427, which supersedes the option-A decision
in 7364450932) and on #251 (comment 7444308577). Both leave every
gate lane identical to the donor and can change play off the lanes, as their
sections above say. The same fix for the store trials (#462) changes play on
the saved lane, and by the same decision is kept out of Track O (draft #465).
