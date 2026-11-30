# Angband 4.2.6-297-gc14fa18b0

The C smoke logs were captured with the upstream Borg and game data at
`c14fa18b0c94c29904ce834f243a5d2af1152935`, using the harness from Borg-rs
`b2c9e9907c51288500adf8b15ce0f4110cabeb50`. The manifest identifies the
prepared source, compiled C reference, configuration and suite. The two
C passes and the Rust pass matched on raw keys, messages, state and
deterministic summary fields. [Run manifest](smoke/manifest)

| Case | Seed | Requested game turns | Keys compared |
| --- | ---: | ---: | ---: |
| Warrior | 101 | 20,000 | 2,705 |
| Mage | 102 | 20,000 | 1,978 |
| Priest | 103 | 20,000 | 2,567 |

Use `sha256sum -c SHA256SUMS` from this directory to verify the recorded
files. The [vanilla parity guide](../../../../docs/ANGBAND-REFERENCE.md)
describes how to reproduce and compare the corpus.
