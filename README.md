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

## Licence

GPLv2 (see [LICENSE](LICENSE)). Angband is dual-licensed under GPLv2 and the Angband licence.
