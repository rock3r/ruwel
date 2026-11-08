#!/bin/sh
# Regenerates both sides and compares them; exits non-zero on any failed check.
# Usage: ./run_parity.sh [--skip-jewel] [--interfere]
# --skip-jewel reuses out/jewel (oracle run and styling dump) and out/jewel_screen. It prints their
# provenance and fails if the oracle sources or scenarios changed since the runs that made them
# (tools/provenance.py check).
# --interfere brings small intruder windows of a separate app (jewel-oracle ring/Intruder.kt) to the
# front during the golden capture, at random times and around every snap of a scenario with a
# window step, as a person switching apps would. The goldens must not change (issue #88).
set -eu
skip_jewel=0
for a in "$@"; do
  case "$a" in
    --skip-jewel) skip_jewel=1 ;;
    --interfere) ORACLE_INTERFERE=1; export ORACLE_INTERFERE ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done
H=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$H/out/jewel" "$H/out/rune"
# Gradle needs a JDK to start (the oracle itself runs on a provisioned JDK 25 toolchain).
if [ -z "${JAVA_HOME:-}" ]; then
  JAVA_HOME=$(ls -d "$HOME"/.gradle/jdks/*/jdk-*/Contents/Home 2>/dev/null | head -1); export JAVA_HOME
fi
if [ $skip_jewel -eq 1 ]; then
  stale=0
  for r in jewel/provenance.json jewel/styling.provenance.json jewel_screen/provenance.json; do
    python3 "$H/tools/provenance.py" check "$H/out/$r" || stale=1
  done
  [ $stale -eq 0 ] || exit 1
else
  # Each oracle run also writes provenance.json next to its outputs.
  (cd "$H/jewel-oracle" && ./gradlew -q run --args="$H/out/jewel $H/scenarios")
  # Jewel's styling values, which the comparator checks Ruwel's theme tokens against.
  (cd "$H/jewel-oracle" && ./gradlew -q dumpStyling -PoutDir="$H/out/jewel")
  # On-screen tests of the oracle's window activation (WindowFocusDriverTest, issue #88).
  (cd "$H/jewel-oracle" && ./gradlew -q onScreenTest)
  # Goldens for real-input frames: real Jewel windows on screen (opens brief always-on-top windows).
  "$H/capture_goldens.sh"
fi
cd "$H/rune-intui"
cargo build -q
B=target/debug/rune-intui
for fx in $($B --list-fixtures); do
  O="$H/out/rune/$fx"
  mkdir -p "$O/scripts"
  # Forced-state scenes: checks the colour resolver in isolation.
  for s in $($B --fixture "$fx" --list-scenes); do
    $B --fixture "$fx" --snap "$O/$s.png" --scene "$s" --scale 2 --theme light >/dev/null 2>&1
  done
  $B --fixture "$fx" --tree "$O/normal.tree.json" --scene normal >/dev/null 2>&1
  # Shared scenarios: real input through Rune's headless script runner, one snap per marked step.
  for f in "$H/scenarios/$fx"/*.json; do
    [ -e "$f" ] || continue
    n=$(basename "$f" .json)
    snaps=$(python3 "$H/scenarios/to_rune_script.py" "$f" "$O/scripts/$n.json")
    for s in $snaps; do
      $B --fixture "$fx" --script "$O/scripts/$n.json" --snap "$O/$s.png" --at "mark:$s" --scale 2 --theme light >/dev/null 2>&1
    done
  done
done
python3 "$H/tools/provenance.py" rune --out "$H/out/rune/provenance.json" --bin "$B" --scale 2
# Per-step observations through Rune's Runtime (pointer hit-testing, Tab traversal, key routing).
cargo test -q
if cargo run -q --bin parity > "$H/out/parity.log"; then status=0; else status=$?; fi
tail -1 "$H/out/parity.log"
# Ring-edge gate: the focused OK ring, in the on-screen golden and in Rune, must match the reference
# geometry. The 2% chrome budget alone could hide a 24-pixel corner defect.
if ! python3 "$H/tools/ring_ideal.py" --gate "$H/out/jewel_screen/buttons/real_ok_down.png" "$H/out/rune/buttons/real_ok_down.png" \
     "$H/out/jewel_screen/buttons/ok_pressed.png" "$H/out/rune/buttons/ok_pressed.png"; then status=1; fi
exit $status
