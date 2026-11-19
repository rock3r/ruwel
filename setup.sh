#!/bin/sh
# Fetches Rune at the revision this harness was built against into vendor/rune and applies the
# patches the Rune port needs: the on_focus_change prototype (rune-on_focus_change.patch),
# centring rounded to device pixels as in Compose (rune-pixel-centring.patch, #139), scrolled-out
# children kept in the accessibility tree (rune-scroll-a11y.patch, #255), Ruwel's input requests
# (rune-ruwel-input.patch: a text field's press sent to its drag handler as well, #285; an empty
# field focused on the release, #292; a press observed without being taken, #234; keys for a
# popup while another element keeps the focus, #225), laid-out
# text and clip axes on ElementInfo (rune-element-info.patch, #289), elements set in a text's
# lines (rune-inline-box.patch: El::inline, as Compose's InlineTextContent, #349), and the leading
# of a text's first and last lines trimmed as Compose does (rune-line-trim.patch: El::trim_lines,
# anomalyco/rune#107).
set -eu
H=$(cd "$(dirname "$0")" && pwd)
REV=ba5e7c80
# The patches applied on top of REV, in order: each is <name>.patch in the repository root.
PATCHES="rune-on_focus_change rune-pixel-centring rune-scroll-a11y rune-ruwel-input rune-element-info rune-inline-box rune-underline rune-line-trim"
if [ ! -e "$H/vendor/rune/.git" ]; then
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
# Jewel's Int UI standalone JAR, at the version the oracle depends on (read from
# jewel-oracle/build.gradle.kts, so there is one version to change). Ruwel embeds the checkbox and
# radio SVGs listed in rune-intui/jewel-icons.txt from it. JEWEL_SHA256 is the JAR at that version:
# a new version fails here until the checksum is updated with it.
JEWEL_V=$(sed -n 's/.*"org\.jetbrains\.jewel:jewel-int-ui-standalone:\([^"]*\)".*/\1/p' "$H/jewel-oracle/build.gradle.kts")
JEWEL_SHA256=90ee74d1f6ae001d8e695c4d314e839d7022c2006366253791b33071085fac97
JEWEL_DIR="$H/vendor/jewel"
JEWEL_JAR="$JEWEL_DIR/jewel-int-ui-standalone.jar"
if [ -z "$JEWEL_V" ]; then
  echo "No jewel-int-ui-standalone version in jewel-oracle/build.gradle.kts." >&2
  exit 1
fi
if [ ! -s "$JEWEL_JAR" ] || [ "$(cat "$JEWEL_DIR/version" 2>/dev/null)" != "$JEWEL_V" ]; then
  mkdir -p "$JEWEL_DIR"
  curl -sL --fail -o "$JEWEL_JAR.part" \
    "https://repo1.maven.org/maven2/org/jetbrains/jewel/jewel-int-ui-standalone/$JEWEL_V/jewel-int-ui-standalone-$JEWEL_V.jar"
  if command -v sha256sum >/dev/null 2>&1; then SUM=$(sha256sum "$JEWEL_JAR.part"); else SUM=$(shasum -a 256 "$JEWEL_JAR.part"); fi
  SUM=${SUM%% *}
  if [ "$SUM" != "$JEWEL_SHA256" ]; then
    rm -f "$JEWEL_JAR.part"
    echo "jewel-int-ui-standalone-$JEWEL_V.jar has sha256 $SUM, expected $JEWEL_SHA256." >&2
    exit 1
  fi
  mv "$JEWEL_JAR.part" "$JEWEL_JAR"
  echo "$JEWEL_V" > "$JEWEL_DIR/version"
  echo "Fetched jewel-int-ui-standalone-$JEWEL_V.jar."
fi
# The sources JAR of jewel-ui at the same version. Ruwel generates its icon keys from the
# AllIconsKeys.java in it, so they have Jewel's names and paths. JEWEL_UI_SOURCES_SHA256 is that JAR.
JEWEL_UI_SOURCES_SHA256=4f09ef05422334bb9d14c4f7d189aa6b5846e8c4097565e43d731c7189ae55c9
JEWEL_UI_SOURCES="$JEWEL_DIR/jewel-ui-sources.jar"
if [ ! -s "$JEWEL_UI_SOURCES" ] || [ "$(cat "$JEWEL_DIR/ui-sources.version" 2>/dev/null)" != "$JEWEL_V" ]; then
  mkdir -p "$JEWEL_DIR"
  curl -sL --fail -o "$JEWEL_UI_SOURCES.part" \
    "https://repo1.maven.org/maven2/org/jetbrains/jewel/jewel-ui/$JEWEL_V/jewel-ui-$JEWEL_V-sources.jar"
  if command -v sha256sum >/dev/null 2>&1; then SUM=$(sha256sum "$JEWEL_UI_SOURCES.part"); else SUM=$(shasum -a 256 "$JEWEL_UI_SOURCES.part"); fi
  SUM=${SUM%% *}
  if [ "$SUM" != "$JEWEL_UI_SOURCES_SHA256" ]; then
    rm -f "$JEWEL_UI_SOURCES.part"
    echo "jewel-ui-$JEWEL_V-sources.jar has sha256 $SUM, expected $JEWEL_UI_SOURCES_SHA256." >&2
    exit 1
  fi
  mv "$JEWEL_UI_SOURCES.part" "$JEWEL_UI_SOURCES"
  echo "$JEWEL_V" > "$JEWEL_DIR/ui-sources.version"
  echo "Fetched jewel-ui-$JEWEL_V-sources.jar."
fi
cd "$H/vendor/rune"
git fetch -q origin
# The patches go on through tools/apply_rune_patches.sh, which tools/test_apply_rune_patches.py tests.
REV="$REV" PATCHES="$PATCHES" sh "$H/tools/apply_rune_patches.sh" "$H"
