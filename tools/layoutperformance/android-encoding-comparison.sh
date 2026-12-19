#!/usr/bin/env bash
# Build both legacy encoding implementations and benchmark them on the same connected Android device.
# The caller reserves the device or emulator, and provides ANDROID_HOME and ANDROID_NDK_HOME.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
output=${1:?usage: android-encoding-comparison.sh OUTPUT}
mkdir -p "$output"
output=$(cd "$output" && pwd)
cd "$root"
adb="${ANDROID_HOME:?name the Android SDK}/platform-tools/adb"
font=rust/target/test-fonts/STIXTwoMath.otf
[[ -f $font ]] || scripts/fetch-test-fonts.sh rust/target/test-fonts

for backend in native rust; do
    MATHML_MOTIF_ENCODINGS=$backend scripts/build-android.sh
    gradle --no-daemon -p android -PperformanceProbe -Pkotlin.compiler.execution.strategy=in-process assembleRelease assembleReleaseAndroidTest
    mkdir -p "$output/$backend"
    apk=$(find android/build/outputs/apk/androidTest/release -name '*.apk' | head -1)
    cp "$apk" "$output/$backend/probe.apk"
    cp android/build/outputs/aar/mathml-motif-release.aar "$output/$backend/package.aar"
    "$adb" install -r "$output/$backend/probe.apk"
    "$adb" shell am instrument -w -r -e class com.vocaro.mathmlmotif.ParserTests \
        com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner > "$output/$backend/parser-tests.log"
    grep -Eq 'OK \([1-9][0-9]* tests?\)' "$output/$backend/parser-tests.log"
done

python3 - "$output" "$adb" <<'PY'
import json
from pathlib import Path
import sys
output, adb = Path(sys.argv[1]), sys.argv[2]
command = ('set -e; "$1" install -r "$2"; "$1" shell am instrument -w -r -e performanceProbe true '
           '-e requireFonts true -e workload encoding.tsv -e count 200 -e rounds 5 '
           '-e class com.vocaro.mathmlmotif.PackageProbe com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner')
config = [{"name": backend, "command": ["bash", "-c", command, "encoding-probe", adb, str(output / backend / "probe.apk")],
           "artifacts": {"aar": str(output / backend / "package.aar")}} for backend in ("native", "rust")]
(output / "builds.json").write_text(json.dumps(config, indent=2) + "\n")
PY
python3 tools/layoutperformance/platform_probe.py --compare "$output/builds.json" --output "$output/comparison" \
    --font "$font" --workload tools/layoutperformance/data/encoding.tsv

# Restore the regular application build after the comparison.
MATHML_MOTIF_ENCODINGS=native scripts/build-android.sh
gradle --no-daemon -p android -Pkotlin.compiler.execution.strategy=in-process assembleRelease
