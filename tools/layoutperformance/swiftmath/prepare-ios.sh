#!/usr/bin/env bash
# Generate the iOS app from an exact checkout of the upstream comparator.
set -euo pipefail
[[ $# == 1 ]] || { echo 'Usage: prepare-ios.sh PATH_TO_SWIFTMATH_CHECKOUT' >&2; exit 2; }
upstream=$(cd "$1" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
revision=c4e9bd8c572266dfde749673e0119548ff25face
[[ $(git -C "$upstream" rev-parse HEAD) == "$revision" && -z $(git -C "$upstream" status --porcelain) ]] || { echo 'SwiftMath checkout must be clean and at the pinned revision' >&2; exit 2; }
font="$upstream/Sources/SwiftMath/mathFonts.bundle/latinmodern-math.otf"
[[ $(shasum -a 256 "$font" | cut -d ' ' -f1) == 6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f ]] || { echo 'Latin Modern font hash does not match' >&2; exit 2; }
mkdir -p "$here/.build/ios-inputs"
ln -sfn "$upstream" "$here/.build/SwiftMath"
cp "$font" "$here/.build/ios-inputs/latinmodern-math.otf"
cp "$here/../data/latex-comparison.tsv" "$here/.build/ios-inputs/latex-comparison.tsv"
git -C "$here" rev-parse HEAD > "$here/.build/ios-inputs/motif-revision.txt"
xcodegen generate --spec "$here/ios-project.yml" --project "$here"
