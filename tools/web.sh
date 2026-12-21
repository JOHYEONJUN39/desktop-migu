#!/bin/sh
# Build the static Astro site and WebAssembly demo in dist/site.
set -eu
cd "$(dirname "$0")/.."
npm --prefix web run build
