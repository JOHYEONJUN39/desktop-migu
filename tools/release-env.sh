# Sourced from the project root by the packaging scripts. Rust panic messages
# can otherwise embed the builder's home and checkout paths in release files.
# Cargo uses the unit separator so a path may contain spaces.
sep=$(printf '\037')
flags=${CARGO_ENCODED_RUSTFLAGS-$(printf '%s' "${RUSTFLAGS:-}" | tr ' ' '\037')}
flags="${flags:+$flags$sep}--remap-path-prefix=$HOME=~"
export CARGO_ENCODED_RUSTFLAGS="$flags$sep--remap-path-prefix=$(pwd -P)=."

# A release tag supplies MIGU_VERSION. Local packages use Cargo's version.
migu_version() {
  version=${MIGU_VERSION:-$(sed -n 's/^version = "\([0-9][0-9.]*\)"$/\1/p' Cargo.toml | head -n 1)}
  if ! printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "MIGU_VERSION must use the X.Y.Z release format, got $version" >&2
    return 1
  fi
  printf '%s\n' "$version"
}
