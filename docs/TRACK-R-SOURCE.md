# Track R donor source index

This index starts from the Rust donor in [#114](https://github.com/diegoami/borg-rs/pull/114)
at `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` and its Angband engine at
`c14fa18b0c94c29904ce834f243a5d2af1152935`. The two lineages are
patched-borg-rs → borg-rs → Track R borg-rs and Angband → borg-rs
Angband references → Track R Angband references. The separate v16
comparison uses patched-borg-c at
`83e3827614c5812889e7fd79e1154f64352c7452`. The evidence linked here
compares Rust builds. C parity requires a separate comparison at its C pin.

Follow the command hook through `borg_think` and its dungeon, town and
store routes. Include startup, shutdown, message-driven resets and new
levels. For each decision record its caller, conditions, observations,
effects, and replay or focused control. Track opt-in options and build
conditions where the donor can reach them. An entry for a module here
identifies its routes and owners. The caller-level ledgers and linked
evidence establish which paths are covered.

- [R2 caution and recovery](TRACK-R-R2.md), [R3 attack and defence](TRACK-R-R3.md),
  [R4 items and town](TRACK-R-R4.md), [R5 flow and navigation](TRACK-R-R5.md),
  and [R7 assessment and policy](TRACK-R-R7.md) record the typed entries.
- [R6 pinned source map](https://github.com/diegoami/borg-rs/issues/194),
  [R7 policy ledger](https://github.com/diegoami/borg-rs/issues/195),
  [R8 observation boundary](https://github.com/diegoami/borg-rs/issues/196),
  and [R9 execution and full-route gate](TRACK-R-R9.md)
  record the integration, engine work and open decisions.

The [R10 closeout](TRACK-R-R10.md) records ownership by slice, the repeatable
adapter inventory, and final paired Zoo evidence.

## Think, position and movement

| Donor files in `borg-rs/src` | Route and responsibility |
| --- | --- |
| `borg_think.rs` | Command, town, store and dungeon dispatch. R6/R7 own their action order. R8 owns observation timing and resets. R9 owns dispatch effects and input lifecycle. |
| `borg_think_dungeon.rs`, `borg_think_dungeon_util.rs` | Startup, recovery, encounter, exploration, departing the level, stair scumming and bravery. R5–R7 name the guards and ordered fallback phases. Clock, goal and cache writes stay with the adapter. |
| `borg_think_store.rs` | Town arrival and in-store dispatch through `shop_route.rs`, `town.rs` and `live_town.rs`. R8 covers store snapshots. R9 covers transaction settlement and menu queues. |
| `borg_flow.rs` | Flow spread, cost updates, tie handling, entry to a committed step, contact, doors and digging. `navigation.rs`, `flow_contact.rs` and `flow_terrain.rs` hold choices. `flow_spread.rs` decides whether spread can admit a grid before the adapter consults cached danger. R8 covers terrain and tracked objects. R9 covers queue, cache and goal effects. |
| `borg_flow_dark.rs`, `borg_flow_glyph.rs` | Dark exploration and glyph-sea placement. `dark_flow.rs` and `glyph_flow.rs` hold search order, eligibility and source order. Keep terrain and spell probes and glyph effects in their original order. |
| `borg_flow_kill.rs` | Pursuit, aiming, anti-summon digging and shoot-and-scoot landing safety. `monster_pursuit.rs`, `monster_aim.rs`, `monster_dig.rs` and `shoot_scoot.rs`. R8 supplies live tracked monsters and geometry. `monster_pursuit::follow` owns the decisions for following a missing tracked monster. `monster_pursuit::near` owns nearby distance, unique weighting, and summoner classification. `monster_pursuit::threat` owns the level-wide threat checks. `monster_pursuit::locate` owns the conversion and existing-monster searches for parsed messages. |
| `borg_flow_misc.rs` | Recovery, veins, lit rooms, vaults, shops, local movement, secret doors and the twitch fallback. The R5/R7 tables map the direct callers and shared rest, recovery-grid and stair-leash helpers. R8 supplies grid and feature observations. R9 owns scratch arrays, target queues and the flow commit. |
| `borg_flow_stairs.rs`, `borg_flow_take.rs` | Stair routing, shared leash and floor item collection. `navigation.rs` and `floor_items.rs` cover thresholds and target decisions. `observations.rs` owns the R8 floor-item value and glyph rules. Review stair and pack observation order under R8 and step execution under R9. |
| `borg_cave.rs`, `borg_cave_light.rs`, `borg_cave_util.rs`, `borg_cave_view.rs`, `borg_projection.rs` | Grid memory, walls, light, view, projection, target and distance. `projection_geometry.rs` computes line of sight, incremental projection steps, and ordinary, offset, pure and dark projection paths from supplied grid observations. `cave_light_geometry.rs` and `cave_view_geometry.rs` collect light and view tiles in donor order. R8 owns observation and memory. R9 owns targeting and world updates. Gameplay policies that consume geometry stay with their callers, including the typed wall-like predicate in R1. |

## Threat, recovery and items

| Donor files in `borg-rs/src` | Route and responsibility |
| --- | --- |
| `borg_caution.rs`, `borg_recover.rs`, `borg_escape.rs` | R2 and R7 cover caution goals, healing bands, recovery, Recall, retreats, escape tiers and landing safety. `healing_ladder.rs`, `combat_conditions.rs`, `combat_injury.rs` and `recovery.rs` cover treatment and rest, including the conditional consumer-build retreat and fleeing exceptions in `caution_travel.rs`. R8 supplies status and environment reads. R9 owns RNG, command attempts and explicit writes. |
| `borg_danger.rs` | R2/R3 type blow, spell, breath and aggregate danger. `assessment.rs` and `threat_reach.rs` cover threat pressure, class and status adjustments, and the ghost and range gates. `unseen_fear.rs` and `fear_spread.rs` cover message-driven threat and regional or grid contributions. R8 owns the observed traits, flags and live monster data. |
| `borg_fight_attack.rs`, `borg_fight_defend.rs`, `borg_fight_perm.rs` | Target selection, scoring, defence simulation and permanent buffs. The R3 and R7 caller tables map the attack profiles, target and scoring rules, the complete reactive defence dispatch and the separate permanent-buff scan. R8 supplies monster, item and spell observations. R9 owns simulations, restoration and commands. |
| `borg_light.rs` | Fuel, equipment, beam, room light and detection. `light_equipment.rs`, `light_detection.rs` and `room_lighting.rs` cover choice, route and primary sources. Detection timers and grid refresh belong to the engine boundary. |
| `borg_magic.rs`, `borg_magic_play.rs` | Spell observations, learned and available spells, book and spell menus, study and spell testing. R7's `magic_play.rs` covers study and testing. R8's `observations.rs` classifies book spell status. The `borg_cheat_spell` adapter reads the class book and player flags, then writes the observed status. R10.4's `spell_casting.rs` owns the readiness and failure rules. R9 owns the spell command and prompt queues. |
| `borg_item_use.rs`, `borg_item_activation.rs` | Identify supplies and execute consumable, device and activation attempts. R4 covers device failure, readiness and matching. R7 covers item-use and recharge priorities. R8 owns observed charges, activation identities and availability. R9 owns use attempts, confirmation prompts, target and menu keys, and post-use flags. |
| `borg_item_decurse.rs`, `borg_item_enchant.rs`, `borg_item_id.rs` | R7 covers decurse, enchant, brand and item-identification selection. Remaining item availability and target observations belong to R8. R9 owns target keys and prompts. |
| `borg_item_wear.rs`, `borg_trait_swap.rs` | Regular wear, best home combinations, ring/recharge changes, removal, backup swaps and trait comparison. R4/R7 cover score and selection. R8 owns ordered notice and trial observations. R9 owns temporary item writes, restoration, and the selected swap, wear or removal command. |
| `borg_junk.rs` | R7 covers junk, pack space, encumbrance, quiver trimming and retention. R8 supplies value, item identity and space. R9 owns trials, consume and discard effects. |
| `borg_inventory.rs`, `borg_item.rs`, `borg_item_analyze.rs`, `borg_item_val.rs`, `borg_trait.rs` | `item_activation.rs` identifies item activations, `item_analysis.rs` resolves device charge values, `item_price.rs` selects and computes item prices, and `item_traits.rs` projects curses, negative flags, and slays. R8 covers pack and equipment snapshots, actual and known item data, subtype identities, and trait updates. R4/R7 valuation and use callers consume these facts. The timed trait and rune update paths remain part of the R8 observation boundary. R10.1 moves several `borg_notice_equipment` sections into Track R. The typed modules are `racial_traits.rs`, `equipment_speed.rs`, `equipment_activations.rs`, `equipment_item.rs`, `equipment_stats_slays.rs`, `equipment_modifiers.rs`, `equipment_curses.rs`, `equipment_defences.rs`, `equipment_armour.rs`, `equipment_enchantments.rs`, `equipment_senses.rs`, `equipment_vulnerabilities.rs`, `stat_modifiers.rs`, `bow_shots.rs`, `main_weapon.rs` and `equipment_closeout.rs`. `equipment_attributes.rs` owns post-scan unlight, curse penalties, stat projection, and HP and spell adjustments. `equipment_traits.rs` holds the shared trait-write type and the bow and weapon weight penalty. `ammo_scan.rs` counts pack and quiver ammunition and identifies stacks eligible for enchantment. `ammo_enchantments.rs` handles branding and enchantment demand for eligible pack and quiver ammunition. `inventory_food.rs` counts food nutrition and cures in the inventory. `inventory_potions.rs` tracks potion supplies and stat gains. `inventory_scrolls.rs` tracks scroll supplies and Remove Hunger counts. `inventory_devices.rs` counts rod, wand, and staff supplies. `inventory_pack_supplies.rs` counts books, fuel, and digging tools. `inventory_capabilities.rs` applies contributions from available spells and activations. `inventory_closeout.rs` applies the oil ammunition cap and computes fuel, food, stat gain, and experience repair needs. `notice_closeout.rs` computes swap resistances, encumbered speed and the game ratio, and final-fight supply needs. `swap_item_flags.rs` applies slays, brands, infravision, object flags, curse classification, elemental immunities and resistances, and uncursability to candidate and selected swaps. The Rust vanilla profile retains the patched Remove Hunger fallback, the 0136 equipment vulnerability closeout and the patch 0082 price rule for positive stat modifiers. The adapter keeps the order of engine reads across sections. `equipment_speed.rs` controls the order of the legacy timed-effect reads. |

## Valuation, town and trip planning

| Donor files in `borg-rs/src` | Route and responsibility |
| --- | --- |
| `borg_power.rs`, `borg_prepared.rs` | R7 covers equipment, pack, preparedness and restock decisions. Preserve casting-stat, spell chance and home observations. Keep reason buffers and readiness writes in the adapter. R10.1 puts the static minimum preparation route in `minimum.rs`, including when to reset readiness and when to query the casting stat. |
| `borg_formulas.rs`, `borg_formulas_calc.rs` | User-configured formula parsing and evaluation provide the opt-in environment for `inventory_valuation.rs` and preparedness. Record variable inputs and whether execution needs an engine read. |
| `borg_home_notice.rs`, `borg_home_power.rs` | R7 covers home score. R10.5's `home_equipment.rs` counts item properties, equipment categories, and duplicates, and evaluates weapon damage. `home_supplies.rs` resets scan counters and counts stock. `home_capabilities.rs` applies spell, activation, and player contributions. R8 owns source counts and full, empty and item-only observations. R9 owns temporary inventory and goal writes that surround simulated trade. |
| `borg_store.rs`, `borg_store_buy.rs`, `borg_store_sell.rs`, `borg_buy_strategy.rs` | R4/R7 cover trade quantity, price, comparison, sale pressure and shop order. Configured buying, reserve and learning choices map to `buying_strategy.rs`. R8 owns shop and home observations. R9 owns settlement and command execution. R10.2 puts shop purchase and sale eligibility in `store_buy_eligibility.rs` and `store_sell_eligibility.rs`. `store_stacking.rs` checks stack compatibility and duplicate holdings. `home_trade.rs` owns home withdrawal, swap selection and deposit eligibility. |
| `borg_town_live.rs` | R7 covers opt-in visit/disable gates, destination, dispatch and settlement projections. R8 owns the observed stock and carried items. R9 owns purchase, sale, home and drop effects. |
| `borg_town_budget.rs`, `borg_town_dispose.rs`, `borg_town_solve.rs`, `borg_town_usefulness.rs`, `borg_town_utility.rs` | The typed constrained solver and signed budget run in `track_r/town_solve.rs` and `track_r/town_budget.rs`. The opt-in live replay compares the full plan records, including budget and urgent purchase results. `track_r/town_utility.rs` owns current utility, packing burden, and marginal-value dispositions with typed carry, light and hunger inputs. Historical plan records use the signed stack-value and ordered disposition policy in `track_r/historical_town.rs`. The adapter supplies legacy trip and damage observations. `track_r/town_capability.rs` owns the engine-free marginal value curves, recharge-target dependency, and overlapping supply groups. `track_r/town_supply.rs` maps observed effects and device service schedules to capabilities, including mutually exclusive effects, rods, oil and ammunition. The stock and knowledge eligibility policy is in `town_ware.rs`. |
| `borg_town_capability.rs`, `borg_town_packing.rs`, `borg_town_shadow.rs`, `borg_town_stock.rs`, `borg_town_traits.rs` | `track_r/town_ware.rs` owns stock service eligibility and shadow item roles, including food urgency, cure value and susceptibility to temporary loss of light. It also governs unknown-item protection, sale quote eligibility and acquisition knowledge. R8 supplies item and effect observations, stack identity and merge capacity, grouping in kind and slot order, and the public quotes. R9 owns the trial writes and restoration surrounding try-on observations. |
| `borg_town_dump.rs`, `borg_town_record.rs` | Planner scenario capture, records and diagnostics. Engine/diagnostic responsibility. Preserve recorded inputs and order for replay. |
| `borg_trip.rs` | `trip_policy.rs` covers route choice, legacy sale hold, and whether an item-learning opportunity is new, actionable, exploratory or deferred. R8 owns unchanged-item matching, cached public quotes and carried-item observations. `trip_policy.rs` also owns identification affordability, sale eligibility and the changed-resource thresholds. The adapter retains the original flavour and shop acceptance probes. R9 owns the selected route and recording effects. |

## Engine lifecycle and diagnostics

| Donor files in `borg-rs/src` | Route and responsibility |
| --- | --- |
| `borg.rs`, `borg_init.rs`, `borg_reincarnate.rs` | Borg state, initialization, configuration, player death, respawn and lifecycle. R8 owns state availability and resets. R9 owns initialization and birth/reincarnation commands. The birth adapter applies the configured race and class, or takes one engine draw for each unset choice. It retains the menu traversal and random name request. R9 owns those birth effects and the configured and randomized command paths. |
| `borg_commands.rs`, `borg_io.rs` | Engine command entry, UI interaction, key queue and prompt tracking. R9 owns queue contents and order, input hooks and actual writes. |
| `borg_messages.rs`, `borg_messages_react.rs`, `borg_update.rs` | R8 owns message parsing, observation timing, world deltas and disappearance handling. R9 owns the effects that run after a reaction. |
| `borg_log.rs`, `borg_object_log.rs`, `borg_util.rs` | Engine/diagnostic responsibilities include notes, telemetry, time and shared utilities. Trace any gameplay predicates called through them to the policy that uses their result. |

The donor also uses `borg_headers/`, `headers/`, bridge and state
modules such as `engine.rs`, `state.rs` and `lib.rs`, and the staged
Angband C engine. These supply representation, the hook boundary and
engine services. The donor's feature flags and restored options can
change which callback is reached. Record that condition at the relevant
caller and use the full-route gate in #193 to catch residual policy
fallback. The fixed replay covers exercised behavior. Paths that remain
unreached need a focused control or an explicit source classification.


## R10.4 function dispositions

| Function | Disposition |
| --- | --- |
| `borg_react_prompted` | R9 adapter. It recognizes the live prompt and supplies the next key in the prompt sequence. |
| `old_level` | World-update adapter. It sequences timer changes, monster presence, fear decay and panel invalidation against the current map. |
| `spread_blocked` | `flow_spread.rs` owns grid admission. The adapter supplies the grid, traits and engine shop query. |
| `borg_object_fully_id` | R9 adapter. It reads the live item and inscription and queues the appropriate inventory or equipment menu sequence. |
| `check_for_deactivate_or_death` | Input lifecycle adapter. It coordinates hook removal, log and map output, respawn and stop signals. |
| `borg_spell_okay` | `spell_casting.rs` owns current cast readiness after spell lookup. |
| `borg_spell_fail_rate` | `spell_casting.rs` owns the calculation and requests the live light and zero-failure observations in donor order. |
| `user_abort` | Input lifecycle adapter. It consumes terminal events, logs the event and releases control. |
| `borg_cheat_spell` | The adapter reads the class book and updates the spell table. `observations.rs` classifies each observed status. |
| `borg_backup_swap` (former `lost_critical` helper) | `equipment.rs` owns critical protection for backup swaps. The swap adapter retains the timing of protection reads relative to trial and restoration. |
