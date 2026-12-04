# borg-rs

borg-rs is a Rust port of the Borg, Angband’s automatic player. You can play
Angband yourself, turn the Borg on during a game, or record and replay a session.

## Play on Linux

On Linux x86-64, download the binary archive from the
[v16 release](https://github.com/diegoami/borg-rs/releases/tag/4.2.6-impact-v16).
Extract it, change into the extracted directory and run `./angband -mx11`.
You need an X11 display and bitmap fonts (`xfonts-base` on Debian or Ubuntu).
Create or load a character. Press Ctrl-Z followed by z to start the Borg and
confirm the prompt if shown. Press a key to interrupt it. Ctrl-X saves and exits.

## Play and record from a checkout

For the recording tools, clone the repository. You need Git, Python 3.12+, a C
compiler, CMake, Make, Cargo/Rust and the X11 development libraries. Run these
commands from the repository root. The first launch builds the game.

```sh
./start-recording.sh MyCharacter --seed 4242  # Start a named game
./start-recording.sh MyCharacter              # Resume the saved character
./run-borg-headless.py MyCharacter --turns 10000
```

Visible play starts with the Borg off. The headless command runs it automatically
for an additional world-turn budget. Both launchers print the recording path.
Pass that path to `./replay-borg.py` to verify and watch the session.

Saves, settings, recordings and new death dossiers live under the sibling
`player-cemetery/` directory shared by linked worktrees. Set
`BORG_PLAY_DATA_DIR` to use another directory. To continue an existing cemetery,
clone it alongside borg-rs before the first session so its saves and death IDs
are available.

- [Player guide](docs/REPLAY-TOOLKIT.md) — backups, batches, publishing recordings, replay controls and taking over at a recorded turn.
- [Developer guide](docs/DEVELOPMENT.md) — building the working tree, running tests, comparing the C and Rust Borgs, and finding milestone evidence.

## Development and parity tracks

Which C Borg and which Angband engine each tag and track reproduces is in [docs/LINEAGE.md](docs/LINEAGE.md).

| Track | Source | Borg-rs checkpoints | Validation |
| --- | --- | --- | --- |
| **Patched C parity** | Selected [patched-borg-c](https://github.com/diegoami/patched-borg-c) milestones, historically better-borg-c | Impact milestones tagged `4.2.6-impact-vN`. The v16 carry is tagged [`4.2.6-impact-v16`](https://github.com/diegoami/borg-rs/releases/tag/4.2.6-impact-v16). | Compare Rust with the pinned patched C Borg on the same engine, data and run inputs. See the [adoption record](docs/adoption/c-v16r/README.md), [validation receipt](docs/validation/2026-11-29-c-v16r/README.md) and [fork corrections](docs/FORK-CORRECTIONS.md). |
| **Vanilla Angband parity** | A selected upstream [Angband](https://github.com/angband/angband) release or snapshot, pinned to its full commit SHA | Proposed namespace `angband-reference/<upstream-tag>`. The first smoke target is [`4.2.6-297-gc14fa18b0`](https://github.com/angband/angband/releases/tag/4.2.6-297-gc14fa18b0), the engine base used for v16R. | Two upstream C runs and the Rust run matched on keys, messages and game state in all three 20,000-turn stock-settings smoke cases. The cases reached at most dungeon depth 2 and character level 3. See the [vanilla parity guide](docs/ANGBAND-REFERENCE.md). |
| **Borg family** | Rust strategy development based on the accepted impact v10 snapshot | Reviewed variants can use `4.2.6-impact-v10-<variant>` tags. | Compare each variant with its declared control using its own strategy tests and outcome measures. The strategy registry and validation scope are in [docs/FAMILY.md](docs/FAMILY.md). |

## Licence

GPLv2 (see [LICENSE](LICENSE)). Angband is dual-licensed under GPLv2 and the Angband licence.
