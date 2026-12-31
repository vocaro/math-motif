#!/usr/bin/env bash
# Builds the archive of the Android package that a release carries, dist/math-motif-android.zip: the AAR
# with the native library for both ABIs, the license and the notices. Stages the Maven publications of
# the package and of its STIX Two Math companion for VERSION in src/bindings/android/build/maven-staging,
# and checks them. It also builds the package's instrumented tests for the release variant, which test the
# AAR on a device. It publishes nothing.
# Name the NDK in ANDROID_NDK_HOME. Gradle finds the SDK as it does for the package's own build.
#
#   scripts/package-android.sh VERSION
set -euo pipefail

version=${1:?usage: scripts/package-android.sh VERSION}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "VERSION is MAJOR.MINOR.PATCH, such as 1.0.0" >&2; exit 2; }
cd "$(dirname "$0")/.."

scripts/build-android.sh
scripts/fetch-test-fonts.sh src/target/test-fonts
# Only what this run puts there goes into the archive.
rm -rf dist/android
mkdir -p dist/android/licenses
cp LICENSE dist/android/
cp doc/licenses/* dist/android/licenses/
source scripts/backend-options.sh android
python3 tools/rust/crate_licenses.py --target aarch64-linux-android "${mathml_cargo_backend_features[@]}" --output dist/android/licenses/RUST-CRATES.txt
gradle -p src/bindings/android -PperformanceProbe -PmathMotifVersion="$version" -PmathMotifRustNotices="$PWD/dist/android/licenses/RUST-CRATES.txt" assembleRelease assembleReleaseAndroidTest publishReleasePublicationToStagingRepository
cp src/bindings/android/build/outputs/aar/math-motif-release.aar dist/android/math-motif.aar
repository="$PWD/src/bindings/android/build/maven-staging"
gradle -p src/bindings/android/font-stix -PmathMotifVersion="$version" publishReleasePublicationToStagingRepository
python3 scripts/maven_bundle.py "$repository" "$version" --aar dist/android/math-motif.aar --companion
# The libraries are shipped ones: without the hook of the panic tests.
python3 scripts/check_test_hooks.py dist/android "$repository"
python3 - <<'PY'
from pathlib import Path
import shutil, zipfile
root = Path('dist/android')
with zipfile.ZipFile(root / 'math-motif.aar') as archive:
    libraries = {name for name in archive.namelist() if name.startswith('jni/') and name.endswith('.so')}
    if libraries != {'jni/arm64-v8a/libmath_motif.so', 'jni/x86_64/libmath_motif.so'}:
        raise SystemExit(f'Unexpected native libraries in the Android package: {sorted(libraries)}')
shutil.make_archive('dist/math-motif-android', 'zip', root)
PY
