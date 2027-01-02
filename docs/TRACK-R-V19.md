# Track R patched-v19 donor candidate

The patched donor is the Track P runtime commit `2505941e18a5b1fe0079eb5567d1682ac78f8000`. The previous patched-v17 donor `d491c4301da812d721d1ef06f023ea88f2ac8e56` is its ancestor. The pristine comparison uses Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. The carry imports official Angband `df767401d73577d5164d635fe8203eb5c95d0470` for the default build.

| Patched donor input | Tree |
| --- | --- |
| Vendored Angband | `c33dd9367f4682c0a7929151690bfc09626a2c75` |
| Patched C Borg | `a5be417720cb98deae75bccc989bc7b76ceb7199` |
| Engine data | `2e0c69ee7848c6958da8958e4d679875fc84e10f` |

Track R uses the same engine data and imports the engine changes outside `angband/src/borg`. A local `BORG_IMPL=c` build links the historical C Borg to the v19 engine and supplies the engine objects for the Rust link audit. For v19 C/Rust parity, build the C oracle from the pinned Track P worktree. CI compares the candidate engine sources with that worktree apart from the in-tree C Borg and the five harness integration files.

The default launcher selects `patched-v19`. Use `BORG_IMPL=rust BORG_RUST_PROFILE=patched-v17 harness/build.sh` for the previous profile, or substitute `patched-v16` for the earlier profile. Each historical build stages its matching engine and data. The v17 stage includes borg-rs's current CMake guard, which checks the profile marker written by staging. For new user profiles, the launcher copies `harness/borg-patched-v17.txt`, which is byte-identical to the v19 donor configuration.

Track R applies the changed policies through its assessment, navigation, recovery, room lighting, equipment and dungeon adapters. The v19 recheck preserves a fit dive intent during recall and checks recall before descending. Policy receipts report calls to the existing policy families. The focused Track P carry scenarios exercise individual v19 decisions, and the engine-linked Track R stair regression runs both the stair flow and caution decisions with a pending recall and with recall cleared. The v19 comparison retains fixed-suite C/Rust parity on the donor, fixed-suite Rust replays on the candidate, ordinary smoke, saved recall and sprint replays, and the pinned Zoo comparison. Promotion requires that evidence and independent review. [Track R v17 checkpoint](TRACK-R-V17.md) · [Track R CI](../.github/workflows/track-r.yml)

## R10.2 store eligibility

`store_buy_eligibility.rs` owns the ammunition and book restrictions,
black-market exceptions and gold tiers, scumming eligibility and purchase
history guard. `store_sell_eligibility.rs` owns the sale checks for shop
acceptance, identification, mana supply, artifacts and purchase history.
The adapters supply live observations, emit the buy-back note and record
the money-scum target. The patched-v19 adapter also checks whether the
shop refuses the actual item as worthless, after checking the Borg estimate.

The Track R checker pins the two C functions and the independent test
transcriptions. The Rust suite compares decisions and the order of engine
queries and tests trait reads, history and target writes through the same
adapter functions used in play. The full route must reach both rules in the
checker. The historical patched full suite also requires both call counts.

`store_stacking.rs` owns the compatibility checks for adding one item to a
stack and the rules for counting duplicate holdings. The adapter resolves
live inscriptions, reads the destination kind's stack limit and supplies
pack and equipment slots in order. The historical patched full suite
requires both rule entries.

`home_trade.rs` owns the room, swap-slot, eligibility and power decisions
for clearing unwanted home stock, withdrawing swaps and considering
deposits. Taking unwanted stock permits a tie and chooses the last ware at
that power. Swaps require strict improvement, including after the pack is
restored and reevaluated. A deposit requires higher home power and at
least the original player power. The adapters keep the original mutations,
observations and restoration order, including device charge adjustments.

The checker pins the C functions and the independent Rust transcriptions
for the home rules. The historical patched full suite requires all nine
home decision receipts in aggregate. The checker exempts them from the
general coverage requirement because short runs can finish without
reaching home withdrawal and swap decisions.

## R10.3 tracking and pursuit

`monster_pursuit::follow` owns visibility and the first decisions for a
missing tracked monster. The adapter supplies the old grid, senses and
race flags. Patched-v19 deletes the tracked monster underfoot before
checking its visibility. The follow loop snapshots the kill record at
entry, so its original position is also the position used by the
stationary-monster check. C's `randint1(100)` becomes
`randint0(100) + 1`, preserving the draw between the floor and race checks.

