# Track R typed execution and full-route gate

The first runtime donor is Rust #114 at
`a4ccd0db06a35f680074a6a0218f1c5ab18285bf` on Angband
`c14fa18b0c94c29904ce834f243a5d2af1152935`. The execution checkpoint
follows the accepted R8 tree from merge
`486fa0b2f45d24cae4f44ceacec67ffb5fe67117`. The vanilla reference
lineage is Angband → borg-rs Angband references → Track R Angband
references. The patched-borg-rs → borg-rs → Track R lineage has its own
pins and evidence. [Source index](TRACK-R-SOURCE.md) ·
[R8 review](https://github.com/diegoami/borg-rs/pull/392) ·
[R9 issue](https://github.com/diegoami/borg-rs/issues/193)

## Execution responsibilities

| Donor path | Track R execution and shared engine responsibilities |
| --- | --- |
| `borg.rs::generate_keypress`, `borg_io.rs` | The engine owns terminal refresh, message arrival, rest and repeat state, key delivery, and the physical queue and key history. The input adapter checks deactivation, death, handover, prompts, queued keys and abort in their original order. Only a new think swaps in the Borg RNG. The retry loop and status display precede saving the Borg seed and restoring the engine RNG. Final dequeue follows restoration and the step counter. |
| `borg_think.rs`, `borg_commands.rs`, `borg_reincarnate.rs` | The typed executor emits save and shape-reversion keys. The thinker owns the save request, archive path backup/restore, one-shot flags and sequencing. The command adapter owns explicit UI commands and engine menus. Birth and respawn retain the configured race/class or original draws and naming, and the engine owns creating the player. |
| `borg_messages*.rs` | The engine supplies text, prompt and cursor state. The prompt adapter retains continuation, direction, verification and death response order with its existing buffer and target-state effects. The event parser decodes the engine messages and updates immediate state. R8 records queued reactions; the execution adapter owns the answer and ordered queue writes. |
| `borg_escape.rs`, `borg_caution.rs`, `borg_recover.rs` | Typed choices select Recall replies, escape attempts, recovery recipes, caution actions, moves and rest. The Recall executor records the reply, emits its original note and key, then Escape. Adapters keep attempt order, first success, conditional RNG and temporary mana restoration or commit. Selection and usage evidence is attached to the ordered effect streams. |
| `borg_fight_attack.rs`, `borg_fight_defend.rs`, `borg_fight_perm.rs` | Typed assessment chooses attack, defence and buff plans. Adapters use the engine's projection, visibility, item, spell and activation operations and retain the aim and prompt sequence. They restore temporary flags between projections, record scores and execute the selected action once. Panel shift retains R8's conditional terminal reads and the existing queued direction and tracking writes. |
| `borg_magic.rs`, `borg_magic_play.rs`, `borg_item_use.rs` | Typed policy selects learning, test eligibility, prompt replies and use attempts. The executor queues the test response after a successful cast. Engine APIs supply mana, availability, charges and actual application. The study adapter retains book/menu order and asks whether the class selects a spell only after queueing the book. |
| `borg_flow*.rs`, `borg_projection.rs` | Typed navigation chooses terrain, target and movement. The engine provides map, target, distance, projection and geometry operations. Flow adapters stage and spread ordered targets, write goals once on successful commit and step only after commitment. The typed floor-item executor owns clear, ordered enqueue, spread, commit and step. The typed twitchy action owns its keys while the adapter retains the original draws and probes. |
| `borg_item_wear.rs`, `borg_trait_swap.rs`, `borg_junk.rs`, `borg_item_{decurse,enchant,id}.rs` | Typed policy selects the item, trial, cleanup or menu target. The adapters own the inventory snapshot and restoration, the selected queue writes and ordered notice calls. The engine supplies slots, identity, known state, reachability of use, constraints and the results of actual changes. |
| `borg_store*.rs`, `borg_town*.rs`, `borg_trip.rs` | Typed plans select routes, quotes, useful wares and transaction decisions from the observed engine facts. The adapters use the existing buy, sell, Home and drop operation, verify settlement from refreshed items and gold, and retain ordered transaction and anti-bounce writes. The engine owns the stock and carried-object transactions. |
| `borg_update.rs`, `borg_light.rs` | Typed observation reads the live world and typed policy chooses detection and fear outcomes. The adapters own the timed effects and ordered grid or region writes. They write each selected effect once and use the original engine read points, including lazy panel reads. |

## Full route

An ordinary Rust Borg launch runs typed policy with replay observation
disabled. `BORG_SHADOW=full` records policy calls and effects in a replay.
The compiled policy boundary accepts typed decisions only. Shared engine
observations and effects remain available to both launch settings.

The official Angband workflow runs three exact builds. The external Rust
donor supplies the gameplay streams, and the frozen shadow build at
`562907ebe6c43066f2b6555041a443269f8e28c1` supplies the `check` and
`switch` receipts. The candidate runs `full` and must match donor gameplay
and the shadow build's ordered effects. The ordered world observation
control compares only the candidate's `full` arm with the Rust donor's
`native` arm. The [default-promotion artifact](https://github.com/diegoami/borg-rs/actions/runs/47477251634/artifacts/15915329774)
retains the earlier world observations for `check` and `switch`. The negative
controls confirm that the frozen shadow build rejects an injected legacy
callback in both full settings and that the candidate rejects the retired
`off` setting.

For a local replay, pass `--shadow-reference` to `harness/track-r/check.py`
with the vanilla harness output directory for the frozen shadow build.
Stage the candidate for this comparison with
`BORG_TRACK_R_CAUTION=frozen harness/vanilla/check.sh`. The two frozen
Rust references predate the stock C caution corrections. The candidate's
build receipt records the historical caution rules so the comparison uses
the same policy on all arms.

The ordinary pristine build uses stock C caution for recall mana (0054),
stair distance (0055), backing away (0056), and retreat's first step
(0138). Run `harness/vanilla/check.sh` with its default settings for the
stock C comparison. It checks smoke and both 20,000-turn warrior and mage
starts with formulas off and on.

The constructed recovery saves require one actual activation each.
The Heavy Stun case starts above 50 timed-stun units and reaches zero
with the donor's Heavy Stun message. The drained-experience case starts
at 100,000 experience and checks the restoration message and state gain.
Both preserve the loaded save identity, key count and ordered effects.

The source index accounts for engine and adapter work performed outside
the policy boundary. Keep the donor path, typed implementation and effect
owner linked when extending the ledger.

## Patched Rust build

The patched replay jobs use the same Rust donor commit with the default
Cargo features and the vendored Angband engine. They compare the donor
with Track R in full mode across the fixed `smoke`, `full` and
`options` suites. The harness verifies keys, messages, state,
deterministic summaries and full-route receipts. The money-scumming
completion fixture stops before its first Borg decision, so the gate
checks the matching stop reason, decision count and abort message for
that run. The smoke lane also compares an ordinary launch against the
donor and checks that the default run writes no Track R receipt.

The patched build follows the impact-v16 engine and policy lineage. Its
replay evidence compares two Rust builds. A C parity claim requires an
independent run at the corresponding patched-borg-c pin.
