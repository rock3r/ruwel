#!/bin/sh
# Runs the Ruwel showcase with Rune's stateful hot reload. Save an edit to a function body under
# rune-intui/src/ruwel/ or rune-intui/showcase/src/ and the open window shows it in a second or two, and keeps its state.
# Any other edit rebuilds and restarts the showcase. See docs/HOT_RELOAD.md.
# Run ./setup.sh first. Arguments go to the showcase, for example: ./hot.sh --theme dark
#
# Rune's hot reload needs Dioxus CLI (dx) at exactly the version of the subsecond crate that Rune
# pins (0.7.10). This script fetches the prebuilt dx into vendor/dx and checks its SHA-256. It
# never uses a dx from PATH: on macOS, Homebrew's Deno also installs a command called dx.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
DX_V=0.7.10
DX_DIR="$H/vendor/dx"
DX="$DX_DIR/dx"

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) DX_TARGET=aarch64-apple-darwin
    DX_SHA256=342c92bc33dca60dadd725ed5e249923f049ae2e1e50b7477f4968d56695b425 ;;
  Darwin-x86_64) DX_TARGET=x86_64-apple-darwin
    DX_SHA256=e3edbba285fa23a834aa7ceb558c9d8088cb3fbdcb48fb8c619532ed4d91cab7 ;;
  Linux-aarch64 | Linux-arm64) DX_TARGET=aarch64-unknown-linux-gnu
    DX_SHA256=8f1a17d3218700ffbe15e6540d936a178b2556fc801121a31082e3ba4ab9ef55 ;;
  Linux-x86_64) DX_TARGET=x86_64-unknown-linux-gnu
    DX_SHA256=4363e4ed2a3f1eb7f4d38d2d59aed59ce43271c44c16b425e92c89a64761fbe7 ;;
  *) echo "hot.sh: no prebuilt dx $DX_V for $(uname -s) $(uname -m)." >&2; exit 1 ;;
esac

[ -d "$H/vendor/rune/.git" ] || { echo "hot.sh: run ./setup.sh first." >&2; exit 1; }

if [ ! -x "$DX" ] || [ "$(cat "$DX_DIR/version" 2>/dev/null)" != "$DX_V-$DX_TARGET" ]; then
  mkdir -p "$DX_DIR"
  TGZ="$DX_DIR/dx-$DX_TARGET.tar.gz"
  curl -sL --fail -o "$TGZ.part" \
    "https://github.com/DioxusLabs/dioxus/releases/download/v$DX_V/dx-$DX_TARGET.tar.gz"
  if command -v sha256sum >/dev/null 2>&1; then SUM=$(sha256sum "$TGZ.part"); else SUM=$(shasum -a 256 "$TGZ.part"); fi
  SUM=${SUM%% *}
  if [ "$SUM" != "$DX_SHA256" ]; then
    rm -f "$TGZ.part"
    echo "hot.sh: dx-$DX_TARGET.tar.gz $DX_V has sha256 $SUM, expected $DX_SHA256." >&2
    exit 1
  fi
  rm -f "$DX"
  tar -xzf "$TGZ.part" -C "$DX_DIR" dx
  rm -f "$TGZ.part"
  chmod +x "$DX"
  echo "$DX_V-$DX_TARGET" > "$DX_DIR/version"
  echo "Fetched dx $DX_V."
fi

# rune-dev builds a copy of the crate and its path dependencies under ~/.cache/rune-dev. The
# vendored JARs and assets/ are not Cargo dependencies, so the copy has no ../vendor or ../assets:
# name them here.
RUNE_DX="$DX"
RUWEL_ICONS_JAR="$H/vendor/icons/icons-263.7307.200.jar"
RUWEL_JEWEL_JAR="$H/vendor/jewel/jewel-int-ui-standalone.jar"
RUWEL_JEWEL_UI_SOURCES="$H/vendor/jewel/jewel-ui-sources.jar"
RUWEL_GOT_IT_IMAGE="$H/assets/got_it_image.png"
export RUNE_DX RUWEL_ICONS_JAR RUWEL_JEWEL_JAR RUWEL_JEWEL_UI_SOURCES RUWEL_GOT_IT_IMAGE

# The copy is outside the repository, so rustup does not read rust-toolchain.toml there and would take
# the machine's default Rust. Name the pinned one.
RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$H/rust-toolchain.toml")}"
export RUSTUP_TOOLCHAIN

# --local compiles and runs here. rune-dev rebuilds and relaunches after an edit outside --patch;
# tools/hot_reload.py does the same after an edit inside it that cannot patch in place.
exec python3 "$H/tools/hot_reload.py" python3 "$H/vendor/rune/scripts/rune-dev" \
  --local \
  --manifest-path "$H/rune-intui/Cargo.toml" \
  --bin showcase_hot \
  --patch 'src/ruwel/**/*.rs' \
  --patch 'showcase/src/showcase/**/*.rs' \
  -- "$@"
