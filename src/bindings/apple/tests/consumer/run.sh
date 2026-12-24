#!/bin/bash
# Builds the consumer at its minimum deployment targets and runs it.
#
#   run.sh macos                   builds for the Mac and runs on it
#   run.sh ios-simulator [UDID]  builds for the iOS simulator; runs on the booted simulator UDID if given
#   run.sh ios                   builds and links for iOS devices
#
# MATH_MOTIF_VERSION picks the release (by default the core's version), MATH_MOTIF_PACKAGE_PATH a
# checkout instead of one, and DEVELOPER_DIR the Xcode. The build goes under MATH_MOTIF_CONSUMER_BUILD, or a new temporary directory.
set -euo pipefail

case ${1:-} in
    macos) destination='generic/platform=macOS' products=Release minimum=14.0 ;;
    ios-simulator) destination='generic/platform=iOS Simulator' products=Release-iphonesimulator minimum=17.0 ;;
    ios) destination='generic/platform=iOS' products=Release-iphoneos minimum=17.0 ;;
    *) echo "usage: $0 macos | ios-simulator [UDID] | ios" >&2; exit 2 ;;
esac

build=${MATH_MOTIF_CONSUMER_BUILD:-$(mktemp -d)}
mkdir -p "$build"
build=$(cd "$build" && pwd)
if [[ -n ${MATH_MOTIF_PACKAGE_PATH:-} ]]; then
    MATH_MOTIF_PACKAGE_PATH=$(cd "$MATH_MOTIF_PACKAGE_PATH" && pwd)
    export MATH_MOTIF_PACKAGE_PATH
fi

cd "$(dirname "$0")"
export MATH_MOTIF_VERSION=${MATH_MOTIF_VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' ../../../../core/Cargo.toml)}
xcodebuild -version
xcrun swift --version
# A resolution left by another version or checkout does not carry over.
rm -f Package.resolved
xcodebuild -quiet -scheme MathMotifConsumer -configuration Release -destination "$destination" \
    -derivedDataPath "$build/$1" -jobs 2 ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build

if [[ -z ${MATH_MOTIF_PACKAGE_PATH:-} ]]; then
    echo "Math Motif release: $(plutil -extract pins.0.state.version raw Package.resolved)"
else
    echo "Math Motif checkout: $MATH_MOTIF_PACKAGE_PATH"
fi

binary="$build/$1/Build/Products/$products/MathMotifConsumer"
found=$(xcrun vtool -show-build "$binary" | awk '$1 == "minos" { print $2 }')
echo "$binary: minimum OS $found"
[[ $found == "$minimum" ]] || { echo "expected minimum OS $minimum" >&2; exit 1; }

if [[ $1 == macos ]]; then
    "$binary"
elif [[ $1 == ios-simulator && -n ${2:-} ]]; then
    xcrun simctl spawn "$2" "$binary"
fi
