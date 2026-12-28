#!/usr/bin/env bash
# Assembles the archive of the Windows SDK that a release carries for one architecture,
# dist/math-motif-RID.zip, from the library that scripts/build-windows.sh --target TARGET built: the
# headers, the DLL and its import library, the CMake package for VERSION, the license and the notices.
# Puts the DLL and the notices of its Rust crates in dist/runtime too, which is what
# scripts/package-nuget.sh takes for that architecture.
#
#   scripts/package-windows-sdk.sh TARGET RID VERSION
#
# TARGET and RID are x86_64-pc-windows-msvc and win-x64, or aarch64-pc-windows-msvc and win-arm64.
set -euo pipefail

usage='usage: scripts/package-windows-sdk.sh TARGET RID VERSION'
target=${1:?$usage}
rid=${2:?$usage}
version=${3:?$usage}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "VERSION is MAJOR.MINOR.PATCH, such as 1.0.0" >&2; exit 2; }
cd "$(dirname "$0")/.."

library="$PWD/src/target/$target/release"
sdk=dist/sdk
# Only what this run puts there goes into the archive.
rm -rf "$sdk" dist/runtime
mkdir -p "$sdk/include" "$sdk/lib" "$sdk/bin" "$sdk/licenses" dist/runtime
cp src/bindings/windows/cpp/include/math_motif.hpp src/capi/include/math_motif.h src/bindings/windows/native/include/math_motif_windows.h "$sdk/include/"
cp "$library/math_motif_windows.dll.lib" "$sdk/lib/"
cp "$library/math_motif_windows.dll" "$sdk/bin/"
cp "$library/math_motif_windows.dll" dist/runtime/
cp LICENSE "$sdk/"
cp doc/licenses/* "$sdk/licenses/"
source scripts/backend-options.sh windows
python tools/rust/crate_licenses.py --manifest src/bindings/windows/native/Cargo.toml --target "$target" "${mathml_cargo_backend_features[@]}" --output "$sdk/licenses/RUST-CRATES.txt"
cp "$sdk/licenses/RUST-CRATES.txt" dist/runtime/
cmake -DSDK_DIR="$PWD/$sdk" -DRID="$rid" -DVERSION="$version" -P src/bindings/windows/cpp/cmake/package-sdk.cmake
# The library is a shipped one: without the hook of the panic tests.
python scripts/check_test_hooks.py "$sdk" dist/runtime
python -c "import shutil; shutil.make_archive('dist/math-motif-$rid', 'zip', 'dist/sdk')"
