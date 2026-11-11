#!/bin/sh
# Captures on-screen Jewel goldens twice and accepts them only if both runs agree pixel for pixel.
# By default both runs take no OS focus (jewel-oracle ring/FocusMode.kt, issue #97).
# With ORACLE_FOCUS_TESTS=1 (./run_parity.sh --focus-tests), run b changes the real OS focus, so the
# goldens must be the same with and without real focus changes. It asks for confirmation first
# (tools/focus_consent.sh) unless RUWEL_FOCUS_CONSENT=1.
# With ORACLE_INTERFERE=1 (./run_parity.sh --interfere, which implies --focus-tests), intruder apps
# come to the front during run b (OnScreenOracle.kt, Interference).
# With ORACLE_ONLY=<fixture,...> (./run_parity.sh --only), both runs capture only those fixtures, and
# out/jewel_screen then holds only them. Its provenance.json lists them.
set -eu
H=$(cd "$(dirname "$0")" && pwd)
[ -n "${JAVA_HOME:-}" ] || { JAVA_HOME=$(ls -d "$HOME"/.gradle/jdks/*/jdk-*/Contents/Home | head -1); export JAVA_HOME; }
if [ -n "${ORACLE_INTERFERE:-}" ] && [ "${ORACLE_FOCUS_TESTS:-}" != 1 ]; then
  echo "ORACLE_INTERFERE=1 needs ORACLE_FOCUS_TESTS=1: interference changes the OS focus." >&2; exit 2
fi
if [ "${ORACLE_FOCUS_TESTS:-}" = 1 ]; then
  . "$H/tools/focus_consent.sh"
  focus_consent "The golden capture with real focus changes" "a minute or two" || exit 1
fi
rm -rf "$H/out/jewel_screen_a" "$H/out/jewel_screen_b"; mkdir -p "$H/out/jewel_screen_a" "$H/out/jewel_screen_b"
for run in a b; do
  focus=; interfere=; consent=
  if [ $run = b ] && [ "${ORACLE_FOCUS_TESTS:-}" = 1 ]; then
    focus=real; interfere=${ORACLE_INTERFERE:+true}; consent=yes
  fi
  echo "golden capture $run: ${focus:-no} OS focus${interfere:+, with intruder apps}"
  (cd "$H/jewel-oracle" && ./gradlew -q onScreenOracle "-PoracleArgs=$H/out/jewel_screen_$run $H/scenarios $H/out/jewel" \
    ${focus:+"-PoracleFocus=$focus"} ${consent:+"-PfocusTests=$consent"} "-PoracleInterfere=$interfere" \
    ${ORACLE_ONLY:+"-PoracleOnly=$ORACLE_ONLY"} > "$H/out/capture_$run.log" 2>&1) || {
    echo "golden capture failed (run $run); see out/capture_$run.log"; grep -h "bad golden" "$H/out/capture_$run.log" || true; exit 1; }
done
unstable=0
for f in "$H"/out/jewel_screen_a/*/*.png; do
  n=${f#"$H/out/jewel_screen_a/"}
  d=$(magick compare -metric AE "$f" "$H/out/jewel_screen_b/$n" null: 2>&1 | cut -d' ' -f1)
  if [ "$d" != "0" ]; then echo "UNSTABLE $n ($d px differ)"; unstable=1; fi
done
if [ $unstable -ne 0 ]; then
  if [ "${ORACLE_FOCUS_TESTS:-}" = 1 ]; then
    echo "Run a took no OS focus and run b changed the real focus. A frame that differs is either unstable, or it" \
      "depends on the real window activation, which the run without focus does not reproduce (issue #97)."
  fi
  exit 1
fi
rm -rf "$H/out/jewel_screen"; mv "$H/out/jewel_screen_a" "$H/out/jewel_screen"; rm -rf "$H/out/jewel_screen_b"
echo "goldens stable: $(ls "$H"/out/jewel_screen/*/*.png | wc -l | tr -d ' ') frames identical across two runs${ORACLE_ONLY:+ (partial capture: $ORACLE_ONLY)}"
