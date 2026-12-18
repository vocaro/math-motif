#!/usr/bin/env bash
# Runs a program built for Android on the device or emulator that adb reaches, as Cargo's runner for
# the Android targets (scripts/android-cargo.sh sets it). It copies there what the tests read: the
# repository's fixtures, and the fonts in MATHML_FONT_DIRECTORY, and passes on the MATHML_ and
# RUST_ settings, with the device's paths.
#
#   scripts/android-run.sh PROGRAM [ARGUMENT...]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
device=/data/local/tmp/mathml-motif
program=$1
shift

# adb, without its report of what it copied unless it fails.
quiet() {
    local output
    output=$(adb "$@" 2>&1) || { echo "$output" >&2; return 1; }
}

# Arguments in single quotes for the device's shell.
quote() {
    local quoted=()
    for argument in "$@"; do quoted+=("'${argument//\'/\'\\\'\'}'"); done
    echo "${quoted[*]}"
}

quiet shell mkdir -p "$device/bin" "$device/repository/rust/tests" "$device/repository/Tests/MathMLMotifTests"
quiet push --sync "$root/rust/tests/fixtures" "$device/repository/rust/tests/"
quiet push --sync "$root/Tests/MathMLMotifTests/ExternalFixtures" "$device/repository/Tests/MathMLMotifTests/"
quiet push --sync "$program" "$device/bin/"

settings=("MATHML_REPOSITORY=$device/repository")
if [[ -n ${MATHML_FONT_DIRECTORY:-} ]]; then
    # Only those fonts: none left from another run.
    quiet shell rm -rf "$device/fonts" '&&' mkdir -p "$device/fonts"
    quiet push --sync "$MATHML_FONT_DIRECTORY/." "$device/fonts/"
    settings+=("MATHML_FONT_DIRECTORY=$device/fonts")
fi
while IFS='=' read -r name value; do
    [[ $name == MATHML_REPOSITORY || $name == MATHML_FONT_DIRECTORY ]] || settings+=("$name=$value")
done < <(env | grep -E '^(MATHML|RUST)_' || true)

# adb returns the program's exit status.
exec adb shell "cd $device && env $(quote "${settings[@]}") $(quote "$device/bin/$(basename "$program")" "$@")"
