#!/bin/sh
# Regenerates both sides and compares them; exits non-zero on any failed check.
# Usage: ./run_parity.sh [--skip-jewel]
set -eu
H=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$H/out/jewel" "$H/out/rune/scripts"
# Gradle needs a JDK to start (the oracle itself runs on a provisioned JDK 25 toolchain).
if [ -z "${JAVA_HOME:-}" ]; then
  JAVA_HOME=$(ls -d "$HOME"/.gradle/jdks/*/jdk-*/Contents/Home 2>/dev/null | head -1); export JAVA_HOME
fi
if [ "${1:-}" != "--skip-jewel" ]; then
  (cd "$H/jewel-oracle" && ./gradlew -q run --args="$H/out/jewel $H/scenarios")
  # Goldens for real-input frames: real Jewel windows on screen (opens brief always-on-top windows).
  "$H/capture_goldens.sh"
fi
cd "$H/rune-intui"
cargo build -q
B=target/debug/rune-intui
# Forced-state scenes: checks the colour resolver in isolation.
for s in normal ok_hovered ok_pressed cancel_hovered cancel_pressed; do
  $B --snap "$H/out/rune/$s.png" --scene "$s" --scale 2 --theme light >/dev/null 2>&1
done
$B --tree "$H/out/rune/normal.tree.json" --scene normal >/dev/null 2>&1
# Shared scenarios: real input through Rune's headless script runner, one snap per marked step.
for f in "$H"/scenarios/*.json; do
  n=$(basename "$f" .json)
  snaps=$(python3 "$H/scenarios/to_rune_script.py" "$f" "$H/out/rune/scripts/$n.json")
  for s in $snaps; do
    $B --script "$H/out/rune/scripts/$n.json" --snap "$H/out/rune/$s.png" --at "mark:$s" --scale 2 --theme light >/dev/null 2>&1
  done
done
# Per-step observations through Rune's Runtime (pointer hit-testing, Tab traversal, key routing).
cargo test -q
if cargo run -q --bin parity > "$H/out/parity.log"; then status=0; else status=$?; fi
tail -1 "$H/out/parity.log"
# Ring-edge gate: the focused OK ring, in the on-screen golden and in Rune, must match the reference
# geometry. The 2% chrome budget alone could hide a 24-pixel corner defect.
if ! python3 "$H/tools/ring_ideal.py" --gate "$H/out/jewel_screen/real_ok_down.png" "$H/out/rune/real_ok_down.png" \
     "$H/out/jewel_screen/ok_pressed.png" "$H/out/rune/ok_pressed.png"; then status=1; fi
exit $status
