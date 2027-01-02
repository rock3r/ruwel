#!/bin/sh
# Fetches Rune at the revision this harness was built against into vendor/rune, and applies the patches
# that Ruwel needs, in the order of PATCHES below. docs/RUNE_PATCHES.md says what each one does and why
# it stays.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
REV=8e002245
# The patches applied on top of REV, in order: each is <name>.patch in the repository root.
PATCHES="rune-pixel-centring rune-underline rune-line-trim rune-popup-surface rune-popup-api rune-popup-macos rune-popup-windows rune-popup-x11 rune-popup-wayland rune-popup-probe rune-skia-pens rune-line-boxes rune-compose-caret rune-whole-pixel-widths rune-popup-headless rune-popup-outside-click rune-text-baselines rune-popup-images rune-popup-corners rune-strike rune-input-requests"
if [ ! -e "$H/vendor/rune/.git" ]; then
  # With CRLF conversion (Git for Windows turns it on by default) the checkout would differ from
  # Rune's own files, and tools/apply_rune_patches.sh would refuse it.
  git clone -c core.autocrlf=false https://github.com/anomalyco/rune.git "$H/vendor/rune"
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
# Jewel, as jewel-oracle/jewel.properties names it (the only place that does). Ruwel embeds the
# checkbox and radio SVGs listed in rune-intui/jewel-icons.txt and the Inter and JetBrains Mono fonts
# from the Int UI standalone JAR, and generates its icon keys from the AllIconsKeys.java in the
# jewel-ui sources JAR. Both JARs go to vendor/jewel. In source mode they come from the same build of
# the same commit that the oracle runs on; in Maven mode, from Maven Central (docs/PROVENANCE.md).
jewel_prop() { sed -n "s/^$1=//p" "$H/jewel-oracle/jewel.properties" | tail -n 1; }
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then S=$(sha256sum "$1"); else S=$(shasum -a 256 "$1"); fi
  echo "${S%% *}"
}
JEWEL_V=$(jewel_prop jewel.version)
JEWEL_COMMIT=$(jewel_prop jewel.source.commit)
JEWEL_REPO=$(jewel_prop jewel.source.repo)
JEWEL_DIR="$H/vendor/jewel"
JEWEL_JAR="$JEWEL_DIR/jewel-int-ui-standalone.jar"
JEWEL_UI_SOURCES="$JEWEL_DIR/jewel-ui-sources.jar"
# What vendor/jewel was made from: "<version> <commit>", or "<version> maven".
JEWEL_STAMP="$JEWEL_V ${JEWEL_COMMIT:-maven}"
if [ -z "$JEWEL_V" ]; then
  echo "No jewel.version in jewel-oracle/jewel.properties." >&2
  exit 1
