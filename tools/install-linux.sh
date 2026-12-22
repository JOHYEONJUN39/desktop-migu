#!/bin/sh
# Build and install Desktop Migu into the current user's ~/.local tree.
set -eu
cd "$(dirname "$0")/.."

autostart=0
skip_build=0
for arg in "$@"; do
  case "$arg" in
    --autostart) autostart=1 ;;
    --skip-build) skip_build=1 ;;
    -h|--help)
      echo "Usage: tools/install-linux.sh [--autostart] [--skip-build]"
      echo "Builds the release binary and installs it under ~/.local."
      echo "--autostart adds an XDG autostart entry."
      echo "--skip-build reuses an existing target/release/migu."
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

if [ "$skip_build" = 0 ]; then
  . ./tools/release-env.sh
  MIGU_VERSION=$(migu_version)
  export MIGU_VERSION
  cargo build --release --locked --bin migu
fi

target_dir=${CARGO_TARGET_DIR:-target}
bindir="${XDG_BIN_HOME:-$HOME/.local/bin}"
datadir="${XDG_DATA_HOME:-$HOME/.local/share}"
applications="$datadir/applications"
icons="$datadir/icons/hicolor"
config="${XDG_CONFIG_HOME:-$HOME/.config}"

mkdir -p "$bindir" "$applications" "$icons/256x256/apps" "$icons/512x512/apps"
install -m 755 "$target_dir/release/migu" "$bindir/migu"
install -m 644 assets/icons/icon-256.png "$icons/256x256/apps/net.mercen.migu.png"
install -m 644 assets/icons/icon-512.png "$icons/512x512/apps/net.mercen.migu.png"

executable="$bindir/migu"
escaped=$(printf '%s' "$executable" | sed 's/[&|\\]/\\&/g')
sed -e "s|^Exec=.*|Exec=$escaped|" -e "s|^TryExec=.*|TryExec=$escaped|" \
  packaging/linux/net.mercen.migu.desktop > "$applications/net.mercen.migu.desktop"
chmod 644 "$applications/net.mercen.migu.desktop"

if [ "$autostart" = 1 ]; then
  mkdir -p "$config/autostart"
  cp "$applications/net.mercen.migu.desktop" "$config/autostart/net.mercen.migu.desktop"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$applications" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "$icons" >/dev/null 2>&1 || true
fi

echo "Installed Desktop Migu to $executable"
if [ "$autostart" = 1 ]; then
  echo "Enabled autostart in $config/autostart/net.mercen.migu.desktop"
fi
