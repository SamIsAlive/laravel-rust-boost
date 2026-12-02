#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OS_NAME="$(uname -s)"
DATA_DIR="${LARAVEL_RUST_BOOST_DATA_DIR:-$HOME/.local/share/laravel-rust-boost}"
LOCAL_BIN="${LARAVEL_RUST_BOOST_BIN_DIR:-$HOME/.local/bin}"
CODEX_DIR="${CODEX_HOME:-$HOME/.codex}"
CLAUDE_DIR="${CLAUDE_HOME:-$HOME/.claude}"

echo "[install] Building laravel-rust-boost (release) on ${OS_NAME}..."
cargo build --release --manifest-path "$REPO_ROOT/Cargo.toml"

mkdir -p "$LOCAL_BIN" "$DATA_DIR"

echo "[install] Installing binary and guidelines..."
install -m 0755 "$REPO_ROOT/target/release/laravel-rust-boost" "$LOCAL_BIN/laravel-rust-boost"
rm -rf "$DATA_DIR/guidelines"
cp -R "$REPO_ROOT/guidelines" "$DATA_DIR/guidelines"

# Install the companion Boost skill into detected AI client homes without creating unused dirs.
if [ -d "$CODEX_DIR" ]; then
  mkdir -p "$CODEX_DIR/skills/laravel-rust-boost"
  install -m 0644 "$REPO_ROOT/skills/laravel-rust-boost/SKILL.md" "$CODEX_DIR/skills/laravel-rust-boost/SKILL.md"
fi
if [ -d "$CLAUDE_DIR" ]; then
  mkdir -p "$CLAUDE_DIR/skills/laravel-rust-boost"
  install -m 0644 "$REPO_ROOT/skills/laravel-rust-boost/SKILL.md" "$CLAUDE_DIR/skills/laravel-rust-boost/SKILL.md"
fi

echo "[install] Running initial sync + FTS5 index build..."
"$LOCAL_BIN/laravel-rust-boost" sync

if [ "$OS_NAME" = "Linux" ] && command -v systemctl >/dev/null 2>&1; then
  SYSTEMD_USER_DIR="$HOME/.config/systemd/user"
  mkdir -p "$SYSTEMD_USER_DIR"
  echo "[install] Installing systemd --user daemon unit..."
  install -m 0644 "$REPO_ROOT/systemd/laravel-rust-boost-daemon.service" \
    "$SYSTEMD_USER_DIR/laravel-rust-boost-daemon.service"

  export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
  if systemctl --user daemon-reload >/dev/null 2>&1; then
    systemctl --user enable --now laravel-rust-boost-daemon.service
    systemctl --user restart laravel-rust-boost-daemon.service
    echo "[install] systemd daemon status: $(systemctl --user is-active laravel-rust-boost-daemon.service)"
  else
    echo "[install] Warning: systemd --user bus unavailable; start manually with 'laravel-rust-boost daemon'."
  fi
elif [ "$OS_NAME" = "Darwin" ]; then
  LAUNCH_AGENTS="$HOME/Library/LaunchAgents"
  PLIST="$LAUNCH_AGENTS/dev.laravel-rust-boost.daemon.plist"
  mkdir -p "$LAUNCH_AGENTS" "$DATA_DIR/logs"
  cat > "$PLIST" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>dev.laravel-rust-boost.daemon</string>
  <key>ProgramArguments</key>
  <array>
    <string>$LOCAL_BIN/laravel-rust-boost</string>
    <string>daemon</string>
  </array>
  <key>EnvironmentVariables</key>
  <dict>
    <key>LARAVEL_RUST_BOOST_POLL_SECS</key>
    <string>1800</string>
  </dict>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardErrorPath</key>
  <string>$DATA_DIR/logs/daemon.err.log</string>
</dict>
</plist>
EOF
  launchctl unload "$PLIST" >/dev/null 2>&1 || true
  launchctl load -w "$PLIST"
  echo "[install] Installed and loaded macOS LaunchAgent: $PLIST"
else
  echo "[install] Unsupported init system for auto-daemon; run '$LOCAL_BIN/laravel-rust-boost daemon' manually."
fi

"$LOCAL_BIN/laravel-rust-boost" doctor
