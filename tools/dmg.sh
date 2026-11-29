#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

app="release/OpenClack.app"
test -x "$app/Contents/MacOS/OpenClack"
codesign --verify --deep --strict "$app"

version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")
arch=$(uname -m)
dmg="release/OpenClack-macOS-${arch}.dmg"
stage=$(mktemp -d /tmp/openclack-dmg.XXXXXX)
trap 'rm -rf "$stage"' EXIT

cp -R "$app" "$stage/OpenClack.app"
ln -s /Applications "$stage/Applications"

rm -f "$dmg"
hdiutil create -volname "OpenClack $version" -srcfolder "$stage" -ov -format UDZO "$dmg"
hdiutil verify "$dmg"
printf '%s\n' "$dmg"
