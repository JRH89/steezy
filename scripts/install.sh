#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "Installing steezy from $REPO_DIR..."
cargo install --path "$REPO_DIR" --offline

mkdir -p "$HOME/.local/share/applications" "$HOME/.config"
cat > "$HOME/.local/share/applications/steezy.desktop" <<EOF
[Desktop Entry]
Version=1.0
Name=steezy
Comment=Native GPU-accelerated terminal multiplexer
Exec=$HOME/.cargo/bin/steezy
TryExec=$HOME/.cargo/bin/steezy
Icon=omarchy-terminal
Terminal=false
Type=Application
Categories=System;TerminalEmulator;
X-TerminalArgDir=--dir=
X-TerminalArgExec=-e
X-TerminalArgAppId=--app-id=
EOF

echo "steezy.desktop" > "$HOME/.config/xdg-terminals.list"
echo "Done! Launch with 'steezy' or your system terminal shortcut."
