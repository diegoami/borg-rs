#!/usr/bin/env bash
# Build the harness binary.
#   BORG_IMPL=c    (default) engine + C Borg            -> build/c
#   BORG_IMPL=rust engine + patched-v17 Rust Borg      -> build/rust
# Usage: harness/build.sh            (uses $BORG_IMPL)
# BORG_RUST_PROFILE=patched-v16 builds the historical profile in build/rust-v16.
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
RUST_PROFILE="${BORG_RUST_PROFILE:-patched-v17}"
ENGINE_SOURCE="$ROOT/angband"
if [ "${BORG_PATCHED_V17:-0}" = 1 ]; then
    if [ "$IMPL" != rust ] || [ "$RUST_PROFILE" != patched-v17 ]; then
        echo "BORG_PATCHED_V17 requires the patched-v17 Rust build" >&2
        exit 2
    fi
    BUILD="$ROOT/build/rust-v17"
fi
if [ "$IMPL" = rust ]; then
    case "$RUST_PROFILE" in
        patched-v17)
            FEATURE_ARGS=(-DBORG_RS_USE_DEFAULT_FEATURES=ON -DBORG_RS_FEATURES=)
            ;;
        patched-v16)
            BUILD="$ROOT/build/rust-v16"
            FEATURE_ARGS=(-DBORG_RS_USE_DEFAULT_FEATURES=OFF -DBORG_RS_FEATURES=)
            ;;
        vanilla-angband) ;; # The official overlay selects Cargo's features.
        *) echo "Unknown Rust Borg profile: $RUST_PROFILE" >&2; exit 2;;
    esac
fi
ID="$ROOT/harness/identity.sh"
rm -f "$BUILD/BUILD_ID"
SRC_BEFORE=$("$ID" source-hash "$IMPL")
if [ "$IMPL" = rust ] && [ "$RUST_PROFILE" = patched-v16 ]; then
    # Replay v16 with its original engine and data alongside the v17 tree.
    ENGINE_SOURCE="$ROOT/build/engines/patched-v16/angband"
    ENGINE_PARENT="$(dirname "$ENGINE_SOURCE")"
    mkdir -p "$ENGINE_PARENT"
    # Serialize v16 builds: one build must not replace the stage while
    # another configures or compiles from it. The lock lasts until exit.
    exec 9>"$ENGINE_PARENT/.lock"
    flock 9
    ln -sfn "$ROOT/vendor" "$ENGINE_PARENT/vendor"
    # The stage is keyed on the engine tree as it is in the working tree,
    # which includes the patch. Reuse an identical stage, so its files
    # keep their mtimes and make does not recompile the whole engine.
    STAGE_MARKER=.borg-rs-patched-v16
    STAGE_KEY=$(cd "$ROOT" &&
        git -c core.quotepath=off ls-files -z -c -o --exclude-standard -- angband \
        | sort -z | xargs -0 git hash-object -- \
        | paste -d' ' - <(git -c core.quotepath=off ls-files -z -c -o --exclude-standard -- angband \
            | sort -z | tr '\0' '\n') \
        | sha256sum | cut -d' ' -f1)
    if [ "$(cat "$ENGINE_SOURCE/$STAGE_MARKER" 2>/dev/null)" != "$STAGE_KEY" ]; then
        STAGE=$(mktemp -d "$ENGINE_PARENT/.stage.XXXXXX")
        trap 'rm -rf "$STAGE"' EXIT
        cp -a "$ROOT/angband/." "$STAGE/"
        (cd "$STAGE" && GIT_CEILING_DIRECTORIES="$ENGINE_PARENT" \
            git apply --no-index --whitespace=nowarn "$ROOT/angband/track-r-patched-v16.patch")
        echo "$STAGE_KEY" > "$STAGE/$STAGE_MARKER"
        rm -rf "$ENGINE_SOURCE"
        mv "$STAGE" "$ENGINE_SOURCE"
    fi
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
    if [ "$IMPL" = rust ]; then echo "rust_profile=$ACTUAL_PROFILE"; fi
    echo "cc=$(cc --version 2>/dev/null | head -1)"
    if [ "$IMPL" = rust ]; then echo "rustc=$(rustc --version 2>/dev/null || echo unknown)"; fi
    echo "built_utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} > "$BUILD/BUILD_ID.tmp"
mv "$BUILD/BUILD_ID.tmp" "$BUILD/BUILD_ID"
echo "$BIN"