The neighbor scan reads the eight engine offsets in order, rejects
out-of-bounds, blocked and occupied grids, then checks visibility before
adding an eligible offset. The destination rule clamps each offset sum
before the adapter reads the destination grid. The relocation check
preserves the donor's unchanged-position guard, so the current adapter
deletes the entry if it reaches that guard.

The historical full suite requires all six follow receipts in aggregate.
Visibility is counted for the original grid and each candidate grid
checked during the neighbor scan. The other receipts count gates reached
once per follow. The Rust tests compare decisions and query order with
the pinned C transcriptions. The native fixture checks engine reads,
coordinate order, tracked state and RNG consumption.

`monster_pursuit::near` classifies tracked monsters after the level-wide
scary-monster checks. It uses the maximum coordinate difference, allows
town scans beyond the supplied radius, and preserves the order of the
unique and summon-flag queries. A questor contributes eleven to the
unique count. A summoner sets the corridor slot only at distances below
eight. The historical patched full suite requires the classification
receipts in aggregate.

`monster_pursuit::threat` owns the level-wide scary-monster rules. They
run before the radius test and retain the donor's resistance, breeder
count, level and class thresholds, with monster base and spell queries
performed only where needed. The adapter snapshots the player level once
per monster, and the differential checks the order of the remaining
trait, base-name, and spell queries.

`monster_pursuit::locate` matches parsed messages against already tracked
monsters of the same race. It first searches the short radius with a
projectable path, then searches the extended radius if the first pass
finds no match. Equal distances keep the later slot. The adapter supplies
the ordered slots, distance and projection queries. The historical full
suite requires the existing-monster match receipt in aggregate.

Before those passes, the adapter looks for a similar object, then a
similar monster on its current native grid. Both conversion searches
use the same display glyph, color exceptions, radius, and tie policy.
The full suite also requires the conversion candidate receipt.

`observations.rs` computes the initial floor-item value and matches
tracked item glyphs. The Rust adapter looks up the floor object once
within creation, after allocating the take slot. The donor obtains the
handle before allocation, and eviction edits only Borg memory. Rust
requires the handle to exist at the lookup, corresponding to the
donor's unconditional dereference. The native fixture checks potion
color, flavor, hallucination and the resulting grid and goal updates.

The historical patched full suite requires four world-observation
receipts in aggregate. The monster receipts count candidates that reach
the appearance check and new records that reach the regional-fear
check. The floor-item receipts count candidates that reach the glyph
check and new records whose value is assessed. Individual runs can
finish before reaching these paths.
The native fixture fills both tracking tables and checks the selected
eviction slot, the original and new grid links, and the RNG state after
one draw per replacement. It also checks the value read from an
inscribed floor object.

## R10.4 spell rules

`spell_casting.rs` checks cast readiness and failure for spells found in
the Borg's book table. Readiness keeps the class mana reserve and tests
the nourishment, teleport and Magic Missile exceptions in that order.
Failure checks the zero-failure flag before testing whether a
necromancer is in bounds and on a lit square. The minimum and the
50-percent cap apply before stun and amnesia, followed by the final cap.

The class-book adapter still reads each spell and its flags in book
order. `observations.rs` classifies its status, prioritizing forgotten
spells and the level requirement before learning and use. The historical
patched full suite checks aggregate coverage of all three paths.

## R10.4 flow spread

`flow_spread.rs` checks whether a flow can enter a grid before the
adapter consults the cached danger. The rule considers terrain,
monsters, shop entrances and traps in donor order. The shop check
preserves the coordinate difference between the patched and vanilla
profiles. The historical patched full suite requires aggregate
coverage of the grid admission check. The receipt counts one call per
spread that reaches grid admission.

## R10.4 backup swap protection

`equipment.rs` checks loss of confusion and blindness resistance and
free action. Light or dark resistance can stand in for blindness
resistance, and a perfect saving throw can stand in for blindness
resistance or free action. The equipment adapter reads the trial
traits at the donor's original points relative to restoration.

The receipt counts each protection evaluation, so a swap can contribute
one for armour and one for the weapon. The full route does not require
this receipt in aggregate. The native fixture drives both trial paths.

## R10.5 line of sight and projection stepping

`projection_geometry.rs` contains the integer line-of-sight and stepping
algorithms from `angband/src/borg/borg-projection.c`. The donor defines
`borg_los` at line 45 and `borg_inc_motion` at line 466 (line 478 in the
patched-v19 C donor).

