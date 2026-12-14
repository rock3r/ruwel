#!/bin/sh
# Applies the Rune patches listed in $PATCHES (each <name>.patch in the repository root $1) to the
# Rune checkout in $1/vendor/rune, at revision $REV. setup.sh calls it after fetching Rune.
set -eu
H=$1
: "${REV:?}" "${PATCHES?}"
cd "$H/vendor/rune"
# Rune keeps some files with CRLF line endings. With core.autocrlf on, git would store such a file
# with LF when a patch is made here or in tools/bump_rune.py's worktree of this checkout, and the
# patch would rewrite the whole file and apply only to a checkout with LF in it.
git config core.autocrlf false
# Copies of the patches applied to this checkout, in order, so a later run can take them off before it
# moves to another REV (tools/bump_rune.py moves REV; docs/RUNE_PATCHES.md).
# In the git directory of the checkout: `vendor/rune/.git` is a file when the checkout is a git
# worktree of another clone.
APPLIED="$(git rev-parse --absolute-git-dir)/ruwel-patches"
# Whether the patches applied here differ from the ones listed now, in name, order or contents: a
# patch that changed or was renamed neither applies nor comes off as it is, so all of them come off
# and go on again.
stale() {
  [ -d "$APPLIED" ] || return 1
  n=0
  for patch in $PATCHES; do
    n=$((n + 1))
    cmp -s "$H/$patch.patch" "$APPLIED/$n-$patch.patch" || return 0
  done
  [ "$(ls "$APPLIED" | wc -l)" -eq "$n" ] || return 0
  return 1
}
# The files the applied patches created, which git doesn't track.
created() {
  for p in "$APPLIED"/*; do
    [ -f "$p" ] && git apply --summary "$p" | sed -n 's/^ create mode [0-7]* //p'
  done
  return 0
}
# What the applied patches left in the checkout, recorded after they went on: a fingerprint of the
# changes in tracked files and of the files the patches created, so a reset or a deleted file shows.
# Of Cargo.lock it takes only the added lines. Cargo removes the `source` and `checksum` lines of a
# crate that the repository's .cargo/config.toml replaces (winit, setup.sh) when it builds in the
# checkout, and that is not a change to the patches.
STATE="$APPLIED.state"
state() {
  {
    git diff HEAD --binary -- . ':(exclude)Cargo.lock'
    git diff HEAD -U0 -- Cargo.lock | grep '^+' || true
    created | while IFS= read -r f; do
      if [ -f "$f" ]; then echo "$f $(git hash-object -- "$f")"; else echo "$f missing"; fi
    done
  } | git hash-object --stdin
}
# Whether the checkout is as the patches left it.
fresh() { [ -f "$STATE" ] && [ "$(cat "$STATE")" = "$(state)" ]; }
if [ "$(git rev-parse HEAD)" != "$(git rev-parse "$REV^{commit}")" ] || stale || { [ -d "$APPLIED" ] && ! fresh; }; then
  if [ -d "$APPLIED" ] && [ -z "$(git status --porcelain --untracked-files=no)" ]; then
    # A reset of the whole checkout by hand took every patch off already, but left the files the
    # patches created, which are untracked: those go, and only those.
    created | while IFS= read -r f; do rm -f "$f"; done
    rm -rf "$APPLIED" "$STATE"
  elif [ -d "$APPLIED" ]; then
    # A copy whose patch is no longer in the files, as after a reset of the checkout by hand, is
    # skipped: only a patch that is there comes off. They come off last first, by the number each
    # copy's name starts with: in the names' text order, 10 would sort before 9.
    for p in $(ls "$APPLIED" | sort -t- -k1,1nr); do
      if git apply -R --check "$APPLIED/$p" 2>/dev/null; then
        git apply -R "$APPLIED/$p"
      elif ! git apply --check "$APPLIED/$p" 2>/dev/null; then
        echo "vendor/rune: $p is neither applied nor cleanly off. Delete vendor/rune and run ./setup.sh again." >&2
        exit 1
      fi
    done
    rm -rf "$APPLIED" "$STATE"
  elif [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "vendor/rune has changes from an earlier setup.sh, which cannot take them off. Delete vendor/rune and run ./setup.sh again." >&2
    exit 1
  fi
  # The patches are off, so what is left in Cargo.lock is Cargo's change for .cargo/config.toml,
  # which would stop the checkout of another REV. Cargo makes it again at the next build.
  git checkout -q -- Cargo.lock 2>/dev/null || true
  git checkout -q "$REV"
elif [ -d "$APPLIED" ]; then
  # Every patch listed is on, as the copies and the fingerprint say. A patch can't tell it is on by
  # itself when a later one changes the same lines of a file after it, so they decide.
  echo "Rune $REV: all patches are already applied."
  exit 0
fi
mkdir -p "$APPLIED"
i=0
for patch in $PATCHES; do
  i=$((i + 1))
  if git apply --check "$H/$patch.patch" 2>/dev/null; then
    git apply "$H/$patch.patch"
    echo "Rune $REV: applied $patch.patch."
  elif git apply -R --check "$H/$patch.patch" 2>/dev/null; then
    echo "Rune $REV: $patch.patch is already applied."
  else
    echo "Rune $REV: $patch.patch does not apply. Delete vendor/rune and run ./setup.sh again; if it still fails, the patch needs porting (docs/RUNE_PATCHES.md)." >&2
    exit 1
  fi
  cp "$H/$patch.patch" "$APPLIED/$i-$patch.patch"
done
state > "$STATE"
