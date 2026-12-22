#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
for icon in assets/icons/icon-256.png assets/icons/icon-512.png; do
  if [ ! -s "$icon" ]; then
    echo "Missing $icon" >&2
    exit 1
  fi
done
. ./tools/release-env.sh
MIGU_VERSION=$(migu_version)
export MIGU_VERSION
cargo rustc --locked --release --bin migu -- -C strip=symbols

target_dir=${CARGO_TARGET_DIR:-target}
arch=$(uname -m)
case "$arch" in
  x86_64) arch=x64 ;;
  aarch64|arm64) arch=arm64 ;;
esac
name="Desktop-Migu-Linux-$arch"
package="dist/$name"
mkdir -p "$package"
install -m 755 "$target_dir/release/migu" "$package/migu"
install -m 644 LICENSE CREDITS.md assets/fonts/MiguRound-LICENSE.txt "$package/"
install -m 644 packaging/linux/net.mercen.migu.desktop "$package/net.mercen.migu.desktop"
install -m 644 assets/icons/icon-256.png "$package/net.mercen.migu-256.png"
install -m 644 assets/icons/icon-512.png "$package/net.mercen.migu-512.png"
install -m 755 packaging/linux/install.sh "$package/install.sh"

# Start from a new archive so old files can never be carried forward.
work=$(mktemp -d dist/.linux.XXXXXX)
trap 'rm -rf "$work"' EXIT
tar -C dist -czf "$work/$name.tar.gz" "$name"
mv -f "$work/$name.tar.gz" "dist/$name.tar.gz"
tar -tzf "dist/$name.tar.gz" >/dev/null