The adapter supplies the origin bounds check and the tile predicate.
The older donor uses `borg_cave_floor_bold`, which admits passable rubble.
The patched-v19 donor uses `borg_cave_sight_bold`, which blocks passable
rubble on intermediate tiles. The Rust adapter preserves that distinction
with `PATCHED_V19`.

The geometry tests, native fixture and replay comparisons cover these
helpers. Moving them adds zero typed-policy entries or receipts.

## R10.5 pure and dark projection paths

`projection_geometry.rs` traverses the ray for `borg_projectable_pure`
and `borg_projectable_dark`. These functions start at lines 373 and 421
in `angband/src/borg/borg-projection.c` (377 and 429 in the patched-v19
C donor). The adapters supply the range check at each step, the profile
settings, and the terrain and monster observations.

Pure projection blocks unknown terrain. Dark projection requires at
least one unknown tile after the origin. Both check terrain before
accepting the target, then check whether monsters or patched-v19 rubble
block further travel. Dark projection checks for an origin monster in
every profile. Pure projection checks for one in vanilla. Geometry
tests and replay comparisons cover the paths.

## R10.5 ordinary and offset projection paths

`projection_geometry.rs` traverses the ray for `borg_projectable`
and `borg_offset_projectable`. These functions start at lines 244 and
327 in `angband/src/borg/borg-projection.c` (244 and 331 in the
patched-v19 C donor). Ordinary projection asks the adapter for its
unknown-terrain limit on each step. The adapter computes that limit
from current HP, defensive position, monster danger and regional fear.

Ordinary projection accepts walkable rubble at the target. Patched-v19
blocks further travel through it. Offset projection rejects walkable
rubble at the origin, at the target and along the ray in all profiles.
Both variants ignore monsters along these paths. Geometry tests and
replay comparisons cover the paths.

## R10.5 cave light collection

`cave_light_geometry.rs` collects the lit coordinates for
`borg_update_light`, whose donor starts at line 70 in
`angband/src/borg/borg-cave-light.c` (line 90 in the patched-v19 C
donor). The adapter clears the previous light, resolves the radius,
and records the player grid first. It supplies engine distance and line
of sight for the patched radius scan and applies each light mark in
the order the traversal emits it.

The vanilla traversal preserves the donor's torch order, strict edge
checks, duplicate west-corner entries and capped outer view scan.

## R10.5 cave view traversal

`cave_view_geometry.rs` computes the ray and octant-strip traversal
used by `borg_update_view`. Both C donors define
`borg_update_view_aux` at line 87 and `borg_update_view` at line 177
of `angband/src/borg/borg-cave-view.c`.

The adapter reads engine bounds and sight, supplies the profile's terrain
predicate, and records the view marks as they are emitted. The traversal
records the player first and retains diagonal, axial and strip order.
It reads marks from the earlier parts of the scan when deciding whether
to check line of sight. The adapter clears the old view before scanning
and removes the temporary easy-view marks afterward.

The view adapter uses `borg_cave_sight_grid`. Walkable rubble obstructs
sight in patched-v19. The older patched profile and vanilla use the
floor predicate, which counts walkable rubble as transparent.

## R10.5 item prices

`item_price.rs` computes known and guessed prices for the item analysis
adapter. The patched C donors define `borg_object_value_known` at line 43
and `borg_object_value_guess` at line 262 of
`angband/src/borg/borg-item-analyze.c`. Pristine Angband at `c14fa18b0`
defines them at lines 43 and 266 of `src/borg/borg-item-analyze.c`.

Rust uses the patched rule from milestone 8 patch 0082 in both profiles.
It prices positive stat modifiers directly. Pristine Angband uses stat
flags and the item's `pval`, and skips the wearable modifier credits
when `pval` is zero.

The adapter reads the base kind and supplies artifact and ego costs on
demand. A zero kind cost stops the calculation before either of those
lookups, and a zero artifact cost stops it before the ego lookup. The
calculation preserves the patched donor's narrower ammunition bonuses
and truncation of intermediate prices. The aware-item lookup and the
final cursed-item rule stay in the item analysis adapter.

Run `python3 harness/track-r/compare_item_price.py` from a checkout
containing the pinned pre-extraction commit to reproduce the price and
lookup-order comparisons.

## R10.5 item-analysis charges and price selection

