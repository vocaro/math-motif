#!/usr/bin/env bash
# Builds the archive a release carries, src/target/release/CMathMotif.xcframework.zip, with the Rust core
# for Macs, the iOS simulator and iOS devices, and writes its address and checksum for VERSION into
# Package.swift. It publishes nothing: commit Package.swift, tag that commit vVERSION, such as v1.0.0, and
# attach the archive to the GitHub release of the tag.
#
#   scripts/package-release.sh VERSION
set -euo pipefail

version=${1:?usage: scripts/package-release.sh VERSION}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "VERSION is MAJOR.MINOR.PATCH, such as 1.0.0" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
if ! git -C "$root" diff --quiet HEAD -- src/core src/capi src/Cargo.toml src/Cargo.lock; then
    echo "src/ differs from HEAD: the archive must be built from committed sources" >&2
    exit 1
fi

MATH_MOTIF_INPUT_FORMATS=both MATH_MOTIF_ENCODINGS=native MATH_MOTIF_INK=auto "$root/scripts/build-rust-core.sh" macos ios-simulator ios
platforms=$("$root/scripts/build-rust-core.sh" --record platforms)
for platform in macos ios-simulator ios; do
    [[ " $platforms " == *" $platform "* ]] || { echo "the core was not built for $platform" >&2; exit 1; }
done

archive="$root/src/target/release/CMathMotif.xcframework.zip"
mkdir -p "$(dirname "$archive")"
rm -f "$archive"
# Without resource forks or extended attributes, so that the archive holds only the framework.
(cd "$root/src/bindings/apple/generated" && ditto -c -k --norsrc --noextattr --keepParent CMathMotif.xcframework "$archive")
# The library is a shipped one: without the hook of the panic tests.
python3 "$root/scripts/check_test_hooks.py" "$archive"
checksum=$(swift package compute-checksum "$archive")

url="https://github.com/vocaro/math-motif/releases/download/v$version/CMathMotif.xcframework.zip"
sed -i '' -E \
    -e "s|url: \"https://github.com/vocaro/math-motif/releases/download/[^\"]*\"|url: \"$url\"|" \
    -e "s|checksum: \"[0-9a-f]{64}\"|checksum: \"$checksum\"|" \
    "$root/Package.swift"
grep -q "$checksum" "$root/Package.swift" && grep -q "$url" "$root/Package.swift" \
    || { echo "Package.swift was not updated" >&2; exit 1; }

echo "Archive:  $archive"
echo "Checksum: $checksum"
echo "Package.swift now names $url"
