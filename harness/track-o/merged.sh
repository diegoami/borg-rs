#!/bin/bash
# The Track O ratchet and its unit tests on a merged tree (#489).
#
#   merged.sh REF...
#
# Merges each REF in turn onto HEAD, in memory (`git merge-tree`, nothing is
# checked out or committed to a branch), and runs the ratchet and the Track O
# unit tests on the resulting tree. A conflict fails the check.
#
# A change can pass on its own branch and still fail once merged: #487 was
# `main`'s `brand_index`, which `feature/track-o2`'s wider measure counted only
# on main + feature/track-o2. The workflow runs this for a pull request into
# `main` (with main, then feature/track-o3, the next promotion) and for Track
# O2's and O3's branches (with main).
set -euo pipefail
[ $# -ge 1 ] || { echo "usage: merged.sh REF..." >&2; exit 2; }
export GIT_AUTHOR_NAME=track-o GIT_AUTHOR_EMAIL=track-o@invalid
export GIT_COMMITTER_NAME=track-o GIT_COMMITTER_EMAIL=track-o@invalid
commit=$(git rev-parse HEAD)
for ref in "$@"; do
  other=$(git rev-parse "$ref^{commit}")
  if ! tree=$(git merge-tree --write-tree "$commit" "$other"); then
    echo "merged.sh: $ref does not merge cleanly:" >&2
    echo "$tree" >&2
    exit 1
  fi
  commit=$(git commit-tree "$tree" -p "$commit" -p "$other" -m "merged with $ref")
  echo "merged with $ref ($other): tree $tree"
done
# The ratchet's parser (items/, #514) builds once, in the checkout's target.
# A relative CARGO_TARGET_DIR is the caller's, resolved before the `cd` below
# (#521 review).
export CARGO_TARGET_DIR="$(realpath -m "${CARGO_TARGET_DIR:-$PWD/harness/track-o/items/target}")"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
git archive "$commit" | tar -x -C "$dir"
cd "$dir"
python3 -m unittest discover -s harness/track-o
python3 harness/track-o/ratchet.py
