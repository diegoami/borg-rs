# v17R parity receipts (in progress)

Raw diff logs, manifests and per-log SHA-256 tables of the C/Rust harness
runs for the [v17R port](../../adoption/c-v17r/README.md). The README is
completed when the final-source full-suite and vanilla runs finish.

| Suite | Result | Source of the Rust build |
| --- | --- | --- |
| Smoke | 3/3 identical | `8b3aba2` |
| Full | 45/45 identical | `94b5836` (rerun at `8b3aba2` pending) |
| Options | 24/24 identical | `8b3aba2` |

`no-c-borg.log`: `harness/check-no-c-borg.sh` reports no C Borg code in the
Rust binary.
