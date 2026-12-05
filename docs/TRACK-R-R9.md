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

An ordinary Rust Borg launch with `BORG_SHADOW` unset runs the typed
side of the shared comparison boundary with replay observation disabled.
Setting `BORG_SHADOW=full` runs the same policy with call and effect
receipts enabled. The shared legacy callback invoker exits with the
entry name if reached in either case. The `off`, `check`, and `switch`
routes retain their diagnostic behavior. Native
counterparts remain available for those routes. Shared engine observations
and effects stay available in every mode.

The workflow enables the full arm alongside native, check and switch
in the fixed fresh, saved, configured, Zoo and constructed controls.
The full receipt attests to zero legacy policy callbacks. The guard exits
before it can write a receipt if it reaches any such callback. The replay
compares its gameplay streams with the Rust donor and its ordered effect
receipts with switch. The ordered world observation control also compares
the full arm. The instrumented negative control deliberately routes the
live wall policy through the guarded legacy invoker. It checks the
rejection message, exact child exit, executable identity and lack of
a successful policy receipt.

The constructed recovery saves require one actual activation each.
The Heavy Stun case starts above 50 timed-stun units and reaches zero
with the donor's Heavy Stun message. The drained-experience case starts
at 100,000 experience and checks the restoration message and state gain.
Both preserve the loaded save identity, key count and ordered effects.

The full route gates legacy policy at the shared boundary. The source
index separately accounts for engine and adapter work performed outside
that boundary. Keep the donor path, typed implementation and effect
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
donor and checks that the default run writes no Track R receipt. The
official Angband fallback control checks the unset and explicit full
settings.

The patched build follows the impact-v16 engine and policy lineage. Its
replay evidence compares two Rust builds. A C parity claim requires an
independent run at the corresponding patched-borg-c pin.
