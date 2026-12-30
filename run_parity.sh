#!/bin/sh
# Regenerates both sides and compares them; exits non-zero on any failed check.
# Usage: ./run_parity.sh [--skip-jewel] [--focus-tests] [--interfere] [--yes] [--headless] [--fresh]
# --skip-jewel reuses out/jewel (oracle run and styling dump) and out/jewel_screen. It prints their
# provenance and fails if the oracle sources or scenarios changed since the runs that made them
# (tools/provenance.py check).
# By default the run takes no OS focus: the on-screen oracle is an accessory app whose windows never
# become active (jewel-oracle ring/FocusMode.kt). The run watches the frontmost app from start to end
# (tools/front_app.py) and fails if an app of the run came to the front (issue #97).
# --focus-tests also runs what changes the real OS focus: the on-screen focus tests
# (WindowFocusDriverTest) and a second golden capture with real focus changes, which must give the
# same pixels as the capture without focus. If the focus tests fail, both captures take
# no focus, the comparison still runs, and the run fails at the end. It warns first and asks for confirmation; --yes (or
# RUWEL_FOCUS_CONSENT=1) skips the question, for the nightly run. Ask the person at the desktop first.
# --interfere implies --focus-tests. During the capture with real focus it brings small intruder
# windows of a separate app (jewel-oracle ring/Intruder.kt) to the front, at random times and around
# every snap of a scenario with a window step, as a person switching apps would. The goldens must not
# change (issue #88).
# --headless compares Rune with the headless oracle only: no on-screen capture, out/jewel_screen is a
# copy of out/jewel, and its provenance says so ("kind": "headless"). It is not the gate: the log
# opens with "headless run, not a gate". tools/bump_rune.py uses it to compare runs before and after a
# Rune update (#145).
# The on-screen goldens come from a cache (tools/golden_cache.py, issue #190). Each fixture has a key:
# a hash of the Jewel versions, the shared capture code (what the on-screen oracle reaches, from
# `gradlew captureInputs`, issue #226), the fixture's oracle source and scenarios,
# its headless trees and steps, and the machine (OS, display scale, screen colour profile, render
# API, from `gradlew machineProbe`, which opens no window). A fixture whose key is in the cache takes
# its goldens from there. Only the others are captured on screen, twice as before, and then stored.
# A change to Ruwel alone captures nothing. The log, out/report.json ("goldens") and
# out/jewel_screen/provenance.json say for each fixture whether its goldens came from the cache or
# a capture, with the key.
# --fresh ignores the cache: it captures every fixture, and fails when a capture differs from the
# cache entry with the same key, naming the fixture and the frame. --focus-tests implies it. The
# nightly run uses it.
set -eu
skip_jewel=0
focus_tests=0
headless=0
fresh=
for a in "$@"; do
  case "$a" in
    --skip-jewel) skip_jewel=1 ;;
    --focus-tests) focus_tests=1 ;;
    --interfere) focus_tests=1; ORACLE_INTERFERE=1; export ORACLE_INTERFERE ;;
    --yes) RUWEL_FOCUS_CONSENT=1; export RUWEL_FOCUS_CONSENT ;;
    --headless) headless=1 ;;
    --fresh) fresh=1 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done
H=$(cd "$(dirname "$0")" && pwd)
if [ $headless -eq 1 ] && { [ $focus_tests -eq 1 ] || [ $skip_jewel -eq 1 ] || [ -n "$fresh" ]; }; then
  echo "--headless runs the headless oracle only; it does not combine with --skip-jewel, --focus-tests, --interfere or --fresh." >&2; exit 2
fi
if [ $skip_jewel -eq 1 ] && [ -n "$fresh" ]; then
  echo "--fresh captures the goldens again, which --skip-jewel skips." >&2; exit 2
fi
# The focus tests check the capture itself, so they capture every fixture.
[ $focus_tests -eq 0 ] || fresh=1
golden_drift=0
focus_failed=0
[ $headless -eq 0 ] || echo "headless run, not a gate"
if [ $focus_tests -eq 1 ]; then
  if [ $skip_jewel -eq 1 ]; then
    echo "--focus-tests and --interfere run the Jewel oracle, which --skip-jewel skips." >&2; exit 2
  fi
  . "$H/tools/focus_consent.sh"
  focus_consent "./run_parity.sh --focus-tests" "a few minutes (the focus tests and one golden capture)" || exit 1
  ORACLE_FOCUS_TESTS=1; export ORACLE_FOCUS_TESTS
