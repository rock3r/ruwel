#!/usr/bin/env bash
# Prepares the desktop of GitHub's Mac runner for the on-screen goldens (docs/CI.md). It does nothing on another computer,
# because there it would change the settings and the screens of a person.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "not a runner of GitHub: nothing to prepare"; exit 0; }

# Without a trackpad macOS always shows the scrollbars. The comparison is for bars that show while something scrolls.
defaults write -g AppleShowScrollBars -string WhenScrolling
# run_parity.sh compares pictures with it.
command -v magick > /dev/null || brew install -q imagemagick

# The goldens have two pixels per point, and the runner's own screen has one.
tmp=${RUNNER_TEMP:?}
clang -fobjc-arc -framework Cocoa ci/virtual_display.m -o "$tmp/virtual_display"
nohup "$tmp/virtual_display" > "$tmp/virtual_display.log" 2>&1 &
for _ in $(seq 30); do grep -q "main 1, error 0" "$tmp/virtual_display.log" && break; sleep 1; done
cat "$tmp/virtual_display.log"
cat > "$tmp/screen.swift" <<'S'
import AppKit
print("screen capture allowed:", CGPreflightScreenCaptureAccess())
for s in NSScreen.screens { print("screen", s.frame, "scale", s.backingScaleFactor) }
exit(CGPreflightScreenCaptureAccess() && NSScreen.screens.first?.backingScaleFactor == 2 ? 0 : 1)
S
swift "$tmp/screen.swift"
