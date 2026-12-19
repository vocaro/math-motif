# Contributing to MathML Motif

Thank you for helping. Open an issue to discuss a larger change before you start, and keep a change
focused on one thing.

## Repository layout

- `src/core/` holds the portable Rust layout, parsing, and speech engine.
- `src/capi/` holds the shared C ABI. The workspace manifest and lockfile are in `src/`.
- `src/bindings/` contains one directory each for Apple, Android, and Windows, including the
  Windows native Rust bridge alongside the C++ and C# bindings.
- `tests/apple/` holds the Swift package tests. The shared fonts, MathML corpora, and reference
  data are in `tests/fixtures/`. Other platform and crate tests follow their package conventions.
- `scripts/` and `tools/` hold the build, test, and developer tools. Swift Package Manager
  discovers the library from the root `Package.swift`.

## Requirements

- [rustup](https://rustup.rs) with the pinned Rust 1.95 toolchain for the shared core.
- Apple builds use macOS 27, Xcode 27 and Swift 6.2.
- Android builds use Gradle, the Android SDK and NDK described in the [Android guide](doc/android.md#building).
- Windows builds use Visual Studio's C++ toolchain, CMake and .NET 10 as described in the [Windows guide](doc/windows.md#building-and-testing).

## Setup

Git does not have the built Rust core. For Apple development, after a clone and after any change to the shared Rust
core or C interface, build it:

```sh
scripts/build-rust-core.sh --setup   # once per Mac: installs the pinned Rust and its Apple targets
scripts/build-rust-core.sh           # after a clone or a change to the Rust core
```

Never commit the built library, and never add it to a release by hand.

Install the Git hooks once per clone. They only warn when the built core is older than the sources:

```sh
git config core.hooksPath scripts/hooks
```

## Testing

Run the Swift tests in debug and in release:

```sh
swift test --jobs 2
swift test --jobs 2 -c release -Xswiftc -enable-testing
```

To verify the all-Rust configuration through the Swift package, run the separate Queuekeeper lane
after the default gate. The lane rebuilds the linked core with every Rust backend override and
runs the macOS debug, macOS optimized, and iOS simulator suites. The Android and Windows hosted
test workflows also exercise both the default and all-Rust application builds.

```sh
qk run gate-apple-rust
```

Run the Rust tests:

```sh
cargo test --manifest-path src/Cargo.toml --locked
```

Many of them use fonts and return early without them: STIX Two Math and STIX Two Text from macOS's
font folder, and Noto Sans Arabic, Noto Sans Hebrew and Liberation Sans, which no system has by
default. Fetch them, pinned and checked by hash, and name their folder (macOS has the STIX Two
fonts itself, and finds the others in `src/target/test-fonts`):

```sh
scripts/fetch-test-fonts.sh /tmp/fonts
MATHML_FONT_DIRECTORY=/tmp/fonts \
MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf" \
    cargo test --manifest-path src/Cargo.toml --locked
```

`MATHML_REQUIRE_FONTS` makes a test that is missing one of those fonts fail instead. The shaping
fixtures were recorded with CoreText against the fetched Noto fonts, and Liberation Sans stands in for
Arial where macOS's is absent. On Linux the core needs fontconfig's headers to build (Debian's
`libfontconfig-dev`), one shaping case needs an installed Chinese font to fall back to, such as
`fonts-wqy-microhei`, and one test looks up Liberation Sans by its family name, which Debian's
`fonts-liberation` installs. Android's own Roboto serves that test there.

To run them on an Android device or emulator that `adb` reaches, name the NDK and build through
`scripts/android-cargo.sh`, which copies each test and the files it reads to the device:

```sh
ANDROID_NDK_HOME=/path/to/ndk MATHML_FONT_DIRECTORY=/tmp/fonts \
    scripts/android-cargo.sh test --manifest-path src/Cargo.toml --locked --target aarch64-linux-android
```

The Android package (`src/bindings/android/`) has tests of its own, which run on a device or emulator too, and the
Windows packages (`src/bindings/windows/`) have tests that run on any system for what needs no Windows:
[Android](doc/android.md#building) and [Windows](doc/windows.md#building-and-testing) say how.

That is all a contributor needs. Maintainers also run the full release gate, `python3 scripts/gate.py`,
whose lanes are in [queuekeeper.json](queuekeeper.json), through
[Queuekeeper](https://github.com/vocaro/queuekeeper). It adds an iOS simulator run, the external
validation corpora and the documentation checks; [doc/gate-measurements.md](doc/gate-measurements.md)
explains its time bounds.

## Pull requests

Open an issue first for anything larger than a small fix, so that we can agree on the change before you
spend time on it. Then open a pull request as usual, having run the commands above.

This repository lands on `main` through Queuekeeper's merge queue, not by merging pull requests. Once a
pull request is accepted, a maintainer lands its commits through the queue, with your authorship kept,
and closes the pull request. On each pull request, GitHub's runners test the Rust core on Linux, on an Android emulator and on
Windows, with the Android and Windows packages, and build it for WebAssembly.
They do not have the macOS and Xcode versions the Swift suites need, so the gate tests your commits on
the maintainer's Macs when they land.

Windows native tests run on the GitHub Actions x64 and ARM64 runners. The
[Windows workflow](.github/workflows/windows.yml) tests the SDK and the Rust encoding override, and
the [encoding comparison workflow](.github/workflows/encoding-backends.yml) measures both backends
on the same runner. To qualify a topic branch from a Mac checkout, push it and dispatch the Windows
workflow with `gh workflow run windows.yml --ref BRANCH`. The results are available in Actions.

## Releasing

On a Mac, run `scripts/package-release.sh VERSION` to create the Apple XCFramework archive and update
`Package.swift`. Commit that change, tag it `vVERSION`, and create the GitHub release with the archive.
The [Android and Windows release workflow](.github/workflows/release-artifacts.yml) builds and attaches
the Android AAR archive, Windows x64 and ARM64 SDK archives, and the .NET NuGet package after the
release is published. A maintainer can also dispatch that workflow for a version to verify the
packages as workflow artifacts before publishing a release.

## Style

- Use American spelling, except in localized user-facing text.
- Change behavior and its tests together. Do not edit the pinned fixtures under
  `tests/fixtures/ExternalFixtures/` to make a test pass; the manifests record where they
  came from.
- Keep the documentation in `doc/` and the code comments true to the code, and add attribution
  under `doc/licenses/` for any third-party material you adapt.

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE).

To report a security problem, see [SECURITY.md](SECURITY.md) instead of opening an issue.
