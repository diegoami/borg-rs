#!/usr/bin/env bash
# Run the pinned vanilla smoke gate using committed Borg-rs inputs.
# Usage: harness/vanilla/check.sh NEW_OUTPUT_DIRECTORY [LOCAL_UPSTREAM_CHECKOUT]
set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "Usage: $0 NEW_OUTPUT_DIRECTORY [LOCAL_UPSTREAM_CHECKOUT]" >&2
    exit 2
fi

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PORT_COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
worktree_status="$(git -C "$ROOT" status --porcelain)"
if [ -n "$worktree_status" ]; then PORT_WORKTREE_DIRTY=yes; else PORT_WORKTREE_DIRTY=no; fi
UPSTREAM_COMMIT="$(git -C "$ROOT" show "$PORT_COMMIT:harness/vanilla/upstream-commit")"
[[ "$UPSTREAM_COMMIT" =~ ^[0-9a-f]{40}$ ]] || { echo "Invalid upstream commit pin" >&2; exit 2; }
REFERENCE="harness/reference/angband/$UPSTREAM_COMMIT/smoke"
if ! git -C "$ROOT" cat-file -e "$PORT_COMMIT:$REFERENCE" 2>/dev/null; then
    echo "Missing frozen vanilla smoke reference at $PORT_COMMIT:$REFERENCE" >&2
    exit 1
fi
OUT="$(realpath -m "$1")"
STAGE="$OUT/source"
mkdir -p "$(dirname "$OUT")"
mkdir "$OUT"
mkdir -p "$STAGE/angband"

UPSTREAM_REPO="${2:-$OUT/upstream.git}"
if [ "$#" -eq 1 ]; then
    git init --bare -q "$UPSTREAM_REPO"
    git -C "$UPSTREAM_REPO" fetch --no-tags --depth=1 https://github.com/angband/angband.git "$UPSTREAM_COMMIT"
fi
git -C "$UPSTREAM_REPO" archive "$UPSTREAM_COMMIT" | tar -x -C "$STAGE/angband"
git -C "$ROOT" archive "$PORT_COMMIT" -- \
    .gitignore Cargo.toml Cargo.lock recorder-pin.json borg-rs vendor/angband-recorder \
    angband/src/main-borgh.c angband/src/main-borgh.h angband/src/replay-observations.h \
    harness/build.sh harness/diff harness/identity.sh harness/run.sh harness/suite.sh \
    harness/supervise.py harness/check-no-c-borg.sh harness/measurement \
    harness/suites/smoke harness/vanilla | tar -x -C "$STAGE"

git init -q "$STAGE"
git -C "$STAGE" apply --directory=angband harness/vanilla/angband.patch
cp "$STAGE/angband/src/borg/borg.txt" "$STAGE/harness/borg.txt"
git -C "$STAGE" add -f -A
git -C "$STAGE" -c core.hooksPath=/dev/null -c commit.gpgSign=false \
    -c user.name='Borg parity harness' -c user.email='borg-parity@localhost' \
    commit -qm "Vanilla Angband $UPSTREAM_COMMIT with Borg-rs $PORT_COMMIT harness"

for path in src/borg lib; do
    expected="$(git -C "$UPSTREAM_REPO" rev-parse "$UPSTREAM_COMMIT:$path")"
    actual="$(git -C "$STAGE" rev-parse "HEAD:angband/$path")"
    if [ "$actual" != "$expected" ]; then
        echo "Prepared Angband $path differs from the pinned upstream tree" >&2
        exit 1
    fi
done

{
    echo "parity_target=vanilla"
    echo "upstream_commit=$UPSTREAM_COMMIT"
    echo "port_commit=$PORT_COMMIT"
    echo "port_worktree_dirty=$PORT_WORKTREE_DIRTY"
    echo "upstream_borg_tree=$(git -C "$STAGE" rev-parse HEAD:angband/src/borg)"
    echo "upstream_data_tree=$(git -C "$STAGE" rev-parse HEAD:angband/lib)"
    echo "overlay_sha256=$(sha256sum < "$STAGE/harness/vanilla/angband.patch" | cut -d' ' -f1)"
} > "$OUT/identity"

build() {
    local implementation="$1"
    BORG_IMPL="$implementation" BORG_RECORDING=0 "$STAGE/harness/build.sh"
    cat "$OUT/identity" >> "$STAGE/build/$implementation/BUILD_ID"
}

suite() {
    local manifest="$OUT/$2/manifest"
    env -i PATH="$PATH" BORG_IMPL="$1" JOBS="${JOBS:-3}" RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-120}" \
        BORGH_DATA_ROOT="$STAGE/angband/lib" "$STAGE/harness/suite.sh" smoke "$OUT/$2"
    if ! grep -Fxq 'build_id_parity_target=vanilla' "$manifest" ||
       ! grep -Fxq "build_id_upstream_commit=$UPSTREAM_COMMIT" "$manifest"; then
        echo "Expected vanilla parity target at $UPSTREAM_COMMIT in $manifest" >&2
        return 1
    fi
}

build c
suite c c-first
suite c c-repeat
"$STAGE/harness/diff" --suite smoke --expect-impl c "$OUT/c-first" "$OUT/c-repeat" | tee "$OUT/c-reproducibility.log"

