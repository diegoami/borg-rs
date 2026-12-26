#!/usr/bin/env bash
# Run the pinned vanilla parity gate using committed Borg-rs inputs.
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
    BORG_IMPL="$implementation" BORG_RUST_PROFILE=vanilla-angband BORG_RECORDING=0 "$STAGE/harness/build.sh"
    cat "$OUT/identity" >> "$STAGE/build/$implementation/BUILD_ID"
}

suite() {
    local manifest="$OUT/$2/manifest"
    env -i PATH="$PATH" BORG_IMPL="$1" JOBS="${JOBS:-3}" RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-120}" \
        BORGH_DATA_ROOT="$STAGE/angband/lib" "$STAGE/harness/suite.sh" smoke "$OUT/$2"
    if [ "$1" = rust ] && ! grep -Fxq 'build_id_rust_profile=vanilla-angband' "$manifest"; then
        echo "Expected the compiled vanilla Rust profile in $manifest" >&2
        return 1
    fi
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
CAUTION="${BORG_TRACK_R_CAUTION:-stock}"
grep -Fxq "vanilla_caution=$CAUTION" "$STAGE/build/rust/BUILD_ID"
suite rust rust
comparison=0
"$STAGE/harness/diff" --suite smoke --expect-impl rust "$OUT/c-first" "$OUT/rust" | tee "$OUT/rust-parity.log" || comparison=$?
audit=0
"$STAGE/harness/check-no-c-borg.sh" | tee "$OUT/link-audit.log" || audit=$?

# These longer starts exercise stock caution beyond the smoke suite.
# The mage starts with spell points and the warrior does not.
compare_start() {
    local name="$1" seed="$2" race="$3" class="$4" formulas="$5"
    local case_dir="$OUT/regression-$name-formulas-$formulas"
    local flags="menu,cheat,borg_uses_dynamic_calcs=$formulas"
    local impl log result=0

    for impl in c rust; do
        if ! env -i PATH="$PATH" BORG_IMPL="$impl" BORGH_DATA_ROOT="$STAGE/angband/lib" \
            RUN_TIMEOUT_SECONDS="${RUN_TIMEOUT_SECONDS:-120}" \
            "$STAGE/harness/run.sh" "$case_dir/$impl" "$seed" "$race" "$class" 20000 "$flags" \
            > "$case_dir-$impl.log" 2>&1; then
            echo "$name formulas=$formulas $impl failed, see $case_dir-$impl.log" >&2
            return 1
        fi
        if [ "$formulas" = TRUE ] && grep -aq "formulas disabled" "$case_dir/$impl/messages.log"; then
            echo "$name formulas=$formulas $impl disabled formulas" >&2
            result=1
        fi
    done
    for log in keys.log messages.log state.log; do
        cmp "$case_dir/c/$log" "$case_dir/rust/$log" || result=1
    done
    if [ "$result" = 0 ]; then
        echo "$name formulas=$formulas: identical keys, messages and state"
    fi
    return "$result"
}

regression=0
if [ "$CAUTION" = stock ]; then
    for formulas in FALSE TRUE; do
        compare_start warrior 42 0 0 "$formulas" || regression=1
        compare_start mage 12345 1 1 "$formulas" || regression=1
    done > "$OUT/regression.log" 2>&1
    cat "$OUT/regression.log"
fi
test "$comparison" = 0 && test "$audit" = 0 && test "$regression" = 0
