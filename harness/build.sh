#!/usr/bin/env bash
# Build the harness binary.
#   BORG_IMPL=c    (default) engine + C Borg            -> build/c
#   BORG_IMPL=rust engine + patched-v19 Rust Borg      -> build/rust
# Usage: harness/build.sh            (uses $BORG_IMPL)
# BORG_RUST_PROFILE=patched-v16 or patched-v17 selects a historical engine and Borg.
# BORG_RUST_PROFILE=vanilla-angband is for the pinned official overlay.
# BORG_PATCHED_V17=1 still selects the separate build/rust-v17 directory.
# After a successful build it writes build/<impl>/BUILD_ID (key=value
# lines): the implementation, the git revision and dirty flags, the sha256
# of the build inputs (harness/identity.sh source-hash) and the sha256 of
# the linked binary. harness/suite.sh refuses a binary that does not match
# its BUILD_ID, or whose BUILD_ID does not match the current checkout. A
# failed build leaves no BUILD_ID.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMPL="${BORG_IMPL:-c}"
BUILD="$ROOT/build/$IMPL"
mkdir -p "$ROOT/build"
case "$IMPL" in c|rust) ;; *) echo "BORG_IMPL must be c or rust" >&2; exit 2;; esac
FEATURE_ARGS=()
RUST_PROFILE="${BORG_RUST_PROFILE:-patched-v19}"
ENGINE_SOURCE="$ROOT/angband"
HISTORICAL_PATCHES=()
if [ "${BORG_PATCHED_V17:-0}" = 1 ]; then
    if [ "$IMPL" != rust ] || [ "${BORG_RUST_PROFILE:-patched-v17}" != patched-v17 ]; then
        echo "BORG_PATCHED_V17 requires the patched-v17 Rust build" >&2
        exit 2
    fi
    RUST_PROFILE=patched-v17
fi
if [ "$IMPL" = rust ]; then
    case "$RUST_PROFILE" in
        patched-v19)
            FEATURE_ARGS=(-DBORG_RS_USE_DEFAULT_FEATURES=ON -DBORG_RS_FEATURES=)
            ;;
        patched-v17)
            BUILD="$ROOT/build/rust-v17"
            FEATURE_ARGS=(-DBORG_RS_USE_DEFAULT_FEATURES=OFF -DBORG_RS_FEATURES=patched-v17)
            HISTORICAL_PATCHES=(track-r-patched-v17.patch)
            ;;
        patched-v16)
            BUILD="$ROOT/build/rust-v16"
            FEATURE_ARGS=(-DBORG_RS_USE_DEFAULT_FEATURES=OFF -DBORG_RS_FEATURES=)
            HISTORICAL_PATCHES=(track-r-patched-v17.patch track-r-patched-v16.patch)
            ;;
        vanilla-angband) ;; # The official overlay selects Cargo's features.
        *) echo "Unknown Rust Borg profile: $RUST_PROFILE" >&2; exit 2;;
    esac
