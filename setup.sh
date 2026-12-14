#!/bin/sh
# Fetches Rune at the revision this harness was built against into vendor/rune and applies the
# patches the Rune port needs: first Rune's own windows-sys 0.61 fix from upstream commit f0c37a20
# (rune-windows-sys-061.patch, #579), then the on_focus_change prototype, with hover, focus, window focus and
# pointer move handlers that add up (rune-on_focus_change.patch, #488, #561),
# centring rounded to device pixels as in Compose (rune-pixel-centring.patch, #139), scrolled-out
# children kept in the accessibility tree (rune-scroll-a11y.patch, #255), Ruwel's input requests
# (rune-ruwel-input.patch: a text field's press sent to its drag handler as well, #285; an empty
# field focused on the release, #292; a press observed without being taken, #234; keys for a
# popup while another element keeps the focus, #225), laid-out
# text and clip axes on ElementInfo (rune-element-info.patch, #289), elements set in a text's
# lines (rune-inline-box.patch: El::inline, as Compose's InlineTextContent, #349), and the leading
# of a text's first and last lines trimmed as Compose does (rune-line-trim.patch: El::trim_lines,
# anomalyco/rune#107), and the native popups prototype (#387): drawing a subtree on a second
# surface (rune-popup-surface.patch), the shared popup API with placement, input routing and
# reports (rune-popup-api.patch), one host per platform (rune-popup-macos.patch,
# rune-popup-windows.patch, rune-popup-x11.patch, rune-popup-wayland.patch) and what
# popup_host_probe measures (rune-popup-probe.patch). docs/POPUP_HOSTS.md says which Rune files
# each popup patch owns. Then a read-only text field that keeps its focus and selection
# (rune-read-only-input.patch: El::input_read_only, #444). Last, a headless run that stands in for
# a native popup host and writes each popup as a frame of its own (rune-popup-headless.patch,
# #389: --popup-screen), and the release observer and PopupInput::AfterClick with which Ruwel's
# popups close after a click outside them, as Jewel's native popups (rune-popup-outside-click.patch).
# After them, El::keeps_motion: a subtree whose layout keeps its motion in a commit that a Ruwel
# handler made instant, so an app's reveal animates (rune-keeps-motion.patch, #443). Last,
# El::keeps_enabled: a subtree that an ancestor's aria_disabled doesn't disable, as a disabled
# search field's clear button (rune-keeps-enabled.patch, #669). After that, wasm32 video/audio
# playback, SurfaceRenderer GPU uploads and thumbnails via HTMLVideoElement (rune-web-video.patch),
# and multi-frame animated GIF/WebP/APNG/AVIF decoding on wasm32 via WebCodecs ImageDecoder with
# reduced-motion frame-0 freezing (rune-web-animated-images.patch),
# and Linux runtime-dlopen GStreamer 1.x video/audio playback and thumbnails
# (rune-linux-video.patch). Then ImageCache::load_transformed: an app's function changes a decoded
# image's pixels before Rune builds the mips, for Coil's Transformation (rune-image-loader.patch,
# #709). Last, the images of a popup's surface (rune-popup-images.patch, #548).
set -eu
H=$(cd "$(dirname "$0")" && pwd)
REV=4918969f
# The patches applied on top of REV, in order: each is <name>.patch in the repository root.
PATCHES="rune-on_focus_change rune-pixel-centring rune-scroll-a11y rune-ruwel-input rune-underline rune-line-trim rune-popup-surface rune-popup-api rune-popup-macos rune-popup-windows rune-popup-x11 rune-popup-wayland rune-popup-probe rune-skia-pens rune-line-boxes rune-compose-caret rune-stepped-loops rune-whole-pixel-widths rune-focus-fallback rune-popup-headless rune-popup-outside-click rune-text-baselines rune-keeps-motion rune-keeps-enabled rune-web-video rune-web-animated-images rune-linux-video rune-image-loader rune-sequence-first-draw rune-sequence-end rune-menu-foreign-tail rune-skip-dropped-decodes rune-content-scales rune-image-byte-size rune-large-png-rows rune-large-jpeg-scaled rune-popup-images"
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
