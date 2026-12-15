# Track O — restructure the Rust Borg in place

Track O makes the ported Borg understandable and maintainable **without
rewriting it**. It keeps the Borg's own files, functions and vocabulary
(traits, power, danger, kills, takes, flows, goals, the ordered check list)
and removes side effects one kind at a time. No step changes a decision:
every step must play the same keys as the frozen Rust donor.

[Track R](TRACK-R.md) pursues the same goal by re-expressing the donor in
the Reborn layered architecture behind a shadow check. The two tracks run
in parallel from the same donor so that they can be compared. The
[epic](https://github.com/diegoami/borg-rs/issues/228) tracks the steps.

## Donor, branch and rules

| Item | Value |
| --- | --- |
| Donor | Rust commit `a4ccd0db06a35f680074a6a0218f1c5ab18285bf` ([#114](https://github.com/diegoami/borg-rs/pull/114)), Angband `c14fa18b0c94c29904ce834f243a5d2af1152935`. The same donor as Track R's R0. It is `4.2.6-impact-v16` (the patched-borg-c v16 carry) plus the vanilla harness: its default build plays the patched v16 Borg, its vanilla build the stock Borg of that Angband commit ([LINEAGE.md](LINEAGE.md)). |
| Integration branch | `feature/track-o`, created from the donor commit |
| Task branches | `task/track-o-<step>-<short-name>`, from `feature/track-o`, merged back by pull request |
| Label | `track:O` |

1. **No behaviour change.** A step that would alter a key, a message, a
   state field, an RNG draw or the order of engine calls is wrong. A defect
   found in the donor is recorded as an issue and left in place.
   *Engine calls* here are the calls with an effect: those that write game
   or Borg state, draw from a generator or produce output. They keep the
   donor's order and count. A call without an effect, a read, may be made at
   another point, made again or left out, provided every value a decision
   uses is the one the donor's read returned at the moment the donor read
   it. A step that moves reads shows that the moved reads have no effect
   (owner decision, 2026-12-03, on the completion review of #228).
2. **In place.** Change the existing function where it lives. Do not add a
   second implementation beside it, a mode switch, or a `native_*` twin.
3. **The Borg's vocabulary.** Keep the existing names. Introduce a new type
   only where a step below names one.
4. **No cross-merges with Track R.** Neither `feature/track-o` nor
   `feature/track-r` takes the other's commits. Ideas may be copied by hand
   and said so in the pull request.
5. **The donor is frozen** for the comparison. A donor change goes into
   both tracks or neither, by owner decision.
6. **Small pull requests.** One module or one kind of change per pull
   request, so the first differing key points at a small diff.

## The gate

Track O has two arms: the frozen donor and the candidate. There is no check
or switch mode.

The lanes build both arms with `harness/vanilla/check.sh`, so they play the
**vanilla** build (`--features vanilla-angband`, pristine upstream Angband).
Code that only the default (patched) build runs is not exercised by the
lanes; see [LINEAGE.md](LINEAGE.md#track-o-what-it-changed) for the check
of that build.

- `harness/track-o/check.py` builds on Track R's driver
  (`harness/track-r/check.py` on `feature/track-r`) reduced to the two
  arms. It runs the same inputs: smoke, the saved controls and deep
  fixtures, the opt-in formula and money controls, the vault control, and
  the Zoo `classes-18` and `classes-18-300k` suites at the pinned Zoo commit.
  O4 adds a town-plan control: with `BORG_TOWN_PLAN_RECORD` set, the town
  planner evaluates (its try-on and try-off) at every town decision while
  the historical chooser acts, and the two arms' plan records must be the
  same bytes.
- It requires identical keys, messages, game state and deterministic
  summary fields for every case, and retains receipts and raw streams for
  failed cells.
- A negative control proves the gate fails on an injected one-key change.
- `.github/workflows/track-o.yml` runs it on every pull request into
  `feature/track-o` and on every push to it.

**Coverage.** Identical keys only prove what the suites execute.

- A change the compiler proves equivalent (a narrowed signature, a moved
  function, a renamed parameter) needs only the gate.
- A change that rewrites a function body needs evidence that the gate
  executed that body. Where it did not, add a constructed case or an
  engine-free test that compares the old and new body on recorded inputs
  before the old body is deleted.

## The ratchet

`harness/track-o/ratchet.py` counts the measures below and compares them
with `harness/track-o/baseline.json`. A count may not rise. A pull request
that lowers one updates the baseline in the same change. O0 fixes the exact
definition of each count; the donor values here come from simple pattern
counts over `borg-rs/src` and are indicative.

| Measure | Donor | Target | Step |
| --- | --- | --- | --- |
| `borg_keypress` call sites outside the executor and `borg_io.rs` | 383 in 27 files | 0 | O1 |
| `simulating(st)` call sites | 86 | 0 | O3 |
| `borg_notice` call sites used to try a loadout and restore it | 53 call sites in all | 0 | O4 |
| Direct writes to `st.borg.goal.*` | 165 in 18 files | only inside the goal transitions | O5 |
| `borg_note(st, …)` call sites that force `&mut BorgState` | 343 | 0 | O6 |
| Functions taking `&mut BorgState` | 618 (215 take `&BorgState`) | the update phase, the executor and a named list | O6 |
| `engine::` call sites in `borg_*.rs` | 977 in 64 files | only the update phase, the executor and the knowledge table | O7 |
| RNG draws through the engine global (`engine::randint0`) | 29 | 0 | O8 |

### Ratchet definitions

O0 fixed these definitions (`harness/track-o/ratchet.py`; donor values in
`harness/track-o/baseline.json`). Every measure counts positions in
`borg-rs/src/**/*.rs` after comments, string literals and character
literals are blanked, so a note or a doc comment never counts. A position
inside a named exception (`baseline.json`, `exceptions`: file, enclosing
function, a pattern of function names such as `dungeon_*`, or `*`, and a
reason) does not count; the exceptions are printed on
every run so that the list cannot grow unseen. A function is its signature
and its body. A method may be named with its `impl` type (`Kit::notice`),
and a method of a trait's `impl` block also with the trait
(`<Kit as Notice>::notice`); a name, bare or with its type, that would
cover methods of two `impl` blocks in its file is refused. A field of a
struct, outside any function, may be named as `Struct.field`
(`MathSection.calculation_index`, #482): the exception covers that field and
nothing else of the struct. It is the only form that covers a field: a `*`
rule does not, so a field that a widened measure starts to count fails the
ratchet until a rule names it (#509 review). Functions, struct fields and
trait method declarations are found by a Rust parser, `syn`, in a small
tool beside the ratchet (`harness/track-o/items/`, #514); the text
scanners it replaced mis-scoped a valid Rust form in each review of #509.
- **Function.** An item, `impl` or trait method with a body. Its owner is
  the type, and the trait, of the innermost `impl` block it is defined in.
  A trait's default method has no owner; a function nested in it, or
  anywhere else inside the trait, keeps the owner of the `impl` block
  around the trait, if any (#521 review).
- **Field.** A named field of a struct. A raw identifier (`r#type`) is
  named without its `r#`. A struct declared inside another's type owns its
  own fields.
- **Declaration.** A trait method declared without a body is named
  `Trait::method`, after the trait that declares it.
- **Ambiguous rule.** A `Struct.field` or `Trait::method` rule that would
  cover two structs or traits of the same name in its file is refused.
- **Macro body.** The body of a macro (`macro_rules!` or an invocation) is
  not parsed, so nothing in it is a function or a field. A `macro_rules!`
  body belongs to no function either, even inside one: a rule naming the
  function does not cover it (#521 review). Only a whole-file `*` rule
  does, in every measure but `raw_ints`, where nothing does. An
  invocation's body inside a function belongs to that function, since its
  tokens expand there.
- **Offsets.** Offsets are characters of the file as read, a leading byte
  order mark included.
- **Unparsable file.** A file the parser cannot read fails the check.

A `*` exception covers the rest of its whole file, code added to it later
included. For `raw_ints`, it covers only positions inside a function. A
position outside every function that no exact rule names (an enum variant's
or a union's field, a const's type, a callback's parameter in a field's
type, code in a macro's body outside a function, any `macro_rules!` body)
counts: the measure fails closed (#509 third review, #523). In the other
measures, `*` covers those positions too.

| Measure | Exact definition | Donor |
| --- | --- | --- |
| `keypress` | The names `borg_keypress` and `borg_keypresses` used as a call or a function value, outside `borg_io.rs`; definitions and `use` items excluded. | 374 in 27 files |
| `simulating` | Uses of `simulating` other than its definitions and method or field accesses. | 86 in 2 files |
| `notice` | Uses of `borg_notice` other than its definition. | 52 in 9 files |
| `goal_writes` | An assignment (`=` or a compound `op=`) to a path through a `goal.<field>` (any receiver: `st.borg.goal`, `b.goal`, …, with field and index steps), and a `&mut` borrow of a path ending in `goal`. | 200 in 20 files |
| `note_with_state` | A call `borg_note(st, …)` whose first argument is `st` (or `&mut *st`). | 354 in 33 files |
| `fn_mut_state` | A function item with a body whose signature contains `&mut BorgState` (with a lifetime or a path prefix too). | 646 in 62 files |
| `engine_in_borg` | In files named `borg_*.rs`: every `engine::` path (calls, types and `use` items) and every use of a name imported from the engine module or of an alias of it. | 1011 in 64 files |
| `engine_rng` | `engine::randint0`, `randint1`, `rand_state`, `set_rand_state`, `rand_*` and `Rand_*` outside `engine.rs`. | 33 in 15 files |

`fn_ref_state` (function items taking `&BorgState`, 222 in 52 files at the
donor) is printed for information and not ratcheted: narrowing raises it.
The pattern counts in the table above are the indicative values the roadmap
was written with; the definitions here are the ones CI enforces.

## Steps

Each step has one issue. Work the steps in order; O6 and O7 are done module
by module and may interleave once O1 to O5 are complete.

| Step | Change | Exit criteria |
| --- | --- | --- |
| [O0](https://github.com/diegoami/borg-rs/issues/229) | The frame: `feature/track-o`, the two-arm gate, its negative control, the workflow, the ratchet with exact definitions and the donor baseline. | The gate passes donor against donor and fails the negative control. The ratchet runs in CI. |
| [O1](https://github.com/diegoami/borg-rs/issues/230) | **Commands.** A `Command` type in the Borg's terms (quaff, read, zap, aim, cast, walk, fire, wear, buy, sell, …) and one executor that turns a command into the exact keys the donor queues. Decision code builds a command; it no longer queues keys. | No `borg_keypress` outside the executor, `borg_io.rs` and a named list of prompt handlers. |
| [O2](https://github.com/diegoami/borg-rs/issues/231) | **The check table.** `borg_think_dungeon`'s ordered `if … return` list, and the store think's, become an ordered table of named checks with the same order, guards and early returns. | The table is the only list of checks. Each check has a name that a trace or a test can use. |
| [O3](https://github.com/diegoami/borg-rs/issues/232) | **Score and perform.** Each attack and defence function that both scores and acts under the `simulating` flag is split into a scoring function that takes `&BorgState` and a perform function that returns a command. | No `simulating` flag. Scoring functions do not take `&mut BorgState`. |
| [O4](https://github.com/diegoami/borg-rs/issues/233) | **Traits from a loadout.** `borg_notice` computes traits from a given set of items instead of from items swapped into the live inventory and restored. Wear, swap, shop and home trials call it on a candidate loadout. | No trial writes the live inventory. No call exists only to restore traits after a trial. |
| [O5](https://github.com/diegoami/borg-rs/issues/234) | **Goals and flows.** Goal changes go through named transitions on the goal record. A flow computation returns its map instead of writing shared scratch state. | Direct writes to `st.borg.goal.*` exist only inside the transitions. Flow scratch is not read across calls that did not produce it. |
| [O6](https://github.com/diegoami/borg-rs/issues/235) | **Who writes what.** Notes go to a log sink that does not need `&mut BorgState`. Signatures narrow from `&mut BorgState` to `&BorgState` or to the sub-structs a function uses. A think becomes update (`&mut`), decide (`&`), act (`&mut`). | Functions taking `&mut BorgState` are the update phase, the executor and a named, justified list. |
| [O7](https://github.com/diegoami/borg-rs/issues/236) | **Engine reads.** Static game facts (races, kinds, constants, direction and distance tables) come from a knowledge table loaded once. Live reads happen in the update phase. Results stay those of the donor; the reads follow rule 1. | No `engine::` call in decision code: decision code reads the live game through the game view, which the update phase reads at the engine boundary; the view's two readers that fetch a value on its first use, a square (`read_square`) and an object, carried or in a store (`read_object`), both in `engine.rs`, are part of the update phase: they read once per square, and once per object and question (a store item can be asked both its sale price and whether it merges), between two points where the game may run, and the value is the one the donor's read returned (rule 1). The main decisions run in tests without the engine. |
| [O8](https://github.com/diegoami/borg-rs/issues/237) | **Explicit randomness.** A function that draws takes the generator as a parameter. The number and order of draws are unchanged. | No decision function draws through the engine global: decision code draws through the generator it is given. The generator that the game passes forwards each draw to the engine's generator, which the boundary sets to the Borg's seed around a think; that adapter (`GameRng` in `engine.rs`) is the boundary. |
| [O9](https://github.com/diegoami/borg-rs/issues/238) | **Tests and module records.** Recorded states become engine-free tests for danger, caution, attack choice, power and the check table. Each module states what it reads and writes. The completion review package is assembled. | The tests run in CI without the engine. Every ratchet target is met or its exceptions are listed. |

## Comparison with Track R

After O3, and again after O6, post on the epic the ratchet counts for
`feature/track-o` and the same counts measured on `feature/track-r`,
together with the source line counts of both branches, the number of merged
pull requests, and the gate results. This is a report for the owner. Work
continues unless the owner says otherwise.

## Reviews and completion

Task pull requests integrate into `feature/track-o` when the gate and the
ratchet pass. Review packages are prepared after O3, after O6 and at
completion (O9): a pinned donor and candidate, the steps covered, the
ratchet before and after, coverage evidence for rewritten bodies, and the
exact CI and Zoo receipts. The owner chooses the reviewer. Findings are
resolved before the checkpoint is recorded as accepted.

Track O is complete when every exit criterion above holds on one commit of
`feature/track-o` and that commit passes the full gate. Promotion to the
default build is a separate owner decision.

## Out of scope

- Any change to how the Borg plays, including fixes.
- Modes, goals with budgets, or a new assessment model. Those are changes
  to the check table and its checks, measured by the Zoo, after Track O.
- Renaming modules or the Borg's own terms for their own sake.
- Carrying a later donor. A new donor gets its own decision and comparison.
