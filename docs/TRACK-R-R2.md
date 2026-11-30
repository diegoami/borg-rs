# Track R R2 — fight or flee

[R2](https://github.com/diegoami/borg-rs/issues/117) preserves the behavior
of the #114 Rust donor pinned by the [R1 gate](TRACK-R-R1.md).

## Boundaries

| Source | Native inputs and effects |
| --- | --- |
| [Danger](../borg-rs/src/borg_danger.rs) | Race and terrain reads, vault and bounds checks, physical and spell adjustments, and ordered accumulation of monster danger. Keep the reads at the native boundary while moving the arithmetic over typed inputs. |
| [Caution](../borg-rs/src/borg_caution.rs) | Healing, retreat and flight decisions can write the goal, mana traits and stair flags or queue actions. Compare ordered observations and effects before switching these decisions. |
| [Escape](../borg-rs/src/borg_escape.rs) | Landing estimates draw RNG and escape attempts may temporarily change mana or commit keys and state. Capture exact draw order and failed as well as successful actions. |
| [Recovery](../borg-rs/src/borg_recover.rs) | Light maintenance can return before danger or RNG reads. Subsequent rest, spell and item attempts queue actions and change state. Preserve early exits and commit the selected effects once. |

## First danger slice

`MonsterDanger` takes the adjusted physical and ranged scores, the energy
multiplier, and the optional mean spell frequency. The native boundary
reads that frequency only for estimates that use it. The candidate
applies the original frequency buckets and signed integer division, then
chooses the greater score with an upper limit of 2,000.
`GridDanger` applies the same upper limit after native accumulation.
The out-of-bounds return, the earlier adjustments, and the order of
engine reads and monster visits stay at their existing call sites.

Check uses the native scores. Switch uses the typed scores. Both modes
record the same inputs and zero-mismatch requirement for each policy.
`track-r.json` now uses `borg-rs/track-r@2` with an `entries` map. The
gate requires a receipt per candidate start and nonzero suite-wide
coverage for each entry. It compares check and switch counts by entry
and keeps the first differing input. The original R1 receipt format and
evidence remain available at the accepted #121 commit.

The focused Rust test covers the frequency cutoffs and full-damage
case, signed truncation, energy scaling and the upper limit. The
three-arm smoke and Zoo jobs compare the donor and both candidate modes
on the established fresh starts. Later R2 slices still need targeted
replays for retreat, stairs, escape, and recovery effects.

## Protection from evil

Physical and spell danger share this check. The native boundary still
looks up the monster race first, reads the evil flag only while the buff
is active, and reads the player level only for an evil monster while
protected. The typed input records why the comparison was skipped or
the two levels used. The rule applies at equal or higher player level.

The focused test checks inactive protection, a non-evil monster, and
player levels below, at, and above the race level. It also checks that
the skipped inputs are never read. The three-arm gate requires a
`protection_from_evil` entry with suite-wide coverage and zero mismatches.
The focused tests supply the eligibility combinations. The Zoo run
checks exact gameplay for the states reached in its starts.

## Sleep and Crush eligibility

The sleep policy covers the physical adjustments for Sleep, Sleep II
and Confuse and the separate ranged Sleep II rule. Physical eligibility
uses player level minus 15. Ranged eligibility uses the donor's piecewise
limit and still reads the player level before checking proximity and
monster flags. Both paths preserve the resistance and unique checks.

Crush requires estimated remaining HP below four times player level and
a visible floor. The native boundary still reads the grid only below the
HP threshold and tests visibility before floor. The existing callers
apply the selected result to the same score as the donor, including the
special vanilla assignment in the ranged block.

An inactive condition is an explicit policy input. The gate counts the
decisions reached in play, including inactive ones. Focused tests cover
active thresholds and skipped reads. A successful fresh-start gate alone
does not establish that a spell was available or cast.

## Sleeping, confused and stunned monsters

Both damage estimates now share the typed adjustment for a sleeping
monster. The native boundary reads the player level only while the
monster sleeps. At level 25 or higher, halve the score before applying
the alertness increase. An awake monster keeps the input score.

The condition adjustment applies confusion before stun using signed
integer arithmetic. The callers keep these adjustments at their
original positions relative to Sleep, Crush and Confuse eligibility.
Focused tests cover signed truncation, the level-25 boundary and
simultaneous conditions. Both adjustments have their own gate entries.

## Regional and nearby grid fear

The grid caller still reads the same bounds, vault checks, depth and
fear-map entries in the same order. The typed policies weight the two
allowed fear contributions by the caller's horizon and apply the
depth-100 limit to regional fear before nearby-monster fear is added.
Monster visits and the final grid limit follow in their existing order.
Focused tests cover the depth and score cutoffs and signed weighting.

## Speed and monster moves

The player cadence policy rounds up game turns per player move. The
monster-move policy keeps the original integer scaling by the danger
horizon, rounds up to whole hits for full-damage estimates, and applies
the minimum energy of ten. The player speed lookup and cadence still
precede the monster speed lookup. The caller retains speed adjustments,
the later pursuit override, and all observations of the game state.

Before the energy lookups, typed speed adjustment applies the fast
player's unique-sensitive cap, temporary haste, the monster slow spell
and the low-max-HP dungeon adjustment. The caller still reads the
player's energy before the monster's energy.

Monster pressure applies the stall discount, physical eligibility and
pack and breeding increases before sleep effects. Physical pressure
retains its two player-level bands. Ranged pressure has its own multipliers
and retains signed truncation after each increase.

## Recovery entry and paranoia roll

The recovery caller maintains light first and computes grid danger
through the native engine path. The typed danger guard preserves the
inclusive threshold of one quarter of avoidance. If the guard permits
recovery, the native caller draws once and reads the half-HP and
quarter-HP conditions in their original order. Both modes see the
same draw and apply the same penalties. Item, spell, and rest effects
remain in the caller. The three-arm gate compares the resulting keys,
messages, and deterministic game state alongside the two new receipts.

## Saved continuation gate

`harness/track-r/check.py DONOR CANDIDATE OUTPUT --saved-controls`
builds two living saves from the pinned Rust donor's Warrior and Mage
smoke births at 20,000 turns. The three arms each resume an isolated
copy with the saved RNG and an exact 65,000-turn cap. The gate checks
the pre-run save hash, native loaded turn, and executable identity.
It retains the donor saves, raw attempt logs and the comparison.
These replays extend coverage beyond fresh births while retaining the
three-arm exact-match and per-policy coverage requirements.

## Rest effects

For ordinary HP/SP recovery and mana recovery, Track R compares the
ordered effects before the native caller applies the selected plan
once. HP/SP recovery announces the rest, queues `R&` and Enter, and
resets the bounce timer and invisibility check. Mana recovery announces
the rest, queues `R*` and Enter, and clears the in-shop flag.

The native caller still owns the rest eligibility checks and the
light-instead-of-rest exit. The gate requires positive coverage of both
rest plans and checks the resulting key and message streams. The focused
test checks the order of the key and state effects for each plan.

## Escape thresholds and landing tolerance

The escape caller reads health before heavy stun and keeps the original
spell failure limits and their precedence. Each escape tier uses the
same signed avoidance scaling and risky-play increment. The tier order
and attempts to use stairs, spells and items remain in the native caller.

Phase Door and Teleport still check the ability first and use the native
landing sampler, with the same grid reads, unknown squares and RNG calls.
The typed policy allows a number of scary landings equal to the current
tolerance. The native caller logs the same result and attempts a chosen
action in its original position.

## Desperate stair approaches

The native caller finds the nearest unoccupied up and down stair in
order. Each approach compares a typed route and success note before
any flow attempt. HP, level and nearby monster checks still occur where
the donor made them. The caller attempts the chosen flow once with the
desperation flag set, logs only success, and clears the flag after
either outcome. A failed flow still falls through to the next approach.

## Deep saved controls

The saved lane also creates two synthetic Warrior saves using the
pinned donor's existing `-make-fixture` frontend. Seed 602 starts at
depth 85 with an equipped character and escape supplies. Seed 603
starts next to Morgoth at depth 100. Every arm loads the same save
with its RNG intact and runs to an exact 25,000-turn cap or death.
The gate checks the origin depths and requires a rejected Teleport
landing in the depth-85 donor trace and a successful melee hit on
Morgoth in the depth-100 trace. The full traces must then match in
both candidate modes. The generated saves and all replay attempts
are kept with the saved-lane evidence.

## First step of a retreat

The retreat caller still simulates movement, assesses danger and reads
level and hit points in the original order. The typed first-step rule
keeps the strict hit-point cutoffs and the inclusive half-current-danger
cutoff. A surrounded Borg of at least level 20 uses the current nearest
route length to decide which hit-point limit applies. Monster checks,
route and tie selection, and the committed movement keep their native
order.

## Ordered effect observations

The candidate arms retain `track-r-effects.jsonl` for every start.
It records the shared recovery RNG draw, each applied rest effect, and
the desperation flag changes around a stair flow attempt and its
outcome. The gate verifies the count of recovery draws and applied rest
plans against their policy receipts. It checks each rest sequence and
the opening and closing of each stair attempt, then compares the full
event order between check and switch. All three arms still compare keys,
messages and deterministic game state against the unchanged Rust donor.

Each completed Phase Door or Teleport sample also records the number
of returned random coordinate pairs, an ordered fingerprint of those
pairs and the scary-square count. The fingerprint includes rejected
coordinates in y-then-x draw order. The gate requires one sample record
per landing decision and compares the sample records between the two
candidate modes. The sampler always uses the native RNG.

## Retreat and back-away movement effects

After selecting a direction, retreat and back-away compare and apply
an ordered move plan. Both paths write the goal coordinates, announce
the move, queue its key and then clear the flow goal. The native
boundary keeps its direction-table lookups and note formatting at
those execution points. The effect receipt checks the order and
requires the same direction for the target and queued step.

## Direct critical escape

At the highest danger tier, the caller tries the stair first. When
teleportation is allowed, the plan tries four spells at 5 percent
failure, then items and leaving the level. It retries the spells and
staff with relaxed limits before attempting Teleport Level. Phase Door
options follow only if the native landing sampler allows them. The
receipt compares ordered attempts and stops at the first success.

## Last-ditch escape

After the first emergency sequence fails, the caller lends the Borg
its maximum mana before trying the remaining options. The typed plan
lists the attempts in each of the three fallback groups. The native
boundary checks each group's eligibility at the original point and
attempts each offered action once, stopping on the first success.
The exact donor leaves the borrowed mana in place on success and
restores the saved value after failure. The ordered effect receipt
checks the borrow, attempted actions and final mana value.

## Escape danger tiers two and three

The next two danger tiers compare five independent attempt sequences.
Tier two tries spells with a stricter failure limit before checking
items and trying the normal limit. Its phase sequence uses ordinary
spell checks. Tier three checks the configured failure limit, with
different action order for the initial and fallback phase sequences.
The native caller still checks stairs, landing safety, the anti-summon
timer and teleport permission in donor order. The gate requires one
ordered effect group for each decision and rejects attempts after success.

## Escape danger tiers four through eight

The remaining tiers use the ordered attempt boundary for teleport,
Phase Door and Shoot and Scoot. The shared phase recipes retain the
caller-specific landing checks, timers and success effects. Tier eight
still tries leaving the level after its other teleport methods fail and
clears the twitch counter only after an escape succeeds.

A depth-65 Priest fixture replays low-mana phase and teleport attempts
and Shoot and Scoot. The saved gate requires each of those three
attempt sequences in both candidate modes. The pinned donor creates
the save and serves as the gameplay oracle for the same continuation.

## Hit-point and mana rest thresholds

The typed rest need checks the strict hit-point deficit and the three
mana limits in their original positions. General recovery checks 60
percent of maximum mana through depth 85 and 70 percent deeper.
The separate mana rest checks 80 percent. The native caller still
reads depth before the condition checks, reads HP before mana, and
skips both resource checks when a recoverable condition already
justifies rest. Safety and light checks stay at their native boundary.

## Healing during combat

Caution compares typed healing estimates and its wound-severity roll.
Vanilla's three lower tiers scale with missing HP and retain their
minimums. The patched rules retain fixed amounts. The native caller
makes the same single decision draw at the original point and captures
it in the ordered receipt. The cutoffs still skip normal healing only
when stun, poison and bleeding permit it.

Confusion and blindness share the existing treatment executor with
recovery. Caution keeps the danger checks, teleport staff availability,
blindness draw and success notes at their donor call sites. Each chosen
recipe attempts the same items in order and ends at the first success.

## First recovery treatment pass

The first pass compares the ordered recipes for the eleven recovery
causes before any treatment attempt. The caller retains the original
condition, paranoia, health and mana gates in their original order.
The boundary reads item and spell availability as each treatment is
attempted, stopping as soon as an action succeeds. The trace reports
active cures and their outcomes separately from the total number of
plans compared.

## Recovery with supplies

The later treatment pass compares nine ordered recipes and uses the
same single-attempt executor as the first pass. Eligibility and item
reads stay in place, including the HP check before selecting forced
critical healing. The poison recipe retains both attempts at the
fast-recovery mushroom. Receipts mark the recovery pass and compare
the order and outcome of the treatments actually attempted.

## Rod recharge

A fifth saved control uses the recorded [depth-78 Warrior](../harness/saves/captured-extended/README.md)
with a pinned save hash. It uses the original natural scenario's seeded
load and cheat-death flag, then stops at turn 3,010,001. All arms must
validate the input hash and loaded turn, and the donor must announce an
actual rod recharge. The native caller still checks rods and rest safety
in its original order. The typed plan announces recharge, resets the
bounce timer, queues `R100` and Enter, and clears the in-shop flag.

Positive rod-plan coverage is required in the saved lane, where the
scenario reaches it. Fresh smoke and Zoo still require receipts and
check every rod observation they encounter.

## Physical blow reduction and hit chance

After scoring a blow, the caller reads the current damage reduction
and the typed calculation keeps the zero floor. Full-damage estimates
skip the hit calculation. Partial estimates preserve the integer
armor formula and five-percent minimum. The vanilla rule can exceed
100 percent and considers a nearby unique even at zero attack power.
The patched rule retains its distinct arithmetic and upper limit.
The callers keep their original blow order and effect-specific scores.

## Elemental physical blows

The native caller checks immunity before assigning damage or hit power.
A single typed calculation handles the four physical elemental effects.
It applies permanent and temporary resistance before vulnerability and
the effect-specific fear adjustment, then applies protection from evil.
Cold keeps its temporary resistance reduction when vulnerability is
present. Acid keeps its separate corrosion penalty and hit power.

## Physical status blows

The typed calculation keeps the donor's effect penalties for poison,
disenchantment, charge drain, blindness, confusion, fear, paralysis, and
hallucination. The caller retains hit power and short-circuit observations,
including the player-class read for unresisted blindness and confusion.
Resisted blows retain their base damage without the protection-from-evil
half, as in the donor.

## Physical resource and stat loss

The typed score covers theft, drained stats, and lost experience. The
caller keeps the original short-circuit order for dexterity, resources,
sustains, and restoration spells. The calculation retains the low-level
gold penalty even when theft is prevented and applies the protection
half only when the donor reached the effect penalty. The caller retains
the distinct level-50 tests for the four experience-drain effects.

## Physical impact and shield armor

The shield calculation preserves the original 16-bit armor conversion.
The impact policy handles ordinary hits, shatter, and all-stat drain.
The caller adds kick fear directly to total danger before reducing and
scaling the individual blow. Shatter caps armor before adding its fear
penalty. The all-stat-drain damage still bypasses the protection half.

## Elemental ranged spells

The saved suite requires this policy because the three opening smoke
runs do not cast these spells. Every suite still checks any casts it sees.

The typed score covers the acid, electricity, fire, cold, and poison
breaths, balls, and bolts. It retains the separate caps and spell-power
formulas. Ranged cold follows the ranged vulnerability rule. Poison
bolts add no fear, and the donor's resistance checks can suppress fear
from poison breath and balls. The native caller still classifies bolts
for trajectory checks, including the immune acid case.

## Summoning fear

The saved suite requires summoning coverage because the opening smoke
runs do not summon. Any summons reached in other suites are still compared.

The native caller still scans the same grids in the same order and
carries the protected-space total between spells. The typed score
keeps the protection and ward multipliers, the distinct near-unique
rules for Ainu and unique summons, and division before the summoner's
unique discount. The single-monster case keeps its undiscounted score.

## Ranged spell aggregation

The caller keeps bolt trajectory checks ahead of scoring and still
drops secondary fear at maximum depth 75. The typed mean applies damage
reduction, the zero floor, and the shelter discount before division.
Peak selection keeps the inclusive one-and-a-half mean cutoff and the
strict four-fifths HP cutoff. The HP read is skipped whenever the caller
requests only the mean or the peak already passes the first comparison.

## Utility spells and simple projectiles

The typed score covers shrieks, distance-limited hits, physical
projectiles, magic missiles, common status spells, and utility fear.
The native caller still checks status resistance before the saving
throw and reads mana for Forget only after a failed save. Magic
Missile retains its bolt trajectory check.

## Non-elemental breaths

The saved suite requires these breath effects. The three smoke cases
do not cast them, and all suites compare any actual casts.

The typed calculation covers the remaining breath caps and damage
divisors. It keeps light and dark blindness fear, the separate sound,
plasma, and force stun rules, and the fear retained by resisted chaos
and stun-protected gravity. The native caller still short-circuits
class and stun observations when protection blocks the effect.

## Other ranged attacks

The saved suite requires this policy. The opening smoke cases do not
cast these spells, and all suites compare any actual casts.

The typed score covers the remaining damaging ranged spells, including
nether delivery types, water, mana, light and darkness, and mind attacks.
The caller still limits save, resistance, and stun observations to the
original paths and retains bolt classification. Water and Storm add
their stun penalties to fear. Plasma and Ice bolts add theirs to damage.

## Healing and defence before flight

Caution chooses the order of its healing and defence attempts from
observations made after describing the current square. It offers
eligible mages defence first and most other characters healing first.
The patched policy can offer healing while fleeing on a survivable
grid. Each action executes at the native boundary and stops the
sequence on success. R3 takes over the decisions inside defence.

## Leaving and fleeing goals

Caution's shared goal transition checks whether the selected flag is
already active. New goals write their note before setting the flag.
Repeated requests leave the flag and message stream alone. The receipt
records the initial flag and validates the ordered effects. The native
caller still determines when to request either goal.

## Normal stair choice

Normal cautious stair choice applies one typed flag change at a time.
The preparedness call still follows the fleeing assignment, and the
scary-monster and town rules keep their late overrides. The caller
retains the original conditional observations for Morgoth readiness,
supplies, and sale counts. Check and switch record each applied flag
assignment in order.

## Strategic retreat route

Retreat ignores targets outside the best route's distance on either
axis, stops before a tenth step and requires each simulated square to
be safer than the current square. These decisions compare and switch at
their original call sites. The engine still visits candidates in order,
checks terrain and adjacent threats and records the last safe arrival
at an allowed distance.

## Back-away grid selection

The native caller still examines neighboring grids and monsters in
the original order. After filtering out adjacent threats it compares
the danger against avoidance, the level-based reduction threshold,
and the best danger. Ties keep the recovery preference and the
freedom and depth checks. The recorded grid danger is still assigned
before the freedom check and the tie decision.
The saved suite requires positive danger coverage. The Zoo requires
a positive count of equal-danger ties, which it reaches in play.
Every suite compares the actual calls it reaches.
