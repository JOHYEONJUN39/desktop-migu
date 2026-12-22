#!/bin/sh
# Build and install Desktop Migu into the current user's ~/.local tree.
set -eu
cd "$(dirname "$0")/.."

autostart=0
skip_build=0
input_access=0
for arg in "$@"; do
  case "$arg" in
    --autostart) autostart=1 ;;
    --skip-build) skip_build=1 ;;
    --input-access) input_access=1 ;;
    -h|--help)
      echo "Usage: tools/install-linux.sh [--autostart] [--skip-build] [--input-access]"
      echo "Builds the release binary and installs it under ~/.local."
      echo "--autostart adds an XDG autostart entry."
      echo "--skip-build reuses an existing target/release/migu."
      echo "--input-access grants the active session read access to pointer devices (niri cursor tracking)."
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

# Use the same launcher and XDG installation logic as the release archive.
set -- --from-build
if [ "$autostart" = 1 ]; then
  set -- "$@" --autostart
fi
if [ "$input_access" = 1 ]; then
  set -- "$@" --input-access
fi
exec ./packaging/linux/install.sh "$@"
