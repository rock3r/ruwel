#!/bin/sh
# Makes vendor/winit for Rune at REV. setup.sh and tools/bump_rune.py run it from vendor/rune, with
# the repository root as the argument.
set -eu
H="$1"
# winit as Rune vendors it at REV (vendor/winit in Rune: crates.io's winit with Rune's own
# winit.patch), with winit-popup.patch applied on top: the Wayland popup host needs the parent
# window's xdg_surface, and the X11 host the X server time of the latest event
# (docs/POPUP_HOSTS.md, section 5). .cargo/config.toml makes every build in this repository use
# vendor/winit instead of the crates.io copy. A changed winit in Rune or a changed patch makes
# vendor/winit again.
WINIT_DIR="$H/vendor/winit"
WINIT_STAMP="$(git rev-parse "$REV:vendor/winit") $(cksum < "$H/winit-popup.patch")"
if [ "$(cat "$WINIT_DIR/.ruwel-patch" 2>/dev/null)" != "$WINIT_STAMP" ]; then
  rm -rf "$WINIT_DIR" "$WINIT_DIR.part"
  mkdir -p "$WINIT_DIR.part"
  # -m: the files take the time they are written, not their commit's. Cargo rebuilds a path
  # dependency only when a source file is newer than its last build, so with the commit's older
  # times a build of the vendor/winit before (a CI cache) would be kept.
  git archive "$REV" vendor/winit | tar x -m -C "$WINIT_DIR.part" --strip-components=2
  if ! (cd "$WINIT_DIR.part" && patch -p1 -s --no-backup-if-mismatch < "$H/winit-popup.patch"); then
    rm -rf "$WINIT_DIR.part"
    echo "winit-popup.patch does not apply to Rune's vendor/winit at $REV." >&2
    exit 1
  fi
  echo "$WINIT_STAMP" > "$WINIT_DIR.part/.ruwel-patch"
  mv "$WINIT_DIR.part" "$WINIT_DIR"
  echo "Made vendor/winit from Rune's vendor/winit and winit-popup.patch."
fi
