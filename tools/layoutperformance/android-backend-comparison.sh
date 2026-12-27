#!/usr/bin/env bash
# Build the package with each decoder of legacy encodings and benchmark both on the same Android device.
# The caller reserves the device or emulator, and provides ANDROID_HOME and ANDROID_NDK_HOME.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
output=${1:?usage: android-backend-comparison.sh OUTPUT}
backends=(native rust)
workload=encoding.tsv
mkdir -p "$output"
output=$(cd "$output" && pwd)
cd "$root"
adb="${ANDROID_HOME:?name the Android SDK}/platform-tools/adb"
font=src/target/test-fonts/STIXTwoMath.otf
[[ -f $font ]] || scripts/fetch-test-fonts.sh src/target/test-fonts

for backend in "${backends[@]}"; do
    mkdir -p "$output/$backend"
    MATH_MOTIF_ENCODINGS=$backend scripts/build-android.sh
    gradle --no-daemon -p src/bindings/android -PperformanceProbe -Pkotlin.compiler.execution.strategy=in-process assembleRelease assembleReleaseAndroidTest
    apk=$(find src/bindings/android/build/outputs/apk/androidTest/release -name '*.apk' | head -1)
    cp "$apk" "$output/$backend/probe.apk"
    cp src/bindings/android/build/outputs/aar/math-motif-release.aar "$output/$backend/package.aar"
    "$adb" install -r "$output/$backend/probe.apk"
    "$adb" shell am instrument -w -r -e requireFonts true \
        com.vocaro.mathmotif.test/androidx.test.runner.AndroidJUnitRunner > "$output/$backend/package-tests.log"
    grep -Eq 'OK \([1-9][0-9]* tests?\)' "$output/$backend/package-tests.log"
done

python3 - "$output" "$adb" "$workload" "${backends[@]}" <<'PY'
import json
from pathlib import Path
import sys
output, adb, workload = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
backends = sys.argv[4:]
command = ('set -e; "$1" install -r "$2"; "$1" shell am instrument -w -r -e performanceProbe true '
           f'-e requireFonts true -e workload {workload} -e count 200 -e rounds 5 '
           '-e class com.vocaro.mathmotif.PackageProbe com.vocaro.mathmotif.test/androidx.test.runner.AndroidJUnitRunner')
config = [{"name": backend, "command": ["bash", "-c", command, "package-probe", adb, str(output / backend / "probe.apk")],
           "artifacts": {"aar": str(output / backend / "package.aar")}} for backend in backends]
(output / "builds.json").write_text(json.dumps(config, indent=2) + "\n")
PY
python3 tools/layoutperformance/platform_probe.py --compare "$output/builds.json" --output "$output/comparison" \
    --font "$font" --workload "tools/layoutperformance/data/$workload" --runs 3

# Restore the regular application build after the comparison.
MATH_MOTIF_ENCODINGS=auto scripts/build-android.sh
gradle --no-daemon -p src/bindings/android -Pkotlin.compiler.execution.strategy=in-process assembleRelease
