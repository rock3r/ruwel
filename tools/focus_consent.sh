# Sourced by run_parity.sh and capture_goldens.sh. A run that takes the OS focus never starts
# silently (issue #97): it warns first, and asks for confirmation when a person is at the terminal.
#
# focus_consent "<what>" "<how long>" returns 0 to go ahead. It goes ahead without asking when
# RUWEL_FOCUS_CONSENT=1 (./run_parity.sh --yes sets it, for the nightly run). Without a terminal and
# without that consent, it refuses.
focus_consent() {
  echo "WARNING: $1 takes the OS focus from whoever uses this desktop, several times, for $2." >&2
  echo "Windows come to the front and take the keyboard. Do not type into other apps meanwhile." >&2
  if [ "${RUWEL_FOCUS_CONSENT:-}" = 1 ]; then
    echo "Going ahead: consent given with --yes or RUWEL_FOCUS_CONSENT=1." >&2
    return 0
  fi
  if [ -t 0 ]; then
    printf 'Type "yes" to go ahead: ' >&2
    read -r answer || answer=
    if [ "$answer" = yes ]; then
      RUWEL_FOCUS_CONSENT=1; export RUWEL_FOCUS_CONSENT
      return 0
    fi
    echo "Not confirmed. Nothing ran." >&2
    return 1
  fi
  echo "No terminal to ask. Pass --yes (or set RUWEL_FOCUS_CONSENT=1) once the person at this desktop agreed. Nothing ran." >&2
  return 1
}
