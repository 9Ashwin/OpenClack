#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

# Avoid rustc strip corrupting LINKEDIT alignment on newer dyld.
MACOSX_DEPLOYMENT_TARGET=13.0 CARGO_PROFILE_RELEASE_STRIP=none cargo build --release "$@"
sh tools/icons.sh

app="release/OpenClack.app"
version=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["packages"][0]["version"])')
build_version=$(printf '%s' "$version" | python3 -c 'import sys;a,b,c=map(int,sys.stdin.read().split("."));print(a*10000+b*100+c)')
icon_name="OpenClack-$(shasum -a 256 build/icon.icns | cut -c1-12).icns"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/OpenClack "$app/Contents/MacOS/OpenClack"
/usr/bin/strip -x "$app/Contents/MacOS/OpenClack"
cp build/icon.icns "$app/Contents/Resources/$icon_name"
cp LICENSE "$app/Contents/Resources/"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleIdentifier</key><string>com.openclack.desktop</string>
<key>CFBundleName</key><string>OpenClack</string>
<key>CFBundleDisplayName</key><string>OpenClack</string>
<key>CFBundleExecutable</key><string>OpenClack</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleDevelopmentRegion</key><string>zh-Hans</string>
<key>CFBundleLocalizations</key><array><string>zh-Hans</string><string>en</string></array>
<key>CFBundleIconFile</key><string>$icon_name</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$build_version</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>NSInputMonitoringUsageDescription</key><string>OpenClack 仅在本机内存中监听键鼠状态驱动桌宠动画，不记录或上传任何按键内容。</string>
<key>NSAccessibilityUsageDescription</key><string>可选：辅助识别系统密码输入框与全屏状态。</string>
<key>NSHumanReadableCopyright</key><string>Copyright © OpenClack Contributors. MIT license.</string>
</dict></plist>
PLIST
printf 'APPL????' > "$app/Contents/PkgInfo"

identity=${OPENCLACK_SIGN_IDENTITY:-${OPENCLACK_FALLBACK_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -n 1)}}
if test -z "$identity"; then
  identity="-"
fi
codesign --force --sign "$identity" --timestamp=none "$app"
codesign --verify --deep --strict "$app"
test ! -d "$app/Contents/Frameworks"
printf '%s\n' "$app"
