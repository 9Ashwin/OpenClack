#!/bin/sh
# Sync Casks/openclack.rb in 9Ashwin/homebrew-tap to a specific release version & DMG SHA-256.
# Usage:
#   sh tools/update-homebrew-cask.sh <version> <sha256> [tap-repo-dir]
set -eu

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <version> <sha256> [tap-repo-dir]" >&2
  exit 1
fi

VERSION="${1#v}"
SHA256="$2"
TAP_DIR="${3:-}"

render_cask() {
  cat <<EOF
cask "openclack" do
  version "${VERSION}"
  sha256 "${SHA256}"

  url "https://github.com/9Ashwin/OpenClack/releases/download/v#{version}/OpenClack-macOS-Universal.dmg"
  name "OpenClack"
  desc "Lightweight native keyboard and mouse synced desktop companion"
  homepage "https://github.com/9Ashwin/OpenClack"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"

  app "OpenClack.app"

  postflight do
    system_command "/usr/bin/xattr",
                   args:         ["-dr", "com.apple.quarantine", "#{appdir}/OpenClack.app"],
                   must_succeed: false
  end

  uninstall quit: "com.openclack.desktop"

  zap trash: [
    "~/Library/Application Support/OpenClack",
    "~/Library/LaunchAgents/com.openclack.desktop.plist",
    "~/Library/Preferences/com.openclack.desktop.plist",
  ]

  caveats <<~EOS
    OpenClack is open-source software without Apple commercial notarization.
    Quarantine attributes are cleared automatically during installation.

    To enable global keyboard & mouse reactions on macOS, please grant
    OpenClack permission in:
      System Settings -> Privacy & Security -> Input Monitoring
  EOS
end
EOF
}

if [ -n "$TAP_DIR" ]; then
  mkdir -p "$TAP_DIR/Casks"
  render_cask > "$TAP_DIR/Casks/openclack.rb"
else
  render_cask
fi