fi
if [ -n "$JEWEL_COMMIT" ]; then
  # A sparse, blob-less fetch of only the paths Jewel's Gradle build reads, at the pinned commit, into
  # a cache outside the repository: RUWEL_JEWEL_SRC (default ~/.cache/ruwel-jewel)/<commit>.
  # jewel-oracle/settings.gradle.kts finds the same directory. Files at the root of the repository,
  # such as build.txt, come with any sparse checkout.
  JEWEL_SRC="${RUWEL_JEWEL_SRC:-$HOME/.cache/ruwel-jewel}/$JEWEL_COMMIT"
  JEWEL_PATHS="platform/jewel platform/bazel-runfiles platform/icons-api platform/icons-impl plugins/devkit/intellij.devkit.compose platform/platform-resources/src/themes"
  if [ "$(git -C "$JEWEL_SRC" rev-parse HEAD 2>/dev/null)" != "$JEWEL_COMMIT" ]; then
    rm -rf "$JEWEL_SRC" "$JEWEL_SRC.part"
    mkdir -p "$JEWEL_SRC.part"
    git -C "$JEWEL_SRC.part" init -q
    # Three of the paths are too long for Git for Windows without this.
    git -C "$JEWEL_SRC.part" config core.longpaths true
    git -C "$JEWEL_SRC.part" remote add origin "$JEWEL_REPO"
    git -C "$JEWEL_SRC.part" sparse-checkout set $JEWEL_PATHS
    git -C "$JEWEL_SRC.part" fetch -q --depth 1 --filter=blob:none origin "$JEWEL_COMMIT"
    git -C "$JEWEL_SRC.part" checkout -q FETCH_HEAD
    mv "$JEWEL_SRC.part" "$JEWEL_SRC"
    echo "Fetched Jewel sources at $JEWEL_COMMIT."
  fi
  HEAD_COMMIT=$(git -C "$JEWEL_SRC" rev-parse HEAD)
  if [ "$HEAD_COMMIT" != "$JEWEL_COMMIT" ]; then
    echo "$JEWEL_SRC is at $HEAD_COMMIT, expected $JEWEL_COMMIT." >&2
    exit 1
  fi
  # The checkout must hold exactly the pinned sources: an edit there would change the oracle unseen.
  if [ -n "$(git -C "$JEWEL_SRC" status --porcelain --untracked-files=no)" ]; then
    echo "$JEWEL_SRC has local changes. Remove the directory and run ./setup.sh again." >&2
    git -C "$JEWEL_SRC" status --short --untracked-files=no >&2
    exit 1
  fi
  SRC_V=$(sed -n 's/^jewel\.release\.version=//p' "$JEWEL_SRC/platform/jewel/gradle.properties")
  if [ "$SRC_V" != "$JEWEL_V" ]; then
    echo "Jewel at $JEWEL_COMMIT is version $SRC_V, but jewel-oracle/jewel.properties says $JEWEL_V." >&2
    exit 1
  fi
  if [ ! -s "$JEWEL_JAR" ] || [ ! -s "$JEWEL_UI_SOURCES" ] || [ "$(cat "$JEWEL_DIR/version" 2>/dev/null)" != "$JEWEL_STAMP" ]; then
    # Jewel's build has no publishing tasks. The init script adds a sources JAR to each module.
    # -PuseCurrentVersion gives the JARs jewel.release.version instead of 1.0.0-SNAPSHOT.
    (cd "$JEWEL_SRC/platform/jewel" && ./gradlew --no-daemon -q --console=plain \
      --init-script "$H/jewel-oracle/jewel-sources-jar.init.gradle.kts" -PuseCurrentVersion \
      :int-ui:int-ui-standalone:jar :ui:sourcesJar)
    mkdir -p "$JEWEL_DIR"
    cp "$JEWEL_SRC/platform/jewel/int-ui/int-ui-standalone/build/libs/int-ui-standalone-$JEWEL_V.jar" "$JEWEL_JAR"
    cp "$JEWEL_SRC/platform/jewel/ui/build/libs/ui-$JEWEL_V-sources.jar" "$JEWEL_UI_SOURCES"
    echo "$JEWEL_STAMP" > "$JEWEL_DIR/version"
    rm -f "$JEWEL_DIR/ui-sources.version"
    echo "Built Jewel $JEWEL_V at $JEWEL_COMMIT into vendor/jewel."
  fi
elif [ ! -s "$JEWEL_JAR" ] || [ ! -s "$JEWEL_UI_SOURCES" ] || [ "$(cat "$JEWEL_DIR/version" 2>/dev/null)" != "$JEWEL_STAMP" ]; then
  mkdir -p "$JEWEL_DIR"
  # Each JAR is checked against its sha256 in jewel.properties: a new version fails here until the
  # checksums are updated with it.
  for PART in "int-ui-standalone jewel-int-ui-standalone/$JEWEL_V/jewel-int-ui-standalone-$JEWEL_V.jar $JEWEL_JAR" \
              "ui-sources jewel-ui/$JEWEL_V/jewel-ui-$JEWEL_V-sources.jar $JEWEL_UI_SOURCES"; do
    set -- $PART
    WANT=$(jewel_prop "jewel.maven.sha256.$1")
    curl -sL --fail -o "$3.part" "https://repo1.maven.org/maven2/org/jetbrains/jewel/$2"
    SUM=$(sha256_of "$3.part")
    if [ "$SUM" != "$WANT" ]; then
      rm -f "$3.part"
      echo "${2##*/} has sha256 $SUM, expected '$WANT' (jewel.maven.sha256.$1 in jewel-oracle/jewel.properties)." >&2
      exit 1
    fi
    mv "$3.part" "$3"
  done
  echo "$JEWEL_STAMP" > "$JEWEL_DIR/version"
  rm -f "$JEWEL_DIR/ui-sources.version"
  echo "Fetched Jewel $JEWEL_V from Maven Central into vendor/jewel."
fi
cd "$H/vendor/rune"
git fetch -q origin
# The patches go on through tools/apply_rune_patches.sh, which tools/test_apply_rune_patches.py tests.
REV="$REV" PATCHES="$PATCHES" sh "$H/tools/apply_rune_patches.sh" "$H"
