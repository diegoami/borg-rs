# Track R R5 · Navigation and dungeon decisions

The donor is the Rust vanilla port from #114 at
`a4ccd0db06a35f680074a6a0218f1c5ab18285bf`. Both donor and candidate use
Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. The Zoo catalogue is pinned
at `207efe2eddf6ea6fb6bf487dd87f08333222d502`.
[Track R roadmap](https://github.com/diegoami/borg-rs/issues/115) ·
[Repository-wide track overview](https://github.com/diegoami/borg-rs/pull/113)

## Decisions and native effects

| Slice | Behavior covered |
| --- | --- |
| Flow budgets and danger | Movement costs stay in grid steps. The spread optimizes against the origin cost and stops at the original depth limit. The danger cutoff keeps the original override order and rounding. |
| Movement ties | Dungeon ties retain the first candidate. Town ties draw once from the original bound. Digging and movement still run after the tie is resolved. |
| Flow cache | A grid can be cached, blocked, marked, or assessed. Vanilla uses different danger sampling for a desperate seed and for a newly reached cell. Requested invalidation clears both danger arrays and the queue. |
| Stair searches | Keep food, light, forced descent and recall restrictions, plus the level-36 change in upward search. Preparation and the sale hold run at their original positions. |
| Dungeon priorities | Encounter, resources, resuming exploration, vault search and deep search use typed ordered action plans. The executor stops at the first successful action and keeps the existing visibility and distance arguments. |
| Stair leash and recall | Keep the exact return and clear thresholds. The queued recall wait remains `R`, `9`, Enter. The safe-grid route keeps its note and checks danger once. |
| Direct path | Step into the next grid using the donor's integer interpolation. Direct-path town danger uses one tenth of avoidance. The breadth-first town flow uses three tenths. |

The donor's breadth-first spread uses unit movement cost. Direct line
interpolation has its own danger threshold and obstacle checks. Both paths
use the danger cache in the shared flow workspace.

## Review evidence

The checkpoint pull request links the exact candidate SHA, both hosted
workflows and retained receipts. The gate compares native Rust, candidate
`check`, and candidate `switch` in four fresh starts, six saved starts and two
Zoo runs of eighteen starts each. The Zoo runs use the same births at 100,000
and 300,000 engine-turn caps with stock settings and no cheat death. The saved
controls include constructed deep fixtures and the 3,000,001-turn Warrior
save. The depth-65 Dwarf Priest fixture (seed `614`) supplies the recall
waits. The saved gate requires each of the five dungeon phases and all four
shop and home trial and command kinds in both candidate modes.

The 300,000-turn suite is a checkpoint measurement. Hosted CI runs it for
the R5 review branch and retains its receipts in the artifact linked from
the checkpoint PR. To repeat the measurement on another branch, pass
`--zoo-checkout <pinned-checkout> --zoo-suite classes-18-300k` to
`harness/track-r/check.py` with that branch's exact candidate build and
the pinned donor build.

Review the decision arithmetic, execution order, cache transitions, and
replay identities across both R4 and R5. Verify the longer Zoo step completed
at the candidate head. The R4 and combat checkpoints carry the earlier
coverage evidence. [R4](TRACK-R-R4.md) · [R3](TRACK-R-R3.md) ·
[R2](TRACK-R-R2.md) · [R1](TRACK-R-R1.md)

## Support limits

The native boundary still executes movement, cave and engine queries, effects,
inventory and home power scoring, and state updates. Entry points outside
these slices include dungeon startup, emergency light recovery, stair
scumming, bravery fallback, and leaving-level orchestration. The oracle
compares keys, messages, outcomes, and per-key player, pack and equipment
state. Full cave, monster, store and private Borg state are outside that
comparison. Tier-eight escape coverage remains a constructed executor case.
The default build uses native decisions. A donor update or a change to the
default mode has its own acceptance decision.
