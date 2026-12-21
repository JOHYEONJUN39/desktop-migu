#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "${REFRESH_ICON:-0}" = 1 ]; then
  MIGU_OUT=assets/icons cargo test --release --locked export_icon -- --ignored
fi
. ./tools/release-env.sh
MIGU_VERSION=$(migu_version)
export MIGU_VERSION
cargo build --release --locked
target_dir=${CARGO_TARGET_DIR:-target}
standalone="dist/Desktop-Migu-macOS-$(uname -m)"
mkdir -p "$standalone"
install -m 755 "$target_dir/release/migu" "$standalone/migu"
install -m 644 LICENSE CREDITS.md assets/fonts/MiguRound-LICENSE.txt "$standalone/"

# Assemble the download from scratch so a previous build can't add files.
app="Desktop Migu.app"
work=$(mktemp -d dist/.migu-bundle.XXXXXX)
trap 'rm -rf "$work"' EXIT
contents="$work/$app/Contents"
iconset="$work/Migu.iconset"
# A new resource name keeps macOS from displaying an older portrait.
icon="Migu-$(shasum -a 256 assets/icons/icon.png | cut -c 1-12).icns"
mkdir -p "$contents/MacOS" "$contents/Resources" "$iconset"
for n in 16 32 128 256 512; do
  sips --resampleHeightWidth "$n" "$n" assets/icons/icon.png --out "$iconset/icon_${n}x${n}.png" >/dev/null
  sips --resampleHeightWidth "$((n*2))" "$((n*2))" assets/icons/icon.png --out "$iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil --convert icns "$iconset" --output "$work/$icon"
install -m 755 "$target_dir/release/migu" "$contents/MacOS/migu"
install -m 644 LICENSE CREDITS.md assets/fonts/MiguRound-LICENSE.txt "$contents/Resources/"
install -m 644 "$work/$icon" "$contents/Resources/$icon"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>migu</string>
<key>CFBundleIdentifier</key><string>net.mercen.migu</string>
<key>CFBundleName</key><string>Desktop Migu</string>
<key>CFBundleDisplayName</key><string>Desktop Migu</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$MIGU_VERSION</string>
<key>CFBundleVersion</key><string>$MIGU_VERSION</string>
<key>CFBundleIconFile</key><string>$icon</string>
<key>NSHumanReadableCopyright</key><string>작가 요메네 (Instagram @yomene_39, X @vocaloid_x39)</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign "${MIGU_SIGN_IDENTITY:--}" "$work/$app"
codesign --verify --strict "$work/$app"
# Keep the signature and the executable bit intact inside the download.
ditto -c -k --norsrc --keepParent "$work/$app" "$work/package.zip"
mv -f "$work/package.zip" "$standalone.zip"

# Replace the local app only after the signed bundle is ready.
if [ -d "dist/$app" ]; then
  mv "dist/$app" "$work/previous.app"
fi
if ! mv "$work/$app" "dist/$app"; then
  if [ -d "$work/previous.app" ]; then
    mv "$work/previous.app" "dist/$app"
  fi
  exit 1
fi
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
if [ -x "$register" ]; then
  "$register" -f "$PWD/dist/$app"
fi
