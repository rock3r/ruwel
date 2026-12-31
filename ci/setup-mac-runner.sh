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
#
# It refuses a public repository. There, a pull request from a stranger can run its code on this Mac:
# use GitHub's own runners instead (docs/CI.md).
# Afterwards, grant Screen Recording once: see docs/CI.md.
set -euo pipefail

REPO=rock3r/ruwel
# Not the name of the computer: the runner's name is in the log of every run.
NAME=${RUNNER_NAME:-ruwel-gui}
DIR=$HOME/actions-runner-ruwel
LABEL=com.ruwel.runner
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist

[[ $EUID -ne 0 ]] || { echo "Run this as the desktop user, not as root." >&2; exit 1; }
[[ $(uname -sm) == "Darwin arm64" ]] || { echo "This script is for Apple silicon Macs." >&2; exit 1; }

# Without a login, GitHub answers 404 for a private repository and 200 for a public one. Any other
# answer proves nothing, so it stops too.
status=$(curl -s -o /dev/null -w '%{http_code}' "https://api.github.com/repos/$REPO" || true)
case "$status" in
  404) ;;
  200) echo "$REPO is public: a pull request could run its code on this Mac. Use GitHub's runners (docs/CI.md)." >&2; exit 1 ;;
  *) echo "Cannot tell whether $REPO is private (GitHub answered $status). Try again later." >&2; exit 1 ;;
esac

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
echo "Next: set the repository variable (gh variable set MACOS_RUNNER -R $REPO -b ruwel-gui)."
echo "Then grant Screen Recording (docs/CI.md), and start the Nightly workflow by hand once."
echo "To remove it: launchctl bootout gui/\$(id -u)/$LABEL; cd $DIR && ./config.sh remove"
