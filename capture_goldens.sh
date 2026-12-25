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
# Stability is checked fixture by fixture (issue #690). A fixture with a frame that differs between
# the runs is left out of out/jewel_screen and named in out/jewel_screen/unstable.json; the others
# stay, and the script exits 4, so tools/golden_cache.py can keep the stable fixtures. Both captures of
# each frame that differs are kept as out/unstable/<fixture>/<scene>-a.png and -b.png.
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
rm -rf "$H/out/jewel_screen_a" "$H/out/jewel_screen_b" "$H/out/unstable"; mkdir -p "$H/out/jewel_screen_a" "$H/out/jewel_screen_b"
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
unstable=
# Notes the fixture of the frame $1 as unstable, and keeps the captures of that frame.
mark() {
  case " $unstable " in *" ${1%%/*} "*) ;; *) unstable="${unstable:+$unstable }${1%%/*}" ;; esac
  mkdir -p "$H/out/unstable/${1%/*}"
  for r in a b; do
    [ ! -e "$H/out/jewel_screen_$r/$1" ] || cp "$H/out/jewel_screen_$r/$1" "$H/out/unstable/${1%.png}-$r.png"
  done
}
for f in "$H"/out/jewel_screen_a/*/*.png; do
  n=${f#"$H/out/jewel_screen_a/"}
  d=$(magick compare -metric AE "$f" "$H/out/jewel_screen_b/$n" null: 2>&1 | cut -d' ' -f1)
  if [ "$d" != "0" ]; then echo "UNSTABLE $n ($d px differ)"; mark "$n"; fi
done
# A frame that only run b wrote has nothing to compare with, so its fixture is unstable too.
for f in "$H"/out/jewel_screen_b/*/*.png; do
  n=${f#"$H/out/jewel_screen_b/"}
  if [ -e "$f" ] && [ ! -e "$H/out/jewel_screen_a/$n" ]; then echo "UNSTABLE $n (only in run b px differ)"; mark "$n"; fi
done
for fx in $unstable; do rm -rf "$H/out/jewel_screen_a/$fx"; done
rm -rf "$H/out/jewel_screen"; mv "$H/out/jewel_screen_a" "$H/out/jewel_screen"; rm -rf "$H/out/jewel_screen_b"
if [ -n "$unstable" ]; then
  printf '[%s]\n' "$(printf '"%s",' $unstable | sed 's/,$//')" > "$H/out/jewel_screen/unstable.json"
  echo "goldens unstable: $unstable; the other fixtures are stable"
  if [ "${ORACLE_FOCUS_TESTS:-}" = 1 ]; then
    echo "Run a took no OS focus and run b changed the real focus. A frame that differs is either unstable, or it" \
      "depends on the real window activation, which the run without focus does not reproduce (issue #97)."
  fi
  exit 4
fi
echo "goldens stable: $(ls "$H"/out/jewel_screen/*/*.png | wc -l | tr -d ' ') frames identical across two runs${ORACLE_ONLY:+ (partial capture: $ORACLE_ONLY)}"