fi
if ((${#HISTORICAL_PATCHES[@]})); then
    ENGINE_SOURCE="$ROOT/build/engines/$RUST_PROFILE/angband"
    ENGINE_PARENT="$(dirname "$ENGINE_SOURCE")"
    mkdir -p "$ENGINE_PARENT"
    # Serialize historical engine builds, receipt included: one build must not replace
    # the stage, or delete or publish the BUILD_ID, while another build
    # is working. The lock lasts until this script exits.
    exec 9>"$ENGINE_PARENT/.lock"
    flock 9
fi
ID="$ROOT/harness/identity.sh"
rm -f "$BUILD/BUILD_ID"
SRC_BEFORE=$("$ID" source-hash "$IMPL")
if ((${#HISTORICAL_PATCHES[@]})); then
    # Replay the historical profile with its original engine and data.
    ln -sfn "$ROOT/vendor" "$ENGINE_PARENT/vendor"
    STAGE=""
    INVENTORY=""
    trap 'rm -rf "$STAGE" "$INVENTORY"' EXIT
    # Leftovers of a build that was killed. We hold the lock, so they are dead.
    rm -rf "$ENGINE_PARENT"/.stage.* "$ENGINE_PARENT"/.inventory.*
    STAGE_DIGEST="$ROOT/harness/stage-digest.py"
    STAGE_MARKER=".borg-rs-$RUST_PROFILE"
    # A digest, or a failure: an empty or failed result must never compare
    # equal to anything or be written to the marker.
    stage_digest() {
        local out
        out=$(python3 -I "$STAGE_DIGEST" "$@") || return 1
        [[ $out =~ ^[0-9a-f]{64}$ ]] || return 1
        printf '%s\n' "$out"
    }
    # Stage exactly the files the engine tree has now: those git tracks or
    # does not ignore, minus tracked files deleted from the working tree.
    # The same list gives the key and the copy. Ignored files are neither.
    INVENTORY=$(mktemp "$ENGINE_PARENT/.inventory.XXXXXX")
    git -C "$ROOT/angband" -c core.quotepath=off ls-files -z -c -o --exclude-standard \
        | sort -zu | while IFS= read -r -d '' f; do
            [ -e "$ROOT/angband/$f" ] || [ -L "$ROOT/angband/$f" ] || continue
            printf '%s\0' "$f"
        done > "$INVENTORY"
    # The key covers the patch too: it is part of the engine tree.
    STAGE_KEY=$(stage_digest "$ROOT/angband" --files0 "$INVENTORY") || {
        echo "cannot digest the engine tree for the historical engine stage" >&2; exit 1; }
    # The patch is applied from the staged copy, whose bytes the key covers.
    # A symlinked patch could change under the key, so it is refused.
    for patch in "${HISTORICAL_PATCHES[@]}"; do
        if [ -L "$ROOT/angband/$patch" ]; then
            echo "angband/$patch must not be a symlink" >&2; exit 1
        fi
    done
    # Reuse the stage only if its key matches and its files still match what
    # staging produced (contents, file kinds and permission bits): a hand
    # edit, an extra file or a changed mode restages it. Directories and
    # empty directories are not compared. A reused stage keeps its file
    # times, so make does not recompile.
    REUSE=no
    MARK_KEY=""
    MARK_DIGEST=""
    if [ -f "$ENGINE_SOURCE/$STAGE_MARKER" ]; then
        { read -r MARK_KEY; read -r MARK_DIGEST; } < "$ENGINE_SOURCE/$STAGE_MARKER" || true
        if [ "$MARK_KEY" = "$STAGE_KEY" ] && [[ $MARK_DIGEST =~ ^[0-9a-f]{64}$ ]] &&
           CURRENT=$(stage_digest "$ENGINE_SOURCE" --walk --exclude "$STAGE_MARKER") &&
           [ "$CURRENT" = "$MARK_DIGEST" ]; then
            REUSE=yes
        fi
    fi
    if [ "$REUSE" = no ]; then
        STAGE=$(mktemp -d "$ENGINE_PARENT/.stage.XXXXXX")
        # Objects built from an earlier stage must not survive: make compares
        # file times, which a coarse or stepped clock can leave equal. Drop
        # the CMake build tree (objects, libraries), so the engine is compiled
        # from the new stage. The cargo target directory is kept.
        rm -rf "$BUILD/CMakeCache.txt" "$BUILD/CMakeFiles"
        # -p keeps each file's modes; umask 022 makes the directories the same
        # whatever the caller's umask.
        (umask 022; tar -C "$ROOT/angband" --null -T "$INVENTORY" -cf - | tar -C "$STAGE" -xpf -)
        # Bind the key to what was really copied: contents and file modes.
        COPIED=$(stage_digest "$STAGE" --walk) || {
            echo "cannot digest the copied historical engine stage" >&2; exit 1; }
        if [ "$COPIED" != "$STAGE_KEY" ]; then
            echo "the engine tree changed while the historical engine stage was copied" >&2; exit 1
        fi
        for patch in "${HISTORICAL_PATCHES[@]}"; do
            (cd "$STAGE" && GIT_CEILING_DIRECTORIES="$ENGINE_PARENT" \
                git apply --no-index --whitespace=nowarn "$STAGE/$patch")
        done
        PATCHED=$(stage_digest "$STAGE" --walk) || {
            echo "cannot digest the historical engine stage" >&2; exit 1; }
        printf '%s\n%s\n' "$STAGE_KEY" "$PATCHED" > "$STAGE/$STAGE_MARKER"
        rm -rf "$ENGINE_SOURCE"
        mv "$STAGE" "$ENGINE_SOURCE"
        STAGE=""
    fi
    rm -f "$INVENTORY"
    INVENTORY=""
    FEATURE_ARGS+=("-DBORG_PORT_ROOT=$ROOT")
fi
# Always pass BORG_IMPL: it is a CMake cache variable, so a build dir once
# configured with another value would otherwise keep it.
# BORG_RECORDING=1 adds the native recording (the C side's
# SUPPORT_BORG_RECORDING): the interactive sessions record the player's
# inputs with it, the headless arms do not need it. The flag is always
# passed, because the cmake cache would otherwise keep the old value.
RECORDING_FLAG=(-DSUPPORT_BORG_RECORDING=OFF)
[ "${BORG_RECORDING:-0}" = 1 ] && RECORDING_FLAG=(-DSUPPORT_BORG_RECORDING=ON)
if [ -f "$BUILD/CMakeCache.txt" ] &&
   ! grep -Fxq "CMAKE_HOME_DIRECTORY:INTERNAL=$ENGINE_SOURCE" "$BUILD/CMakeCache.txt"; then
    rm -f "$BUILD/CMakeCache.txt"
    rm -rf "$BUILD/CMakeFiles"
fi
cmake -S "$ENGINE_SOURCE" -B "$BUILD" -DCMAKE_BUILD_TYPE=Release \
    -DSUPPORT_BORG_HARNESS=ON -DCMAKE_EXPORT_COMPILE_COMMANDS=ON \
    -DBORG_IMPL="$IMPL" "${RECORDING_FLAG[@]}" "${FEATURE_ARGS[@]}" >"$BUILD.cmake.log" 2>&1 || {
    cat "$BUILD.cmake.log"; exit 1; }
make -C "$BUILD" -j"$(nproc)" >"$BUILD.make.log" 2>&1 || {
    tail -50 "$BUILD.make.log"; exit 1; }
BIN="$BUILD/game/angband"

# Build identity
SRC_AFTER=$("$ID" source-hash "$IMPL")
if [ "$SRC_BEFORE" != "$SRC_AFTER" ]; then
    echo "build inputs changed during the build; no BUILD_ID written" >&2; exit 1
fi
ELF_IMPL=$("$ID" binary-impl "$BIN")
if [ "$ELF_IMPL" != "$IMPL" ]; then
    echo "$BIN reads as implementation '$ELF_IMPL', expected '$IMPL'" >&2; exit 1
fi
if [ "$IMPL" = rust ]; then
    OFFICIAL_PROFILE=$(sed -n 's/^BORG_RS_PROFILE:INTERNAL=//p' "$BUILD/CMakeCache.txt")
    if [ "$OFFICIAL_PROFILE" = vanilla-angband ]; then
        ACTUAL_PROFILE="$OFFICIAL_PROFILE"
        VANILLA_CAUTION=$(sed -n 's/^BORG_RS_CAUTION:INTERNAL=//p' "$BUILD/CMakeCache.txt")
        # Fixture rebuilds use this same official CMake adapter.
        if [ -z "${BORG_RUST_PROFILE:-}" ] && [ "${BORG_PATCHED_V17:-0}" != 1 ]; then
            RUST_PROFILE="$OFFICIAL_PROFILE"
        fi
    elif [ "$RUST_PROFILE" = vanilla-angband ]; then
        echo "$BIN lacks the official Rust profile marker" >&2
        exit 1
    else
        ACTUAL_PROFILE=$("$BIN" --borg-profile)
    fi
    if [ "$ACTUAL_PROFILE" != "$RUST_PROFILE" ]; then
        echo "$BIN was built with profile '$ACTUAL_PROFILE', expected '$RUST_PROFILE'" >&2
        exit 1
    fi
fi
if [ -n "$(git -C "$ROOT" status --porcelain 2>/dev/null)" ]; then DIRTY=yes; else DIRTY=no; fi
{
    echo "impl=$IMPL"
    echo "git_rev=$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo unknown)"
    echo "git_dirty=$DIRTY"
    echo "inputs_dirty=$("$ID" inputs-dirty "$IMPL")"
    echo "source_sha256=$SRC_AFTER"
    echo "binary=$BIN"
    echo "binary_sha256=$(sha256sum < "$BIN" | cut -d' ' -f1)"
    if [ "$IMPL" = rust ]; then
        echo "rust_profile=$ACTUAL_PROFILE"
        if [ "$ACTUAL_PROFILE" = vanilla-angband ]; then
            echo "vanilla_caution=$VANILLA_CAUTION"
        fi
    fi
    echo "cc=$(cc --version 2>/dev/null | head -1)"
    if [ "$IMPL" = rust ]; then echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"; fi
    echo "built_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > "$BUILD/BUILD_ID.tmp"
mv "$BUILD/BUILD_ID.tmp" "$BUILD/BUILD_ID"
echo "$BIN"
