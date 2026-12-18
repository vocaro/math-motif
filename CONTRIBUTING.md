# Contributing to MathML Motif

Thank you for helping. Open an issue to discuss a larger change before you start, and keep a change
focused on one thing.

## Requirements

- macOS 27 with Xcode 27 and Swift 6.2.
- [rustup](https://rustup.rs). The core is written in Rust, and the Swift package links it.

## Setup

Git does not have the built Rust core. After a clone, and after any change to `rust/`, build it:

```sh
scripts/build-rust-core.sh --setup   # once per Mac: installs the pinned Rust and its Apple targets
scripts/build-rust-core.sh           # after a clone or a change to rust/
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

Run the Rust tests:

```sh
cargo test --manifest-path rust/Cargo.toml --locked
```

Many of them use STIX Two Math and STIX Two Text from macOS's font folder and return early without
them. Elsewhere, fetch the same fonts, pinned and checked by hash, and name their folder:

```sh
scripts/fetch-test-fonts.sh /tmp/stix
MATHML_FONT_DIRECTORY=/tmp/stix MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf" \
    cargo test --manifest-path rust/Cargo.toml --locked
```

`MATHML_REQUIRE_FONTS` makes a test that is missing one of those fonts fail instead. On Linux the
core needs fontconfig's headers to build (Debian's `libfontconfig-dev`), and one shaping case needs an
installed Chinese font to fall back to, such as `fonts-wqy-microhei`.

To run them on an Android device or emulator that `adb` reaches, name the NDK and build through
`scripts/android-cargo.sh`, which copies each test and the files it reads to the device:

```sh
ANDROID_NDK_HOME=/path/to/ndk MATHML_FONT_DIRECTORY=/tmp/stix \
    scripts/android-cargo.sh test --manifest-path rust/Cargo.toml --locked --target aarch64-linux-android
```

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
and closes the pull request. On each pull request, GitHub's runners test the Rust core on Linux and on an Android emulator, and
build it for WebAssembly.
They do not have the macOS and Xcode versions the Swift suites need, so the gate tests your commits on
the maintainer's Macs when they land.

## Style

- Use American spelling, except in localized user-facing text.
- Change behavior and its tests together. Do not edit the pinned fixtures under
  `Tests/MathMLMotifTests/ExternalFixtures/` to make a test pass; the manifests record where they
  came from.
- Keep the documentation in `doc/` and the code comments true to the code, and add attribution
  under `doc/licenses/` for any third-party material you adapt.

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE).

To report a security problem, see [SECURITY.md](SECURITY.md) instead of opening an issue.
