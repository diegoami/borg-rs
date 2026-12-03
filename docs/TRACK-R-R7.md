# Track R R6 and R7 review

The Rust donor for this checkpoint is the #114 head
`a4ccd0db06a35f680074a6a0218f1c5ab18285bf`. The engine and the official
Angband C smoke reference are pinned to Angband `4.2.6-297-gc14fa18b0` at
`c14fa18b0c94c29904ce834f243a5d2af1152935`. The replay gate builds the
donor and candidate against the same staged Angband engine. Its saved,
configured, and Zoo comparisons use the Rust donor. The separate v16
carry uses the patched-borg-c v16 product snapshot
`83e3827614c5812889e7fd79e1154f64352c7452`.
[Roadmap #115](https://github.com/diegoami/borg-rs/issues/115) ·
[Vanilla Rust port #114](https://github.com/diegoami/borg-rs/pull/114) ·
[Patched v16 provenance](adoption/c-v16r/README.md)

The milestone lineage is patched-borg-rs → borg-rs → Track R borg-rs.
The vanilla reference lineage is Angband → borg-rs Angband references →
Track R Angband references. The r16 C receipt belongs to the separate v16 carry pinned above.

## Lifecycle paths from R6

The R6 source map starts at the tested integration
`224b60af0f51174a3252a18ba00f69bd38336eca`. The table follows each of its
dungeon driver paths into R7 and records the boundary between the choice
and its execution. [R6 issue and pinned replay](https://github.com/diegoami/borg-rs/issues/194)

| Native caller and path | Track R policy | Engine observations and effects |
| --- | --- | --- |
| `borg_think_dungeon_util::borg_leave_level`, including town dispatch | `dungeon.rs` and `departure.rs` select budgets, timeout action, exit guards, heading, town return, Recall, and travel eligibility. | The adapter reads the clock, buffs, depth and shop pressure. It keeps the town Recall preparation gate and queries preparedness and restocking in order, applies goal and stair flags, uses RNG only for the chosen random-stair outcome, and runs flows. |
| `borg_think_dungeon::borg_think_dungeon` before encounter actions | `startup.rs` selects clock handling, monster scan and stair-leash eligibility. `dungeon_checks.rs` selects bounce recovery, breeder responses, retreat timer and twitch guards, and the critical recovery branch. | The engine owns UI delay and redraw, floor destruction, observations, trait refresh, danger cache invalidation, notes, and reset writes. Cache deletion and note order stay in the adapter. |
| `borg_think_dungeon_light` | `light.rs` selects fuel, mana rest, and the light or darkness grid action. | The adapter queries spell and item availability at the original call sites, observes grid visibility and bounds, and executes the first successful recovery action. |
| `borg_think_dungeon` around encounter and resources | `dungeon.rs` holds the action order. `dungeon_checks.rs` selects mana-stair, town affordability, fleeing, leaving and Morgoth position prerequisites. `sell_count.rs` supplies town sale pressure. | The engine keeps danger queries and preparation short circuits, updates the goals, checks the current stair, queues a step or rest, and runs the existing flow calls. The spell-flag observation is conditional on the static mana-stair gate. |
| `borg_think_dungeon` around exploration and departure | `dungeon.rs` selects resume, vault and deep-search order. `dungeon_checks.rs` selects power-dive guards, door-detection timing, and the money-scumming branch. `shop_route.rs` selects the next shop attempts. | Preparation is still queried at the donor's lookahead point. Engine flows, notes, candidate grids, and the shop goal are applied in the previous order. |
| `borg_think_stair_scum`; late `borg_think_dungeon`; `borg_think_dungeon_brave` | `fallback.rs` covers scumming, boost checks, and ordered Phase and Teleport attempts. `dungeon.rs` covers the boosted contact, vault, search and exploration sequences. | The engine supplies spell legality and stair availability, applies avoidance and cache resets, and stops an action sequence on its first success. It maintains the original gear, map and target lifecycle. |
| `borg_money_scum` | `dungeon_checks.rs` chooses the rest duration and day or night movement cadence. | The adapter queues rest before considering movement, collects adjacent floor candidates, draws only when one is available, and resets the clocks. |
| `borg_excavate_vault` | `dungeon_checks.rs` orders Stone to Mud, the digging ring, the digging activation, and adjacent Shatter Stone. | Geometry, line of sight, terrain and adjacency observations, scratch list order, target updates, command queue, and cave invalidation remain in the adapter. |

## R7 assessment paths

| Native caller | Typed policy | Boundary and observations |
| --- | --- | --- |
| `borg_restock`, `borg_prepared`, `borg_must_return_to_town` | `prepared.rs` and `minimum.rs` preserve reason precedence, including the early or late minimum decision. | The adapter refreshes home as required, preserves the conditional casting-stat read, and owns the preparation buffer and endgame readiness writes. |
| `borg_power_equipment` | `power.rs` and `equipment_details.rs` cover weapon and launcher, light and speed, attribute and skill, flags, depth bonuses, armor, curses, identification, weight, and ordered activation weights. | The adapter supplies the observed equipment and traits. It reads the casting stat, the first spell chance, the zero-fail flag, and the conditional second chance in order. Item ID and activation lookup use the existing engine identities. |
| `borg_power_inventory`, `borg_power_dynamic`, and `borg_power` | `inventory_power.rs` and `inventory_valuation.rs` cover stock, stat gains, repairs, books, shovels, encumbrance, and the dynamic route's adjustments. | The formula environment evaluates configured expressions, range indexes and conditions in donor order. The adapter supplies ordered spell observations and the temporary pack observation. Full power still accumulates the first failed preparedness depth and the two swap values. |
| `borg_power_home`; home trial callers in `borg_store_buy.rs` and `borg_store_sell.rs` | `home_power.rs` values spares, stats, duplicates, stack limits and supplies using the observed home counts. | `borg_home_notice` runs in the original place for empty, item-only and full-home observations, including the trial's temporary writes. The adapter supplies the spell stat and the engine's stack limits. |
| `borg_notice_weapon_swap`, `borg_notice_armour_swap` | `swap_power.rs` covers candidate value, the 1,000-point rejection, the later-slot tie, eligibility and enchantment targets. | The slot walk, flag observations, spell queries and selected-state writes stay at the existing boundary. The R4 emergency swap route still compares trial danger. |
| `borg_choose_shop`, `borg_think_store` | `shop_route.rs` covers urgent and routine priorities, human money scumming, home stocking and sell-before-buy order. `town.rs` continues to provide earlier price, quantity, trial comparison and key decisions. | The engine handles shop observations, explicit menu overrides, slot trials, goals and transactions. The next row covers the opt-in entry and destination policy. |
| `borg_buy_strategy`, `borg_buy_reserve410`, `borg_buy_identify` | `buying_strategy.rs` governs configured class precedence, urgent supply holds, the buy-to-identify and reserve stock filters, and cheapest affordable choice with first ties. | The adapter validates parsed settings, retains the original awareness query, observes shop stock and prices, and applies the chosen buy goal once. |
| `borg_town_live::choose`, disabled town strategy | `live_town.rs` governs mode and visit gates, explicit shop overrides, timeout, retained destinations, and model-action projection onto pack and store slots. | The adapter settles old attempts before the visit gate, clears or updates the existing goals, observes the planner's stock and inventory, and retains the executor. |
| `borg_town_solve` | `town_solve.rs` houses the donor's typed solver, including budget, weight and pack constraints, repair order, and ties. | Engine stock and budget projections still feed the same solver. The live replay compares the complete solve records, including the resulting ordered plan. |
| Historical `borg_town_record::step` dispositions | `historical_town.rs` values counted and condition needs and applies the historical store, sale, drop and take ordering, including no-gold sales and the signed weight rules. | The adapter resolves the record revision, supplies carried stock, wounds and configured weights, and applies the selected changes to the historical replay state. |
| `borg_town_live::execute_store`, `execute_outside`, and settlement | `live_town.rs` governs transaction dispatch, store match, pack drops, retry confirmation from observed progress and visit resets. | The engine adapter keeps the live preflight, sale stamps, observed inventory fingerprints, pending effects and queue execution. Home movement settles only after the observed carried quantity changes in the expected direction. |
| `borg_trip::consult`, `apply_return`, `legacy_sale_hold` | `trip_policy.rs` governs the opt-in ordered reasons, target depth, route, return application, and legacy sale hold. | The adapter keeps the engine observations, temporary preparedness and home-state restoration, and diagnostic recording. The departure controller applies the result through its existing goals and commands. |
| `borg_count_sell` | `sell_count.rs` selects the greed bands, gear and supplies to reserve, the cheap-item threshold, and the inclusive 50-point power tolerance. | The adapter reads the book and identification observations, removes each trial stack by quantity, evaluates it once, restores the quantity, and finally refreshes traits. |
| `borg_wear_stuff` and selected store transactions | `equipment.rs` and `town.rs` retain the R4 rank and tie rules. | Saved receipts validate pack and equipment restoration, all four trade trial kinds, and the exact selected wear and transaction queues. The native executors enqueue the chosen command once. [R4 source map](TRACK-R-R4.md) |
| `borg_drop_junk`, `borg_drop_hole`, `borg_drop_slow` and disposal consumption | `junk.rs` and `disposal.rs` cover retention, signed pricing, the desperate retry, ranking and consumption gates. | The adapter resolves item identities and observes danger, runs each temporary inventory trial, restores it, and dispatches the selected consume or drop. |
| `borg_destroy_floor`, `borg_dump_quiver`, `borg_remove_stuff` | `cleanup.rs` covers the floor junk marker, quiver allowance and lowest eligible slot, and the last removal that meets the original power. | The adapter confirms the actual floor object only after a tracked object exists, observes item identity and terrain, restores the equipment and empty pack quantity after each trial, and queues each selected command once. |
| `borg_use_things`, `borg_recharging` | `use_items.rs` covers the useful-item phase order, ordered attempts, immediate-item eligibility, and wand and staff recharge selection. | The adapter resolves subtype and activation IDs, preserves the low-charge staff spell query, invokes the original executors in order until the first success, and queues the selected recharge target. |
| Consumable attempts in `borg_item_use.rs` | `consumable_attempts.rs` governs unknown-item eligibility, known and unknown scroll prerequisites, inventory food scans and Cure Critical rationing. | The adapter keeps the ordered light and status queries, last eligible inventory slot, conditional RNG draw, and distinct command and prompt effects. |
| `borg_test_stuff`, `borg_enchanting` | `item_maintenance.rs` covers rune scoring and strict identification ties, enchant availability and rank, and the ordered identification, enchant, brand, and decurse dispatch. | The adapter keeps the two identification scans and ordered observations, effectful attempts, and pack, equipment, and quiver target queues. |
| `borg_decurse_armour`, `borg_decurse_weapon`, `borg_decurse_any` | `decurse.rs` governs eligibility, the six-method order, and pack, equipment, and quiver targeting. | The adapter keeps the separate short-circuited availability query and execution, re-reads the selected slot after a successful method, and sends the selected item and first curse keys once. |
| `borg_play_magic` | `magic_play.rs` governs study readiness, rating and ties, town testing, spell exclusions and any follow-up prompt. | The adapter keeps the reverse spell traversal and existing cast attempts. The engine provides books, status, effect aiming, class study mode, and the menu keys. The adapter verifies the one study queue or the follow-up keys of a successful test cast. |
| `borg_perma_spell`, `borg_perma_aux_*` | `permanent_buffs.rs` governs eligibility, threat-based failure caps, affordability, activation order, simulation scores and ties, and the selected attempt's outcome. | The adapter preserves the original state changes on early exits, observes readiness and costs in order, and runs the selected spell, item, or activation once. It applies the planned rest and see-invisible timers. |
| Reactive Heroism, Rapid Regeneration, Berserk and Smite Evil | `physical_defence.rs` governs active and impaired states, cure and Heroism thresholds, nearby targets, scores, rest delay and Berserk source order. | The adapter preserves conditional spell, item and monster reads, distinct availability and execution orders, and score-only simulation. |
| Reactive elemental resistance defence | `resistance_defence.rs` governs distinct availability and execution orders and projected danger adjustments. | The adapter keeps the ordered fire flag restoration, spell and device checks, self-targeted ring keys, notes, and rest delay. |
| `borg_flow_take`, `borg_flow_take_scum`, shared stair leash | `floor_items.rs` and `navigation.rs` govern target filters, stair preference, quiver cap, wealth and leash cutoffs, and collection spread parameters. | The adapter keeps the observed object order, visibility and book queries, per-candidate flow resets and routed cost probes. It enqueues the accepted targets, commits the flow once, and only steps when the commit succeeds. The tracked-object lifecycle goes to #196. |
| `borg_prep_leave_level_spells` | `stair_prep.rs` governs the departure mana gate, ordered spells and blessing fallback, heroism tier and rest timers. | The adapter keeps the heroism tier read after a successful cast. That cast can enqueue keys and continue to the next spell below the tier threshold. The completed preparation records its note and writes the timer once. |
| `borg_flow_kill` | `monster_pursuit.rs` governs eligibility, fear and race filters, danger bands, stair preference and leashes, hallway and group rules, and the distance-two exclusion. | The adapter keeps live kill slot order, geometry and danger observations, flow enqueue order, and one commit before movement. The vanilla corridor counters and skip flag can carry across candidates. |
| `borg_flow_kill_aim`, `borg_has_distance_attack` | `monster_aim.rs` governs search eligibility, the 24-position scan, screen boundary and adjacency cutoffs, and the ordered ranged-attack probes. | The adapter projects the player position only for candidate evaluation, preserving the slot-zero and dead-slot adjacency checks. It restores the player coordinates before committing the first viable candidate or returning without a target. |
| `borg_flow_kill_corridor`, `borg_flow_kill_direct` | `monster_dig.rs` governs eligibility, ordered digging-source checks, anti-summon placement and terrain rules, the contrasting distance ties, and route budgets. | The adapter keeps the 25-cell pattern geometry and ordered distance and terrain observations. It preserves the digging resets and the east reassertion, probes the summoner path when line of sight is absent, and attempts one commit before movement through a selected tunnel. |
| `borg_flow_dark`, `borg_flow_dark_*` | `dark_flow.rs` governs interesting and reachable grids, breeder-door exceptions, near and far method order and extents, and direct-path danger, terrain and trap cutoffs. | The adapter preserves visibility and digging probes, the grid reread after a vault-wall check, search order, and the direct and spread flow scratch state. Panel edges keep the original mark and clear order before a commit. |
| `borg_flow_vein`, `borg_flow_light`, `borg_flow_vault` | `terrain_flow.rs` governs wealth and digging thresholds, farthest-stair ties, glow capacity, eligible vault walls and spread parameters. | The adapter keeps viewport and geometry observations, the vein route's ordered leash probes, and one target entry per adjacent permanent vault wall without an intervening flow clear. It preserves each commit and movement sequence. |
| `borg_flow_recover`, `borg_happy_grid_bold` | `recovery_flow.rs` governs recovery eligibility, the scan and minimum distance, safe-grid terrain and neighborhood patterns, and the recent-step fallback used by both recovery and caution. | The adapter preserves the floor and distance probes, recent-step order, the downstream rest-safety check, and commit-before-step. The separate rest-safety policy is mapped below. |
| `borg_flow_spastic` | `secret_door_flow.rs` governs search gating, target and stair limits, neighborhood evidence, signed score and later-grid ties, and the nine search counters on arrival. | The adapter keeps panel knowledge and route observations in order, retains the build-dependent reverse spread, records arrival with the original target reset and counter writes, and commits before moving. |
| `borg_check_rest` | `rest_safety.rs` governs combat regeneration, recent breeder kills, active buffs and preparation, lava, fear and supply thresholds, and monster spacing and danger. | The adapter preserves the donor's two-by-two vault lookup relative to the player, probes each live monster at its own coordinates, and keeps the original line-of-sight and wall-crossing query order. Wear, recovery and recall keep their shared entry. |
| `borg_twitchy` | `twitchy.rs` governs the fallback phase sources, the valid-direction budget, the deterministic search after exhaustion, terrain checks and the final move or rest. | The adapter keeps every random draw and goal write, checks the deterministic fallback even when the twentieth candidate is usable, and queues the selected keys once. A constructed paired replay exercises the move and boxed-in rest routes. |
| `borg_flow_glyph` | `glyph_flow.rs` governs sea replacement and center eligibility, glyph and cost weights, outer-ring selection, later-grid ties and creation source order. | The adapter preserves reverse flow, ring scan and completed-center override, target and center writes, and tracked glyph updates. The constructed paired replay exercises center selection, an outer slot and successful creation. |
| `borg_goto_dir`, `borg_flow_shop_entry` | `local_navigation.rs` governs the ordered direction alternatives and the ignore, reenter or approach shop decision. | The adapter retains the directional coordinate mapping in `borg_extract_dir`, observes terrain for each ordered probe, and handles store coordinates, feature names, flow commitment and the reentry key. |
| `borg_shoot_scoot_safe` | `shoot_scoot.rs` governs phase-door eligibility, class supplies, adjacent targets, landing bounds, terrain and danger, and the signed tolerance threshold. | The adapter preserves ordered spell and monster queries, consumes one Y and one X draw per candidate before the distance check, and accumulates one penalty per adjacent awake monster at eligible landings. The replay digest records every draw once. |
| `borg_maintain_light`, `borg_light_beam` | `light_equipment.rs` governs light upkeep, the directional search and panel veto, and the beam source order. | The adapter retains the oil and spare-lantern inventory scan, refueling's shop-goal reset, ordered beam terrain observations, simulation without a command, and one queue for each selected effect. |
| `borg_check_light` | `light_detection.rs` governs panel detection entry conditions, cooldowns, priority and source order. | The engine adapter retains all twenty ordered panel observations and handles the selected command and reaction, timer writes, and wall map refresh. |
| `borg_check_light_only`, `borg_check_dark_only` | `room_lighting.rs` governs room and wizard cooldowns, the build-specific scan, tile thresholds, and source order for illumination and darkness. | The engine adapter keeps bounded terrain and glow observations in donor order, runs the first successful source, and applies its message, reaction and timer once. |
| `borg_swap_rings`, `borg_wear_rings` | `rings.rs` governs the town swap window, tight-finger protection, eligible initial candidates, signed rank with later ties, and strict acceptance. | The adapter retains the ordered notice and power trials, restores quantities and the right slot in donor order, and queues each selected wear or removal once. |
| `borg_wear_stuff` | `wear_selection.rs` governs hunger, level age, item and artifact eligibility, strength under encumbrance, full-hand trials, and the final wear or removal. `equipment.rs` keeps danger and score ranking. | The adapter preserves the ordered trials and restoration, the donor's random draw even for eligible non-rings, artifact tracking, and the selected key queue. |
| `borg_wear_recharge` | `wear_recharge.rs` governs which uncharged candidates are eligible and whether the last candidate calls for rest, wear and rest, or neither. | The adapter preserves the rest-safety query and slot lookups, then emits only the selected wear and 75-turn rest keys. The engine owns item observations and the resulting equipment and recharge effects. |
| `borg_allow_teleport`, `borg_shadow_shift`, `borg_dimension_door` | `targeted_escape.rs` governs teleport restrictions, the Shadow Shift HP threshold, landing eligibility, search extent, and strict danger comparison. | The adapter preserves ordered arena and grid queries, the X-major landing search, the current fear reread, and the selected target, spell, and confirmation key sequence. |
| `borg_surrounded`, `borg_freedom` | `escape_spacing.rs` governs nearby monster eligibility, unsafe neighbors, the one-square hallway exception, and signed stair proximity. | Reads for line of sight, awake monsters and wall movement stay in order. The adapter counts each unsafe neighbor once, keeps the ignoring override after the note, and measures distance to the first tracked stair. |
| `borg_escape` danger tiers | `escape_tiers.rs` governs imminent death, the unique-fight hold, and later escape routes for stun, fear, low level, mana, or twitching. `escape.rs` also retains the signed danger formula and attempt order. | The adapter takes a fresh view for each tier after any earlier attempt. Safe landing trials, selected effects, notes and resets stay on their original paths. |
| `borg_escape` level exit and opening checks | `level_escape.rs` governs the town ailment and rune-position holds, level-one starvation, the ascent gate, pending travel, and Teleport Level before possible Deep Descent. | The adapter keeps conditional forced-descent and glyph reads, the ordered source attempts, and the exact command effect. |
| Failed teleports and fallback Phase Door | `level_escape.rs` covers the separate flee and leave cutoffs, vault and unique exceptions, class thresholds, and the strict anti-summon age gate. | The adapter applies flee before leave, emits each note before the write, and keeps the original order of Phase Door safety draws and spell attempts. |
| `borg_safe_to_phase`, `borg_caution_teleport` | `escape_landing.rs` owns the random sampling extent, retries, landing eligibility and dangerous-grid classification. | The adapter preserves each Y and X draw, the last observed grid even when retries run out, the ordered detection reads, and the danger observation. |
| `borg_best_stuff`, `borg_best_stuff_aux`, `borg_best_stuff_order` | `best_equipment.rs` governs slot and candidate order, item eligibility, distinct rings, and strict power improvement for the home search. | The adapter retains ordered pack and home reads, recursive trial mutation and restoration, and goal materialization. |
| `borg_one_step_wearing_best` | `best_equipment.rs` governs the next pending change, full-slot retries, home or pack dispatch, and first matching item identity. | The adapter retains the original store and inventory retries, clears only the consumed pending change, and queues exactly one chosen step. |
| `borg_play_step` direct contact and `step_take` | `flow_contact.rs` governs the immediate up-stair, monster, chest, Orb of Draining and trap conditions. | The adapter keeps grid observation order, terrain and spell queries, directed commands, temporary trap resets and tracked-object orbing. |
| `borg_flow_old`, `select_step`, terrain paths in `borg_play_step` | `navigation.rs` retains flow ties. `flow_terrain.rs` governs progress, corridor arrival, dig thresholds, door selection and vetoes, and ordered melting methods. | The adapter keeps geometry and danger observations, one draw at each original site, terrain queries and queues, and goal and cache writes. |
| Early `borg_caution` lifecycle | `caution_lifecycle.rs` governs danger states, the Morgoth bailout, excessive escapes, pending Recall rest and preparation, and restock and danger-driven leaving. | The adapter retains ordered rest, preparedness and danger queries, including the repeated restock reason query, and applies the selected notes, flags and commands. |
| `borg_caution` movement, light and starvation | `caution_travel.rs` owns stair planning, first nearest free stair, and use, local survival choices, food and mana source order, and the thresholds for desperate stairs, strategic retreat and back-away. | The adapter keeps the forced-descent option, vault and terrain queries, preparation before descent, goal writes and first successful escape. |
| Consumer build retreat and fleeing | `caution_travel.rs` covers the exception for exactly one fresh, adjacent enemy that a single blow kills and the strict danger-versus-HP gate for healing while fleeing. | The adapter retains the build gate and the order of race, age, distance and damage probes. The focused Rust test exercises the pure predicates. Consumer adapter, dispatch and replay evidence belongs to #193. |
| Late `borg_caution` cures, flight and Recall | `late_caution.rs` governs confusion and fear cures, low-health and bleeding flight, reserve healing, Recall and unknown-item order. | The adapter reads traits, draws each eligible RNG value once and executes the first available source. |
| `borg_heal` treatment ladder | `healing_ladder.rs` governs wound bands, post-heal danger and benefit cutoffs, reserve eligibility, and the method order for each band. | The adapter reads live health for each band, keeps the priest and endgame supply hold in its original place, runs the first available method, and preserves duplicate rod and potion attempts where reachable. |
| Combat wound and reserve guards | `healing_ladder.rs` covers healing rod failure, admission for missing HP and urgent conditions, deferral, and the questor reserves. | The adapter reads device failure only after finding a rod slot, reads status and class at their original gates, and keeps the shared healing draw intact. |
| `borg_recover` inexpensive and scarce cures | `recovery::cures` orders the two sets of candidates and governs the shared roll cutoffs, fear curse, free heals and Reprieve thresholds. | The adapter takes one original RNG draw, reads conditions in donor order, and queues only the first successful cure and its note. |
| `borg_recover` healing, mana and rod rest | `recovery.rs` covers the ordered blocking conditions, rod readiness, healing reason, region and danger thresholds, and mana and food gates. | Preserve rest-safety and recharge spell query order, the light-before-healing attempt, and the original rest effects. |
| `borg_attack_aux_spell_bolt` and `borg_attack_aux_spell_bolt_reserve` | `spell_attack.rs` governs aim, the low-level simulation roll gate, hunger, class spell and mana reserve, failure limits, and the borrowed-mana target and danger checks. | Preserve short-circuit spell queries, targeting, the existing score calculation, and the failed, simulated and committed mana writes. |
| Level-scaled attack profiles in `borg_calculate_attack_effectiveness` | `spell_attack.rs` carries signed level-based estimates, radius and range boundaries, the Holy Word fallback, Curse self-cost gate and the staff or activation holiness boost. | The adapter supplies level and HP, resolves engine spell, device and activation identities, and invokes the existing spell or device route. |
| `borg_launch_damage_one` target and missile valuation | `combat::ProjectilePriority` governs nonunique damage caps, unique preference, breeder, summoner and Questor bonuses, and arrow conservation. | Teleport-away scoring returns before these adjustments. The adapter retains target and missile eligibility probes and their order. |
| `borg_launch_damage_one` projectile resistance | `combat::ProjectileRule` covers legacy drain, nether, chaos, breath resistances, water, Tap Unlife, Curse and pure projection for Lightning Strike. | Preserve signed overrides and truncation, conditional race flag and projection reads, and the donor mana subtraction. |
| `borg_launch_bolt_aux_hack` target safety and score | `bolt_targets.rs` covers observation freshness, phasing-monster terrain, dangerous sleepers, and the danger and lethal-damage weights in both profiles. | Keep projection, terrain and danger reads in caller order. Teleport-away scores bypass the direct-hit adjustments. |
| Bolt and arc path interruption | `projectile_path.rs` values partial beam and dispel paths, governs the follow-up miss and forget rule, and sets the unmapped fear cutoff. | The adapter retains the four ordered panel probes, directional projection, and the one-time target reset. |
| Blast and arc damage to floor items | `projectile_path::Collateral` applies the donor penalties for threatened boots, unknown rings, speed rings and potions. | Preserve item awareness, stat need order, and the higher potion cost. |
| Projectile confusion, fear, slow, sleep, polymorph and turning | `projectile_control.rs` governs level and condition eligibility and signed danger reduction. | Preserve affinity checks, the unique penalty, the low-level fear bonus, and the flag being cleared after each projection. |
| Dispel, Crush and Trance | The existing spell-cost policy handles dispel reserves. `spell_attack.rs` covers area spell mana use, Crush health and danger checks, and the missed Tap Unlife gate. | Preserve spell and RNG query order, effect flag clearing, the target reset, and the active result after a failed cast. |
| Selectable dragon armour and activation breaths | `combat::first_best_breath` picks the first maximum among signed scores. | The adapter preserves source simulation order, restores the caller’s simulation flag, and executes the chosen effect once on a real call. |
| Whirlwind, Leap into Battle, Maim Foe and Vampire Strike | `special_melee.rs` governs reach, blow counts, fear, Vampire Strike landing and the sleeping-target danger gate. Leap and Maim use the existing last-equal melee ranking. | Preserve original spell check order, projection and target reads, simulated return values, and one selected cast. |
| Aimed attack devices and unknown wands or rods | `device_attack.rs` scores staff and wand charge use and governs the unknown-device scan, device failure, Wand of Wonder danger and dragon armour eligibility. | The adapter preserves the last eligible slot, the conditional text read, failure queries, notes, target keys and the unknown-item flag. |
| Fixed device and equipment attack profiles | `attack_profiles.rs` holds the source, geometry, damage and effect data for 100 fixed wand, staff, rod, ring, dragon armour and activation entries. | The adapter supplies subtype and activation identities and executes the selected route using its existing availability, scoring and targeting helpers. |
| Fixed spell and selectable breath profiles | `attack_profiles.rs` holds fixed spell geometry, signed scores and effects, plus the ordered sets for selectable dragon armour and activation breaths. | The adapter supplies the maximum range and engine identities, then uses the existing spell or breath executor. The typed signed ranking retains the first tie and applies the chosen source once. |
| `danger_one_kill` melee and ranged reach | `threat_reach.rs` covers the movement gates, candidate terrain guards, and the score adjustments for movement, sleep and confusion. | Preserve terrain and projection query order, last viable neighbor behavior, signed integer truncation, and the build-specific Crush assignment. |
| Per-monster range and aggregate fear guards | `threat_reach.rs` covers the 20-grid cutoff, ghost score, innate and spell eligibility, range and energy caps, the depth and bounce gates for fear maps, signed fear spread and unseen contact weights. | Keep engine lookup, vault and geometry reads in the donor order, then apply typed assessments and accumulate danger. |
| `borg_fear_spell` for unseen attackers | `unseen_fear.rs` values damage, resistances, status and spell threats from observed messages, including the low-level Shriek warning and unknown spell fallback. | The adapter reads existing player knowledge, applies the one selected warning or departure effect, and updates regional fear in the original reaction phase. |
| `borg_fear_grid` and `borg_fear_regional` | `fear_spread.rs` covers cumulative signed falloff and the ordered region contributions, including duplicate writes at cave edges. | The adapter retains vault gating, the five repeated line-of-sight checks where applicable, and the original unsigned map writes and shift request. |
| Grim Purpose, Protection from Evil and Shield | `defensive_wards.rs` covers overlapping protections, masking spell and scroll sources, the town exception and score adjustments. | The adapter preserves ordered availability and execution queries, trait restoration, signed improvement, and result timing when a selected execution fails. |
| Reactive Teleport Other | `teleport_other.rs` governs danger and reserve thresholds, target-grid eligibility, signed improvement and ordered spell, activation, wand and rod sources. | Preserve targeting list reset order, the double wand lookup, query and effect order, and committed targeting keys. |
| Reactive Earthquake, Destruction and Teleport Level | `emergency_defence.rs` covers danger and health bands, the earthquake threat-count projection, Destruction score and the unique exclusions for level escape. | Preserve source and landing probe order, committed return scores, and all rune-sea writes. |
| Mass Banishment and periodic banishment | `banishment.rs` covers danger, strain, signed projection and nasty population thresholds. | Preserve the last qualifying symbol, ordered execution, and the difference between bounded simulated targets and engine-visible removal. |
| Morgoth displacement and illumination | `morgoth_defence.rs` covers the glyph supply, freshness and distance gates, near-target weighting, simulation minimums and Teleport Other cap. | Preserve projection and source order, list clearing, and each distinct committed and simulated score. |
| Symbol Banishment | `banishment.rs` covers the shared maximum for immediate danger and the level threat, strict ties, strain and HP, and the depth-specific danger gates. | The adapter preserves ordered notes, immediate-selection precedence, signed race symbols, and tracked monster removal after the selected command. |
| Banish Evil | `banishment.rs` covers danger thresholds, artifact HP, wounded unique exclusion and projected danger near Sauron or Morgoth. | Keep both monster passes, native notes, removal timing, and the distinction between simulated and active results. |
| Reactive invisible detection and hallway beam fallback | `reactive_detection.rs` covers both age gates, danger, ordered detection source selection and the resulting sight and rest timers. | Preserve the original hallway geometry and source queries, and write the timers once after the first successful effect. |
| Precautionary panel shifts and waiting near Morgoth | `defensive_position.rs` covers shift bounds and priority, cooldown, approach freshness and threats that interrupt waiting. | The adapter observes the terminal and monster tracks, evaluates corridor and line-of-sight queries, and queues the legacy commands. |
| Pack-object throwing | `throwing.rs` covers dice damage, value and item exclusions, fuel reservation, first ties and range. | The adapter keeps pack order, browse and equipment queries, the opt-in supply forecast, aiming and throw commands. |
| `borg_attack` target list | `attack_targets.rs` covers freshness, ignored breeders, the town Mage exception, adjacent threats, scary-level exceptions and visible range. | The adapter reads race, spell and grid observations, preserves the order of the exceptions, repairs the tracked grid index, and evaluates attacks in donor order. |
| Adjacent melee eligibility and missile affinity | `attack_targets.rs` covers fear, adjacency, positive damage, and the sleeping target exclusions. `combat::Affinity` selects the strongest observed slay or applicable brand, including doubled vulnerability. | The adapter preserves monster lookup and threat order, brand and slay identity reads, temporary effects, and the original command queues. |
| Reactive glyph, door creation and resistance refresh | `defensive_terrain.rs` covers blocked grid features, total door penalties, protected opponents and resistance refresh thresholds. Glyph sources reuse `glyph_flow.rs`. | The adapter keeps exhaustive availability checks, first-success execution, radius-one grid traversal, temporary defence traits and the ordered engine writes. |
| Reactive Blessing and Speed | `reactive_speed.rs` covers the Blessing danger window, unique and summoner adjustments to projected speed danger, and renewable versus scarce speed use. | Preserve effect source order, the temporary speed flag, sequential signed truncation, and the delay and note timing. |
| `borg_heal` confusion, blindness and mana | `combat_conditions.rs` governs urgent cure eligibility, when a teleport staff takes priority, blindness and mana rolls, and the low-mana danger gate. | The adapter retains ordered device checks, each conditional draw, and the existing treatment sequence and effects. |
| `borg_heal` poison and wounds | `combat_injury.rs` governs treatment gates, the bleeding draw and ordered remedies. | The adapter borrows mana only at the donor's two sites and restores it at the original failure points. It preserves source effects and their original stopping order. |
| `stats_needing_fix`, `borg_heal` questor response | `questor_healing.rs` governs stat restoration weights, Life reserves, the thirteen ordered sources and the questor healing cutoffs. | The adapter retains current HP reads at each Holy Word threshold, the conditional inventory lookup before a Life attempt, and the first successful effect. |
| `borg_recall`, `buy_time_for_recall` | `recall.rs` governs the pending gate, source order, depth prompt answer, and mana, Phase Door and cure choices while waiting. | The adapter retains the post-success depth reads, conditional Sauron and winner checks, Phase Door safety query and ordered command attempts. It queues the answer when needed and then Escape. |

## Reactive defence dispatch

`borg_calculate_defense_effectiveness` visits the following donor choices in
numeric `BD_*` order. `combat.rs` ranks the returned signed scores, retaining
the first strict maximum. The adapter sets the simulation flag before the
scan and preserves the donor's resistance refresh early exit, which leaves
it set. The normal selected branch runs once in execution mode. The world
and command effects are tracked in #193.

| Dispatcher arms | Typed family |
| --- | --- |
| Speed and Bless | `reactive_speed.rs` |
| Protection from Evil, Grim Purpose and Shield | `defensive_wards.rs` |
| Resist All, fire, cold, acid, electricity and poison | `resistance_defence.rs` |
| Heroism, Berserk, Smite Evil and Rapid Regeneration | `physical_defence.rs` |
| Teleport Other | `teleport_other.rs` |
| Glyph and Create Door | `defensive_terrain.rs`, `glyph_flow.rs` |
| Mass Banishment, symbol Banishment and periodic nasty removal | `banishment.rs` |
| Earthquake, Teleport Level and Destruction | `emergency_defence.rs` |
| Banish Evil | `banishment.rs` |
| Detect Invisible and hallway light | `reactive_detection.rs` |
| Wait for Morgoth | `defensive_position.rs` |
| Displace, banish around, or illuminate Morgoth | `morgoth_defence.rs` |

The default dispatcher arm returns zero. Terminal panel shifts run before
this table and use `defensive_position.rs`. The adapter supplies current
spell, item and monster knowledge and applies the resulting world changes.

## Source reconciliation and engine boundaries

[Donor source index](TRACK-R-SOURCE.md) links the donor modules to the
policy, observation and execution inventories.

The R6 driver map above leads to the policy callers and engine boundaries
below. These rows supplement the caller inventory with the ownership of
queries, effects and build-dependent routes. The execution work in #193
will exercise the full route with legacy policy callbacks disabled.

| Source family | Work to carry forward |
| --- | --- |
| `borg_item_use.rs` | Rod, staff and wand helpers read slots, charges and failure observations. `item.rs` selects failure limits and activation matching. `consumable_attempts.rs` and `use_items.rs` hold consumable and recharge choices. #193 owns notes, item-use command queues, flags and retry effects. |
| `borg_item_id.rs` | `trip_policy.rs` selects item kinds eligible for flavour learning by sale. #196 owns the ordered identification facts used by wear, sale and retention. The manual Power, Prepare and Has What commands call `borg_object_fully_id` to format and queue inscriptions. That diagnostic output path belongs to the command boundary in #193. |
| `borg_item_enchant.rs` | `item_maintenance.rs` owns spell and scroll order, target eligibility and ranking, timing and action selection. The adapter supplies item observations and retains the ordered slot and prompt keys for #193. |
| `borg_flow_misc.rs` | The recovery, vein, light, vault, secret-door, shop, twitch, rest, and stair-leash rows above account for this module's policy entry points. The engine maps coordinate deltas to keypad directions, supplies grid memory, queues targets in order, initializes and clears scratch arrays, and commits flow and movement. [R5 source map](TRACK-R-R5.md) |
| `borg_caution.rs`, `borg_recover.rs`, `borg_escape.rs` | The early and late caution, combat and questor treatment, ordinary recovery and rest, and escape tiers, landing and staircase checks above extend the [R2 map](TRACK-R-R2.md). R8 supplies conditions, availability and projected danger in caller order. R9 preserves conditional RNG, borrowed-mana lifetimes, first successful source and goal changes. |
| `borg_danger.rs`, fear-producing paths in `borg_update.rs` | The blow, spell and aggregate assessments in [R2](TRACK-R-R2.md) and [R3](TRACK-R-R3.md), typed reach and fear rows above cover score, cutoff and spread. R8 owns race records, player traits, walls, distances and message-derived observations. R9 owns ordered writes to the grid and region maps and the warning and leaving effects. |
| `borg_fight_attack.rs` | [R3](TRACK-R-R3.md) and the attack rows above cover melee and missile ranking, partial projections, signed control danger, fixed and scaled attack profiles, spell reserves, device risks, and special melee. R8 owns monster knowledge, item and spell observations, and path geometry. R9 owns aim, simulated state and rollback, then one selected command and its effects. |
| `borg_fight_defend.rs`, `borg_fight_perm.rs` | The reactive dispatch table accounts for the scored methods, the no-op slot and the trailing visit. The permanent-buff row covers its separate ordered scan. R8 owns the facts supplied to projections. R9 owns temporary state, first-success alternatives, and final effects. |
| `borg_town_stock.rs`, `borg_town_shadow.rs`, `borg_town_record.rs`, `borg_town_dispose.rs`, `borg_trip.rs` | Modern plans use typed stock and ware service, eligibility and utility rules. Historical records use typed ordered dispositions. Trip planning uses the typed rune-resource, sale and changed-resource gates. R8 owns public knowledge, quotes, stock and slot order. R9 owns state restoration after kit trials, settlement and route effects. |
| `borg_update.rs`, `borg_messages*.rs`, notice and inventory modules, monster and object tracking, and the cave modules | #196 owns the typed per-think observations, knowledge, messages, updates, and resets. Include the order of the home and inventory trial observations where they feed R7. |
| `borg_think.rs`, `borg_commands.rs`, `borg_io.rs`, action and flow executors, and shop and wear commands | #193 owns the native command and effect routes, prompt handling, queue order and explicit mutation; verify that observations create no extra writes and that the selected effect executes once. Save and input lifecycle remain engine services. |

## Replay and review

The review pull request records the full candidate SHA, its tree and the
hosted runs. The gate uses four fresh starts, nine saved starts, two
opt-in formula starts, and one start each for town money scumming,
live town, disabled stores, dungeon trip planning, reserve purchases, and
learning purchases. It runs eighteen
Zoo starts at each of the 100,000 and 300,000 turn caps. The same workflow
requires the eighteen constructed controls listed below. The Zoo catalogue is
`207efe2eddf6ea6fb6bf487dd87f08333222d502`. Each suite compares native
Rust against candidate `check` and `switch`, with exact gameplay
streams and identical ordered effects between candidate modes. Runnable
fixtures, suite coverage and limitations are recorded in the artifacts.

Normal replay uses unmodified staged builds. The vault lane additionally
rebuilds the verified stages with the same test-only setup and one-shot
entry into the actual excavation routine. It requires a successful
Turn Stone to Mud cast in every arm and excavation-plan calls in both
candidate modes. The artifact records both baseline and rebuilt
identities, the source diffs, the common save, and its replay streams.
The lane exercises the successful cast. The focused Rust test checks
the order of the fallback actions.

The same instrumented builds run two lantern upkeep controls. Each arm
loads the same living depth-65 save for each action and reaches one
successful wear or refuel. The gate compares gameplay streams and
verifies the selected two-key queue in both candidate modes. A separate
Druid save with both fingers empty verifies the initial ring power
trial's restoration and one successful wear. A Mage save verifies the
Dimension Door target, the confirmation key, and the engine landing at
the selected grid. The remaining controls exercise two twitchy paths,
three glyph paths, and a successful escape from depth 100. The escape
starts from one common living save and verifies the transition to
depth 99 in each arm. A weak Warrior save verifies one successful meal
through the caution path in all three arms. A wounded depth-100 save
verifies a single questor healing potion and the resulting HP gain. A
bleeding Warrior save verifies one conditional roll and one treatment. A
wounded Priest save verifies one healing activation through ordinary
recovery and the exact donor note. Heavy stun and experience restoration
remain candidates for focused execution controls in #193. The
Trance Druid save verifies the signed score and one selected spell cast.
The Destruction Priest save verifies the projection and committed score
and one selected Word of Destruction cast after a Banish Evil projection.
A depth-100 Mage save reaches the reactive Teleport Other, Banishment
and Door Creation scoring routes. A second observation in the Mage control
compares the actual available missile brand and slay multipliers.

The additional local evidence in #195 includes extracted donor
comparisons of the scoring contributions, temporary logging of full
scores, and preparedness and restock controls. Hosted receipts compare
typed decisions with the native candidate implementations and compare
gameplay across both candidate modes and the pinned Rust donor. The
activation scorer retains the pinned donor table for the per-call
comparison. The fixed attack profile check compares 100 device profiles,
seven spells and ten ordered breath profiles with the pinned Rust donor
source. Panel detection receipts require one recorded effect per live note
of each kind. An audit invocation count establishes that the decision
was reached. Branch and effect coverage require separate evidence.

Independently review the named candidate's signed arithmetic, setup and
restoration order, ranking and ties, exact selected key sequences, the
two donor lineages, and the remaining source classification. Resolve
findings and revalidate the candidate before advancing beyond this gate.
[Milestone evidence #195](https://github.com/diegoami/borg-rs/issues/195) ·
[Observation #196](https://github.com/diegoami/borg-rs/issues/196) ·
[Execution #193](https://github.com/diegoami/borg-rs/issues/193)
