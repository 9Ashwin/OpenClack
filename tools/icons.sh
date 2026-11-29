#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

mkdir -p build/icon.iconset
src="assets/app-icon.png"
if [ ! -f "$src" ]; then
  echo "missing $src" >&2
  exit 1
fi

for pair in \
  "16:icon_16x16.png" \
  "32:icon_16x16@2x.png" \
  "32:icon_32x32.png" \
  "64:icon_32x32@2x.png" \
  "128:icon_128x128.png" \
  "256:icon_128x128@2x.png" \
  "256:icon_256x256.png" \
  "512:icon_256x256@2x.png" \
  "512:icon_512x512.png" \
  "1024:icon_512x512@2x.png"; do
  sz="${pair%%:*}"
  name="${pair#*:}"
  sips -z "$sz" "$sz" "$src" --out "build/icon.iconset/$name" >/dev/null
done

iconutil -c icns build/icon.iconset -o build/icon.icns
rm -rf build/icon.iconset
