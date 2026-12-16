# Track O3: decision functions off `&mut BorgState`

Track O3 continues [Track O2](TRACK-O2.md), promoted to `main` by
[#533](https://github.com/diegoami/borg-rs/pull/533). It takes the first item of
[TRACK-O-ARCHITECTURE.md](TRACK-O-ARCHITECTURE.md) §6, *What is not finished*:
many functions still decide and act in one step on `&mut BorgState`. Epic:
[#535](https://github.com/diegoami/borg-rs/issues/535). Owner direction
(2026-12-16): open Track O3, start with the flow scratch.

## Donor, branch and rules

| Item | Value |
| --- | --- |
| Donor | Unchanged from Track O2: `main` at `efb6a2d0c8d7839aada9dac740f1ae3fb820bae5` (`harness/track-o/check.py`, `DONOR`). Every Track O2 change played identically to it, so Track O3 starts from a tree that plays as the donor. |
| Integration branch | `feature/track-o3`, created from `main` at `7a64e0aaaad22fb444564ad0565fa4185c671eb9` (the promotion #533) |
| Task branches | `task/track-o3-<step>-<short-name>`, from `feature/track-o3`, merged back by pull request when the gate and the ratchet pass |
| Label and milestone | `track:O`, "Track O3" |
| Promotion | A review pull request `feature/track-o3` → `main` after each step; the owner names the reviewer and approves each merge into `main` |

Track O's rules apply unchanged: the Borg plays exactly as the donor on every
gate lane (vanilla and patched), and the ratchet's measures may only fall.
`fn_ref_state` may rise by as much as `fn_mut_state` falls in the same change
(`TRADES` in `ratchet.py`): a function that stops writing moves from one to the
other. Track R stays separate.

## Where it starts

`docs/track-o/mut-functions.md` at `7a64e0aa` lists 614 functions that take
`&mut BorgState`, 418 of them decision functions. Of those 418:

- 225 write nothing themselves: they take `&mut` because a function they call
  does;
- the others write flow scratch (the temporary grid list, the know/icky
  danger caches, the latest flow map), goals (68 functions), Borg and think
  flags (about 60), and records (kills, takes, cave marks, store and home);
- about 175 also call update-phase code (`borg_notice`, `borg_power`, the kill
  updates, `borg_react`) or queue keys directly (`borg_queue_direction`).

## Steps

Estimates come from a fixed point over the record's call graph (the record
resolves a call by name, so they are approximate).

| Step | What | Decision functions off `&mut` (cumulative, estimate) |
| --- | --- | --- |
| [O17](https://github.com/diegoami/borg-rs/issues/536) | **Flow scratch.** The flow code's work buffers move to a work object passed beside `&BorgState`. | ~56 |
| [O18](https://github.com/diegoami/borg-rs/issues/537) | **Goals and flow commits** return `Change`s. | ~114 |
| [O19](https://github.com/diegoami/borg-rs/issues/538) | **Borg and think flags** return `Change`s. | ~152 |
| [O20](https://github.com/diegoami/borg-rs/issues/539) | **The remaining direct writes**, where deferring them keeps play and the message order. | ~243 |
| [O21](https://github.com/diegoami/borg-rs/issues/540) | **Update calls and key queueing inside decisions**, case by case. | the rest, where play allows |

A function whose write is read back later in the same function, or whose
deferral would change the order of the game's messages, stays `&mut` with a
reason, as in O11 and O13b.
