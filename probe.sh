#!/bin/sh
# Runs one scenario on the headless Jewel oracle and prints one line per step (#370).
# Usage: ./probe.sh <fixture> <scenario.json> [--vs-rune] [--emit FILE]. See docs/PARITY_HARNESS.md.
exec python3 "$(cd "$(dirname "$0")" && pwd)/tools/probe.py" "$@"
