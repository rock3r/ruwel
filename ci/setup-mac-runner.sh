#!/usr/bin/env bash
# Installs the self-hosted runner for the nightly on-screen goldens, for rock3r/ruwel only.
# Run it on the Mac, as the user who stays logged in at the desktop (not with sudo):
#
#   ./ci/setup-mac-runner.sh
#
# It needs a runner registration token: set RUNNER_TOKEN, or have the GitHub CLI (gh) logged in
# with admin rights on rock3r/ruwel so the script can ask for one. It installs the runner in
# ~/actions-runner-ruwel and a LaunchAgent that starts it in the desktop session. It does not
# touch runners of other repositories.
# Afterwards, grant Screen Recording once: see docs/CI.md.
set -euo pipefail

REPO=rock3r/ruwel
NAME=${RUNNER_NAME:-$(scutil --get LocalHostName)-ruwel-gui}
DIR=$HOME/actions-runner-ruwel
LABEL=com.ruwel.runner
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist

[[ $EUID -ne 0 ]] || { echo "Run this as the desktop user, not as root." >&2; exit 1; }
[[ $(uname -sm) == "Darwin arm64" ]] || { echo "This script is for Apple silicon Macs." >&2; exit 1; }

version=$(curl -fsSL https://api.github.com/repos/actions/runner/releases/latest \
  | sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p')
token=${RUNNER_TOKEN:-$(gh api -X POST "repos/$REPO/actions/runners/registration-token" -q .token)}

mkdir -p "$DIR"
cd "$DIR"
if [[ ! -x ./config.sh ]]; then
  curl -fsSL -o runner.tgz \
    "https://github.com/actions/runner/releases/download/v$version/actions-runner-osx-arm64-$version.tar.gz"
  tar xzf runner.tgz
  rm runner.tgz
fi
./config.sh --unattended --replace --url "https://github.com/$REPO" --token "$token" \
  --name "$NAME" --labels ruwel-gui --work _work

# The runner reads its PATH from .env. Homebrew, rustup and cargo must be on it.
cat > .env <<ENV
PATH=/opt/homebrew/bin:/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
LANG=en_US.UTF-8
ENV

mkdir -p "$HOME/Library/LaunchAgents" "$DIR/_diag"
cat > "$PLIST" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key><array><string>$DIR/run.sh</string></array>
  <key>WorkingDirectory</key><string>$DIR</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
  <key>ProcessType</key><string>Interactive</string>
  <key>StandardOutPath</key><string>$DIR/_diag/launchagent.out.log</string>
  <key>StandardErrorPath</key><string>$DIR/_diag/launchagent.err.log</string>
</dict></plist>
PLIST

launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
launchctl bootstrap "gui/$(id -u)" "$PLIST"
echo "Runner $NAME installed and started. Check it under $REPO > Settings > Actions > Runners."
echo "Next: grant Screen Recording (docs/CI.md), then start the Nightly workflow by hand once."
echo "To remove it: launchctl bootout gui/\$(id -u)/$LABEL; cd $DIR && ./config.sh remove"
