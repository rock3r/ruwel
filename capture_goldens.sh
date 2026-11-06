#!/bin/sh
# Captures on-screen Jewel goldens twice and accepts them only if both runs agree pixel for pixel.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
[ -n "${JAVA_HOME:-}" ] || { JAVA_HOME=$(ls -d "$HOME"/.gradle/jdks/*/jdk-*/Contents/Home | head -1); export JAVA_HOME; }
rm -rf "$H/out/jewel_screen_a" "$H/out/jewel_screen_b"; mkdir -p "$H/out/jewel_screen_a" "$H/out/jewel_screen_b"
for run in a b; do
  (cd "$H/jewel-oracle" && ./gradlew -q onScreenOracle "-PoracleArgs=$H/out/jewel_screen_$run $H/scenarios $H/out/jewel/normal.tree.json" > "$H/out/capture_$run.log" 2>&1) || {
    echo "golden capture failed (run $run); see out/capture_$run.log"; grep -h "bad golden" "$H/out/capture_$run.log" || true; exit 1; }
done
unstable=0
for f in "$H"/out/jewel_screen_a/*.png; do
  n=$(basename "$f")
  d=$(magick compare -metric AE "$f" "$H/out/jewel_screen_b/$n" null: 2>&1 | cut -d' ' -f1)
  if [ "$d" != "0" ]; then echo "UNSTABLE $n ($d px differ)"; unstable=1; fi
done
[ $unstable -eq 0 ] || exit 1
rm -rf "$H/out/jewel_screen"; mv "$H/out/jewel_screen_a" "$H/out/jewel_screen"; rm -rf "$H/out/jewel_screen_b"
echo "goldens stable: $(ls "$H"/out/jewel_screen/*.png | wc -l | tr -d ' ') frames identical across two runs"