fi
mkdir -p "$H/out/jewel" "$H/out/rune"
# The frontmost app, sampled for the whole run. A default run fails if an app of the run came to the
# front; with --focus-tests the log is only reported.
rm -f "$H/out/front_app.jsonl"
python3 "$H/tools/front_app.py" watch --log "$H/out/front_app.jsonl" --repo "$H" --harness-pid $$ &
front_watch=$!
# Wait for the first sample, so the log always holds the front app at the start.
i=0
while [ ! -s "$H/out/front_app.jsonl" ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i + 1)); done
finish() {
  s=$?
  kill "$front_watch" 2>/dev/null || true
  wait "$front_watch" 2>/dev/null || true
  if [ $focus_tests -eq 1 ]; then
    python3 "$H/tools/front_app.py" check --log "$H/out/front_app.jsonl" --report-only || true
    if [ $focus_failed -eq 1 ]; then
      echo "FOCUS TESTS FAILED: the on-screen focus tests failed (Gradle's output above), so no golden was captured with real focus changes."
      [ $s -ne 0 ] || s=1
    fi
  elif ! python3 "$H/tools/front_app.py" check --log "$H/out/front_app.jsonl"; then
    [ $s -ne 0 ] || s=1
  fi
  exit $s
}
trap finish EXIT
trap 'exit 130' INT TERM
# Gradle needs a JDK to start (the oracle itself runs on a provisioned JDK 25 toolchain).
if [ -z "${JAVA_HOME:-}" ]; then
  JAVA_HOME=$(ls -d "$HOME"/.gradle/jdks/*/jdk-*/Contents/Home 2>/dev/null | head -1); export JAVA_HOME
fi
if [ $skip_jewel -eq 1 ]; then
  stale=0
  for r in jewel/provenance.json jewel/styling.provenance.json; do
    python3 "$H/tools/provenance.py" check "$H/out/$r" || stale=1
  done
  # The goldens must be on-screen captures, not headless frames a --headless run copied there.
  python3 "$H/tools/provenance.py" check "$H/out/jewel_screen/provenance.json" --kind on_screen || stale=1
  [ $stale -eq 0 ] || exit 1
else
  # Each oracle run also writes provenance.json next to its outputs. It opens no window.
  (cd "$H/jewel-oracle" && ./gradlew -q run --args="$H/out/jewel $H/scenarios")
  # Jewel's styling values, which the comparator checks Ruwel's theme tokens against.
  (cd "$H/jewel-oracle" && ./gradlew -q dumpStyling -PoutDir="$H/out/jewel")
  if [ $focus_tests -eq 1 ]; then
    # On-screen tests of the oracle's window activation (WindowFocusDriverTest, issue #88).
    # The comparison does not depend on them. If they fail, a capture with real focus changes would
    # fail too, so both captures take no focus, and the run fails at the end.
    (cd "$H/jewel-oracle" && ./gradlew -q onScreenTest -PfocusTests=yes) || { focus_failed=1; unset ORACLE_FOCUS_TESTS ORACLE_INTERFERE; }
  fi
  if [ $headless -eq 1 ]; then
    # No on-screen capture: the headless oracle's frames stand in for the goldens, and its
    # provenance ("kind": "headless") goes with them.
    rm -rf "$H/out/jewel_screen"
    cp -R "$H/out/jewel" "$H/out/jewel_screen"
  else
    # Goldens for real-input frames: real Jewel windows on screen (opens brief always-on-top windows,
    # which take no focus unless --focus-tests), for the fixtures that the cache does not hold.
    (cd "$H/jewel-oracle" && ./gradlew -q machineProbe -PprobeOut="$H/out/machine.json")
    # What the on-screen capture runs, for the shared part of the keys. If this fails, the keys fall
    # back to every shared oracle input, which is safe but captures more.
    rm -f "$H/out/capture_inputs.json"
    (cd "$H/jewel-oracle" && ./gradlew -q captureInputs -PcaptureInputsOut="$H/out/capture_inputs.json") ||
      echo "captureInputs failed: the golden cache keys fall back to every shared oracle input"
    if python3 "$H/tools/golden_cache.py" run --out "$H/out" --machine "$H/out/machine.json" \
         --capture "$H/capture_goldens.sh" ${fresh:+--fresh}; then :
    else
      s=$?
      # 3: a fresh capture differs from the cache. The goldens are complete, so compare, then fail.
      [ $s -eq 3 ] || exit 1
      golden_drift=1
    fi
  fi
