#!/usr/bin/env bash
# Puts the STIX Two fonts that the Rust core's tests take from macOS into DIRECTORY, for systems
# that do not have them: name it in MATHML_FONT_DIRECTORY when running the tests. They come from
# STIX Two v2.13 b171 (SIL Open Font License 1.1, https://github.com/stipub/stixfonts), pinned by
# commit and checked by hash. These are the very files macOS 27 has, byte for byte, so the
# fixtures recorded with CoreText hold for them.
#
#   scripts/fetch-test-fonts.sh DIRECTORY
set -euo pipefail

[[ $# -eq 1 ]] || { echo "usage: $0 DIRECTORY" >&2; exit 2; }
directory=$1
commit=744a22a4dd626cd14d75728aef34fc8ad7c85db0 # tag v2.13b171
source=https://raw.githubusercontent.com/stipub/stixfonts/$commit/fonts

# The name macOS gives each file, its path in the release, and its SHA-256.
fonts=(
    "STIXTwoMath.otf static_otf/STIXTwoMath-Regular.otf 3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c"
    "STIXTwoText.ttf variable_ttf/STIXTwoText%5Bwght%5D.ttf 7962b8b7811e6a896c9a91a0bccbb5241047770eb24d4997c5cb5fe21d5c0df2"
)

sha256() {
    if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

mkdir -p "$directory"
for font in "${fonts[@]}"; do
    read -r name path hash <<< "$font"
    target=$directory/$name
    if [[ -f $target && $(sha256 "$target") == "$hash" ]]; then
        continue
    fi
    curl --fail --silent --show-error --location --retry 3 --output "$target.part" "$source/$path"
    actual=$(sha256 "$target.part")
    if [[ $actual != "$hash" ]]; then
        rm -f "$target.part"
        echo "$name: SHA-256 $actual, not $hash" >&2
        exit 1
    fi
    mv "$target.part" "$target"
done
echo "STIX Two fonts are in $directory"
