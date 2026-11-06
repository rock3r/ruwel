#!/bin/sh
# Fetches Rune at the revision this harness was built against into vendor/rune and applies the
# on_focus_change prototype (rune-on_focus_change.patch), which the Rune port needs.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
REV=781e2b6
if [ ! -d "$H/vendor/rune/.git" ]; then
  git clone https://github.com/anomalyco/rune.git "$H/vendor/rune"
fi
# The IntelliJ Platform icons JAR that Jewel 0.42.0-263.7307.200 uses. Ruwel reads its SVGs.
ICONS_V=263.7307.200
ICONS_JAR="$H/vendor/icons/icons-$ICONS_V.jar"
if [ ! -s "$ICONS_JAR" ]; then
  mkdir -p "$H/vendor/icons"
  curl -sL --fail -o "$ICONS_JAR" \
    "https://www.jetbrains.com/intellij-repository/releases/com/jetbrains/intellij/platform/icons/$ICONS_V/icons-$ICONS_V.jar"
  echo "Fetched icons-$ICONS_V.jar."
fi
cd "$H/vendor/rune"
git fetch -q origin
git checkout -q "$REV"
if git apply --check "$H/rune-on_focus_change.patch" 2>/dev/null; then
  git apply "$H/rune-on_focus_change.patch"
  echo "Rune $REV ready, with the on_focus_change patch applied."
else
  echo "Rune $REV ready; the patch is already applied (or no longer applies)."
fi
