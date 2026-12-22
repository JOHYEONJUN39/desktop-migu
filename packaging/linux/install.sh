#!/bin/sh
# Install the unpacked Desktop Migu archive for the current user.
set -eu
autostart=0
from_build=0
for arg in "$@"; do
  case "$arg" in
    --autostart) autostart=1 ;;
    --from-build) from_build=1 ;;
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
if [ "$from_build" = 1 ]; then
  binary="${CARGO_TARGET_DIR:-target}/release/migu"
  icon="$here/../../assets/icons/icon"
else
  binary="$here/migu"
  icon="$here/net.mercen.migu"
fi
bindir="${XDG_BIN_HOME:-$HOME/.local/bin}"
datadir="${XDG_DATA_HOME:-$HOME/.local/share}"
applications="$datadir/applications"
icons="$datadir/icons/hicolor"
config="${XDG_CONFIG_HOME:-$HOME/.config}"
executable="$bindir/migu"

newline='
'
carriage_return=$(printf '\r')
case "$executable" in
  *"$newline"*|*"$carriage_return"*|*=*)
    echo "Cannot install a desktop entry for a path containing a newline, carriage return, or =" >&2
    exit 1
    ;;
esac

mkdir -p "$bindir" "$applications" "$icons/256x256/apps" "$icons/512x512/apps"
install -m 755 "$binary" "$bindir/migu"
install -m 644 "$icon-256.png" "$icons/256x256/apps/net.mercen.migu.png"
install -m 644 "$icon-512.png" "$icons/512x512/apps/net.mercen.migu.png"

# Exec is a command line. Its quoted argument needs both desktop-entry string
# escaping and command-line escaping. TryExec is only an executable path.
command=$(printf '%s' "$executable" | sed 's/[\\$`"]/\\&/g; s/\\/\\\\/g; s/%/%%/g')
try_exec=$(printf '%s' "$executable" | sed 's/\\/\\\\/g')
while IFS= read -r line; do
  case "$line" in
    Exec=*) printf 'Exec="%s"\n' "$command" ;;
    TryExec=*) printf 'TryExec=%s\n' "$try_exec" ;;
    *) printf '%s\n' "$line" ;;
  esac
done < "$here/net.mercen.migu.desktop" > "$applications/net.mercen.migu.desktop"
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
