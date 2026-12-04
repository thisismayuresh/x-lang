#!/bin/sh
# Build (if needed) and run the X language CLI from this repository.
# Usage: ./x [run|format|check|version|help] [file.x] [args…]
#        ./x main.x hello
set -e
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
bin="$root/target/release/xrs"
# Rebuild when the binary is missing or older than the sources/manifest.
if [ ! -x "$bin" ] || [ -n "$(find "$root/src" "$root/Cargo.toml" -newer "$bin" -print -quit 2>/dev/null)" ]; then
    (cd "$root" && cargo build --release --quiet)
fi
exec "$bin" "$@"
