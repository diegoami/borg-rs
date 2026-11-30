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
