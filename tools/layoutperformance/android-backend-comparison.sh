#!/usr/bin/env bash
# Build both implementations of a selected component and benchmark them on the same Android device.
# The caller reserves the device or emulator, and provides ANDROID_HOME and ANDROID_NDK_HOME.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
output=${1:?usage: android-backend-comparison.sh OUTPUT [encoding|graphemes|bidi|xml|combined]}
component=${2:-encoding}
backends=(native rust)
workload=$component.tsv
runs=3
case $component in
    encoding) selection=MATHML_MOTIF_ENCODINGS ;;
    graphemes) selection=MATHML_MOTIF_GRAPHEMES ;;
    bidi) selection=MATHML_MOTIF_BIDI ;;
    xml) selection=MATHML_MOTIF_XML ;;
    combined) backends=(auto rust); workload=formulas.tsv; runs=8 ;;
    *) echo "unknown component: $component" >&2; exit 2 ;;
esac
mkdir -p "$output"
output=$(cd "$output" && pwd)
cd "$root"
adb="${ANDROID_HOME:?name the Android SDK}/platform-tools/adb"
font=src/target/test-fonts/STIXTwoMath.otf
[[ -f $font ]] || scripts/fetch-test-fonts.sh src/target/test-fonts

for backend in "${backends[@]}"; do
    mkdir -p "$output/$backend"
    if [[ $component == bidi || $component == graphemes ]]; then
        case $("$adb" shell getprop ro.product.cpu.abi | tr -d '\r') in
            arm64-v8a) target=aarch64-linux-android ;;
            x86_64) target=x86_64-linux-android ;;
            *) echo "unsupported audit device ABI" >&2; exit 2 ;;
        esac
        audit=bidi
        features=rust-graphemes,"$backend-bidi",rust-xml
        if [[ $component == graphemes ]]; then features="$backend-graphemes,rust-bidi,rust-xml"; audit=grapheme; fi
        CARGO=$(rustup which --toolchain 1.95.0 cargo) RUSTC=$(rustup which --toolchain 1.95.0 rustc) \
            PATH="$(dirname "$adb"):$PATH" ANDROID_API=31 scripts/android-cargo.sh test --manifest-path src/Cargo.toml \
            --locked --target "$target" -p mathml-motif --no-default-features --features "$features" \
            --lib "$audit" -- --nocapture > "$output/$backend/audit.log" 2>&1
        tail -20 "$output/$backend/audit.log"
        if [[ $component == bidi ]]; then
            CARGO=$(rustup which --toolchain 1.95.0 cargo) RUSTC=$(rustup which --toolchain 1.95.0 rustc) \
                PATH="$(dirname "$adb"):$PATH" ANDROID_API=31 MATHML_FONT_DIRECTORY="$root/src/target/test-fonts" \
                MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf" MATHML_REQUIRE_FONT_ORACLE=1 \
                scripts/android-cargo.sh test --manifest-path src/Cargo.toml --locked --target "$target" -p mathml-motif --no-default-features \
                --features "$features,encodings,system-fonts" --test layout --test shaping > "$output/$backend/core-tests.log" 2>&1
            tail -10 "$output/$backend/core-tests.log"
        fi
    fi
    if [[ $component == combined ]]; then
        MATHML_MOTIF_ENCODINGS=$backend MATHML_MOTIF_GRAPHEMES=$backend MATHML_MOTIF_BIDI=$backend \
            MATHML_MOTIF_XML=$backend MATHML_MOTIF_INK=$backend scripts/build-android.sh
    else
        MATHML_MOTIF_BIDI=rust MATHML_MOTIF_XML=rust MATHML_MOTIF_INK=rust env "$selection=$backend" scripts/build-android.sh
    fi
    gradle --no-daemon -p src/bindings/android -PperformanceProbe -Pkotlin.compiler.execution.strategy=in-process assembleRelease assembleReleaseAndroidTest
    apk=$(find src/bindings/android/build/outputs/apk/androidTest/release -name '*.apk' | head -1)
    cp "$apk" "$output/$backend/probe.apk"
    cp src/bindings/android/build/outputs/aar/mathml-motif-release.aar "$output/$backend/package.aar"
    "$adb" install -r "$output/$backend/probe.apk"
    "$adb" shell am instrument -w -r -e requireFonts true \
        com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner > "$output/$backend/package-tests.log"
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
           '-e class com.vocaro.mathmlmotif.PackageProbe com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner')
config = [{"name": backend, "command": ["bash", "-c", command, "package-probe", adb, str(output / backend / "probe.apk")],
           "artifacts": {"aar": str(output / backend / "package.aar")}} for backend in backends]
(output / "builds.json").write_text(json.dumps(config, indent=2) + "\n")
PY
python3 tools/layoutperformance/platform_probe.py --compare "$output/builds.json" --output "$output/comparison" \
    --font "$font" --workload "tools/layoutperformance/data/$workload" --runs "$runs"

# Restore the regular application build after the comparison.
if [[ $component == combined ]]; then
    MATHML_MOTIF_ENCODINGS=auto MATHML_MOTIF_GRAPHEMES=auto MATHML_MOTIF_BIDI=auto \
        MATHML_MOTIF_XML=auto MATHML_MOTIF_INK=auto scripts/build-android.sh
else
    env "$selection=auto" scripts/build-android.sh
fi
gradle --no-daemon -p src/bindings/android -Pkotlin.compiler.execution.strategy=in-process assembleRelease
