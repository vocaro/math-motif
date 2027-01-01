#!/usr/bin/env bash
# Git Bash in the Windows 11 ARM64 guest. The caller has unpacked the candidate in a fresh directory.
set -euo pipefail
cd "$(dirname "$0")/.."
echo "Windows $(uname -m)"
export CARGO_HOME=C:/mm/cargo RUSTUP_HOME=C:/mm/rustup
export RUSTFLAGS="-D warnings" DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
export MATHML_FONT_DIRECTORY=C:/mm/fonts
export MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf latinmodern-math.otf"
export MATHML_REQUIRE_FONT_ORACLE=1
vs=$("/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -products '*' -latest -property installationPath | tr -d '\r')
cmake_bin="$(cygpath -u "$vs")/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin"
export PATH="/c/mm/cargo/bin:$cmake_bin:/c/Program Files/dotnet:/c/Program Files/Python313-arm64:$PATH"
RUSTUP_TOOLCHAIN=$(sed -n 's/^channel = "\(.*\)"/\1/p' src/rust-toolchain.toml)
export RUSTUP_TOOLCHAIN
target=aarch64-pc-windows-msvc
root=$(cygpath -m "$PWD")
release="$root/src/target/$target/release"
panics="$root/src/target/panics/$target/debug"
cpp=src/target/windows-cpp
project=src/bindings/windows/dotnet/MathMotif.Tests
tests=(cargo test --manifest-path src/Cargo.toml --locked --target "$target")
bindings=(--package math-motif-windows)
step() {
    echo "=== $1"
    shift
    "$@"
}
# Windows 11 on ARM runs x64 executables under emulation. Require the native integration
# suite for each feature set before building the ARM64 packages.
export MATH_MOTIF_TRACE_FONTS=1
x64=(cargo test --manifest-path src/Cargo.toml --locked --target x86_64-pc-windows-msvc --package math-motif-windows --test windows)
step x-shipped "${x64[@]}" --no-default-features --features latex,mathml
step x-defaults "${x64[@]}"
step x-encodings "${x64[@]}" --features rust-encodings
step library bash scripts/build-windows.sh --target "$target"
python scripts/check_test_hooks.py "$release/math_motif_windows.dll"
bash scripts/build-panic-tests.sh windows "$target"
cmake -S src/bindings/windows/cpp -B "$cpp" -A ARM64 -DMATH_MOTIF_LIBRARY_DIR="$release" -DMATH_MOTIF_PANIC_LIBRARY_DIR="$panics"
# Require MSVC rather than accepting a portable generator found earlier on PATH.
grep -q 'set(CMAKE_CXX_COMPILER_ID "MSVC")' "$cpp"/CMakeFiles/*/CMakeCXXCompiler.cmake
step msvc cmake --build "$cpp" --config Release --parallel 2
step cpp ctest --test-dir "$cpp" --build-config Release --verbose --no-tests=error
export MATHML_NATIVE_LIBRARY="$release/math_motif_windows.dll"
step dotnet dotnet run --project "$project" --property:UseSharedCompilation=false
MATHML_NATIVE_LIBRARY="$panics/math_motif_windows.dll" step panic dotnet run --no-build --project "$project" -- --panics
# Run the tests with the system backends as well as with the workspace defaults.
step shipped "${tests[@]}" "${bindings[@]}" --no-default-features --features latex,mathml
step defaults "${tests[@]}"
step encodings "${tests[@]}" "${bindings[@]}" --features rust-encodings
MATH_MOTIF_ENCODINGS=rust MATH_MOTIF_INK=rust bash scripts/build-windows.sh --target "$target"
cp "$MATHML_NATIVE_LIBRARY" "$cpp/Release/"
step cpp-rust ctest --test-dir "$cpp" --build-config Release --verbose --no-tests=error
step dotnet-rust dotnet run --no-build --project "$project"
echo '=== complete'
