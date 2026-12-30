#!/usr/bin/env bash
# Runs a program built for Android on the device or emulator that adb reaches, as Cargo's runner for
# the Android targets (scripts/android-cargo.sh sets it). It copies there what the tests read: the
# repository's fixtures, and the fonts in MATHML_FONT_DIRECTORY, and passes on the MATHML_ and
# RUST_ settings, with the device's paths.
#
#   scripts/android-run.sh PROGRAM [ARGUMENT...]
#   scripts/android-run.sh --with-inputs scripts/android-cargo.sh test ...
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)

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

# The platform gate wraps the Cargo invocation once, inside its emulator lock. A runner
# called on its own prepares the same files for just its program.
device=${MATH_MOTIF_ANDROID_INPUTS:-}
if [[ $1 == --with-inputs || -z $device ]]; then
    # mkdir must fail on a collision. Even an interrupted run cannot supply a deleted fixture or font.
    device=/data/local/tmp/math-motif-$$-$RANDOM
    quiet shell mkdir "$device"
    trap 'quiet shell rm -rf "$device"' EXIT
    quiet shell mkdir -p "$device/bin" "$device/repository/tests"
    quiet push "$root/tests/fixtures" "$device/repository/tests/"
    if [[ -n ${MATHML_FONT_DIRECTORY:-} ]]; then
        quiet shell mkdir "$device/fonts"
        quiet push "$MATHML_FONT_DIRECTORY/." "$device/fonts/"
    fi
    if [[ $1 == --with-inputs ]]; then
        shift
        MATH_MOTIF_ANDROID_INPUTS=$device "$@"
        exit
    fi
fi

program=$1
shift
quiet push --sync "$program" "$device/bin/"
settings=("MATHML_REPOSITORY=$device/repository")
if [[ -n ${MATHML_FONT_DIRECTORY:-} ]]; then
    settings+=("MATHML_FONT_DIRECTORY=$device/fonts")
fi
while IFS='=' read -r name value; do
    [[ $name == MATHML_REPOSITORY || $name == MATHML_FONT_DIRECTORY ]] || settings+=("$name=$value")
done < <(env | grep -E '^(MATHML|RUST)_' || true)

# adb returns the program's exit status.
adb shell "cd $(quote "$device") && env $(quote "${settings[@]}") $(quote "$device/bin/$(basename "$program")" "$@")"
