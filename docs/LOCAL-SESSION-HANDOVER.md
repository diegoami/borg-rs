# Local checkpoint — 2026-11-10 (C milestone 10)

This handover records the milestone-10 session. Later carries are listed in the [adoption index](adoption/status.json).

## C milestone 10 adoption

Owner direction (2026-11-10): after `4.2.6-impact-v9`, carry C milestone10.
Target better-borg-c `6944d88e87d02e9d24e85438d25f0c6ef864c170`, tag
`4.2.6-impact-v10`. Tracking [Rust#23](https://github.com/diegoami/borg-rs/issues/23).
Record `docs/adoption/c-m10`; receipt `docs/validation/2026-11-10-c-m10`.
C review: better-borg-c#420 (approve with corrections M10-R-01..07, applied
in the snapshot commit, re-reviewed approve at `46057bc4a`).

**Milestone 10 carries no new bug ordinal.** Its units are two owner-directed
local improvement units (I-001, I-002; never proposed upstream, charter in the
consumer's PR 389) and one crash correction attached to the already-carried
0099 entry. The consumer's ledger is unchanged (98 entries, 98 patch files);
the two improvement units live in its separate `patches/improvements.json`.

Carried in C and Rust, for C/Rust parity (the units change Borg behaviour by
design, so not carrying them would leave Rust behind the accepted C target):

- **I-001** (consumer PR 394, issue #324): a lone adjacent known monster that
  one blow would kill no longer justifies a strategic retreat. New
  `borg_adjacent_kill_in_one_blow()` in `borg-caution.c`; `borg_thrust_damage_one()`
  becomes non-static. **The guard is in the strategic-retreat condition only**;
  the C back-away condition does not carry it. Rust factors the shared guard
  clauses into `may_move_away()`, so that helper takes a `retreat: bool` to
  select the I-001 face and leave the back-away call unchanged.
- **I-002** (consumer PR 414, issue #408): `borg_caution()` tends wounds,
  poison and cuts while fleeing when the grid is survivable this round
  (`pos_danger < BI_CURHP`). The flee goal itself is untouched and
  `borg_heal()`'s own danger gates still apply.
- **0099 crash correction** (consumer PR 398, fix `dbc2bed77`): the consumer
  adopted the `square_in_bounds(cave, borg.c)` guard that **borg-rs already
  carried since milestone9**, so the C side needed a comment sync only and the
  Rust side needed no change.

C files: `borg-fight-attack.h` and `borg-magic.c` are byte-identical to the
consumer's blobs at `6944d88e8`; `borg-fight-attack.c` keeps local #322;
`borg-caution.c` differs only by pre-existing local history outside the m10
hunks.

**Validation (author, not independent review or acceptance).** 131/131 cases of
the exact milestone2 plan complete in both roles with full C/Rust parity on
keys, messages, state and the terminal native save; `harness/diff` exit 0
(131/131 identical). Native fixtures 8/9 normal before → 9/9 after; the
fail→pass is the I-002 anchor `fleeheal flee-low` (before: the recall rest,
`heal=0 rest=1`; after: the Herbal Curing cure, `heal=1 rest=0`), and the
three I-002 controls are byte-identical across the builds; ASan 5/5 modes with
no report. Per-unit Rust fault controls: I-001 13/23 cases differ, I-002
14/23 — both units are reached by the ordinary suite. Behaviour change against
milestone9: 94/131 cases, deaths 13 → 14. The `cfg-munchkin-dunadan-bg`
livelock case from the milestone9 receipt now completes in both roles; the
mechanism is unchanged, the units reach a different path, and the earlier
report on better-borg-c#204 stands.

Removal units: five (three C, two Rust) in `docs/adoption/c-m10/removals`.
Each reverse-applies on its own; together they restore `8a7579d` exactly for
the changed C and Rust files; the implementation diff's hunks are partitioned
across the units. There is no Rust unit for the 0099 correction (the Rust
guard was already present and is unchanged).

Merged to main as `44a96af` "Impact v10: carry better-borg-c milestone 10",
followed by `9674ca0` (dropped the empty fixture link logs). Pushed to
`origin/main` and to `origin/claude/m10-carry`.

**Independent review: qualified pass, no acceptance blockers**
([borg-rs#23](https://github.com/diegoami/borg-rs/issues/23#issuecomment-6770750242)).
The reviewer found no C/Rust semantic mismatch in the three units and judged
the parity reasoning for the two improvement units sound. Four findings:
M10-R-01 (minor — the committed `C-BUILD_ID` was not the matrix's actual C
binary identity; fixed by adding `MATRIX-C-BUILD_ID`/`MATRIX-RUST-BUILD_ID`
and a `build_id` field in the compact summary, with no gate rerun and no
evidence relabelled), M10-R-02 (minor — the `borg-caution.c` include is
placed in the local sorted block, not as in the consumer; README wording
narrowed, no C source change), M10-R-03 (observation — I-001's evidence is
adequate for a bounded parity adoption but is not a direct edge-case or
policy-benefit oracle; limitation preserved), M10-R-04 (note — `status.json`
said "units" for fault-detected cases; now "cases").

**Owner accepted the batch as impact v10** (tag `4.2.6-impact-v10`). The
findings were addressed in `dd9983b`; the acceptance is recorded in the
commit that follows. No tag is placed by the session: per the v8/v9
precedent it is an annotated tag on the merged main commit, and the session
git proxy refuses tag pushes, so the owner pushes it.

Two things a reviewer should look at first (the review confirmed both):

1. **I-001's Rust placement.** The C applies the guard only to the strategic
   retreat; Rust's shared `may_move_away()` helper now takes a `retreat`
   flag. If that flag were dropped or mis-set, the change would silently
   widen to the back-away path.
2. **I-001 has no native fixture.** The consumer declares the absence (its
   guard never fires in any of its fixtures, and its own matrix shows zero
   row changes). Its evidence is a targeted life and a paired cohort, both
   the consumer's own runs and outside this lane's reach. The Rust coverage
   is the parity matrix, the 13/23 fault control, and the translation review.
   This is the thinnest part of the batch and the record says so.

## Local checkpoint — 2026-11-08

## C milestone2 adoption

Owner selected better-borg-c milestone2 bug fixes and requested Rust#6.
Target runtime2675d198e4c3fcb1c69ee63ef25a2b6ac27ab96f, distinct reviewed
package9929eb4eb16412ef2415a5711a3eecab92fa1288; C approval38/comment6705894080.
Seven fixes are mirrored in six C/six Rust files. All six C files equal the
target blobs; local287/290/322/295/345 remain. No later C milestone, strategy,
tag or original death identity is changed. C approval is not Rust signoff;
actual batch state lives in docs/adoption/status.json and adoption/c-m2.

Original native49:32pass before/49after in C twice;17changed cases and32
unchanged controls (only isolated PROFILE path literal aliased). Selected
production-body/seam checker:1,785 C/Rust comparisons under C UBSan and9
rejected actual Rust faults, including independent ring loops and first-use
potion sentinel. This is not native Rust49 or whole-private-Borg equivalence.
A NUL boundary in the first name translation was caught/corrected. Release
100pass/one existing ignored, clippy, existing checker/12faults+UBSan,
14 independent C/Rust removal reverse checks and no-C-Borg audit pass.
Production link has154engine objects; two unlinked unit helpers make156
matching stored engine/test objects after native fixture builds.

Validation root:harness/out/c-m2; final Rust image:build/rust-m2, exact source/
binary hashes in BUILD_ID and the final receipt.131-case game plan keeps
original inputs/budgets/full terminal saves. Initial C/C/old-Rust sweeps each
retain3wall timeouts and11suite-specific save-path preflight failures. Private
hashed fixture union supplies11successful C/C/final-Rust repeats. Lower-
concurrency C repeats reach the deep Ranger, Blackguard munchkin and2M Rogue
limits within unchanged300s budgets. Final Rust pass is separate from the
initial name-guard variant; never relabel original failed suites successful.

harness/adoption/m2/compare.py makes attributed case views only after fresh
strict C/C/Rust diffs and whole-save comparisons, validates source/binary/
input/config/budgets, retains excluded failures and rejects one C execution
reused as two repeats.8 controls pass. Final join131/131 C/C/Rust matches all
three logs and full native saves; exported target references read back exactly.
Ordinary9 inputs were uniformly re-recorded with terminal-save instead of
living-save (27 unchanged three-log/summary controls); initial load hashes use
pre-launch config.txt and mutable autosaves are also compared. Target references
stay separate from M4/M5. Receipt:docs/validation/2026-11-08-c-m2. Issue6 holds
delivery and accumulated review; no new Rust milestone/tag acceptance inferred.

## Human takeover tooling

Owner authorized playing from a recorded turn, then explicitly delegated D6
analysis. `replay-borg.py RECORDING --play-from-turn N` and
`replay_next_death.py --case D0006 --play-from-turn N` create independent human
save sessions; `--prepare-only` prepares without X11, `--output NEW_DIR` selects
the destination. `play-branch.py DIRECTORY` resumes the private native save.
This is a game/session branch, not Git. Viewing `--from-turn` is unchanged.

Takeover rebuilds exact historical committed Rust/engine code with declared
capture/manual-start hooks; the entire original run/raw frames/full native
saves/checkpoints must match before capture is used. Capture occurs before
the first living top-level command at/after N, with exact original prefixes
and fork-private native saving. New copies have frozen engine/data, profile,
lock, five backups and replayable GUI recordings. The GUI validates serialized
player state and complex game RNG and requires Borg off before accepting input.
Originals are preserved; native serialization/private Borg memory and future
counterfactual survival are not uninterrupted replay equivalence. GUI-origin
movies are viewable but currently unsupported for takeover. Human attempts
do not auto-register death dossiers or mark the original owner review complete.

Qualified D5 captures:36004(town),36094,request36095->36104. Terminal36289
refused (no living boundary). D6:22794 at refuge/downstairs(33,49),HP9/SP3;
queue request22795->22804. Raw local evidence: harness/out/human-takeover;
ready D6 private save: d6-final-22794. Tests/receipt are in
docs/validation/2026-11-08-human-takeover. Use private displays/profiles for
further validation. Ctrl-X saves; Escape closes the native exit screen.
M4/M5 tags and gameplay algorithms are unchanged.

## D0006 analysis completed

Owner comment6714194885 explicitly requested the D6 case/analysis; delegated
analysis is posted at borg-rs#3 comment6714363270, focused investigation#5.
Original aa4ad6c Half-Elf Priest seed2647001198 dies to grey mold at22841.
It repeatedly returns from the safe down stair(33,49) to adjacent doorway
(33,48), never reaching attacks while adjacent. The stairs lead D1->D2,
not town. No learned healing: initial cures sold, Recall stored at Home,
one Phase scroll spent earlier; nine spare torches remain.

Read-only historical Rust instrumentation in five files preserves every
original key/message/state/raw frame/config/full final save and22 scheduled
saves; only the existing archive clock-header exception applies. It observes
danger16 in the doorway,0 at the stair; no durable flee/leave/descent intent;
emergency flow seeds doorway know1/icky0 while skipping danger, then normal
dark3 exploration reuses that cache without recomputing danger. Existing
ready_morgoth guard lead neo156 also appears. This establishes selected private
control flow, not a safe cure/attack/descent, a minimal fix or population benefit.
No gameplay correction or C milestone adoption is authorized by this analysis.

Dossier has overall-assessment,39-row timeline,21 original-frame anchors,
42 private trace rows, complete observer patch, source/build qualification and
analysis-validation. Root reran the7-check curator validation. Original
record SHA7489569bad588aa75720e230150ac3f33b268cb8735d0917165e8aafd948faa8
and24 declared immutable artifacts are preserved; raw manifest unchanged.
Registry now6 cases/6 starting conditions/14 death processes. Analysis and
human attempts do not mark owner reviewed. Raw qualification/source/curator
remain under harness/out/d0006-analysis; preserve unique supporting evidence.

## Current owner-approved direction

M5 is owner-accepted and tagged **m5** at **020322749026418a666da3209c169f48ec9d608c**.
Original candidate28468aa plus follow-up0203227 received independent PASS,
no open findings (comment6712010550). The owner said “yes accepted, tag it”;
acceptance is recorded athttps://github.com/diegoami/borg-rs/issues/2#issuecomment-6712169628.
Annotated tag objectf1cdf2167ef1f66fda15afc6aecbbffbb7553dc4 is pushed/verified; review#2 is closed as completed.
M4 remains accepted/unchanged. Preserve earlier reviewer worktrees/evidence.

Read M5-PLAN.md, C-CONSUMER-ADOPTION.md and adoption/status.json before
continuing. The owner selected C milestone2; see the active batch above.
Do not substitute a moving head or tooling pin. Author/
reviewer evidence and dispositions remain on closed review#2. A later
runtime change needs its own source-qualified validation, not inherited signoff.

Exact accepted better-borg-c milestones now schedule Rust work;
neo links remain historical/source provenance and not a parallel Rust queue.
Reconcile local corrections against the C patch ledger, qualify engine/data/
ABI/config, run controlled cases and C twice/Rust comparisons, and retain
separate target references and historical death identities. The material below
records the completed work leading to this checkpoint.

## Current owner feedback / native views

Owner requested a death-review issue analogous to C163 and the updated C
available-spell views. Rust hub#3 is open; D0005's original collected death
is published unchanged. Owner comment6713459074 is answered by the analysis
agent in6713687354; focused next-evidence investigation is Rust#4. D5 has a
full overall-assessment,24-row timeline,16 supplemental exact-frame anchors
and feedback/actions. It used a Phase scroll and did attempt stair/walking
retreat; a known CLW remains unused; legal NW does not prove safe complete
escape. Native-vs-terminal-Borg fail discrepancy is source-consistent with
existing296, not a new C bug/carry or proved rescue. Exact private gates remain
provisional. Case/start/process counts remain5/5/13. Owner-review status is not
automatically marked by analysis. Check hub#3/#4 feedback before further work.

C observation/viewer tooling pin85b6ba8 adds i/e known gear, s native magic,
p event logs and stale-sidebar indication. New native headers/GUI message hook
are read-only output, no new AI input. D5's missing fields are separately
qualified historical-source observations with exact original channel/base-frame/
full-save equality and observer-off control. Original recording is immutable.
Raw original and final display pointers: harness/out/player-observations/
d5-display-final.json. i/e/s/p are functional in terminal replay; new GUI and
headless captures include fields directly. Unsupported historical sources show
original views without guesses; old GUI enrichment is not qualified. Source
Cpp/Rust gameplay remains the old baseline, m5 fixed at0203227; no C game fix
is imported just by this newer observation-tool pin.

## Post-M5 tooling addition

The owner explicitly requested produce_death.py and replay_next_death.py.
Both root commands now exist with Rust adapters for the donor22f817c96843
bounded collector and owner replay queue. Source/ref, seed/character choices,
configuration and budgets freeze before outcomes; no hidden seed/budget growth.
The queue groups canonical families, skips missing/legacy/corrupt recordings
and never marks owner review complete on viewer exit or technical verification.
Use --mark-reviewed/--mark-unreviewed explicitly. Local owner state/replay proofs
live under primary harness/out/death-workflow; BORG_DEATH_WORKFLOW_DIR and
BORG_DEATH_RECORDS_DIR isolate tests. Committed owner baseline starts empty;
no C owner marks are copied. Collector random selections use a prospective
SHA-256 policy plus explicit native menus, so C random-birth seed outcomes are
not asserted equal. --stall-timeout now works for collection and named headless
(default30/off respectively), watching flushed key-log world-turn advancement.
Prepared builds pin a committed Rust source and data snapshot; current runners
are frozen/fingerprinted separately. Tests/real receipts are under
harness/out/death-workflow-validation and docs/validation/2026-11-07-death-workflow.
This is tooling after accepted m5, with no C gameplay target selected/imported.

## Completed work and retained evidence

Current branch: `main`. The owner resumed work and explicitly delegated
creation/push of milestone tag `m4`; it identifies reviewed main commit
`3923a21`. This was an author checkpoint audit, not independent signoff.
The old claude-named branch is historical. The tagged production
inputs are `28b8170`; M4 A-F and the added synthetic scenarios are complete
for their declared scope. The main review rechecked 874 artifact-hash entries,
all139 retained coverage profiles and the targeted strict comparisons.

The owner explicitly accepted M4's qualified pass and requested review
closure. Issue#1 is closed as completed; acceptance comment6708079318 records
that the D/E qualifications remain and tag m4 is unchanged. The owner then
authorized the post-M4 investigation queue and, after that if time permits,
import of launch/backup/headless/replay tooling from the better-borg project.
No better-borg-t directory was found; matching tools exist in better-borg-c,
which is the likely intended source (an optional clarification was asked).

Investigation source/receipts are published at d0803c6. Existing C tracker345
update6709066618 was posted/read back; independent source-board adoption is
separate. Requested tools are adapted from committed donor feature08a5cd019
in better-borg-c (merged PR147), with source hashes/licence in tools/IMPORTED.json.
Commands: start-borg.sh NAME [--from-backup=1], run-borg-headless.py NAME
[--new|--from-backup=1] --turns N, replay-borg.py RECORDING --turn N.
Default saves/backups/recordings remain under .angband-rust. Shared locks
and atomic checked publication protect named saves. Headless continuation
detects actual race/class and preserves saved engine RNG; Borg memory starts
fresh. Replay reruns the frozen Rust executable/origin/data/config and checks
actual logs/frames/native saves. Engine spoiler diagnostics are never AI input.
GUI input recording is now ported too (Linux/X11 character mode), using the
same pinned donor's engine-only recorder without C Borg globals. Every GUI
session prints a frozen recording path; default replay reruns actual Rust
with captured terminal/clock/file inputs and checks actions, frames, world
fingerprints and final native saves. Six real GUI cases replay exactly,
including fresh birth, loaded Rogue, save/reload/restore, manual interruption,
live preferences and geometry. Ten negative GUI controls plus ten headless
tool tests pass. An observer-disabled control has identical actions and
final save. Private C Borg diagnostics remain omitted. All tests use isolated profiles,
private display/build, never owner saves/display. Tool-test and integration
receipts: validation/2026-11-07-launch-tool-port and validation/2026-11-07-gui-recording.

The owner additionally requested C-compatible replay parameters and adoption
of death logging. Replay supports --from-turn/--dump-turn/--view-only/
--verify-only/--output/--timeout, retaining Rust aliases; turn means viewing,
not mid-run restoration. Headless --timeout aliases its wall budget; --stall-timeout was unported at
M5 and is added by the post-M5 workflow tools above. Both launchers auto-export completed natural
deaths to docs/deaths (BORG_DEATH_RECORDS_DIR override), with immutable identity,
curated native artifacts, actual windows/nearby anchors, checkpoint metadata,
unassessed assessment/actions and deduplicated aggregate. GUI native archives
verify byte-exactly; historical headless death-log clock headers are separately
reported, with all other log bytes checked. Four older cohort dossiers retain
four inputs/twelve C/C/Rust attempts and no invented movies. No issues are
posted automatically. Read docs/deaths/FEEDBACK.md for active case feedback.
New validation receipt: validation/2026-11-07-death-recording.

Current post-M4 investigation results:
- #345 mirrored caller-only reverse-flow correction now constructs25 actual
  Runes,24 around the player, with40 scrolls dropping to15, by turn177 in
  a controlled wizard preparation room. C twice/Rust match3/3 full logs/saves.
  The reverted caller cannot complete within500 turns. No combat/win claim.
- Self-lunal:3,000 inputs give911 depth20/21 transitions at world turn371;
  option-off/history controls advance. It is an inherited deliberate reroll
  policy, not a Rust divergence. New key-limit bounds it independently of
  the clock. No unproven strategy rewrite was made.
- Ordinary cohort:9 fresh distinct inputs, all9 classes, cheat death/live off;
  four deaths/five alive at100k. C/C/Rust match9/9, and540 complete capture
  sets are byte-equal. Four deaths have assessments in docs/deaths.
- Both builds match smoke3/full45/deep9 references. Native checker12 fault
  controls/C UBSan, release100/one ignored, clippy and154 engine/link checks
  pass. Primary receipts: validation/2026-11-07-post-m4-investigation.

The user's three reviewer worktrees remain preserved. Do not delete unique
review evidence. Source findings follow the active milestone/consumer-ownership policy above;
existing canonical links stay preserved. Never post to angband/angband. Tool imports must not pull C Borg code into the Rust build;
use pinned donor commits and preserve licences and existing character data.

First post-M4 task #295 now has a mirrored C/Rust correction and six new
engine recognition controls, published at `da39bf5`. Tracker295 update
6705894975 was posted/read back; independent tracker adoption is separate.
It reads known glyphs from map_info, independently
of harmful traps. C/C/Rust and before/after native C observer comparisons pass;
the hidden Rune stays unknown, the pit stays a trap, and the prelaid ring
is recognized without another cast. Both implementations match121 existing
references:105 baseline,8 captured-Rogue,6 crash-fixes and2 natural. New
recognition6 and original synthetic6 pass C twice and Rust, with full final
saves. Tests100/one existing ignored, clippy, native glyph1,600 and154
engine-object/link checks pass. No validation jobs remain active. Full local
outputs are under harness/out/glyph-295; durable receipts and log hashes are
in docs/validation/2026-11-07-glyph-recognition. Original M4 inputs,
references and measured percentages are not claims about this later source.

Read CLAUDE.md, docs/FORK-CORRECTIONS.md, M4-PLAN.md, STATUS.md and receipts:

* `docs/validation/2026-11-07-coverage/README.md`
* `docs/validation/2026-11-07-synthetic-tactics/README.md`
* `docs/validation/2026-11-06-native-expanded/README.md`
* `docs/validation/2026-11-07-launcher/README.md`

## Owner policy

Crash-causing inherited C behavior and blatant play blockers may be fixed
narrowly in C/Rust, marked FORK, linked to the tracker and validated. Other
conflicts are case by case; broader divergence follows the verified milestone
and owner-created tag. That gate was fulfilled by the explicitly delegated
`m4` tag before #295 changes. Original references are preserved; corrected C references
require two identical C passes. Findings/updates go to
`diegoami/neo-angband-tracker`, never `angband/angband`.

## Tagged M4 production checkpoint

* #290: stale panel offsets reset at equality with cave bounds.
* #287: actual UTF-8 output byte capacity, reserve NUL and deterministic
  invalid-encoding behavior. The initial byte-limited fix truncated Sméagol;
  the actual-capacity refinement restored all original baseline parity.
* #322: thrust targets require distance exactly one. Warrior2000's former
  `+5` abort at1,887,392 is corrected; all three runs finish5,000,001 turns.

At source28, ordinary C/C and Rust/C pass crash-fixes6/6, extended12/12 and
natural2/2; both builds match105 baseline and8 captured-Rogue references.
All extended original2M/5M limits are reached. Thirty fork-private engine
captures match metadata and complete C/C/Rust bytes. Saved current depth78
is distinct from source observed depth99; fresh natural replays reach84/41.
The audited deepest logged current depths for longWarrior2000/Warrior2007/
Blackguard3100 are52/99/59. The final max_depth summary fields44/99/51 can
reset with recall and are not lifetime peaks. Depth-audit inputs are hashed.
Release tests100 passed/one existing ignored, clippy and154 identical engine
object/actual link-input no-C-Borg checks pass at these unchanged inputs.

## Persistent native checks

Actual C/Rust calculator30k, spatial/flow/physical-melee4k, glyph1,600 and
lunal1,280 states compare the declared logical maps/queues/tracking and ordered
callbacks/notes/keys. Seven actual-source faults, including private-state-only
changes, are rejected. Non-recovering C UBSan, clippy and real dependency-cache
invalidation controls pass. Separate Rust body coverage: melee84/84 lines,
thrust52/52, spread73/73, glyph121/124, lunal154/157. Engine/environment adapters
are explicit; whole-Borg private state and all historical checks are not claimed.

## Real engine synthetic scenarios

`harness/scenarios/` relinks unchanged native C objects with a fixture-only save
constructor/inspector. It never replaces a Borg algorithm. Five canonical engine
saves were generated twice identically; actual replay uses verified normal C,
normal Rust and the frozen Rust coverage image. Six cases pass all three logs
and complete final engine saves. The finalsave flag makes missing/changed saves
fail diff; negative controls are retained.

Ready self-lunal starts depth20/max99/clevel50 with the option on:155 real thinker
entries and descent to21; option-off and max34 controls have zero entries. The
accepted case stops at its first descent. Earlier game-clock/later-depth pilots
timed out during zero-clock stair cycling; their FAILED receipts are excluded.

Glyph-ready starts at100 with20 known Rune scrolls and a safe preparation room:
4 builder entries, one engine glyph, scrolls20 to19. Supply9 gives0 entries/no
glyph. Prelaid24-glyph ring gives4 entries and25 engine glyphs/19 scrolls,
exposing existing#295. A read-only native C stop observer sees23 visible engine
glyphs but Borg map0/tracked1; all normal-C output/save bytes remain unchanged.
No TRAP bit or private Borg field is forced. Full rune formation/scumming/win
are not established; no tactical source correction is applied.

Canonical data/ref: `harness/saves/synthetic-tactics`,
`harness/reference/synthetic-tactics`; suite `harness/suites/synthetic-tactics`.
Reproduction is in `harness/scenarios/README.md`. Native finding#295 is separate
from reverse-flow lead#345 and counter/rollback#118. Source lead#357 concerns
X11 preferences only, not the repaired wrapper save-path issue.

## Full F measurement

All11 groups/139 successful oracle-checked executions use one frozen image:
logic29550/34610 lines (85.38%),1269/1380 LLVM function instances (91.96%).
Branch coverage is unmeasured; closures/monomorphizations count separately.
The original133 baseline (84.65%/91.59%) is retained under original-133;
source26's48-run pilot remains historical. Native checker profiles are separate.

The frozen image/source checkout is `/tmp/borg-rs-m4-coverage` at build revision
f987c07, production input bytes identical to28b8170/tag m4.
It uses instrument-coverage/link-dead-code, LLVM22.1.8 and an explicit profiler
runtime/_exit flush shim. Actual flags and runtime/shim/image hashes are retained.
Only harness/data files were added for the new scenarios; no image rebuild or
identity override was used. Original profiles plus six new profiles form139.
Matching tools remain under `/tmp/borg-llvm-tools`.

One original collector's shell footer failed after all groups passed because its
script was edited live. It did not get full DONE. Strict join independently
validated every accepted group, process, recipe/source/binary/profile hash and
created the assembled full DONE. Current coordinator runs an immutable startup
script snapshot; a deliberate disposable live-edit smoke control passes3/3.
Duplicate complete extended/natural collections passed and are excluded from the
merge. The original attempted interruption was rejected by automatic approval
review, so the collectors were left to finish; no required engine run was lost.

Full local data: `harness/out/coverage/{complete-133,complete-139,current-matrix,
current-natural,synthetic-collection,current-long}` in the isolated checkout.
Durable export retains all139 raw profiles, merged profdata, raw LLVM JSON,
process/config/summary ledgers and all three full-log hashes. Keep the local
image for re-exporting these exact profiles; fresh source can recollect them.

## Owner-requested interactive launcher

Rust launch commands and save/settings locations are in the project README.
The local native C reference launcher is
`/home/diego/projects/angband/better-borg-c/start-borg.sh [CHARACTER]`:
it prompts when the name is omitted (default BorgPlay), stores saves under
that project's `build/native/game/lib/save/CHARACTER`, and supports five rolling
backups, save locks and `--from-backup[=SLOT]`. Both scripts exist and are
executable. They use separate build/data directories. The owner also added
game-start scripts to the next-session agenda; further requested changes were
not specified, so clarify those when resuming and preserve existing saves.

`./run-rust-borg.sh` builds ordinary X11/Rust in `build/play-rust` with harness
hooks off and verifies the binary's Rust identity. Main font is the C launcher's
28-pixel Courier (BORG_PLAY_FONT override); explicit one-window layout verified
1362x722. Ctrl-Z, confirm if needed, then z starts Borg; Ctrl-X saves/exits.

Default save: `/home/diego/projects/borg-rs/.angband-rust/save/RustBorg`.
Existing borg.txt is preserved; first stock copy has cheat death FALSE.
BORG_PLAY_DATA_DIR supports isolated profiles. Directory overrides must precede
-u because the engine freezes the filename at -u. This wrapper ordering bug
was fixed. A generated legacy lib/save symlink repaired the owner's already-
running session, and the retry created the57KB save. A separate two-profile
real GUI load/save/reload/save cycle passes with a synthetic level50 fixture;
the owner's save is never used in that test or committed.

## Earlier technical queue (completed; superseded by current M5 review)

The owner explicitly resumed the agreed sequence in docs/M4-PLAN.md.
Main integration, the M4 author audit and the delegated tag are complete.
M4 qualified pass is owner-accepted and issue#1 is closed by explicit request.
The current focus is the authorized post-M4 investigations and then tools.
Recognition #295 is complete; #345 now has construction evidence. Self-lunal
and the first ordinary nine-class cohort are assessed in the investigation
receipt. Requested launch/backup/headless/replay tools, including GUI recording, are delivered with isolated validation receipts.
The game-start scripts remain an additional owner topic; no further requested
script behavior was specified. Preserve existing character saves/settings.

## C milestone3 adoption (2026-11-08)

Owner directed milestone3 after the milestone2 carry. Branch
`claude/wonderful-bell-3a7j6m`, tracking borg-rs#8, record docs/adoption/c-m3,
receipt docs/validation/2026-11-08-c-m3. 22 carries in C/Rust, 3 C-only
calculator releases, 0025/0027 covered by local #287/#322, local #290 equality
reset retired for the consumer guard. Native 37→62/64 (two pinned dispel-259
reds), ASan/LSan clean after, 131/131 C/Rust parity with 79 cases changed vs
the M2 reference, 6/22 Rust fault controls detected on a 23-case subset.
Not merged to main; independent review and owner acceptance pending.
Reproduction: harness/adoption/m3/README.md. Raw outputs harness/out/c-m3.
Review (issue8 comment 6720857563): qualified pass, no blocker/major; four
findings addressed in ec13462. Owner: "if accepted, create the milestone and
the tag" -> integrated into main (PR9). Named after the C milestone, as the
owner corrected: annotated tag `4.2.6-impact-v3`, GitHub milestone "4.2.6
impact v3" and a docs/STATUS.md milestone row. An interim "M6/m6" name was
written in docs only and corrected; no m6 tag or milestone was created.
Next C milestone is the owner's choice.

## C milestone4 adoption (2026-11-08)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v3`, tracking
borg-rs#11, record docs/adoption/c-m4, receipt docs/validation/2026-11-08-c-m4.
All eight consumer patches (0035-0042) carried in C and Rust. Native 15→24/24;
130/131 C/Rust parity; 3/8 Rust fault controls detected on the 23-case subset.
Open: `cfg-lunal-deep-warrior` (seed2007) now hits an engine SIGSEGV in
ui-curse.c `curse_menu` (known curse listed, real `obj->curses` NULL) in both
C and Rust; unchanged on official master. Owner decision pending; no engine
change made. Not merged to main.
Engine crash root-caused to wizard cure-all (cheat-death path) and fixed
narrowly in cmd-wizard.c (neo-angband-tracker#474). Review: qualified pass.
Owner: allow the mid-command self-stop in harness/diff, merge and accept ->
impact v4, tag `4.2.6-impact-v4` (owner pushes the tag).

## C milestone5 adoption (2026-11-08)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v4`, tracking
borg-rs#13, record docs/adoption/c-m5, receipt docs/validation/2026-11-08-c-m5.
All eight patches (0043-0050) carried in C and Rust; Rust adds the
`square_islit` FFI binding for the live Floors branch. Native 9→16/16,
flowcache contract 19→30/30, native checker (flow kernel covers 0049),
131/131 C/Rust parity with harness/diff exit 0, 2/8 Rust fault controls
detected. Review and owner acceptance pending; not merged.
Review (issue13): qualified pass, no blocker/major; findings addressed in
b35d112. Owner: "accept, merge and tag" -> impact v5, tag `4.2.6-impact-v5`.

## C milestone6 adoption (2026-11-08)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v5`, tracking
borg-rs#15, record docs/adoption/c-m6, receipt docs/validation/2026-11-08-c-m6.
All thirteen patches (0051-0063) carried in C and Rust; source250 overlap
already carried as 0012. Native 13→30/31 (recall-mana lowmana red both as the
consumer asserts; adapted fixture flips), second C pass identical, 131/131
C/Rust parity, harness/diff exit 0, 4/12 Rust fault units detected. Review
and owner acceptance pending; not merged.
Review (issue15): qualified pass, no blocker/major; findings addressed in
975fdb0 and the 131-case plan rerun on its builds (identical streams).
Owner: "accept, merge and tag" -> impact v6, tag `4.2.6-impact-v6`.

## C milestone7 adoption (2026-11-09)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v6`, tracking
borg-rs#17, record docs/adoption/c-m7, receipt docs/validation/2026-11-09-c-m7.
All thirteen patches (0064-0071, 0073-0077) carried in C and Rust; 0068/0065
supersede local #287/#345 (#322/#295 stay); 0072 deferred by the consumer.
Native 24→42/43 (painmsg puff red both, as the consumer asserts), ASan 6→8/8,
second C pass identical, 131/131 C/Rust parity, harness/diff exit 0, 3/12
Rust fault units detected; Rust rerun at 7efe65c identical. Review and owner
acceptance pending; not merged.
Review (issue17): qualified pass, no blocker/major; doc-comment findings fixed
in 1c1fa0c/2e9a609, Rust rerun at 2e9a609 identical (rust-reruns.json).
Owner: "accept, merge and tag" -> impact v7, tag `4.2.6-impact-v7`.

## C milestone8 adoption (2026-11-09)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v7`, tracking
borg-rs#19, record docs/adoption/c-m8, receipt docs/validation/2026-11-09-c-m8.
Patches 0078-0089 plus the owner's munchkin-by-class change (PR302, owner
decision: carry the whole pinned tree) in C and Rust. Native 19->31/31,
131/131 C/Rust parity, harness/diff exit 0, 6/13 Rust fault units detected;
117/131 cases changed vs M7 (munchkin start now active for Druid/Ranger/most
Warrior runs). Review and owner acceptance pending; not merged.
Review (issue19): qualified pass, no blocker/major; findings fixed in
d7f4cb2/2664122, Rust rerun at 2664122 identical (rust-rerun.json).
Owner: "accept, merge and tag" -> impact v8, tag `4.2.6-impact-v8`.

## C milestone9 adoption (2026-11-09)

Branch `claude/wonderful-bell-3a7j6m` from `4.2.6-impact-v8`, tracking
borg-rs#21, record docs/adoption/c-m9, receipt docs/validation/2026-11-09-c-m9.
Patches 0090-0099 in C and Rust. 0098 replaces local #295; as written it
dereferences a NULL cave trap for a rune broken out of view (reproduced by
harness/adoption/m9/local/staleglyph), so it is carried with a narrow guard
(owner decision; reported on better-borg-c#375). 0099 crashed every
Necromancer case of the 131-case plan (stale borg.c after a level change);
carried with a bounds guard (b89c106; better-borg-c#377). Native 23->39/41,
ASan 6->12/12. 131-case plan: 130 complete with full C/Rust parity;
cfg-munchkin-dunadan-bg times out in both roles in a pre-existing munchkin
blind livelock (prefix-identical; owner: record and report, better-borg-c#204).
2/10 Rust fault units detected. Review and owner acceptance pending; not merged.
Review (issue21): qualified pass, no blocker; findings fixed in 55cd233/72bec24
(healchance cflags, M9 summary, wording, Rust 0098 guard tests); Rust rerun at
72bec24 identical for all 130 completing cases (rust-rerun.json).
Re-review (issue21): pass. Owner: "accept, merge and tag" -> impact v9, tag `4.2.6-impact-v9`.
