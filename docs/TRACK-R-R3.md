# Track R R3 — combat

[R3](https://github.com/diegoami/borg-rs/issues/120) builds on the
[R2 fight-or-flee gate](TRACK-R-R2.md) and compares against the same
pinned Rust donor from #114.

## Candidate selection

Attack and defence score candidates in increasing engine order. Both
choose the first strictly positive maximum, so a tie retains the earlier
candidate. The native caller prepares the target list, simulates each
candidate once and invokes only the selected action in execution mode.
The receipt records the ordered fingerprint of candidate IDs and scores,
the selected ID and score, and the native execution result. It records
an empty selection when all scores are nonpositive. Panel shifts and Resistance refresh can exit defence before
candidate scoring.

## Melee targets

The shared melee score adds the threat posed by the target to estimated
attack damage. A partial kill above the level cutoff gets one tenth of
that bonus, with signed truncation. For normal weapon thrusts, a target
with the same final score replaces the earlier target. The target scan
observes sleeping monsters, grid knowledge and proximity in donor order.

## Melee damage and hit chance

Melee estimates the dice average first, then applies the selected
slay or brand multiplier, damage bonuses and blows for a full round.
The hit calculation preserves the armor cutoff, the five-to-ninety-five
percent limit and the subsequent level and caster adjustments. It
floors the result at one before the target's HP cap and priority bonuses.

The damage multiplier takes the strongest applicable slay or brand.
After the hit estimate, melee caps damage before class adjustments,
then weighs uniques, breeders, summoners and questors in donor order.

## Basic projectile damage

Arrow damage takes the strongest bow or ammo multiplier, applies
point-blank conservation and then checks armor. Six elemental forms
apply immunity and vulnerability in donor order. Mana, Holy Orb,
dispels, Drain Life, Holy Word and weak light apply their original
resource and target rules before general target weighting.

## Trajectory and ammunition ranking

Bolts, balls and arcs choose the better score and prefer the closer
monster on a tie. The scan can substitute a later target at the same
score and distance. Ammunition uses cost to break equal scores and
retains the earlier quiver entry if both score and cost match. The saved
suite requires ammunition ranking coverage. Bounding, trajectory checks
and target execution run in donor order.

## Spell mana cost

Bolt and arc spells subtract ordinary mana and reserve penalties in
donor order. The extra small-pool cost compares against the score after
the first subtraction. The primary spell can skip ordinary penalties,
while the teleport reserve remains a separate condition. Spell legality,
class and mana are observed at their original call sites.

## Defensive risk thresholds

Defence scales casting failures for low, medium and extreme danger.
The saved suite requires improvement decisions. Each decision requires
a lower projected danger within the cap and current danger above the
action's minimum. Low-priority
buffs use a strictly bounded danger window, wider for a nearby unique.
Simulation continues to supply the danger estimates at the native
call sites.

## Resistance projections

Single and combined resistance simulations save the requested flags,
raise them for one danger estimate and restore them in the same order.
Fire uses the value captured before the first danger estimate. The
saved suite requires resistance projection coverage. The receipt verifies the actual raised and restored flag values for each
projection and compares the resulting danger between candidate modes.

## Waiting for a monster

The wait fallback can clear a prior wait during simulation before
scanning monsters. An eligible simulation scores one. Execution queues
the wait key, names the monster and sets the waiting flag in that order.
The saved suite requires each candidate mode to execute a wait and clear
an earlier wait flag. The receipt validates the cleared flag and the
applied effect order. An unexpected pre-scan decision after the scan
scores one without applying wait effects, so the finished replay can
report the mismatch.

## Combat draws

Attack skips use the native random value after the original simulation
and class checks. The receipt compares the draw and strict cutoff in
order and requires one recorded draw for each decision.

## Rare escape controls carried from R2

The three pinned smoke starts have a separate fresh Human Mage control
at seed `660`. The donor and both candidate modes execute the tier-five
phase fallback before the run ends. Both candidate receipts require the
actual fallback sequence. The executable hash is verified before and
after each run. Reloading a saved version changes this start's route.

Tier eight uses a constructed executor case. It covers phase exhaustion,
teleport success before later attempts, and leaving the level after all
previous attempts fail. This exercises the live attempt iteration with
fixed outcomes. The deterministic game replays have yet to reach the
tier-eight attempt sequences.