mkdir "$OUT/reference"
git -C "$ROOT" archive "$PORT_COMMIT" -- "$REFERENCE" | tar -x -C "$OUT/reference"
"$STAGE/harness/diff" --suite smoke --expect-impl c "$OUT/reference/$REFERENCE" "$OUT/c-first" | tee "$OUT/frozen-reference.log"

build rust
suite rust rust
comparison=0
"$STAGE/harness/diff" --suite smoke --expect-impl rust "$OUT/c-first" "$OUT/rust" | tee "$OUT/rust-parity.log" || comparison=$?
audit=0
"$STAGE/harness/check-no-c-borg.sh" | tee "$OUT/link-audit.log" || audit=$?
# #496: the stock borg.txt's dynamic formulas load in the Rust Borg. The
# smoke suite plays with them off (the stock default), so it cannot see a
# trait name the formulas use and the Rust Borg lacks.
formulas=0
env -i PATH="$PATH" BORG_IMPL=rust BORGH_DATA_ROOT="$STAGE/angband/lib" \
    RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-120}" \
    "$STAGE/harness/run.sh" "$OUT/rust-formulas" 42 0 0 2000 menu,cheat,borg_uses_dynamic_calcs=TRUE \
    > "$OUT/rust-formulas.log" 2>&1 || formulas=$?
if [ "$formulas" = 0 ] && grep -aq "formulas disabled" "$OUT/rust-formulas/messages.log"; then
    grep -a -B1 -A3 "borg formula failure" "$OUT/rust-formulas/messages.log" | head -8 >&2
    echo "The Rust Borg disabled the stock borg.txt's dynamic formulas" >&2
    formulas=1
fi
echo "dynamic formulas: $([ "$formulas" = 0 ] && echo loaded || echo FAILED)" | tee "$OUT/formulas.log"
# #497: starts that play 20,000 game turns as the stock C Borg does, with
# the dynamic formulas off (the stock default) and on. The seed-42 Human
# Warrior met three fixes the patched build carries from better-borg-c
# (0055, 0056, 0138), which the vanilla build leaves out; the smoke suite's
# warrior does not reach them. The seed-12345 Half-Elf Mage has spell points,
# so it can reach the recall-mana comparison (0054), which the warrior
# cannot.
regression=0
for start in "warrior 42 0 0" "mage 12345 1 1"; do
    set -- $start
    for calcs in off on; do
        flags=menu,cheat
        [ "$calcs" = on ] && flags=$flags,borg_uses_dynamic_calcs=TRUE
        case_dir="$OUT/regression-$1-formulas-$calcs"
        for impl in c rust; do
            env -i PATH="$PATH" BORG_IMPL=$impl BORGH_DATA_ROOT="$STAGE/angband/lib" \
                RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-120}" \
                "$STAGE/harness/run.sh" "$case_dir/$impl" "$2" "$3" "$4" 20000 "$flags" \
                > "$case_dir-$impl.log" 2>&1 || { regression=1; continue; }
        done
        for log in keys.log messages.log state.log; do
            cmp "$case_dir/c/$log" "$case_dir/rust/$log" >&2 || regression=1
        done
    done
done
# #502: six of the 18 classes-18 pilot starts, which played differently
# from the stock C Borg until the fixes outside borg_caution had the gate,
# play 100,000 game turns with the stock settings: a Human Druid, Priest,
# Necromancer, Rogue and Blackguard and a Half-Elf Necromancer.
for start in "druid 102023799 0 2" "priest 1569794094 0 3" "necromancer 300036923 0 4" \
    "rogue 1502695781 0 6" "blackguard 1472012981 0 8" "he-necromancer 1574344917 1 4"; do
    set -- $start
    case_dir="$OUT/regression-$1-$2"
    for impl in c rust; do
        env -i PATH="$PATH" BORG_IMPL=$impl BORGH_DATA_ROOT="$STAGE/angband/lib" \
            RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-600}" \
            "$STAGE/harness/run.sh" "$case_dir/$impl" "$2" "$3" "$4" 100000 menu,cheat \
            > "$case_dir-$impl.log" 2>&1 || { regression=1; continue; }
    done
    for log in keys.log messages.log state.log; do
        cmp "$case_dir/c/$log" "$case_dir/rust/$log" >&2 || regression=1
    done
    # Both runs reached the turn limit, and their summaries agree apart
    # from the wall time.
    python3 - "$case_dir/c/summary.json" "$case_dir/rust/summary.json" >&2 <<'PY' || regression=1
import json, sys
c, r = (json.load(open(p)) for p in sys.argv[1:])
for s in (c, r):
    s.pop("wall_seconds", None)
if c != r or c.get("stop_reason") != "turns":
    sys.exit(f"{sys.argv[1]}: summaries differ or the run stopped early ({c.get('stop_reason')})")
PY
done
echo "regression starts: $([ "$regression" = 0 ] && echo identical || echo FAILED)" | tee "$OUT/regression.log"
test "$comparison" = 0 && test "$audit" = 0 && test "$formulas" = 0 && test "$regression" = 0