fi
cd "$H/rune-intui"
# Clippy first: it also rejects direct calls to Rune's memo (clippy.toml, docs/memo.md).
cargo clippy -q --all-targets -- -D warnings
cargo build -q
# cargo honours CARGO_TARGET_DIR (the shared target directory), so the binary is there.
B="${CARGO_TARGET_DIR:-target}/debug/rune-intui"
# Rune's debug warnings from every run below go to one log, which is checked at the end
# (ruwel::perf_warn). The canary is a warning caused on purpose: without it, the check fails,
# because warnings exist only in debug builds.
PW="$H/out/rune/perf_warn.log"
unset RUNE_PERF_WARN
: > "$PW"
"$B" --perf-warn-canary 2>>"$PW"
for fx in $("$B" --list-fixtures); do
  O="$H/out/rune/$fx"
  mkdir -p "$O/scripts"
  # Forced-state scenes: checks the colour resolver in isolation.
  for s in $("$B" --fixture "$fx" --list-scenes); do
    "$B" --fixture "$fx" --snap "$O/$s.png" --scene "$s" --scale 2 --theme light >/dev/null 2>>"$PW"
  done
  "$B" --fixture "$fx" --tree "$O/normal.tree.json" --scene normal >/dev/null 2>>"$PW"
  # Shared scenarios: real input through Rune's headless script runner, one snap per marked step.
  for f in "$H/scenarios/$fx"/*.json; do
    [ -e "$f" ] || continue
    n=$(basename "$f" .json)
    snaps=$(python3 "$H/scenarios/to_rune_script.py" "$f" "$O/scripts/$n.json")
    for s in $snaps; do
      # The tree of the same frame: the comparator judges the snap's controls at its bounds (#214).
      "$B" --fixture "$fx" --script "$O/scripts/$n.json" --snap "$O/$s.png" --tree "$O/$s.tree.json" --at "mark:$s" --scale 2 --theme light >/dev/null 2>>"$PW"
    done
  done
done
python3 "$H/tools/provenance.py" rune --out "$H/out/rune/provenance.json" --bin "$B" --scale 2
# Per-step observations through Rune's Runtime (pointer hit-testing, Tab traversal, key routing).
cargo test -q
[ $headless -eq 0 ] || echo "headless run, not a gate" > "$H/out/parity.log"
# The comparator goes over millions of pixels, so its own package is built with optimisation here (3 minutes
# in place of 28; level 1 does not inline its loops). The tests above keep the plain build, which compiles faster.
compare() { cargo run -q --config 'profile.dev.package.ruwel-parity.opt-level=2' --bin parity; }
if [ $headless -eq 1 ]; then
  if compare >> "$H/out/parity.log"; then status=0; else status=$?; fi
elif compare > "$H/out/parity.log"; then status=0; else status=$?; fi
tail -1 "$H/out/parity.log"
# Ring-edge gate: the focused OK ring, in the on-screen golden and in Rune, must match the reference
# geometry. The 2% chrome budget alone could hide a 24-pixel corner defect.
if ! python3 "$H/tools/ring_ideal.py" --gate "$H/out/jewel_screen/buttons/real_ok_down.png" "$H/out/rune/buttons/real_ok_down.png" \
     "$H/out/jewel_screen/buttons/ok_pressed.png" "$H/out/rune/buttons/ok_pressed.png"; then status=1; fi
# Fails on a deterministic Rune warning that is not known, or a missing canary; reports the others.
if ! "$B" --check-perf-warnings "$PW"; then status=1; fi
if [ $golden_drift -eq 1 ]; then
  echo "GOLDEN DRIFT: a fresh capture differs from the cached goldens with the same key (lines starting GOLDEN DRIFT above)."
  status=1
fi
exit $status
