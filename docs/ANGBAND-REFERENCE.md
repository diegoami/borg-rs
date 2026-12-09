# Vanilla Angband parity

The first target is Angband snapshot `4.2.6-297-gc14fa18b0` at
`c14fa18b0c94c29904ce834f243a5d2af1152935`. The proposed checkpoint tag
is `angband-reference/4.2.6-297-gc14fa18b0`, pending broader stock-play
evidence and acceptance. The upstream source is pinned in
[the harness](../harness/vanilla/upstream-commit).
[Upstream snapshot](https://github.com/angband/angband/releases/tag/4.2.6-297-gc14fa18b0)

## Run the smoke check

On Linux, install Git, Python 3, a C compiler, CMake, Make, binutils,
`bc`, X11 development headers and a stable Rust toolchain. Run from the
Borg-rs checkout.

```sh
harness/vanilla/check.sh /tmp/borg-vanilla-smoke
```

Use a fresh output directory. An optional second argument names a local
Angband Git checkout or mirror containing the pinned commit. This replaces
the upstream fetch. The Borg-rs inputs come from its committed `HEAD`.
The output identity and run manifests record whether the source checkout
had local changes. The staged build uses only committed inputs.

The script stages the exact upstream tree, adds the harness overlay and verifies
that `src/borg` and `lib` still match the upstream Git trees. The overlay
adds deterministic seeding and calendar selection, key and message capture,
the headless frontend, and read-only engine queries used by the Rust link.
The C measurement adapter records effective settings, decision count and Borg
RNG through the existing observer hooks. [Engine overlay](../harness/vanilla/angband.patch)

Both implementations start from upstream's `borg.txt`. The shared runner
sets respawn race and class to the case's birth parameters. The Rust build
uses the vanilla player-options ABI and selects vanilla behavior for the
duration of a run. The evidence below covers stock play. The upstream
munchkin, lunal and self-lunal modes are outside the Rust port's support.

## Evidence

The Warrior, Mage and Priest cases use the existing smoke recipes with a
20,000-game-turn limit. The script first requires two matching C passes,
then compares Rust against C. A pass requires byte-identical keypress,
message and game-state logs, matching deterministic summary fields,
and a link audit showing that both builds used identical engine objects
and that Rust linked zero C Borg objects. The output directory keeps each
run, its manifests, the first differences on failure, and the link audit.
[Smoke recipes](../harness/suites/smoke)

The first validated corpus records 3/3 C/C and 3/3 C/Rust matches. These
opening runs reached at most dungeon depth 2 and character level 3.
The Rust link audit matched all 154 engine objects and found zero C Borg
objects. [First vanilla reference](../harness/reference/angband/c14fa18b0c94c29904ce834f243a5d2af1152935)

The Rust Borg carries better-borg-c's fixes to the C Borg. The vanilla
build is meant to leave out each fix the stock Borg lacks, behind the
`vanilla-angband` feature, so that it plays as the stock Borg; a fix
without that gate makes the vanilla build play differently. In
`borg_caution`, all eleven differences between the stock and the patched C
Borg now have the gate (#497). Four were added for #497: 0055, which keeps
the nearest free staircase in the desperate dash for stairs; 0056, which
judges each grid of the back-away step on its own (two differences); 0138,
which rules out a retreat whose first step is next to a faster monster; and
0054, which compares the current mana with the maximum while waiting for
recall. The check plays the seed-42 Human Warrior and the seed-12345
Half-Elf Mage to 20,000 game turns, with the dynamic formulas off and on, in
C and in Rust, and requires identical keypress, message and game-state logs.

Outside `borg_caution`, every remaining difference between the stock and
the patched C Borg has been audited against the Rust code and given the gate
(#502): danger, fight and defence, escape, recover, light, item values,
wear, junk, power, the stores, the traits and the trait swap, the flows,
item use and the dungeon think. Before #502, 12 of the 18 classes-18 pilot
starts (two races, nine classes) played 100,000 game turns as the stock C
Borg does; after it, all 18 do, with identical keypress, message and
game-state logs. The check now also plays the six starts that differed
before (a Human Druid, Priest, Necromancer, Rogue and Blackguard and a
Half-Elf Necromancer) to 100,000 game turns.

Some differences stay on purpose:

- the crash fix in the thrust attack (c-bugs §54), which a fork
  correction keeps in both builds;
- reading a malformed `borg.txt` value (0057, 0058): on a line with a
  minus sign and no number after it, the stock Borg negates the setting's
  default. The stock `borg.txt` has no such line (its negative values,
  such as `borg_respawn_race = -1`, are well formed and read the same);
- the stale contents of the Teleport Other list: the stock Borg keeps the
  list in a global, and its danger scan reads one entry past the list's
  end. The vanilla build reads that extra entry too (0012), but Rust
  builds the list afresh for each scoring, so that entry never holds what
  an earlier scoring left there;
- screen-bounds guards, and the munchkin and lunal modes, which the Rust
  port does not support.

Stored oracles live at `harness/reference/angband/<upstream-sha>/`.
The smoke check requires the stored oracle for that pin and checks the
vanilla target and upstream SHA in each fresh manifest before comparing
directories. A later upstream snapshot needs
its own source pin, C/C repeat and C/Rust validation.
