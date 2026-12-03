#!/bin/sh
# Builds the release binary and packages it as a .deb with cargo-deb.
# Requires: cargo install cargo-deb
# Uninstalling the package leaves ~/.local/share/duality and
# ~/.local/share/gnome-background-properties/duality-*.xml in place; remove them by hand to wipe user data.
set -eu

cd "$(dirname "$0")/.."

cargo build --release
cargo deb --no-build

# cargo-deb writes the package to target/debian/
deb=$(ls -t target/debian/*.deb | head -n 1)
echo "$(pwd)/$deb"