The charge and final-price blocks in the three C donors use the same
rules. In `angband/src/borg/borg-item-analyze.c` they are at lines
557–595 and 607–619 in the vendored patched-v16 tree, and at
592–630 and 642–653 in patched-v19 (`2505941e`). In pristine Angband
(`c14fa18b0`), see lines 561–599 and 611–623 of
`src/borg/borg-item-analyze.c`.

The `borg_item_analyze` adapter supplies the known and live pval values,
timeout and kind recharge time on demand. `item_analysis.rs` interprets
rod stack readiness and staff and wand charges. It keeps the donor's
read order, rounding and fallback for a zero kind recharge time.

`item_price.rs` selects the price from the known item, the aware kind or
the guessed value, in that order. The curse check follows price
selection, and The One Ring retains its selected price.

Run `python3 harness/track-r/compare_item_pval.py` from a checkout
with the pinned base commit to compare pval and ordered reads.

## R10.5 item activation identification

`item_activation.rs` records the activation of an observed item. An
explicit activation takes precedence. The donor treats BIZARRE as The One
Ring’s activation, assuming no other artifact has it. With no explicit activation, the rule resolves
the elemental rings and supported dragon armour by subtype. If subtype
IDs coincide, the last match in donor order wins.

The adapter supplies the observed activation and the initialized subtype
and activation indices. The activation block is identical in all three
donors. See `angband/src/borg/borg-item-analyze.c` at lines 513–555 in the
vendored patched-v16 tree and 548–590 in patched-v19 (`2505941e`).
Pristine Angband (`c14fa18b0`) has the block at lines 517–559 of
`src/borg/borg-item-analyze.c`.

Run `python3 harness/track-r/compare_item_activation.py` to compare against
the pinned pre-extraction Rust rule. The native recall-stairs probe also
checks activation identification through `borg_item_analyze`.

## R10.5 item curses, negative flags, and slays

`item_traits.rs` projects active curses and slays into the Borg item and
detects known flags with negative property power. Curse power 100 is
permanent. The slay attached to the last active entry for a race supplies
its multiplier. The adapter retains the order of the flag, curse-name,
and slay-table queries and passes the observed arrays to the helpers.

The three donor helpers match across all profiles. See
`angband/src/borg/borg-item-analyze.c` at lines 322–421 in the vendored
patched-v16 tree and patched-v19 (`2505941e`), and
`src/borg/borg-item-analyze.c` at lines 326–425 in pristine Angband
(`c14fa18b0`). The native recall-stairs probe checks the adapter with a
weapon carrying an orc slay, an aggravation flag, and curse powers 99 and
100.

## R10.5 home equipment scan

`home_equipment.rs` counts the properties and equipment scanned at home,
includes worn equipment in duplicate matching, and computes weapon
damage. Duplicate matching reserves a second ring slot and uses subtypes
for rings, amulets, and dragon armour. The donor's sustain tally, ring
stat threshold, and 16-bit counter arithmetic are preserved. The adapter
still supplies flags, class and combat traits, and live equipment.

A byte-for-byte comparison of `src/borg/borg-home-notice.c` at lines
283–339 and 381–639 matched in vendored patched-v16, patched-v19
(`2505941e`), and pristine Angband (`c14fa18b0`). The patched trees'
banishment scroll counter at lines 740–741 falls outside those excerpts. Run
`python3 harness/track-r/compare_home_equipment.py` for the pinned Rust
comparison. The native recall-stairs probe covers full and hypothetical
home scans, including an equipped ring and an unidentified home item.

## R10.5 home supplies and capabilities

`home_supplies.rs` resets the scan counters and accounts for fuel, books,
food, potions, scrolls, devices, and ammunition. It preserves healing
stock across hypothetical and empty scans, the staff charge threshold,
and the patched count for banishment scrolls in both Rust profiles.
`home_capabilities.rs` accounts for spell access, the glyph activation,
sustained stats, player flags, and racial resistances. The adapter
supplies observations and applies each spell or activation contribution
in donor order.

The source is `src/borg/borg-home-notice.c` in the vendored patched-v16
and patched-v19 (`2505941e`) trees. Reset and supply rules are at lines
146–278, 558–576, and 641–790, and capability rules are at lines 796–934.
Pristine Angband (`c14fa18b0`) omits the two-line regular banishment
scroll rule. Its subsequent lines are shifted by two.

Run `python3 harness/track-r/compare_home_supplies.py` to compare stock
counts, capability contributions, and query order with the pinned Rust
adapter. The native recall-stairs probe covers full, hypothetical, and
empty home scans with healing, banishment, teleport staves, and a glyph
activation.
