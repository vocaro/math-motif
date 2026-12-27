#!/usr/bin/env bash
# Puts the fonts that the Rust core's tests read into DIRECTORY, for systems that do not have
# them: name it in MATHML_FONT_DIRECTORY when running the tests. All are pinned and checked by hash.
#  - STIX Two Math and STIX Two Text, v2.13 b171 (SIL Open Font License 1.1,
#    https://github.com/stipub/stixfonts), by commit. These are the very files macOS 27 has, byte
#    for byte, so the fixtures recorded with CoreText hold for them.
#  - Noto Sans Arabic and Noto Sans Hebrew (SIL Open Font License 1.1,
#    https://github.com/notofonts/notofonts.github.io), by commit. Apple's SF Arabic and SF Hebrew
#    cannot be redistributed; the shaping fixtures are recorded with CoreText against these.
#  - Latin Modern Math 1.959 (GUST Font License, https://ctan.org/pkg/lm-math), by commit of a
#    repository that carries it. It is a second font with a MATH table, for the test of ink collisions.
#  - Liberation Sans 2.1.5, Regular and Bold (SIL Open Font License 1.1,
#    https://github.com/liberationfonts/liberation-fonts), in the release's archive. It stands in
#    for Apple's Arial, which has no MATH table either.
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

noto=https://raw.githubusercontent.com/notofonts/notofonts.github.io/3a2262c1710440df154ef613c8d7a206c51035d8/fonts
fonts+=(
    "NotoSansArabic-Regular.ttf $noto/NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf bdff3e5659d67e67def05b33f749683b9376ae819d65d3dd62ac4640b3aaef48"
    "NotoSansHebrew-Regular.ttf $noto/NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf cdefaf8efd47045f6820928eba84db5bed7557539328952b5f828315485e02ee"
)
fonts+=(
    "latinmodern-math.otf https://raw.githubusercontent.com/mgriebling/SwiftMath/c4e9bd8c572266dfde749673e0119548ff25face/Sources/SwiftMath/mathFonts.bundle/latinmodern-math.otf 6075562b771f8b82f0c179e363389684f2dd09de30038269e2628e504bd7be0f"
)
liberation=https://github.com/liberationfonts/liberation-fonts/files/7261482/liberation-fonts-ttf-2.1.5.tar.gz
liberation_hash=7191c669bf38899f73a2094ed00f7b800553364f90e2637010a69c0e268f25d0
# The name of each file in the archive, and its SHA-256.
liberation_fonts=(
    "LiberationSans-Regular.ttf 76d04c18ea243f426b7de1f3ad208e927008f961dc5945e5aad352d0dfde8ee8"
    "LiberationSans-Bold.ttf 788abee4c806d660e8aee46689dd8540cd4bb98da03dcc9d171ce3efd99a9173"
)

# Read from standard input: given a name with a backslash, as a Windows path, sha256sum escapes it and
# puts a backslash before the hash too.
sha256() {
    if command -v sha256sum > /dev/null; then sha256sum; else shasum -a 256; fi < "$1" | cut -d' ' -f1
}

# curl waits 1 s before the first retry and twice as long before each later one: about four minutes in
# all, for an outage of the host. It retries only errors that can pass, not a missing file.
download() {
    curl --fail --silent --show-error --location --retry 8 --output "$1" "$2"
}

mkdir -p "$directory"
for font in "${fonts[@]}"; do
    read -r name path hash <<< "$font"
    target=$directory/$name
    if [[ -f $target && $(sha256 "$target") == "$hash" ]]; then
        continue
    fi
    case $path in
        http*) url=$path ;;
        *) url=$source/$path ;;
    esac
    download "$target.part" "$url"
    actual=$(sha256 "$target.part")
    if [[ $actual != "$hash" ]]; then
        rm -f "$target.part"
        echo "$name: SHA-256 $actual, not $hash" >&2
        exit 1
    fi
    mv "$target.part" "$target"
done

missing=0
for font in "${liberation_fonts[@]}"; do
    read -r name hash <<< "$font"
    if [[ ! -f $directory/$name || $(sha256 "$directory/$name") != "$hash" ]]; then missing=1; fi
done
if [[ $missing == 1 ]]; then
    scratch=$(mktemp -d)
    trap 'rm -rf "$scratch"' EXIT
    download "$scratch/archive.tar.gz" "$liberation"
    actual=$(sha256 "$scratch/archive.tar.gz")
    if [[ $actual != "$liberation_hash" ]]; then
        echo "Liberation Fonts archive: SHA-256 $actual, not $liberation_hash" >&2
        exit 1
    fi
    tar -xzf "$scratch/archive.tar.gz" -C "$scratch"
    for font in "${liberation_fonts[@]}"; do
        read -r name hash <<< "$font"
        actual=$(sha256 "$scratch/liberation-fonts-ttf-2.1.5/$name")
        if [[ $actual != "$hash" ]]; then
            echo "$name: SHA-256 $actual, not $hash" >&2
            exit 1
        fi
        cp "$scratch/liberation-fonts-ttf-2.1.5/$name" "$directory/$name"
    done
fi
echo "The test fonts are in $directory"
