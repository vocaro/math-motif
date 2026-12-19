#!/usr/bin/env bash
# Build both implementations of a selected component and benchmark them on the same Android device.
# The caller reserves the device or emulator, and provides ANDROID_HOME and ANDROID_NDK_HOME.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
output=${1:?usage: android-backend-comparison.sh OUTPUT [encoding|graphemes|bidi|xml|ink]}
component=${2:-encoding}
case $component in
    encoding) selection=MATHML_MOTIF_ENCODINGS ;;
    graphemes) selection=MATHML_MOTIF_GRAPHEMES ;;
    bidi) selection=MATHML_MOTIF_BIDI ;;
    xml) selection=MATHML_MOTIF_XML ;;
    ink) selection=MATHML_MOTIF_INK ;;
    *) echo "unknown component: $component" >&2; exit 2 ;;
esac
mkdir -p "$output"
output=$(cd "$output" && pwd)
cd "$root"
adb="${ANDROID_HOME:?name the Android SDK}/platform-tools/adb"
font=rust/target/test-fonts/STIXTwoMath.otf
[[ -f $font ]] || scripts/fetch-test-fonts.sh rust/target/test-fonts

failed=0
for backend in native rust; do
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
            PATH="$(dirname "$adb"):$PATH" ANDROID_API=31 scripts/android-cargo.sh test --manifest-path rust/Cargo.toml \
            --locked --target "$target" -p mathml-motif --no-default-features --features "$features" \
            --lib "$audit" -- --nocapture > "$output/$backend/audit.log" 2>&1
        tail -20 "$output/$backend/audit.log"
        if [[ $component == bidi ]]; then
            CARGO=$(rustup which --toolchain 1.95.0 cargo) RUSTC=$(rustup which --toolchain 1.95.0 rustc) \
                PATH="$(dirname "$adb"):$PATH" ANDROID_API=31 MATHML_FONT_DIRECTORY="$root/rust/target/test-fonts" \
                MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf" MATHML_REQUIRE_FONT_ORACLE=1 \
                scripts/android-cargo.sh test --manifest-path rust/Cargo.toml --locked --target "$target" -p mathml-motif --no-default-features \
                --features "$features,encodings,system-fonts" --test layout --test shaping > "$output/$backend/core-tests.log" 2>&1
            tail -10 "$output/$backend/core-tests.log"
        fi
    fi
    MATHML_MOTIF_BIDI=rust MATHML_MOTIF_XML=rust MATHML_MOTIF_INK=rust env "$selection=$backend" scripts/build-android.sh
    gradle --no-daemon -p android -PperformanceProbe -Pkotlin.compiler.execution.strategy=in-process assembleRelease assembleReleaseAndroidTest
    apk=$(find android/build/outputs/apk/androidTest/release -name '*.apk' | head -1)
    cp "$apk" "$output/$backend/probe.apk"
    cp android/build/outputs/aar/mathml-motif-release.aar "$output/$backend/package.aar"
    "$adb" install -r "$output/$backend/probe.apk"
    if ! "$adb" shell am instrument -w -r -e requireFonts true \
        com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner > "$output/$backend/package-tests.log"; then
        [[ $component == ink ]] || exit 1
        failed=1
    fi
    if ! grep -Eq 'OK \([1-9][0-9]* tests?\)' "$output/$backend/package-tests.log"; then
        [[ $component == ink ]] || exit 1
        failed=1
    fi
done

python3 - "$output" "$adb" "$component" <<'PY'
import json
from pathlib import Path
import sys
output, adb, component = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
command = ('set -e; "$1" install -r "$2"; "$1" shell am instrument -w -r -e performanceProbe true '
           f'-e requireFonts true -e workload {component}.tsv -e count 200 -e rounds 5 '
           '-e class com.vocaro.mathmlmotif.PackageProbe com.vocaro.mathmlmotif.test/androidx.test.runner.AndroidJUnitRunner')
config = [{"name": backend, "command": ["bash", "-c", command, "package-probe", adb, str(output / backend / "probe.apk")],
           "artifacts": {"aar": str(output / backend / "package.aar")}} for backend in ("native", "rust")]
(output / "builds.json").write_text(json.dumps(config, indent=2) + "\n")
PY
comparison_options=()
if [[ $component == ink ]]; then comparison_options=(--allow-result-differences); fi
python3 tools/layoutperformance/platform_probe.py ${comparison_options[@]+"${comparison_options[@]}"} --compare "$output/builds.json" --output "$output/comparison" \
    --font "$font" --workload "tools/layoutperformance/data/$component.tsv"

# Restore the regular application build after the comparison.
env "$selection=auto" scripts/build-android.sh
gradle --no-daemon -p android -Pkotlin.compiler.execution.strategy=in-process assembleRelease
exit "$failed"
