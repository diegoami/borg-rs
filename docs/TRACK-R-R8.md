# Track R typed world observations

The observation boundary follows the Rust donor at
`a4ccd0db06a35f680074a6a0218f1c5ab18285bf` against Angband
`c14fa18b0c94c29904ce834f243a5d2af1152935`. R7 callers consume these
observations and select policy. R9 owns commands, prompt effects,
temporary trial mutations, and committed game changes.
[Donor source index](TRACK-R-SOURCE.md) ·
[R8 issue and evidence](https://github.com/diegoami/borg-rs/issues/196)

## Observation routes

| Donor path | Observation contract |
| --- | --- |
| `borg_update::borg_update` panel and cave passes | Observe cave and panel extents and offsets in donor order. Match screen entries by the original exact, nearby and relaxed passes. Each pass consumes the original scan order. |
| `borg_update::update_map_grid` | Distinguish a remembered feature from a new observation and restore view and light when a wall opens or closes. Preserve that the vanilla build samples the old wall after applying feature knowledge. Keep mimic projections in the original scan without changing object or monster reads. |
| `borg_flow_kill::observe_kill_diff`, `observe_kill_move`, `borg_new_kill` | Read the live race and check hallucination before creating a record. In each match pass, preserve the radius expansion for unique monsters, the native index and speed gates, and the glyph and color queries before optional reidentification. Clear regional fear for a new record after the original timeout. |
| `borg_magic::borg_cheat_spell` | Read spell flags in class-book order. Forgotten spells take precedence over level, learning, and successful use. |
| `borg_flow_take::borg_new_take`, `observe_take_move` | Observe item awareness, gold and cost, known bonuses and inscriptions for new records. Match a tracked kind's display glyph using the flavor and hallucination exceptions before updating the take. |
| `borg_update::expire_kills`, `expire_takes` | Distinguish missing, stale and otherwise retained tracks using the same visible knowledge and ages. Keep object and monster scans in slot order. |
| `borg_update::borg_handle_self`, message passes and location fallback | Interpret detection report categories and queued message kinds. Preserve the original stage order, location and radius probes, and message-consumption flags. |
| `borg_update::new_level`, position observations | Distinguish a town departure, another depth change, and remaining on the same floor. Read corridor and rune-sea tiles in the donor order, including conditional visibility. |
| `borg_update::count_live_uniques` | Observe death, questor, seasonal and shape exclusions without moving the race queries. Preserve observation-order first race and the donor's shallowest-depth selection, including its unsorted fourth entry. |
| `borg_trait::borg_notice_player` | Read the player snapshot and food thresholds before timed flags. Observe nutrition, restoration and Recall without changing the original conditional timed queries. |
| `borg_inventory.rs`, `borg_item.rs`, `borg_item_id.rs` | Read equipment before pack and quiver. Preserve the occupied pack extent and the distinctions among seen, aware, known and fully identified objects and runes. The old inventory trial callers keep their read timing. |
| `borg_store::borg_notice_store` | Observe stores and wares in slot order. Keep home item knowledge separate from store knowledge, preserve the selected public or legacy price observation, and duplicate the finished snapshot into the trial baseline. |
| `borg_messages.rs` and prompted reactions | The engine owns terminal text, continuation, prompt recognition and message arrival timing. The observation model classifies queued messages and preserves their ordered consumption and clearing. Prompt key writes belong to R9. |
| Engine bridge and area state | The engine provides live grid, player, pack, equipment, quiver and shop queries. The Borg adapter keeps the original query order, tracks remembered knowledge, and applies the selected observation deltas. |
| Temporary wear, home and trade trials | Observe the trial inventory and home inputs at the original notice calls. R9 owns temporary writes, restoration and transaction effects. The normal saved replay retains the earlier checks for those effects. |

## Engine ownership

- The engine adapter owns raw reads of terminal geometry, cave tiles,
  player fields, carried objects and shop stock. Its borrowed object
  handles and the known-item analysis in `borg_item_analyze.rs` supply
  facts to the world model and to R7 policy. Equipment valuation and
  action selection remain R7 responsibilities.
- The world model owns the ordered snapshots and their lifetimes.
  `borg_update.rs` applies scan results, consumes queued reactions and
  updates tracked monsters and objects. The cave view and light modules
  supply geometry and visibility and refresh their existing caches.
- The message adapter observes terminal messages and prompts and queues
  the resulting reactions. The execution boundary in #193 owns the
  emitted keys and committed game effects. The world replay compares the
  observed queue contents and commands via the message and key streams.
- Wear, home and store trials keep their existing temporary item state.
  R8 accounts for the observation order while that state is visible.
  R9 owns the temporary mutations, the restoration and the final command.

## Validation

The uninstrumented replay uses the existing fresh and saved gates. The
additional `harness/track-r/observation_world.py` comparison applies the
same test hook to separate copies of the verified donor and candidate.
It records the update order and hashes ordered grid, monster, object,
inventory, detection, unique, player and shop observations. Each mode must also match
the raw key, state and message streams. The control requires a depth
transition and fewer tracked monsters and objects at the same depth.
Its receipt records both source pins, Angband, the instrumentation hash,
and the exact living save.

The level-observation preparation matched 2,262 fresh and 1,678 saved
updates. The saved run covered depths 85, 0, 1, 2, 3 and 4, with cave,
monster, object, inventory and detection changes.
[Local level-observation evidence](https://github.com/diegoami/borg-rs/issues/196#issuecomment-7368046671)

The hosted gate uses the same fixed fresh and saved seed-602 controls to
compare ordered query fingerprints and per-kind counts. It records
terminal, cave, grid, player, pack, equipment, quiver and stock reads,
inventory and home notice inputs, and the reaction queue before clears.
Each candidate mode must also reach wear and trade trials in both cases.
The observation hook excludes its own cave read. The defensive panel adapter
retains the donor’s separate size queries for eligibility, division and
edge checks. Receipts retain both
instrumentation patches and the raw traces for the donor and every candidate mode. The
ordinary replay remains the wider check for gameplay and effects.

[Local depth and track-removal evidence](https://github.com/diegoami/borg-rs/issues/196#issuecomment-7368310463)
