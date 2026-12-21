#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ ! -s assets/icons/icon.ico ] || [ "${REFRESH_ICON:-0}" = 1 ]; then
  MIGU_OUT=assets/icons cargo test --release --locked export_icon -- --ignored
fi

. ./tools/release-env.sh
MIGU_VERSION=$(migu_version)
export MIGU_VERSION
target=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo rustc --locked --release --bin migu --target "$target" -- -C strip=symbols -C link-arg=-static

release="${CARGO_TARGET_DIR:-target}/$target/release"
name=Desktop-Migu-Windows-x64
mkdir -p "dist/$name"
install -m 755 "$release/migu.exe" "dist/$name/Desktop Migu.exe"
install -m 644 LICENSE CREDITS.md assets/fonts/MiguRound-LICENSE.txt "dist/$name/"
# Start from a new archive so old files can never be carried forward.
work=$(mktemp -d dist/.windows.XXXXXX)
trap 'rmdir "$work"' EXIT
zip -q -X -9 -j "$work/$name.zip" "dist/$name/Desktop Migu.exe" \
  "dist/$name/LICENSE" "dist/$name/CREDITS.md" "dist/$name/MiguRound-LICENSE.txt"
mv -f "$work/$name.zip" "dist/$name.zip"
unzip -t "dist/$name.zip"
