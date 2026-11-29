#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

app="release/OpenClack.app"
test -x "$app/Contents/MacOS/OpenClack"
codesign --verify --deep --strict "$app"

swift -e 'import AppKit
for app in NSRunningApplication.runningApplications(withBundleIdentifier: "com.openclack.desktop") where app.bundleURL?.path == "/Applications/OpenClack.app" { app.terminate() }'
for _ in $(seq 1 40); do
  if ! pgrep -f '^/Applications/OpenClack.app/Contents/MacOS/OpenClack' >/dev/null; then break; fi
  sleep 0.1
done

mkdir -p .local/installed-backups
if test -d /Applications/OpenClack.app; then
  backup=$(mktemp -d .local/installed-backups/update.XXXXXX)
  mv /Applications/OpenClack.app "$backup/OpenClack.app.saved"
fi
ditto "$app" /Applications/OpenClack.app
codesign --verify --deep --strict /Applications/OpenClack.app
touch /Applications/OpenClack.app
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f /Applications/OpenClack.app
mdimport -i /Applications/OpenClack.app
open /Applications/OpenClack.app
