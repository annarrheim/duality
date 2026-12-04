#!/bin/sh
# Builds the snap with snapcraft in an LXD container (never --destructive-mode).
# Requires: sudo snap install snapcraft --classic, and LXD set up for snapcraft.
set -eu

if ! command -v snapcraft >/dev/null 2>&1; then
    echo "snapcraft is not installed: sudo snap install snapcraft --classic" >&2
    exit 1
fi

cd "$(dirname "$0")/.."

mkdir -p target/snap
snapcraft pack --output target/snap/

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
echo "$(pwd)/target/snap/duality_${version}_amd64.snap"
