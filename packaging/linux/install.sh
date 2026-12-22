#!/bin/sh
# Install the unpacked Desktop Migu archive for the current user.
set -eu
autostart=0
for arg in "$@"; do
  case "$arg" in
    --autostart) autostart=1 ;;
    -h|--help)
      echo "Usage: ./install.sh [--autostart]"
      echo "Install Desktop Migu into ~/.local. --autostart adds an XDG autostart entry."
      exit 0
      ;;
    *)
      echo "Unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bindir="${XDG_BIN_HOME:-$HOME/.local/bin}"
datadir="${XDG_DATA_HOME:-$HOME/.local/share}"
applications="$datadir/applications"
icons="$datadir/icons/hicolor"
config="${XDG_CONFIG_HOME:-$HOME/.config}"

mkdir -p "$bindir" "$applications" "$icons/256x256/apps" "$icons/512x512/apps"
install -m 755 "$here/migu" "$bindir/migu"
install -m 644 "$here/net.mercen.migu-256.png" "$icons/256x256/apps/net.mercen.migu.png"
install -m 644 "$here/net.mercen.migu-512.png" "$icons/512x512/apps/net.mercen.migu.png"

executable="$bindir/migu"
escaped=$(printf '%s' "$executable" | sed 's/[&|\\]/\\&/g')
sed -e "s|^Exec=.*|Exec=$escaped|" -e "s|^TryExec=.*|TryExec=$escaped|" \
  "$here/net.mercen.migu.desktop" > "$applications/net.mercen.migu.desktop"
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
echo "Start it with 'migu' or from your application launcher."
