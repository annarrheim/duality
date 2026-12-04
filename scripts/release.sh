#!/bin/sh
# Builds a release zip ready to upload to a GitHub release.
#
# Usage: scripts/release.sh [--sign]
#
# Produces target/release-artifacts/duality-<version>.zip containing:
#   duality_<version>_amd64.deb, duality_<version>_amd64.snap,
#   README.md, LICENSE, SHA256SUMS
# and target/release-artifacts/duality-<version>.zip.sha256 next to it.
# With --sign, SHA256SUMS is also signed with your default GPG key
# (SHA256SUMS.asc, inside the zip).
#
# Requires: cargo-deb (cargo install cargo-deb), snapcraft (builds the .snap,
# see scripts/build-snap.sh), zip, sha256sum; gpg for --sign.
set -eu

cd "$(dirname "$0")/.."

sign=false
case "${1:-}" in
  "") ;;
  --sign) sign=true ;;
  *) echo "usage: $0 [--sign]" >&2; exit 2 ;;
esac

for tool in cargo snapcraft zip sha256sum; do
  command -v "$tool" >/dev/null || { echo "error: $tool is not installed" >&2; exit 1; }
done
cargo deb --version >/dev/null 2>&1 || { echo "error: cargo-deb is not installed (cargo install cargo-deb)" >&2; exit 1; }
if $sign; then
  command -v gpg >/dev/null || { echo "error: gpg is not installed" >&2; exit 1; }
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
[ -n "$version" ] || { echo "error: couldn't read the version from Cargo.toml" >&2; exit 1; }
tag="v$version"

# A release must come from a clean tree at its tag.
if [ -n "$(git status --porcelain)" ]; then
  echo "error: the working tree has uncommitted changes" >&2
  exit 1
fi
if [ "$(git rev-parse -q --verify "refs/tags/$tag^{commit}" || true)" != "$(git rev-parse HEAD)" ]; then
  echo "error: HEAD is not tagged $tag (create it with: git tag -a $tag -m \"Duality $version\")" >&2
  exit 1
fi

echo "==> Checks"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --release --all-targets -- -D warnings
cargo test

echo "==> Building the .deb"
rm -f target/debian/duality_*.deb
./scripts/build-deb.sh >/dev/null
deb="target/debian/duality_${version}_amd64.deb"
[ -f "$deb" ] || { echo "error: expected $deb was not produced" >&2; exit 1; }

echo "==> Building the .snap"
rm -f target/snap/duality_*.snap
./scripts/build-snap.sh >/dev/null
snap="target/snap/duality_${version}_amd64.snap"
[ -f "$snap" ] || { echo "error: expected $snap was not produced" >&2; exit 1; }

echo "==> Assembling the release"
out=target/release-artifacts
name="duality-$version"
stage="$out/$name"
rm -rf "$stage" "$out/$name.zip" "$out/$name.zip.sha256"
mkdir -p "$stage"
cp "$deb" "$snap" README.md LICENSE "$stage/"
(cd "$stage" && sha256sum "$(basename "$deb")" "$(basename "$snap")" README.md LICENSE > SHA256SUMS)
if $sign; then
  gpg --armor --detach-sign --output "$stage/SHA256SUMS.asc" "$stage/SHA256SUMS"
fi
(cd "$out" && zip -q -r -X "$name.zip" "$name" && sha256sum "$name.zip" > "$name.zip.sha256")
rm -rf "$stage"

echo
echo "Release $tag ready:"
echo "  $(pwd)/$out/$name.zip"
echo "  $(pwd)/$out/$name.zip.sha256"
echo
echo "Upload both to the GitHub release for $tag, after pushing it:"
echo "  git push origin main $tag"
echo "  gh release create $tag $out/$name.zip $out/$name.zip.sha256 --title \"Duality $version\" --notes-file <notes>"
