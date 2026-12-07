#!/usr/bin/env bash
# lightcraft-fujix: bring upstream LightCraft changes into this fork, then rebuild and reinstall.
# Run by Help > Check for Updates > Update (in Terminal), or by hand.
# Stops without changing anything if there are uncommitted changes or the merge conflicts.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

fail() { echo; echo "!! $*"; echo "Nothing was installed. Close this window when done."; exit 1; }

branch="$(git branch --show-current)"
[[ -n "$branch" ]] || fail "The checkout is not on a branch."
[[ -z "$(git status --porcelain --untracked-files=no)" ]] || fail "There are uncommitted changes in $ROOT. Commit or stash them first."

echo "==> Fetching upstream"
git fetch upstream
behind="$(git rev-list --count HEAD..upstream/main)"
if [[ "$behind" = 0 ]]; then
  echo "Already up to date with upstream."
else
  echo "==> Merging $behind upstream change(s) into $branch"
  if ! git merge --no-edit upstream/main; then
    git merge --abort || true
    fail "The merge has conflicts, so it was undone. Resolve it by hand (or ask Claude): git merge upstream/main"
  fi
fi

"$ROOT/fork/install-mac-app.sh"
echo
echo "Done. Your fork's $branch now includes upstream; push it when ready: git push origin $branch"
