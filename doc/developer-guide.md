# Developer guide

Start with [Contributing](../CONTRIBUTING.md) for the review process and [the user guide](user-guide.md) for the behavior the bindings share. Run commands from the repository root unless a section specifies a different directory.

| Task | Sections |
| --- | --- |
| Find the code | [Repository layout](#repository-layout) · [Requirements](#requirements) |
| Build a binding | [Apple](#apple-builds) · [Android](#android-builds) · [Windows](#windows-builds) · [Parity](#binding-parity) |
| Check a change | [Running tests](#running-tests) · [Gate bounds](#gate-bounds) · [Performance](performance.md) |
| Trace the [Rust core](#rust-core) | [Parser](#parser) · [Operator dictionary](#operator-dictionary) · [Fonts](#font-layer) · [Shaping](#shaping) · [Layout](#layout) · [Display list](#display-list) · [Speech](#speech) |
| Embed the engine | [C interface](#c-interface) · [Regenerate the header](#regenerating-the-c-header) · [Native backends](#native-backends) |
| Check reference data | [Stack tests](#worker-stack-coverage) · [Direction tests](#bidirectional-text-regressions) · [External validation](#external-mathml-validation) · [Bundled corpora](#bundled-corpora) · [Speech tests](#testing-custom-vocabularies) · [Wording audit](speech-wording-audit.md) |
| Prepare a release | [README gallery](#regenerating-the-readme-gallery) · [Contact sheet](#contact-sheet) · [Releasing](#releasing) · [Notices](licenses/THIRD_PARTY_NOTICES.md) |

## Repository layout

- `src/core/` holds the portable Rust layout, parsing, and speech engine.
- `src/capi/` holds the shared C ABI. The workspace manifest and lockfile are in `src/`.
- `src/bindings/` contains one directory each for Apple, Android, and Windows, including the Windows native Rust bridge alongside the C++ and C# bindings.
- `tests/apple/` holds the Swift package tests. The shared fonts, MathML corpora, and reference data are in `tests/fixtures/`. Other platform and crate tests follow their package conventions.
- `scripts/` and `tools/` hold the build, test, and developer tools. Swift Package Manager discovers the library from the root `Package.swift`.

## Requirements

- [rustup](https://rustup.rs) with the pinned Rust 1.95 toolchain for the shared core.
- The Apple gate uses macOS 27 and Xcode 27. The [Swift package](../Package.swift) requires Swift 6.2 or later and supports iOS and iPadOS 17 or later and macOS 14 or later on arm64.
- Android builds use Gradle, the Android SDK and NDK described in the [Android guide](#android-builds).
- Windows builds use Visual Studio's C++ toolchain, CMake and .NET 10 as described in the [Windows guide](#windows-builds).

## Apple builds

For a source checkout, build the core after cloning and after any change to the Rust core or C interface. The script writes `CMathMotif.xcframework` under `src/bindings/apple/generated/`. [Package.swift](../Package.swift) automatically uses that copy when present.

```sh
scripts/build-rust-core.sh --setup   # once per Mac: installs the pinned Rust and its Apple targets
scripts/build-rust-core.sh           # after a clone or a change to the Rust core
```

Never commit the built library, and never add it to a release by hand.

Install the Git hooks once per clone. They only warn when the built core is older than the sources:

```sh
git config core.hooksPath scripts/hooks
```

Keep the path relative so that each worktree runs its own copy of the hooks. When Claude Code creates a worktree, it can replace the relative path in the clone's shared configuration with the absolute path of the main checkout's hooks. A worktree can also have an override that hides the shared setting.

At session start, [Claude Code](../.claude/settings.json) and [Codex](../.codex/hooks.json) run `qk doctor --hooks` in the worktree. Review the command in `/hooks` before trusting it in Codex. To check a worktree by hand, run `qk doctor --hooks` there. It restores the relative path from [queuekeeper.json](../queuekeeper.json), clears an override pointing to the main checkout's hooks, and warns if the path names another folder.

The default build targets Apple silicon Macs, the iOS simulator and iOS devices. Use `scripts/build-rust-core.sh macos` for just the Mac. The script reuses an up-to-date build. Run `scripts/build-rust-core.sh --check` to check freshness without rebuilding. The hooks do this after checkout, merge and rebase.

The wrapper is `src/bindings/apple/Sources/MathMotif/RustCore`. It copies the tree into the core, finds the fonts with CoreText, the math font's fallbacks among them, and turns the core's commands into the boxes that the package draws.

### In an app

To try changes in an app, add the checkout as a local Swift package after building the core. The local dependency takes precedence over a dependency with the same package identity from a remote URL. SwiftPM may warn about the duplicate.

In a tree that a host builds, one list of children may be under many parents. The core has every element apart, so the `MMLTree` that the wrapper hands a tree over through takes at most four times the node bound, and the wrapper refuses to lay out a tree with more.

### Consumer check

[src/bindings/apple/tests/consumer](../src/bindings/apple/tests/consumer) is an application that depends on the released package and builds for macOS 14 and iOS 17. It checks parsing, layout, the scripts of a stretched integral, drawing, speech and font selection, and exits with a nonzero status if a check fails.

```sh
src/bindings/apple/tests/consumer/run.sh macos
src/bindings/apple/tests/consumer/run.sh ios                    # builds and links for devices
src/bindings/apple/tests/consumer/run.sh ios-simulator <UDID>   # a booted simulator
```

`MATH_MOTIF_VERSION` selects a release (by default the version in `src/core/Cargo.toml`), `MATH_MOTIF_PACKAGE_PATH` uses a checkout instead, and `DEVELOPER_DIR` selects the Xcode. The script prints the compiler, the package version, the binary's minimum OS and, for a run, the OS version.

The script checks the binary's deployment target even when it only builds. Correctness and performance checks run on current, locally installed systems. Support at the declared minimums is assumed unless a bug report calls for testing on a specific older version.

## Running tests

### Swift tests

Run both configurations on macOS.

```sh
swift test --jobs 2
swift test --jobs 2 -c release -Xswiftc -enable-testing
```

If the iOS simulator reports missing files under `tests/apple` or `tests/fixtures` that macOS can open, run `ls -1` at the repository root. SwiftPM puts lowercase `tests` in `#filePath`. The simulator requires the case on disk to match, even when the Mac accepts both spellings and Git reports a clean checkout.

If the directory is named `Tests`, correct its spelling and verify the checkout on that Mac. The command checks that both names refer to the same directory before renaming it.

```sh
python3 -c 'import os; os.path.samefile("Tests", "tests") and os.rename("Tests", "tests")'
qk run --here gate-ios
```

To verify the all-Rust configuration through the Swift package, run the separate Queuekeeper lane after the default gate. The lane rebuilds the linked core with every Rust backend override and runs the macOS debug, macOS optimized, and iOS simulator suites. The Android and Windows hosted test workflows also exercise both the default and all-Rust application builds.

```sh
qk run gate-apple-rust
```

### Rust tests

Run the workspace tests from the repository root.

```sh
cargo test --manifest-path src/Cargo.toml --locked
```

The tests in `src/core/tests` are crates of their own, so they see only what is public. What they need of the engine beyond the API is in `math_motif::internals`, which the `internals` feature adds: the operator dictionary, shaping, lengths, math variants and the MATH table's reader. The crate names itself among its development dependencies with that feature, so every build of its tests has it and no other build does. Add what a new test needs to `src/core/src/internals.rs` and leave its module private. A function that only the tests call has `#[cfg(feature = "internals")]`, or a build without the feature warns that nothing uses it.

Many of them use fonts and return early without them: STIX Two Math and STIX Two Text from macOS's font folder, and Noto Sans Arabic, Noto Sans Hebrew, Liberation Sans and Latin Modern Math, which macOS does not have. Fetch them, pinned and checked by hash, and name their folder (macOS has the STIX Two fonts itself, and finds the others in `src/target/test-fonts`):

```sh
scripts/fetch-test-fonts.sh /tmp/fonts
MATHML_FONT_DIRECTORY=/tmp/fonts \
MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf latinmodern-math.otf" \
    cargo test --manifest-path src/Cargo.toml --locked
```

`MATHML_REQUIRE_FONTS` makes a test that is missing one of those fonts fail instead. The shaping fixtures were recorded with CoreText against the fetched Noto fonts, and Liberation Sans stands in for Arial where macOS's is absent. On Linux the core needs fontconfig's headers to build (Debian's `libfontconfig-dev`), one shaping case needs an installed Chinese font to fall back to, such as `fonts-wqy-microhei`, and one test looks up Liberation Sans by its names, which Debian's `fonts-liberation` installs. Android's own Roboto serves that test there.

From the checkout root, run the gate's Rust lane with Queuekeeper and [rustup](https://rustup.rs):

```sh
qk run gate-rust-core
```

The lane runs the workspace tests, tests the `math-motif` crate as packaged for crates.io and tests the C interface with each input format alone. Each uses the Rust version pinned by `scripts/build-rust-core.sh`. The gate's other lanes test the whole package on the core they build. In the gate and in the hosted workflows a Rust warning is an error, and a font in the list above that is missing fails its tests.

To run just the workspace tests, use `qk admit -- scripts/build-rust-core.sh --test`. The script passes arguments after `--test` to the pinned `cargo test`. For example, to run the layout tests:

```sh
qk admit -- scripts/build-rust-core.sh --test --test layout
```

To repeat the single-format tests, run:

```sh
scripts/build-rust-core.sh --test-mathml-only
scripts/build-rust-core.sh --test-latex-only
```

To run them on an Android device or emulator that `adb` reaches, name the NDK and build through `scripts/android-cargo.sh`. It copies each test and the files it reads to the device. A panic's backtrace there names files and lines, but the tests carry no other debug information. To step through one in a debugger, set `CARGO_PROFILE_DEV_DEBUG=full` too:

```sh
ANDROID_NDK_HOME=/path/to/ndk MATHML_FONT_DIRECTORY=/tmp/fonts \
    scripts/android-cargo.sh test --manifest-path src/Cargo.toml --locked --target aarch64-linux-android
```

The device gets `tests/fixtures` and the fonts in `MATHML_FONT_DIRECTORY`, and nothing else of the checkout. A test therefore finds a file of the repository through `common::repository()` in `src/core/tests/common/mod.rs`, never through `CARGO_MANIFEST_DIR`, which is a path on the machine that built the test. A test that reads sources, compiles C or needs anything else the device lacks has `#[cfg(not(target_os = "android"))]`, and so has every item that only such tests use: the Android build does not use it, and an unused item is a warning, which fails the build where warnings are errors. The hosted Android workflow runs the tests this way, and so does the [platform gate](#release-gate) on its own emulator before a change lands.

Where another Rust than the pinned one comes first in `PATH`, as Homebrew's, name the pinned `cargo`, `rustc` and `rustdoc` in `CARGO`, `RUSTC` and `RUSTDOC`, each as `rustup which --toolchain 1.95.0 cargo` prints it. Another `rustdoc` cannot build the documentation tests for Android, and fails with "can't find crate for `std`".

Queuekeeper users can run them on an emulator of the project's pool instead, which needs no `ANDROID_NDK_HOME`, `adb` setup or running emulator:

```sh
scripts/fetch-test-fonts.sh src/target/test-fonts
MATHML_FONT_DIRECTORY="$PWD/src/target/test-fonts" \
MATHML_REQUIRE_FONTS="STIXTwoMath.otf STIXTwoText.ttf LiberationSans-Regular.ttf NotoSansArabic-Regular.ttf NotoSansHebrew-Regular.ttf latinmodern-math.otf" \
    qk android cargo --image "system-images;android-35;default;arm64-v8a" \
    test --manifest-path src/Cargo.toml --locked -p math-motif
```

`qk android cargo` builds with the NDK that `android.cargo` in [queuekeeper.json](../queuekeeper.json) names, takes an emulator when the first test program is ready to run, copies `tests/fixtures` and the font folder to it, and releases it at the end. Without `MATHML_FONT_DIRECTORY` the tests that need its fonts return early and still count as passed; `MATHML_REQUIRE_FONTS` makes them fail instead. Queuekeeper admits the command itself, and keeps the run on this Mac while the shell sets a variable that matches `MATHML_*` (listed under `android.cargo.pass` in `queuekeeper.json`), since a shell's variables do not go to another Mac. `--image` names an installed system image. Without it, Queuekeeper uses its own default, an API 36 image, which must be in the SDK that `ANDROID_HOME` names. The tests are built for API level 24, as `scripts/android-cargo.sh` builds them; put `--api 31` before `test` to build for the level that the packaged library is built for. This is a local check: the hosted workflow and the platform gate use `scripts/android-cargo.sh`.

For the binding tests, see [Android builds](#android-builds) and [Windows builds](#windows-builds).

### Panic tests

The C interface catches a panic in the core, and each binding turns the status into its internal error. The panic tests make the core panic during a parse and a layout in Swift, Kotlin, C++ and C#. They check that the call throws that error, and that the library then gives the same results as before, on the same thread and on another. The Kotlin tests run on the host's JVM, where Android's fonts are missing, so their layouts are made to panic but never succeed.

A shipped library has no way to be made to panic, so these tests have a library of their own. The Cargo feature `test-hooks` of the C interface adds the function in [`hooks.rs`](../src/capi/src/hooks.rs), which no header declares: it makes the next call of the thread panic before its work, or the next parse or layout after it. `scripts/build-panic-tests.sh` builds that library as a debug build in `src/target/panics`, apart from every library that is shipped. On a Mac, run the tests of each binding from the repository root:

```sh
scripts/build-panic-tests.sh swift
src/target/panics/swift/panic-tests

scripts/build-panic-tests.sh kotlin
gradle -p src/bindings/android testDebugUnitTest -PmathMotifPanicLibrary="$PWD/src/target/panics/jni"

scripts/build-panic-tests.sh windows
cmake -S src/bindings/windows/cpp -B src/target/windows-cpp -DMATH_MOTIF_LIBRARY_DIR="$PWD/src/target/release" -DMATH_MOTIF_PANIC_LIBRARY_DIR="$PWD/src/target/panics/debug"
cmake --build src/target/windows-cpp --target math_motif_panic_tests --config Release
ctest --test-dir src/target/windows-cpp --build-config Release --tests-regex panic --output-on-failure
MATHML_NATIVE_LIBRARY="$PWD/src/target/panics/debug/libmath_motif_windows.dylib" \
    dotnet run --project src/bindings/windows/dotnet/MathMotif.Tests -- --panics
```

The `gate-macos-debug` lane runs the Swift tests and `gate-platform` the others. The hosted Windows workflow runs the C++ and C# tests on the Windows build of the library.

Two things keep the hook out of what is shipped. Every shipped library is a release build, and a release build with `test-hooks` does not compile. And `scripts/check_test_hooks.py` fails for a library, an archive or a folder that has the function's name or the message of its panic. The two lanes run it on the libraries that they build as the release does, the hosted Windows workflow on the DLL, and the packaging scripts on each package. The build of the panic tests runs it with `--present` on their own library, which shows that the check finds the hook where there is one.

### Fuzzing

The seeded tests in the suites, such as [`fuzz.rs`](../src/core/tests/fuzz.rs), try the same formulas in every run. The `fuzz` lane looks for new ones. It changes the shared fixtures with [libFuzzer](https://llvm.org/docs/LibFuzzer.html), under AddressSanitizer and with overflow checks, for ten minutes, and then runs the [tests of the C interface](#c-interface-tests) under AddressSanitizer:

```sh
qk run fuzz
```

[`scripts/release.py`](#releasing) runs the lane before it lands a release, and stops if it fails. Run it by hand after a change to a parser, line breaking or the loading of fonts.

[`src/fuzz`](../src/fuzz) is a workspace of its own with four targets, which run side by side:

- `mathml` and `latex` parse bytes, check that each place in the source map can be cut out of the markup, read the formula aloud and lay it out on narrow lines in STIX Two Math.
- `font` loads bytes as a font, reads its names, metrics and MATH table, and lays a formula out in it.
- `ink` loads bytes as a font, and measures and copies the outlines of its glyphs, at its defaults and at a weight.

The run fails for a crash, a fault that AddressSanitizer reports, an input that never returns, and an input over its budget of memory or CPU time, both in [`src/fuzz/src/lib.rs`](../src/fuzz/src/lib.rs). It makes each of these faults on purpose first, and exits 3 if one passes. A run goes on from the inputs that earlier runs on the same Mac found, in `src/target/fuzz` of the main checkout. The failing ones are in `failures` there.

An input that fails may show a vulnerability. Report it as [SECURITY.md](../SECURITY.md) says, not in a public issue. To give one to its target again, or to fuzz one target for a time of your choice:

```sh
qk admit --here -- scripts/fuzz.py --replay src/target/fuzz/failures/latex/FILE latex
qk admit --here -- scripts/fuzz.py --seconds 60 latex
```

A fault in the core gets a test in `src/core/tests` with the smallest markup or font that shows it. After a change of a dependency in `src/Cargo.lock`, give `src/fuzz/Cargo.lock` the same version, which `scripts/tests/test_fuzz.py` checks.

### Attribute pairs

`tests/fixtures/formulas/mathml3-attributes.json` lists the presentation elements and attributes of MathML 3, chapter 3, as pairs of formulas. A row's `markup` is the body of a `math` element (or a whole `math` element), with `@` where the attribute in `set` goes. It is compared with one other formula:

- `same`: markup that means the same, which must be drawn the same, to the same extents.
- `differs`: markup that must be drawn differently. Without either key, it is `markup` without `set`.

`section` and `expects` state what the specification asks. `width` breaks lines at that many points, and `defaults` checks the row again with `set` on an `mstyle` around the markup and on `math`. A missing-character box fails either comparison. A row with `gap` (`mstyleGap` or `mathGap` for a default) records a fault, named by its issue, or a difference that is `by design`: that comparison must fail, so a change that closes it must remove the key. A row that tests an attribute uses a value other than its default, on content the value visibly changes. `elements` lists what must have a row, and `omitted` what has none, with the reason.

Two tests read the table: `attribute_pairs.rs` in the core compares what is to be drawn, and `AttributePairTests.swift` compares drawn pixels. [Supported presentation elements and attributes](supported-attributes.md) is written from it; after changing the table, write the document again:

```sh
UPDATE_SUPPORTED_ATTRIBUTES=1 cargo test --manifest-path src/Cargo.toml --locked --test attribute_pairs
```

### Golden files

The files in `tests/fixtures/golden` record what the core does with a set of formulas. A test fails where the core differs from them.

| File | What it has |
| --- | --- |
| `layout.json` | Formulas with their layout in STIX Two Math at 20 points, or in the project's test font where `font` names it, in the default style: the size of each formula and row, the widest unbreakable unit, where each glyph starts, and what the backgrounds, images, rules and strokes of each color cover. All are in points, y down. The glyphs and colors of a row are placed from the left end of its baseline. |
| `speech.jsonl` | Trees with their readings in each built-in vocabulary, one to a line. The tests of the C interface and of the Swift, Kotlin, C++ and C# bindings read this file too. |
| `operator-dictionary.json` | Every entry of the [operator dictionary](#operator-dictionary). |

Numbers are rounded to 0.001 point and compared within 0.01. After a deliberate change to layout, speech or the dictionary, write the files again:

```sh
UPDATE_GOLDENS=1 cargo test --manifest-path src/Cargo.toml --locked --package math-motif --test layout --test speech --test operators golden
```

The command needs STIX Two Math, which macOS has. A layout that still agrees keeps its numbers, so the diff has only the cases that changed: review each, with drawings where the change can be seen, and commit the files with the change.

To add a case, add its input and run the command, which fills in the rest. For a layout, the input is `id`, `markup` and, where needed, `maximumWidth` in points. For a reading it is a line with a `tree`, as `{"tree":{"name":"mi","text":"x"}}`. `SpeechTests.kt`, `SpeechTests.cs` and the C++ `tests.cpp` state how many readings there are, so change their counts with it.

### Element boxes

`src/core/tests/elements.rs` checks `Line.elements` against what is drawn. A case marks one element with `@`. It is laid out red, so that its ink is told from the rest, and again with a yellow `mathbackground`, which paints its layout box. An element has a box in a row exactly when the row draws something red, its boxes hold that ink, they are together what is red and yellow, and each piece of background is in a box of its own. Every case is also laid out inside a sum that breaks around it, and from right to left. `ElementFrameTests.swift` compares `MathLayout.Row.elements` with the pixels a context draws.

### Ink collisions

`src/core/tests/collisions.rs` lays formulas out and fails where the ink of one part covers the ink of another. It fills the shape of each drawing command (glyph outlines, rules, strokes, filled paths and images) on 50 lines to the em and adds up what two commands share. Glyphs of one run are not compared with each other.

- **Formulas.** Seventeen schemata, such as scripts, fractions, roots, fences, enclosures and tables, are filled with 19 parts chosen for ink near their edges, in both directions, with STIX Two Math and with Latin Modern Math. Large operators are also tried inline. All pairs of parts are tried side by side in a row. A schema that sets its second part apart takes six for it (three letters, a fraction, a root and a script), and one that only sets parts side by side takes three, which keeps the test to a few seconds in debug. The formulas of `golden/layout.json`, `mathml3-attributes.json` and `input-formats.json` are scanned as well.
- **Deliberate overlaps.** Backgrounds, strikes and crossed-out digits are taken out of the markup before layout. The lines of a long division may meet at their corners.
- **Reviewed collisions.** The lists at the end of the test name each formula that may collide, with the reason or the issue. A listed formula that no longer collides fails the test: remove its entry.

### Script tests

The tests of `scripts/`, and of some of the tools in `tools/`, are Python `unittest` modules in `scripts/tests`. Run all of them, or name one module, class or test, from the repository root:

```sh
qk unittest -s scripts/tests
qk unittest -s scripts/tests test_backend_options
qk unittest -s scripts/tests test_backend_options.WindowsBuildTests
```

`scripts/tests` is not a package, so a name starts at the module, without `scripts.tests`. The commands need no `PYTHONPATH`. The `gate-checks` lane runs all of these tests with the [other first checks](#release-gate).

### Generated files and pinned versions

`scripts/tests/test_generated_files.py` runs the `--check` of each generator in `tools/rust`, which regenerates in memory and fails when the file in the repository differs: the [operator dictionary](#operator-dictionary), the mathvariant mappings, the mirrored characters and the [crate license report](licenses/RUST-CRATES.txt). A check passes only after it compared, so it fails on a machine that lacks what its generator reads:

- The operator dictionary and the mathvariant mappings need the tables of w3c/mathml-core that [mathml-core-pins.json](../tools/rust/mathml-core-pins.json) pins by revision and SHA-256. `python3 tools/rust/mathml_core.py fetch` downloads them into the gate's cache, each checked against its pin. The gate's setup runs it, so the `provision` lane fetches them before a lane runs.
- The mirrored characters need a Python whose `unicodedata` has the Unicode version that [bidi_mirrored.py](../tools/rust/bidi_mirrored.py) names. Python 3.14 has it, and the gate's tool environment is one.
- The license report needs the pinned Rust's `cargo` and Cargo's copies of the crates in `src/Cargo.lock`, which `scripts/build-rust-core.sh --setup` fetches. The check runs Cargo offline.

`scripts/tests/test_pins.py` compares what several files state:

- Every build script, workflow, action and manifest that names a Rust version names the one in [rust-toolchain.toml](../src/rust-toolchain.toml), which rustup uses for a `cargo` that runs in `src/` or below. Every file that names an NDK or a Gradle names the one in [pins.py](../scripts/pins.py), which the platform gate reads.
- The Android platform and build tools, .NET, CMake, Swift, Playwright and the Python of the gate's tools each have one file that decides their version, which `TOOLS` in the test names. The other files name the same one.
- This guide, the [user guide](user-guide.md), the README and the [sample apps' README](examples/native/README.md) name those versions too. A document may leave out the last parts of a version, as in "Rust 1.95". The versions in the performance report are those of its measurements and are not compared.
- Every `--features` list, also in those documents, names features that the Cargo manifests declare, and the platform gate checks the features that `scripts/build-windows.sh` selects.

To change a version, change it in each file that the failing test lists. For Gradle, also change its SHA-256 in [queuekeeper.json](../queuekeeper.json).

Both files run in the `gate-checks` lane, and in the [Linux workflow](../.github/workflows/linux.yml) for each push to `main` and each pull request. A hosted runner has no Queuekeeper, so neither file imports it or a module that does.

### Public API records

The public API of the Rust crate, the Swift package and the Android package is recorded in a file each, with a line for every declaration and its signature. The gate compares each record with the sources and fails for a difference, so a public declaration that is added, removed or changed, or that is public by oversight, shows in the diff of the commit that makes it.

| Package | Record | Lane | Command that records it |
| --- | --- | --- | --- |
| Rust crate | [src/core/public-api.txt](../src/core/public-api.txt) | `gate-rust-core` | `qk admit -- python3 tools/publicapi/public_api.py update rust` |
| Swift package | [src/bindings/apple/public-api.txt](../src/bindings/apple/public-api.txt) | `gate-macos-debug` | `qk admit -- python3 tools/publicapi/public_api.py update swift` |
| Android package | [src/bindings/android/api/math-motif.api](../src/bindings/android/api/math-motif.api) | `gate-platform` | `qk admit --here -- gradle -p src/bindings/android updateKotlinAbi` |

To change the API deliberately:

1. In Kotlin, give a public declaration its visibility and type explicitly. The compiler enforces [explicit API mode](https://kotlinlang.org/docs/api-guidelines-simplicity.html#use-explicit-api-mode).
2. Record it with the package's command, and commit the record with the change.
3. If a line of the record went away or changed, code that compiles against the last release may not compile against this one. Say so in the notes of the next version in [CHANGELOG.md](../CHANGELOG.md), which then has to be a new major version. Lines that are only added need no new major version, except a case of an enumeration that callers match in full, and a requirement that a protocol, trait or interface gains without a default.
4. Change the tables of [Binding parity](#binding-parity) for a public name that is new, renamed or gone.

`check` in place of `update` compares, and for the Android package the task is `checkKotlinAbi`. None of the checks needs the network or a built core.

- The Rust record is the output of the [public-api](https://crates.io/crates/public-api) crate for the default features, which are all but the test-only `internals`. It reads the JSON that rustdoc writes. rustdoc writes it only in a nightly build or with `RUSTC_BOOTSTRAP`, which the script sets for this one crate. Items that are `#[doc(hidden)]` are not in it. The format of the JSON changes with Rust: for another Rust version, take the version of the crate that reads its format in [tools/publicapi/Cargo.toml](../tools/publicapi/Cargo.toml).
- The Swift record is made from the symbol graph that the compiler writes of the package's sources for macOS. No public declaration of the package depends on the platform. An Xcode that writes a declaration in another way changes the record without a change to the API.
- The Android record is written by the library of Kotlin's [binary compatibility validator](https://github.com/Kotlin/binary-compatibility-validator), and lists the class files' public members as Java and Kotlin callers link them. Kotlin's `internal` members and synthetic ones are not in it, and neither is whether a reference may be null: a type that becomes or stops being nullable changes no line. Every member of `Native` is `@JvmSynthetic`, because Kotlin's `internal` is public to Java.

The public names of the C++ and C# bindings are held by [Binding parity](#binding-parity), and the C interface by its [checked-in header](#regenerating-the-c-header).

### Release gate

Run `qk docs check` for documentation changes. A landing of Markdown alone skips the code gate, except for the documents that `queue.unread.exclude` in [queuekeeper.json](../queuekeeper.json) names, which a test or a build reads. When you add a test that reads a document, add the document there. `scripts/tests/test_gate.py` fails for one that is missing, if the source names it in one string.

Maintainers run `qk run gate-platform` and `qk run gate` through [Queuekeeper](https://github.com/vocaro/queuekeeper). `qk run gate` and `qk run gate -- --serial` each run the script tests, documentation check and path-case check before the suites. The merge queue runs these checks once in `gate-checks` and selects `gate-queued` for the suites and `gate-platform` for the platform tests. Queuekeeper supplies the Python modules for [scripts/gate.py](../scripts/gate.py) and runs the [configured lanes](../queuekeeper.json), including iOS simulator tests, external validation and documentation checks. See [Gate bounds](#gate-bounds) for the timeout measurements.

The merge queue runs each of the four lanes only for a change to a path that one of the lane's `inputs` in [queuekeeper.json](../queuekeeper.json) matches. `gate-checks` takes every path. `gate-queued` takes what the Swift package, the Rust workspace and the validation tools build or test, and `gate-platform` takes what the Android and Windows bindings build or test and what the Rust tests read when they are built for Android, so a change to the Android binding alone does not run the Swift suites. The core, the C interface, the fixtures and [supported-attributes.md](supported-attributes.md), which a test of the core includes, are inputs of both, and so is each script that both run. A change to documentation alone runs none of the three. The `gate-windows` lane runs MSVC and the native Windows tests for changes under `src/bindings/windows/` and `src/capi/` and for changes to its build and gate scripts. The Windows guest also runs for core changes, shared fixtures and workspace dependency and compiler changes. An Android-only change does not start a VM. Changing the queue configuration selects every lane.

The local Codex platform monitor checks Android and Windows pushes to main every 15 minutes while the app is running and the Mac is awake. Run `python3 scripts/platform_watch.py` in the project to see outstanding failures. It reads GitHub through `gh` and the local Queuekeeper landing journal. A newer canceled or running push leaves the last failure outstanding. The first failing push for each job identifies candidate branches. A batch can contain several changes, so check the diff before attributing the cause.

Install the hooks with `git config core.hooksPath scripts/hooks`. The post-commit hook records the local session for the submitted tip under Git’s common directory. The monitor asks the original session to repair the failure. A fresh session handles missing owners, ended sessions and stalled repairs. The owner claims the first failed SHA with `python3 scripts/platform_watch.py claim SHA`. Claims last one hour and can be renewed with the same command. Session IDs stay in the clone. The GitHub issue workflow records failed jobs independently of the Mac.

An input is a glob of the whole path: `src/core/**` matches every file in the folder, and `src/core/` matches nothing. When you add a file outside the listed paths, add it to the `inputs` of every lane that builds or tests it. `scripts/tests/test_lanes.py` fails for a tracked path that no lane names, and prints the path. It has a list, with reasons, of the paths that only the checks read. It also fails for a file that a Rust source includes with `include_str!` or `include_bytes!` and that is not an input of both lanes that build the Rust tests. The same file fails for a test that no lane of the queue runs, Rust, Kotlin, C# and C++ tests included: `testLanes.selects` names the folders of each lane's tests, and `testLanes.skip` names the tests that are run by hand, with the reason.

Queuekeeper can run `gate-platform` on any Mac that passes the `platform-gate-tools` checks. The lane gets the toolchain’s search paths from [queuekeeper.json](../queuekeeper.json). It checks the Windows x64 MSVC target with native and Rust backend features using LLVM, runs the C++ and C# portable suites and the [panic tests](#panic-tests) of C++, C# and Kotlin, and on an API 35 arm64 emulator runs the workspace's Rust tests and then the Android binding tests. The binding tests run again on API 31, the minimum supported version. Both use the application defaults. The C++ and C# tests call the functions that a Windows app calls for fonts from a file and for parsing. The gate does not compile the C++ with MSVC or the C++ tests between `#if defined(_WIN32)` and `#endif`, and does not run DirectWrite, Direct2D or the code pages. The C# cases that need Windows and the three Android on-demand probes are excluded. The gate checks test totals and fails if a suite reports no tests.

The Rust tests are built for Android and run on the emulator [as the hosted Android workflow does](#rust-tests): with the pinned Rust, a warning as an error, and the six fetched fonts and the font oracle required. Tests that do not build for Android fail the gate before the emulator starts, and a test that reads a file the emulator lacks fails on it. The gate builds them without debug information (`CARGO_PROFILE_DEV_DEBUG=0`), which changes no warning and no result. See [Time limits](#time-limits) for what that saves.

The gate runs `scripts/android-run.sh --with-inputs` around the Cargo command on the selected emulator. It copies the fixtures and fonts once into a fresh directory, copies each test program as it runs, and removes the directory when Cargo exits. A standalone runner copies the inputs for its own program.

Prepare each Mac that runs the platform gate with Homebrew LLVM, CMake, .NET 10, Gradle 9.9.1, the Android SDK and NDK from [Android builds](#android-builds), and the API 35 `default` and API 31 `google_apis` arm64-v8a system images in the SDK that the Queuekeeper pool uses. The SDK discovery supports the Android Studio SDK and Homebrew command-line tools. Set `ANDROID_HOME`, `ANDROID_NDK_HOME`, or `MATH_MOTIF_GATE_LLVM` (LLVM’s `bin` directory) for other locations. Install Rust’s `x86_64-pc-windows-msvc` and `aarch64-linux-android` targets for Rust 1.95.0. Run `qk run provision` to fetch the test fonts and warm the Android Gradle dependencies by building and testing once using the commands below. The gate takes one emulator at a time from the project pool, checks its API and ABI, and verifies the serial in each instrumentation report. Cargo and Gradle run offline. The gate runs the Gradle that `platform-gate-tools` installs, or else the one in `PATH`, and refuses one of another version. Missing prerequisites or a failed test block landing.

The `platform-gate-tools` toolchain in [queuekeeper.json](../queuekeeper.json) declares these tools with their versions. For another Mac of the farm, the first command says what it lacks, and the second prints the steps that would install it:

```sh
qk remote setup --check --toolchain platform-gate-tools --host NAME
qk remote setup --plan --toolchain platform-gate-tools --host NAME
```

Two steps are left to a person: accepting the Android SDK license, and one build and test of the Android package without `--offline`, which fetches the Gradle dependencies. If the `android-gradle-plugin` check still fails after a successful build, run `qk admit --here -- gradle --refresh-dependencies --no-daemon -p src/bindings/android checkKotlinAbi assembleDebugAndroidTest` on that Mac with `ANDROID_HOME` set to the SDK directory. Check placement with `qk queue placement gate-platform --worktree`.

## Android builds

The Android package needs the pinned Rust toolchain with the two Android targets `aarch64-linux-android` and `x86_64-linux-android`, the NDK, Gradle 9 and the SDK packages `platforms;android-36` and `build-tools;36.0.0`. `scripts/build-android.sh` links the core and [JNI layer](../src/bindings/android/src/main/jni) into `libmath_motif.so` for each ABI under `src/target/android/jni`. Gradle packages the results.

```sh
ANDROID_NDK_HOME=/path/to/ndk scripts/build-android.sh
gradle -p src/bindings/android assembleRelease
```

The release AAR is `src/bindings/android/build/outputs/aar/math-motif-release.aar`. It works with whichever [backends](#native-backends) the native libraries were built with.

Gradle fails a build that would package no native library, and says to run the script.

A parsed tree and a layout cross from the core to Kotlin in one array of bytes each. [`bytes.rs`](../src/capi/src/bytes.rs) in the C crate writes both and says what the bytes are, and `Tree.kt` and `LayoutBytes.kt` read them. Each array starts with the version of its format, and a reader throws an `IllegalStateException` for a version it does not know. To change a format, change the writer and raise its version there, write the fixtures in `tests/fixtures/android` again as [`tests/bytes.rs`](../src/capi/tests/bytes.rs) says, then change the reader, its `FORMAT` and the host test. The Rust test fails for a writer that the fixtures do not match, the host tests for a reader that does not read them, and `test_header_mirrors.py` for versions that differ.

The host tests need no device, and only the [panic tests](#panic-tests) among them need a library. Without the property that names it, Gradle leaves those out:

```sh
gradle -p src/bindings/android testDebugUnitTest
```

The other tests run on a device or emulator that `adb` reaches:

```sh
ANDROID_NDK_HOME=/path/to/ndk scripts/build-android.sh arm64-v8a
gradle -p src/bindings/android connectedDebugAndroidTest
```

The tests lay out in the fonts of the Swift package's tests and read the core's speech fixture. Those that need a MATH font take STIX Two Math from `src/target/test-fonts`, where `scripts/fetch-test-fonts.sh src/target/test-fonts` puts it, and are skipped without it. `RenderingProbe` writes PNGs of sample formulas for a person to look at; its comment says how. [Rust tests](#rust-tests) says how to run the core's own tests on the device, or with `qk android cargo` on an emulator from the project's pool.

### Android Maven publication

The Android Maven coordinates are `com.vocaro:math-motif:VERSION`. The `com.vocaro` namespace corresponds to the publisher's verified vocaro.com domain. The release artifact workflow stages the `release` variant in the Gradle Maven repository, checks the AAR, POM, Kotlin sources, documentation and licenses, and builds and tests the native gallery through that versioned Maven dependency, as it is and [minified by R8](examples/native/README.md#android). A rule that is missing from [`consumer-rules.pro`](../src/bindings/android/consumer-rules.pro) fails the test of the minified app. The published AAR uses the normal Android backend defaults and both 64-bit ABIs.

To reproduce the staging build locally, run the script that the release artifact workflow runs, with the NDK named in `ANDROID_NDK_HOME`:

```sh
scripts/package-android.sh VERSION
```

Replace `VERSION` with the intended numeric release version. The script builds both ABIs with the default backends and both parsers, generates the matching Rust dependency notices, stages and checks both Maven publications, and writes the archive that a release carries to `dist/math-motif-android.zip`. The separate STIX companion project verifies the pinned font hash and stages an asset-only AAR, including its copyright, license and changelog. Its staging repository is shared with the main publication. To build the native gallery against this local repository, give Gradle the same `-PmathMotifVersion=VERSION` and `-PmathMotifRepository` with the absolute path to `src/bindings/android/build/maven-staging`. Add `-PmathMotifStixCompanion=true` to resolve and draw with the companion.

The platform gate tests the core and the Android package on `arm64-v8a`. The Android workflow tests them on `x86_64`. The release archive and the Maven bundle must contain exactly these two native libraries. Both target Android 12 (API 31) or later.

For publication, register a [Central Portal namespace](https://central.sonatype.org/register/namespace/) for `com.vocaro`, create a [Central Portal API user token](https://central.sonatype.org/publish/publish-portal-api/), and generate a GPG signing key with its public key available as [Sonatype requires](https://central.sonatype.org/publish/requirements/gpg/). Configure the repository's `maven-central` GitHub environment for the `main` branch with these secrets:

- `MAVEN_CENTRAL_USERNAME` and `MAVEN_CENTRAL_PASSWORD` hold the generated user token credentials.
- `MAVEN_GPG_PRIVATE_KEY` holds the ASCII-armored private signing key and `MAVEN_GPG_PASSPHRASE` holds its passphrase.

After the GitHub release artifact workflow succeeds, the [registry publication workflow](../.github/workflows/publish-registries.yml) dispatches [Publish Android packages on Maven Central](../.github/workflows/maven-central.yml) with the stable release tag and the successful artifact workflow run ID. The publisher checks the release ZIP digest and verifies the staged AAR against that ZIP before signing. Central validates the signed bundle and automatically publishes it. The workflow waits for publication, compares the public Maven files with the staged files, and builds and tests the native gallery against the public Maven dependencies. If publication fails, inspect the deployment ID in the job summary and Central Portal before retrying. For a manual retry, dispatch the Maven workflow on `main` with the release tag and the successful run that produced the attached Android ZIP. Use the original run if a later build preserved existing release assets.

### Android platform services

| Work | Android |
| --- | --- |
| Finding the fonts to fall back to | `TextRunShaper`, which names the system's font for a character |
| Finding the font that markup names | `SystemFonts`, and the names in each font's `name` table |
| Reading a font's bytes | `Font.getBuffer`, the mapped file, without a copy |
| Measuring glyphs that are pictures or layers of color | `Font.getGlyphBounds` |
| Markup in encodings other than Unicode's | `java.nio.charset.Charset` |
| Drawing | `Canvas.drawGlyphs`, `drawPath`, `drawRect` and `drawBitmap` |

Shaping and outline measurement stay in the core. The package's tests hold STIX Two Math layouts to the sizes the core gives on the other platforms.

## Windows builds

The [Windows bridge](../src/bindings/windows/native) combines the C interface and the DirectWrite and Direct2D services into `math_motif_windows.dll`. The [C++ header](../src/bindings/windows/cpp) and [.NET library](../src/bindings/windows/dotnet) both call this DLL. From a shell with the Visual Studio C++ tools, CMake, .NET 10 and the pinned Rust toolchain, run the following.

```sh
scripts/build-windows.sh
cargo test --manifest-path src/Cargo.toml --package math-motif-windows
```

The release build script selects the [application defaults](#native-backends). Direct Cargo builds default to the Rust implementations.

The DLL's version resource, which Windows shows in the file's properties, comes from [the build script](../src/bindings/windows/native/build.rs). It takes the version from the crate's manifest and needs the resource compiler of the Windows SDK. On other systems Cargo checks the crate for Windows without it, unless `RC_PATH` names an `llvm-rc`.

The library and its import library are in `src/target/release`. The C++ tests build with CMake, and the C# tests are a program of their own:

```sh
cmake -S src/bindings/windows/cpp -B src/target/windows-cpp -DMATH_MOTIF_LIBRARY_DIR="$PWD/src/target/release"
cmake --build src/target/windows-cpp --config Release
ctest --test-dir src/target/windows-cpp --build-config Release --output-on-failure
dotnet run --project src/bindings/windows/dotnet/MathMotif.Tests
```

On other systems the library has the C interface and every function for Windows but the three that draw. `mmlw_fonts_new_from_file`, `mmlw_node_parse` and `mmlw_node_parse_with_source` are there the functions that a Windows app calls, with the core in place of DirectWrite and the code pages. `mmlw_fonts_new` finds no installed font, so a style without a font file is refused with `FontUnavailable`. Neither package has code of its own for another system, except that C# refuses to draw with `PlatformNotSupportedException`. A C++ program that draws compiles there and does not link. A build there, as on a Mac, needs no options: `scripts/build-windows.sh` selects the Rust [glyph ink](#build-time-glyph-ink-selection) and [encodings](#build-time-encoding-selection) by default for any target but Windows. It refuses `MATH_MOTIF_INK=native` there, because without DirectWrite such a library could open no font. The same commands run the tests of both packages that need no font of the system's and draw nothing: parsing, layout in the test fonts, and the core's speech fixture. The crate's own tests are divided in the same way: [`portable.rs`](../src/bindings/windows/native/tests/portable.rs) runs on every system but Android, and [`windows.rs`](../src/bindings/windows/native/tests/windows.rs) on Windows. What DirectWrite and Direct2D do is tested on Windows alone, by GitHub's runners ([the workflow](../.github/workflows/windows.yml)).

### Windows before landing

On the maintainer Mac, run `qk run gate-windows` on a committed branch. The lane passes the Git archive of
`HEAD` through the Parallels home share, checks its SHA-256 in Windows and unpacks it in a new directory.
The guest reads no branch from a network remote. A dirty edit is outside the archive.

Reserve a Windows 11 ARM64 guest for this lane. With the guest stopped, put its UUID alone in
`~/.config/math-motif/windows-vm` on the Mac. Find the UUID with `prlctl list -a`. Keep the guest dedicated
to trusted project commits, with Parallels Tools and the Mac home share available to `prlctl exec`.
The lane holds a lock shared by checkouts, refuses a guest in use and requests a graceful shutdown
of the one it starts. A missing guest, transfer failure or missing result blocks the landing.

Install the Rust target `x86_64-pc-windows-msvc` with `rustup target add x86_64-pc-windows-msvc` in the guest using the gate’s Rust installation. The guest runs the x64 native integration suite under Windows emulation with shipped features, workspace defaults and Rust encodings. Install Git for Windows, Visual Studio with ARM64 MSVC and CMake, Python and .NET 10 in the guest.
Keep Cargo in `C:\mm\cargo`, rustup in `C:\mm\rustup` with the workspace's pinned ARM64 MSVC toolchain,
and the fonts from `scripts/fetch-test-fonts.sh` in `C:\mm\fonts`. The tests use a fresh source tree
and the guest's dependency caches. They cover both Windows backends, the shipped Rust features, the
Windows-only C++ and C# cases and the panic libraries. The guest executes ARM64 binaries and the x64 native integration tests under emulation. The x64
MSVC target also gets the platform lane's type check.

### Windows platform services

| Work | Windows |
| --- | --- |
| Finding the math font by name | DirectWrite's font set, by PostScript name |
| Finding the fonts to fall back to | `IDWriteFontFallback::MapCharacters` |
| Finding the font that markup names | DirectWrite's font set, by PostScript, full and family name, compared again by case |
| Reading a font's bytes | The font file's own stream, where DirectWrite has it mapped, or has the copy in memory of a style's font file |
| Measuring glyph ink | `IDWriteFontFace::GetDesignGlyphMetrics` |
| Markup in encodings other than Unicode's | The registry's character sets and `MultiByteToWideChar` |
| Drawing | `ID2D1RenderTarget`: glyph runs, with a color font's layers, geometries and bitmaps |

Shaping and mathematics-specific metrics stay in the core. The native and Rust ink backends passed the platform's package tests and the shared geometry comparisons.

The layer is written in Rust, with Microsoft's `windows` crate for the calls, so that it builds with the core into the one library and is checked by the compiler against the same declarations wherever it is built. `src/bindings/windows/native/include/math_motif_windows.h` declares it for C.

Windows native tests run on the GitHub Actions x64 and ARM64 runners. The [Windows workflow](../.github/workflows/windows.yml) tests the SDK and the Rust encoding override, and the [encoding comparison workflow](../.github/workflows/encoding-backends.yml) measures both backends on the same runner. To qualify a topic branch from a Mac checkout, push it and dispatch the Windows workflow with `gh workflow run windows.yml --ref BRANCH`. The results are available in Actions.

## Binding parity

[Binding parity](binding-parity.md) has a row for each capability and a column for each binding: the public names that give the capability in Swift, Kotlin, C++ and C#, or that a binding has none and why. `scripts/tests/test_parity.py`, which the gate runs with the other script tests, reads the public names out of each binding's sources and fails for one that the tables do not list, and for a name in the tables that no source declares. When you add, rename or remove a public name, change the tables in the same commit, and fill in the cell of every binding. The comments in the test say what counts as public in each language, and its readers follow how these sources are written: where one cannot name a declaration, it fails with the file and the line.

## Rust core

The [Rust crate](../src/core) parses markup into a tree. Layout turns the tree into boxes and a display list. Speech walks the same tree independently, so it needs neither fonts nor a drawing context. What both need to know of the tree alone, such as the child a `maction` shows or the columns of a stack, is in [`semantics.rs`](../src/core/src/semantics.rs), which imports neither. All three platform bindings call the core through the [C interface](#c-interface).

[`content`](../src/core/src/content.rs) turns Content MathML into Presentation MathML before either begins: `defaults`, which both layout and speech call first, takes the tree from it. It is a function from a tree to a tree, and lends back one without Content MathML after a single walk. [`content/operators.rs`](../src/core/src/content/operators.rs) is a table with a line for each operator: its element, its content dictionary and symbol, its sign or name, and the kind of construction it is drawn as. [`content/convert.rs`](../src/core/src/content/convert.rs) draws each kind, and [`content/build.rs`](../src/core/src/content/build.rs) has the levels of precedence that decide where parentheses go. To add an operator that is drawn as others are, add its line. [`content/words.rs`](../src/core/src/content/words.rs) has the words of cases and operators in each language of speech: layout gives the conversion the style's locale, which the markup may override, and speech the language of the reading. The conversion counts each element that it visits, so that a `share` cannot multiply a small document without end. What a tree without its Content MathML would be is what the unit tests in [`content/tests.rs`](../src/core/src/content/tests.rs) state, as lines of text.

The crate's API is what its [README](../src/core/README.md#modules) lists. What only the C interface needs of the core is in the hidden module `c_interface`, and what only the tests need in [`internals`](#rust-tests); neither is part of the API. Types that can gain cases or fields are `#[non_exhaustive]`: the C interface matches an `Error` through `c_interface::Fault`, which is not, so that it does not compile until a new case has a status. No type of a dependency is in a public signature.

The descriptions below assume the standalone Cargo defaults. See [native backends](#native-backends) for the services each application build delegates to the platform.

Module paths such as `layout/table.rs` below are relative to [`src/core/src/`](../src/core/src).

### Font layer

`font` reads the OpenType MATH table with [read-fonts](https://github.com/googlefonts/fontations), with this policy:

- Constants in ems, with Latin Modern–like fallbacks and implausible script percentages replaced.
- Italics corrections, top accent attachments, extended shapes, MathKernInfo and glyph constructions, with at most 64 variants and 32 parts.
- `VariationIndex` deltas from the GDEF 1.3 item variation store, at coordinates normalized with `fvar` and `avar` 1.0. read-fonts parses and evaluates the store; this crate adds the limits and refuses malformed stores and `avar` 2 as a whole.
- Device corrections only with a device scale (`layout::Style::device_scale`), converted back to design units at the actual size, with ppem rounded half up.
- Cambria Math's swapped minimum heights swapped back, as HarfBuzz does.

The reader treats a truncated glyph construction or italics-correction array as missing. It sums variation deltas in read-fonts' 16.16 fixed point.

#### Faces

`font::Face` loads a font from its bytes with [skrifa](https://github.com/googlefonts/fontations): character-to-glyph mapping, advances, vertical metrics, exact ink bounds from the outlines, and the MATH table at the instance's variation settings. skrifa applies the variations to outlines and metrics, `avar` 2 included; the MATH table's own coordinates still come from `fvar` and `avar` 1.0. On Apple platforms the Swift wrapper finds installed fonts with CoreText and passes their bytes; elsewhere the host passes them. skrifa reads no outlines from Apple's `hvgl` table, which has PingFang's: for such a font, and for one of pictures, the host measures the ink (`Face::with_ink`).

`src/core/tests/face.rs` checks every face against CoreText's measurements in `tests/fixtures/coretext/coretext-metrics.json`, for the project's test fonts and, when installed, the system's STIX Two Math. Tests take STIX Two Math and STIX Two Text from the folder that `MATHML_FONT_DIRECTORY` names when it is set, as on Linux, where `scripts/fetch-test-fonts.sh` fetches release v2.13 b171: the same files as macOS 27's, byte for byte. It also checks every MATH record of STIX Two Math against fontTools's ([external validation](#independently-decoded-font-data)). Regenerate the fixture on a Mac with `qk admit --here -- swift tests/fixtures/coretext/coretext_metrics.swift > tests/fixtures/coretext/coretext-metrics.json`.

### Shaping

`text::shape` turns a token's text into positioned glyphs. `unicode-bidi` resolves levels and visual runs. The core splits the text where the face or script changes, and [harfrust](https://github.com/harfbuzz/harfrust) shapes each piece, at 64 times the font's units per em so that variations keep fractional advances. A `font::FontStack` chooses each character's face: its own faces in order, then a `font::Fallback`. `font::SystemFonts`, behind the default `system-fonts` feature, asks the operating system through [fontique](https://github.com/linebender/parley). fontique is held at 0.13, the last release that builds with Rust 1.95; it reads fonts with its own read-fonts 0.46 and is only handed bytes. Where it knows no font for a character, as for mathematical alphanumerics, the math fonts in `font/fallback.rs` are tried by name. A math font may have Arabic letters without the forms that join them. A word of two or more letters then takes the first face that has the features `init`, `medi` or `fina`, or Apple's `morx`, if there is one.

At script levels 1 and 2, the shaper selects the OpenType `math` script and enables `ssty` for Latin, Greek and common text. STIX Two Math registers its script forms only under `math`. CoreText's automatic `latn` selection would leave those forms unused.

For a right-to-left override (U+202E), the shaper kerns Latin letters in visual order. CoreText uses logical pairs, which can change spacing by about a tenth of an em for “WA”.

HarfBuzz spaces text by the `trak` table of a font that has one and a `STAT`, such as PingFang, and CoreText does not. harfrust has no switch for it, so it shapes with a copy of such a font without the table.

`src/core/tests/shaping.rs` checks 22 cases against CoreText in `tests/fixtures/coretext/coretext-shaping.json`: glyphs, positions and clusters of the case's own font, and that characters CoreText takes from a fallback fall back here too. Regenerate the fixture on this Mac with `qk admit --here -- swift tests/fixtures/coretext/coretext_shaping.swift > tests/fixtures/coretext/coretext-shaping.json`. Without `--here`, [Queuekeeper](https://github.com/vocaro/queuekeeper) may run it on another Mac and mix that Mac's status lines into its output.

### Input formats

Both parsers are enabled by default. Set `MATH_MOTIF_INPUT_FORMATS` to `mathml`, `latex`, or `both` when running `scripts/build-rust-core.sh`, `scripts/build-android.sh`, or `scripts/build-windows.sh`. The selected configuration is part of the Apple build record and Android ABI staging. For instance:

```sh
MATH_MOTIF_INPUT_FORMATS=both scripts/build-rust-core.sh
MATH_MOTIF_INPUT_FORMATS=latex scripts/build-android.sh
MATH_MOTIF_INPUT_FORMATS=both scripts/build-windows.sh
```

For Cargo builds, select `mathml` for MathML and `latex` for LaTeX. Use `--no-default-features` to omit MathML and its XML decoding dependencies, selecting the desired font features explicitly. `encodings` is only needed for legacy XML encodings. Every feature of the crates adds something and takes nothing away, so a build in which several crates ask for different features has all of them. For example, from `src/`:

```sh
cargo test -p math-motif --all-features
cargo test -p math-motif-c --no-default-features --features mathml --test formats
cargo test -p math-motif-c --test formats
cargo test -p math-motif-c --no-default-features --features latex --test formats
cargo test -p math-motif --features latex --test latex
cargo test -p math-motif --no-default-features --features latex --test latex
cargo tree -p math-motif-c --no-default-features --features latex -e normal
```

The parser entry points select the input format explicitly: Rust `latex::parse` or `mathml::parse`, C `mml_node_parse_latex` or `mml_node_parse`, Swift `MathMLNode.parse(latex:)` or `parse(xml:)`, Kotlin `MathMLNode.parseLatex` or `parse`, C++ `Node::parse_latex` or `parse`, and C# `MathMLNode.ParseLatex` or `Parse`. A library without the requested parser answers `MML_STATUS_PARSER_UNAVAILABLE` in C, with the name of the input as the detail, and each binding reports its parser-unavailable error. Both parsers produce the same presentation tree for layout and speech.

LaTeX input is UTF-8 math without surrounding dollar signs or document markup. White space between tokens is ignored. Commands and environments outside the subset below are unsupported, and the error names them. Missing or unexpected delimiters and operands, duplicate scripts and malformed UTF-8 give invalid markup errors. Macro definitions and expansion, file inclusion, and document-level commands are unsupported. Parsing is bounded by 4 MiB of input, 64 levels, 20,000 work units and 20,000 output nodes. Inputs that exceed those bounds give limit exceeded errors.

- **Characters:** Unicode alphabetic identifiers, ASCII digits, the operators `+ - = ( ) [ ] , . / * < > | ! : ;`, brace groups and escaped punctuation. Digits with periods between them form one number; any other period is punctuation. `~` is a space, beside the spacing commands `\,`, `\:`, `\;`, `\!`, `\ `, `\quad` and `\qquad`.
- **Scripts:** `^`, `_` and primes (`'`), which are superscripts and join a `^` right after them. Named operators with movable limits use under/over scripts in display style and side scripts in inline style. `\limits` and `\nolimits` after a large operator or named function choose one of them.
- **Fractions and roots:** `\frac`, `\dfrac`, `\tfrac`, `\binom`, `\dbinom`, `\tbinom`, `\cfrac` (with `[l]`, `[c]` or `[r]`), `\sqrt` and `\sqrt[n]`.
- **Delimiters:** those after `\left`, `\middle` and `\right` grow with what they enclose, and `\big`, `\Big`, `\bigg` and `\Bigg` (with `l`, `r` and `m` forms) give fixed sizes. Any of them takes brackets, bars, `/`, `\backslash`, vertical arrows, or `.` for none. A delimiter without such a command keeps its size, as in LaTeX, so it gets `stretchy="false"`.
- **Styles:** `\displaystyle`, `\textstyle`, `\scriptstyle` and `\scriptscriptstyle` apply to the rest of their group, cell, delimited part or root index, and cannot be arguments.
- **Accents:** `\hat`, `\check`, `\tilde`, `\acute`, `\grave`, `\dot`, `\ddot`, `\breve`, `\bar`, `\vec` and `\mathring` keep their size over a wide argument. `\widehat`, `\widetilde`, `\overline`, `\underline`, `\overrightarrow`, `\overleftarrow` and `\overleftrightarrow` stretch with it. So do `\overbrace` and `\underbrace`, after which `^` or `_` is a label above or below in display and inline style.
- **Stacks:** `\overset`, `\stackrel` and `\underset` set their first argument over or under the second. `\xrightarrow` and `\xleftarrow` take an upper label, after an optional lower one in brackets, and are at least as long as their labels.
- **Text:** `\text`, `\mbox`, `\textrm`, `\textbf`, `\textit`, `\textsf` and `\texttt` make `mtext`. White space in the argument is kept, nested font commands combine, and `$...$` is inline math. TeX's quotation marks and dashes are converted, and escaped punctuation and spacing commands work; other commands in text are unsupported.
- **Function names:** `\sin` and its like, and `\operatorname{rank}`, make an upright `mi`. U+2061 (function application) follows it before an operand, and a thin space precedes it after a factor outside scripts, so that `2\sin x` is spaced as in LaTeX. `\operatorname*{argmax}` makes an `mo` with the spacing and movable limits of `\max`.
- **Environments:** `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `smallmatrix`, `cases`, `aligned`, `gathered`, `split`, `align*`, `gather*` and `array`, with `&` between cells and `\\` between rows; `\substack` stacks lines in script size. A `\\` before the end starts no row. `\\[length]` adds space in `pt`, `em`, `ex`, `pc`, `in`, `bp`, `cm` or `mm`, scaled as in a 10-point document; after a space, `[` is cell content. `aligned`, `gathered` and `array` take `[t]`, `[c]` or `[b]`. `array` takes `l`, `c` and `r` columns, with `|` and `\hline` for lines between cells or for a complete frame. Numbered environments such as `align` are unsupported.
- **Tags:** `\tag{1}` labels an equation (1), and `\tag*{1}` leaves out the parentheses. The label is text, as in `\text`. A tag applies to the whole formula, or to its line in `align*` and `gather*`, and can be anywhere in it outside other environments. It makes an `mlabeledtr` in an `mtable` of `width="100%"` and display style. With a maximum layout width, the label is at the end of the line and the equation is centered on the line, or moved as far as [its label needs](user-guide.md#equation-labels), and two equations on a row are spaced over what the label leaves; without one, the label is next to the equation. A second tag for the same equation is invalid.
- **Color and enclosures:** `\color` applies to the rest of its group and `\textcolor` to its argument. Colors are the base names of the `xcolor` package with LaTeX's values, `#rgb`, `#rrggbb`, or the `HTML`, `rgb`, `RGB` and `gray` models. `\cancel`, `\bcancel`, `\xcancel`, `\boxed`, `\phantom`, `\hphantom` and `\vphantom` are supported.
- **Blanks:** `\mathblank{id}{width}{height}{depth}` makes the `mpadded` of a [blank](user-guide.md#blanks). It is an extension of Math Motif. No package of TeX Live defines the name, while `\blank`, `\fillin`, `\placeholder` and `\cloze` have other meanings in some. An `id` that is empty or has white space or one of `\ { $ & # % ^ ~` is invalid with the reason "identifier", and a length that is negative or without one of the units `em`, `ex`, `pt`, `pc`, `in`, `cm` and `mm` with the reason "length". A number past the bound on extent is refused.
- **Dots:** `\dots` is `⋯`, centered, or `…`, on the baseline, by the atom before it and the token after it, as the [user guide](user-guide.md#latex-input) says. [The parser](../src/core/src/latex/dots.rs) goes by these rules, in order:
  1. After a comma or semicolon: baseline.
  2. After a binary operator, a large operator such as `\sum` or an integral: centered.
  3. After a relation, `)` or `]`: centered, unless a comma follows and a list goes on after it. A list does not go on at the end of the formula, group, cell or line, or before `\quad`, `\qquad` or `\text`.
  4. Otherwise: centered before a binary operator, relation, large operator, integral, `(` or `[`, and on the baseline before anything else.

  Operators are `+ - * = < > :`, `\not`, `\stackrel`, `\xrightarrow`, `\xleftarrow` and the symbols that the operator dictionary has as such. Spacing commands, braces, style declarations, `\boldsymbol` and `\bm` are looked through, up to eight tokens after the dots. A parenthesis or bracket counts with its scripts, and after `\left`, `\right`, `\big` and its relatives. `\overset`, `\underset`, `\color` and `\textcolor` are looked through before the dots only. Dots that are themselves an argument, as in `x^\dots`, are on the baseline. `\cdots`, `\dotsb`, `\dotsm` and `\dotsi` are always centered, and `\ldots`, `\dotsc` and `\dotso` are always on the baseline.
- **Symbols:** those of LaTeX and `amssymb` that have a Unicode character, as listed in [the symbol table](../src/core/src/latex/symbols.rs). `\not` negates the operator after it where Unicode has the negated character. `\bmod`, `\pmod`, `\mod` and `\pod` write moduli.

A math alphabet command takes one token or brace group and sets `mathvariant` on its `mi` and `mn` elements. An inner command takes precedence over an outer one.

| LaTeX | `mathvariant` |
|---|---|
| `\mathrm` | `normal` |
| `\mathbf` | `bold` |
| `\mathit` | `italic` |
| `\boldsymbol`, `\bm` | `bold-italic`; numbers, `\nabla` and names such as `\sin` are `bold` |
| `\mathbb` | `double-struck` |
| `\mathcal`, `\mathscr` | `script` |
| `\mathfrak` | `fraktur` |
| `\mathsf` | `sans-serif` |
| `\mathtt` | `monospace` |

Inside `\mathrm`, adjacent letters without scripts form one identifier, so `\mathrm{kg}` is `<mi mathvariant="normal">kg</mi>`. The other commands keep one identifier for each letter. Speech reads the letters without naming their alphabet, and reads an integral with limits as other large operators.

The shared `tests/fixtures/formulas/input-formats.json` corpus records equivalent formulas and their intended display mode for parser, layout and speech regression tests.

### Parser

`mathml::parse` builds a `mathml::Node` tree using roxmltree by default. The reader is `mathml.rs`, and the tree is `mathml/tree.rs`, which is the same in a build that reads no XML.

- **Encodings:** UTF-8, UTF-16 with a byte order mark or starting with `<`, or the ASCII-compatible encoding the XML declaration names. Malformed bytes are invalid markup. The encodings other than UTF-8 and UTF-16 are encoding_rs's, behind the default `encodings` feature; the Swift package leaves them out, and Foundation decodes those.
- **Entities:** only XML's predefined and numeric references. roxmltree refuses any document type declaration, in every encoding.
- **Tree:** namespaces are dropped, and text is kept only in tokens. An attribute of another namespace than MathML's, XML's (`xml:id`) or XLink's (`xlink:href`) is ignored ([MathML 3 §2.1.6](https://www.w3.org/TR/MathML3/chapter2.html#fund.globatt)). A token's descendants add their text to it, but only its direct children are kept. An `mglyph` marks its place with U+FFFC; a typed U+FFFC is dropped.
- **Limits:** 4 MiB, 64 levels and 20,000 elements (`limits`). `check_bounds` counts elements, attributes and namespace declarations in the text before roxmltree builds its tree, which takes many times the memory of the text, and `nodes_limit` bounds the comments, processing instructions and text in it. The tree is walked and dropped without recursion, so deep markup cannot exhaust the stack.

A `malignmark`'s `token_text_offset` counts UTF-8 bytes in Rust and UTF-16 units in Swift.

### Operator dictionary

`operator::entry(text, form)` returns spacing, properties and the line-break class. The generator writes MathML Core's entries to `src/core/src/operator/core.rs` (1,177 entries, from w3c/mathml-core's `tables/operator-dictionary.html`). `src/core/src/operator/overlay.rs` adds by hand what Core leaves out:

- line-break classes for operators whose spacing alone gives the wrong break priority
- accents
- 56 additional entries, such as `lim` and the combining accents
- inline-axis stretching for those accents

The overlay changes three entries. It spaces `:` as a relation and `\` as a set difference, and lets `|` stretch between operands. Products such as `×` have Core's thin spaces, where sums have medium ones. A [golden file](#golden-files) has every entry.

A product is a binary operator under TeX's rule 5, so the minus in `a × −b` is a sign with no space.

For vertical bars, `pair_bars` in [`layout/row.rs`](../src/core/src/layout/row.rs) counts the bars in each bracketed group and in the surrounding row. An even count produces unspaced opening and closing pairs, as in `|x| + |y|`. An odd count keeps relation spacing on all bars, including the inner pair in `{x | |x| < 1}` when written as one row. Explicit `form`, `lspace` or `rspace` attributes take precedence.

To regenerate, from the repository root, with a checkout of [w3c/mathml-core](https://github.com/w3c/mathml-core) at the [pinned revision](../tools/rust/mathml-core-pins.json) and a Python that has the Unicode version of the mirrored characters:

```sh
python3 tools/rust/operator_dictionary.py generate PATH/TO/mathml-core
python3 tools/rust/math_variants.py PATH/TO/mathml-core
python3.14 tools/rust/bidi_mirrored.py
```

The first two refuse a table that differs from its pin. To move to another revision, run `python3 tools/rust/mathml_core.py pin PATH/TO/mathml-core` first, and name the revision in [the license notice](licenses/W3C-LICENSE.txt) and in the crate's copy of it. Regenerating can change layout: review what it changes. With `--check`, a generator writes nothing and [compares](#generated-files-and-pinned-versions).

### Layout

`layout::layout(node, fonts, style)` lays a `mathml::Node` tree out as one row. The engine builds nested boxes, each a `MathBox`, which is private to the crate: it has what an enclosing element or the line breaker still needs of the box. `layout::finished_row` takes from a row's box what a host gets, a `display::Row`, and shares the box's items with it. The layout modules handle the following elements and attributes.

- tokens (`mi`, `mn`, `mo`, `mtext`, `ms`) and `mspace`
- the CSS of a `style` attribute (`style.rs`), which `defaults::resolve_marking` puts on its element as attributes before layout reads the tree, and the font, weight and slant of a token's text (`layout/typeface.rs`)
- rows (`math`, `mrow`, `mstyle`, `mphantom`, `mfenced`, `semantics`, `maction`). `defaults::resolve_marking` gives each `mfenced` the row it abbreviates as its children, so that layout meets the formula's own nodes there and not copies
- inherited attributes: `displaystyle`, `scriptlevel`, `mathsize`, `mathcolor`, `mathvariant`, `dir`
- operator forms and spacing, TeX's rule for unary operators, and the thin space after a function name
- display-size large operators, `mathbackground`, and a result that covers its ink
- vertical stretching (`layout/stretch.rs`): fences, bars and arrows cover the rest of their row, within `minsize` and `maxsize`, by the MATH table's size variants and glyph assemblies, or drawn when the font has neither
- fractions and radicals (`layout/fraction.rs`): `mfrac` with `linethickness`, `numalign`, `denomalign` and `bevelled`, `msqrt` and `mroot`
- ink kept apart (`layout/clearance.rs`): a beveled fraction's slash from a part it would cut through, and a base from the script on its left, compared by the glyphs' outlines
- dots between two factors, as far from the ink on one side as on the other (`layout/dots.rs`)
- scripts (`layout/scripts.rs`): `msub`, `msup`, `msubsup` and `mmultiscripts` with the MATH table's cut-in kerns, and `munder`, `mover` and `munderover` with accents, movable limits and horizontal stretching to the widest child, again by variants, assemblies or a drawn bar, brace or arrow
- `mpadded` with relative values and pseudo-units, `menclose` and `merror` (`layout/enclose.rs`)
- tables (`layout/table.rs`, which reads the element, with the grid, the authored column widths, the wrapping of cells, the room for the labels, the stretching of operators and the assembly of the box each in a module of `layout/table/`): `mtable`, `mtr` and `mlabeledtr` with row and column spans, `rowalign`, `columnalign`, `align`, spacing, lines, frame, labels on either side, `columnwidth`, `width`, `equalrows` and `equalcolumns`, and cells that are stretchy operators stretched to cover their row or column. A nested table is measured once in a pass, and kept by its `TableId`, which `Rows` gives only to the formula's own tables: never key what layout keeps by the address of a node that may be a copy
- alignment groups in tables (`layout/align.rs`): `maligngroup`, `malignmark` in rows and tokens, `groupalign` on the table, its rows, cells and groups and on `mstyle`, `decimalpoint` and `alignmentscope`, with groups that break across rows aligned as broken
- element boxes: `display::Row::elements` says where each row draws the elements with an `id` or an `href`. `defaults::resolve_marking` numbers them in document order, each box that is built for one carries a frame (`MathBox::mark`), and the frames travel with their boxes in the display list's groups. The line breaker gives a row that it flattened a frame for each line from the places of its members (`layout/paragraph/assemble.rs`), a table gives each `mtr` its band and a stack its rows, groups and carries. A formula without a marked element builds no frames
- links to the source (`layout/links.rs`): with `Style::with_links`, `defaults` numbers every element of the tree as it was given, before anything rewrites it, and what is made for an element carries its number. Every box then has a frame, and a frame also says for whom the items of its group are drawn. `layout::links` walks a finished row once, gives each command to the innermost of those elements, and finds the characters of each glyph from the clusters of its run. With links off none of this is built. `source.rs` keeps where the parsers found each element and character. The XML and LaTeX parsers fill it only for the `parse_with_source` functions
- elementary math (`layout/stack.rs`): `mstack` with `msgroup`, `msrow`, `mscarries`, `mscarry` and `msline`, their columns, positions, carries, crossouts and rules, and `mlongdiv` in its ten `longdivstyle`s. A number takes a column for each grapheme cluster, found with [unicode-segmentation](https://github.com/unicode-rs/unicode-segmentation)

#### Line breaking in the core

`layout::lines(node, fonts, style, maximum_width, first_row_maximum_width)` breaks a formula into rows. It returns a `display::DisplayList`, as `layout::layout` does. The following rules apply in `layout/lines.rs`, which has what a laid-out row keeps for breaking, and in `layout/paragraph.rs`, which has the model of a row that may break. The modules of `layout/paragraph/` flatten a row into that model (`flatten.rs`), build the row between two breaks (`assemble.rs`), choose the breaks (`search.rs`), stack the rows (`result.rs`) and hold `layout::lines` itself (`entry.rs`).

- breaks at operators, relations sooner than sums and sums sooner than products, an outer level sooner than an inner, with no break beside a sign, a fence, a script or a function application
- `linebreak` (`newline`, `nobreak`, `goodbreak`, `badbreak`) on `mo`, `mspace` and `mstyle`, `linebreakstyle` and `infixlinebreakstyle` (`before`, `after`, `duplicate`), `linebreakmultchar` and `lineleading`
- `indentalign`, `indentshift` and their `first` and `last` forms, and `indenttarget` with `indentalign="id"`; a display formula indents rows after its first by an em
- `mtext` breaking between words, only at U+0020 spaces. The words of left-to-right text are cut from the whole of it shaped. Text with anything that runs right to left (`layout/logical.rs`) breaks in logical order, and each row is shaped from its part of the text with the levels the whole paragraph gives it, in its own visual order. Trying rows shapes text over and over, so one layout pass can exhaust `limits::TEXT_WORK`. An `mtext` of 2,000 short Hebrew words that must break is refused with `Limit::TextWork`
- a row base of a script, which breaks with its scripts held to it
- a row with a background, `mpadded` and `merror` content, and the row base of an under- or overscript, each rebuilt around the part of its content on each row, a stretchy annotation stretched to that part
- a bracket pair that ends up on one row, sized to that row
- wrapping (`layout/wrap.rs`): a fraction's parts, a radicand, enclosed content and table cells too wide for the line stack into rows inside them, and a row of the other direction is broken before it becomes one unit. The formula is laid out again until what wraps leaves room for what stands beside it: narrower where a row still overflows, each part with its own width when one shared width cannot choose which should wrap, and wider again where it wrapped further than the line asked. A `fit` column fills the line, and a percentage table `width` is relative to it
- `maxwidth` on `math`, and the width of the widest unit that cannot break

#### Operator forms and images

An operator in a script position after the base takes postfix form under MathML Core. Its spacing and accent flags come from the postfix entry: `^` and `_` are infix operators but postfix accents.

For `mglyph`, the host fills `Style::images` with sizes and optional metrics keyed by `src`. The core places the image in the display list and the host draws it. If `src` is present but unresolved, layout falls back to `alt`. Only an element without `src` can use MathML 2's `fontfamily` and `index`. For this and for [text that names a font](user-guide.md#fonts-named-in-markup), the core checks the font stack and `Fallback::face_named`, which every platform answers by [one rule](user-guide.md#how-a-named-font-is-found). The platform lists its fonts and their names. The choice among a family's faces is [`font/named.rs`](../src/core/src/font/named.rs), which `SystemFonts` and the Windows library call, and which `LegacyGlyphFonts.swift` and `FaceStyle` in `Fonts.kt` repeat. The cases in `tests/fixtures/formulas/shared-named-faces.tsv` run in all three.

[Image operators](user-guide.md#image-operators) stretch or grow as a unit only when their attributes request it. The Rust implementation in [`layout/image.rs`](../src/core/src/layout/image.rs) does not kern an `alt` on a background with its neighbors.

#### Styling and regression fixtures

`Style::script_forms` enables the font's `ssty` forms at script levels by default (see [Shaping](#shaping)).

`length` parses MathML lengths, `display::Color::parse` parses colors and `variant` applies `mathvariant`. The [variant generator](../tools/rust/math_variants.py) writes MathML Core's mappings, including the Arabic mathematical alphabet and bold digamma, to [`variant/core.rs`](../src/core/src/variant/core.rs). Where no font has the Arabic mathematical symbol a letter maps to, layout draws the letter.

[Layout tests](../src/core/tests/layout.rs) compare 660 formulas with a [golden file](#golden-files), including wrapped rows, alignment groups, elementary math, images and bidirectional text.

Layout recurses once per level of markup up to `limits::DEPTH`. See [worker stack coverage](#worker-stack-coverage) for how the core handles deep formulas on small stacks.

### Speech

`speech::read(node, locale, catalog)` returns a [spoken description](user-guide.md#spoken-readings) and a single `Reading::language` tag. The host chooses a voice for that language.

- **A host's vocabulary** implements the `speech::Vocabulary` trait and goes into a `speech::Catalog` for the calls that use it, under the [extension contract](user-guide.md#custom-vocabularies). A trait object stands where Swift has a type. `primed`, `carries` and the [phrases that may be left out](user-guide.md#phrases-that-may-be-left-out) have defaults, made of the vocabulary's own words, so a host need not write them. Swift has defaults for the last of these alone. There is no counterpart of `MathRegionalVocabulary`; a vocabulary may call the built-in ones.
- **The flat form** of a vocabulary is the one that a host has when it is not written in Rust: each word by its `speech::Word`, and one function that composes every `speech::Phrase` from its parts, a number and a flag. `Vocabulary::word`, `is_before`, `ordinals` and `compose` give any vocabulary in that form, and a `speech::FlatVocabulary` is a vocabulary that is given in it. The two tables in [`speech/flat.rs`](../src/core/src/speech/flat.rs) define both: add a word there, and a phrase there with its function in `Vocabulary`. A word that vocabularies may lack goes last, in `FurtherSymbols` or `FurtherAccents`: a catalog keeps a vocabulary without it, the character is read as it is written, and the numbers of the other words stay. A phrase that vocabularies may lack also goes last, and names the function that says it instead, which is the default in `Vocabulary` and what a `FlatVocabulary` turns to where `compose` returns nothing. `MMLWord` and `MMLPhrase` of the C interface have the same values at the same numbers, and the C crate does not compile, or its tests fail, until they do.
- **Locales** are BCP 47 tags, or POSIX or ICU identifiers. A three-letter language code becomes the two-letter one where Foundation's does. Grandfathered tags such as `i-klingon` are English. `en-Latn-GB` selects `en` because the catalog requires an exact match before falling back to the base language.
- **Bounds** limit traversal by node count, depth and text length. The reader omits content beyond these limits and uses the same stack management as layout.
- **Digits** in a stack are named in every script, by Unicode's Numeric_Value (`speech/numbers.rs`).
- **Large operators** are those of this crate's operator dictionary.

[Speech tests](../src/core/tests/speech.rs) compare the readings of 864 formulas in all six built-in vocabularies with a [golden file](#golden-files), with cases covering each word and phrase. [More of them](../src/core/tests/speech_structures.rs) read labels, binomials, stacks, strikes, boxes, equations, cases, conditions, and what is over and under a base, from MathML and LaTeX.

#### Testing custom vocabularies

`SpeechVocabularyAPITests` imports the public API without `@testable`. Its synthetic `qaa` provider independently supplies every term and required composition, including a non-space joiner, count templates, nested fraction/root/power boundaries, accents, prime sequences, carry-group composition, and stack geometry. `qaa` belongs to the [private-use language range in RFC 5646 §2.2.1](https://www.rfc-editor.org/rfc/rfc5646.html#section-2.2.1); the sentinel fixture is not a natural-language translation. A `qaa-ZZ` regional fixture changes symbols and power composition. Tests cover exact script/region matching, base and whole-English fallback, malformed/incomplete providers, first-registration precedence, per-call isolation, selected voice tags, and literal author `mtext`/`ms`/image `alt` words. Existing token normalization and mathematical-symbol naming remain.

`SpeechLocaleBoundsTests` exercises source node/depth/text budgets, stack group collection, and small thread stacks for that complete fixture, its region, `en-GB`, and English fallback. The existing five-language phrase fixtures continue to pin all unqualified default readings.

For a change to spoken wording, check the [source audit](speech-wording-audit.md) and regenerate the [native-speaker review packet](speech-wording-audit.md#review-material) on a Mac with STIX Two Math installed. The generator builds the macOS core and writes readings, images, a checklist and one standalone HTML review packet per language to `.build/speech-review/`. Each `review-<language>.zip` contains the standalone HTML, sharing instructions, and an optional structured response form.

```sh
python3 tools/speechreview/generate.py
```

For a returned structured response, compare it against the original generated JSON form with `python3 tools/speechreview/collect.py .build/speech-review/response-fr.json returned-response.json`. This checks the declared language, revision, fingerprint, case identifiers, reviewer consent and required response fields. It does not establish linguistic approval. Keep responses and attribution in accordance with the reviewer’s agreement.

### Display list

`display::DisplayList` is the result of a layout: its size, its rows and the faces it draws with. The C interface builds an `MMLLayout` from it. A row has what it draws, in points with y up: glyph runs naming their face, filled rectangles, stroked or filled paths, dashed paths and image placeholders, nested in offset groups as boxes are in the engine. A group also has the frames of the marked elements that its box is for, which `display::frames` finds with their final places. `geometry` holds the points, rectangles, transforms and paths; rounded rectangles, ellipses and arcs become cubic Béziers, so any renderer can draw them.

## C interface

A static and a dynamic library, `math_motif_c`, with one header, [`include/math_motif.h`](../src/capi/include/math_motif.h), which documents every function. It is for hosts in any language that can call C. The Swift package is built on it (see [Apple builds](#apple-builds)), and so are the packages for [Android](user-guide.md#android), through a JNI layer, and for [Windows](user-guide.md#windows).

A host:

1. makes an `MMLFace` from a font file's bytes, and `MMLFonts` from its faces and a fallback: the operating system's, or the host's own functions;
2. parses markup into an `MMLNode`, builds one, or hands a tree of its own over through an `MMLTree`;
3. lays it out with an `MMLStyle`, to a width, into an `MMLLayout`;
4. draws each row's `MMLCommand`s: glyphs, rectangles, paths and images, in points with y up, with the bytes, index and variation settings of the layout's own faces;
5. finds where a row drew the elements that have an `id` or an `href` with `mml_layout_elements`, to follow a link or outline a part, and with `links` in the style what each command draws with `mml_layout_links`;
6. reads it aloud with `mml_node_read`, in a built-in vocabulary or its own.

[`examples/describe.c`](../src/capi/examples/describe.c) does all of it but the drawing.

Collect `mglyph` sources from the tree and supply each image's metrics by `src` before calling layout. The Swift wrapper does this through the app's image provider. Text offsets in the C interface count UTF-8 bytes. Swift, Kotlin and C# offsets count UTF-16 units: `mml_tree_set_token_text_offset_utf16` takes those, and `mml_node_child_token_text_offsets_utf16` returns them for all the children of a token at once. The functions that parse with a source take which of the two its places count, and `links_are_utf16` of an `MMLStyle` says it for the text of links.

### Handing a tree over

A host with a tree type of its own, as each binding has, hands it over through an `MMLTree` and not node by node. The tree applies the bounds on untrusted input, the `MML_LIMIT_*` numbers of the header, and the core's rules about what is neither drawn nor read: of `none`, `mprescripts` and an annotation it keeps the name alone, and of a `semantics` the children up to the one that stands for it and the annotation of Presentation MathML that may be drawn in that one's place. Where that one is a `ci`, it also keeps the first annotation of Content MathML before that, which may name the operator that the `ci` stands for. The rules are in [`semantics.rs`](../src/core/src/semantics.rs), and the bounds in [`limits.rs`](../src/core/src/limits.rs), where [`src/capi/src/limits.rs`](../src/capi/src/limits.rs) states them for the header and fails to compile when one differs.

The host's part is one loop, which names no element and no bound:

```c
// Opens `node`, and gives it what it has.
static bool opens(MMLTree *tree, const HostNode *node) {
    if (!mml_tree_open(tree, node->name)) return false;
    for (size_t index = 0; index < node->attribute_count; index++)
        mml_tree_set_attribute(tree, node->attributes[index].name, node->attributes[index].value);
    mml_tree_set_text(tree, node->text);
    if (node->has_offset) mml_tree_set_token_text_offset(tree, node->offset);
    return true;
}

MMLTree *tree = mml_tree_new();
if (opens(tree, root)) push(root);
while (!is_empty()) {
    Frame *top = last();
    if (top->next < top->node->child_count && mml_tree_wants_child(tree)) {
        const HostNode *child = top->node->children[top->next++];
        if (opens(tree, child)) push(child);
    } else {
        mml_tree_close(tree);
        pop();
    }
}
```

The loop keeps its own stack, because a host's tree may be deeper than the thread has stack for. Lay out `mml_tree_node` only if `mml_tree_exceeded` is empty, and otherwise report `MML_STATUS_LIMIT_EXCEEDED` with the bound that it names. A reading takes the tree as it is, and is incomplete if `mml_tree_exceeded` or the last parameter of `mml_node_read` names a bound. `mml_tree_source` lists the `src` of each `mglyph` that the tree kept, for the host's images.

### Building the C library

From `src/`, on a Mac:

```sh
cargo build --release --package math-motif-c
cc -I capi/include capi/examples/describe.c target/release/libmath_motif_c.a \
    -liconv -framework Foundation -framework CoreText -framework CoreFoundation -lobjc -o describe
./describe /System/Library/Fonts/Supplemental/STIXTwoMath.otf
```

On other systems, `cargo rustc --release --package math-motif-c --lib --crate-type staticlib -- --print native-static-libs` lists what to link with the static library. The standalone core and C interface are also built in Linux, Android, Windows, and WebAssembly CI. `--no-default-features --features latex,mathml` leaves out the search of the system's fonts and legacy encoding tables, for a host that has its own. Without the default feature `outline-ink`, the library reads no outlines, and every `MMLFontData` must have an ink callback: that is for a host whose font service measures glyphs. See [native backends](#native-backends).

Build with `panic = "unwind"`, which the workspace's release profile states: the interface catches a panic and returns `MML_STATUS_INTERNAL`, NULL or zero, where `abort` would end the host's process. A status says whose fault a failure is: `MML_STATUS_UNSUPPORTED`, `MML_STATUS_LIMIT_EXCEEDED` and `MML_STATUS_INVALID_MARKUP` are about the markup, `MML_STATUS_INVALID_ARGUMENT` is about the call, and `MML_STATUS_INTERNAL`, `MML_STATUS_FONT_UNAVAILABLE` (from `mml_layout_new` without fonts) and `MML_STATUS_PARSER_UNAVAILABLE` are about the library, its fonts and its build. The detail of `MML_STATUS_LIMIT_EXCEEDED` is the name of the bound, as `Limit::name` in the core has it. [`shared-errors.tsv`](../tests/fixtures/formulas/README.md) has a case of each status and of each bound, which the tests of the C interface and of every binding run.

### Adding to the C interface

Two rules keep a host's mistake, or a defect in the library, from being undefined behavior. The tests hold every function to both.

- The whole body of a function that C calls is one `guard!`, from [`common.rs`](../src/capi/src/common.rs), with what the function returns for a defect as its first argument. That value clears whatever the function hands out through its arguments. This applies to the exported functions of `src/capi` and `src/bindings/windows/native` and to the callbacks that they pass to a host.
- An enum whose value a host supplies, in an argument, in a structure that the host fills or as what its callback returns, is declared as `u32` and converted with the function that `numbered!` gives the enum. Name the enum in `[export] include` of [`cbindgen.toml`](../src/capi/cbindgen.toml) where no other declaration uses it, or the header leaves it out. An enum that only the library writes stays an enum.

Call a host's callback with no lock held, so that the callback may call the library.

### Regenerating the C header

[cbindgen](https://github.com/mozilla/cbindgen) writes the header from the sources, and a test fails when it is out of date. After changing the interface, run this from `src/`.

```sh
UPDATE_HEADER=1 cargo test --package math-motif-c --package math-motif-windows --test header
```

### Interface version and build features

`MML_ABI_VERSION`, in [`version.rs`](../src/capi/src/version.rs), numbers the interface that `math_motif.h` and `math_motif_windows.h` declare. `mml_abi_version` returns the number that the library was built with. A host compares the two before any other call, as `describe.c` does, because a structure of another version may have another layout.

Raise the number with every change of what either header declares, then regenerate the headers. A `header.abi` file beside each header's test records the number and a hash of the declarations, and the test fails, and says what to do, when the declarations change and the number does not. `UPDATE_HEADER=1` writes no record for a changed header under a number that is already recorded. Comments and spacing are not part of the hash, so a corrected comment needs no new number.

`mml_version` returns the library's version, such as `2.0.1`. `mml_features` returns what the library was built with, as a sum of the `MMLFeature` bits: the parsers it has, the legacy encodings, the search of the system's fonts, and the measuring of glyphs by their outlines. The platform or the host does what a bit is missing for ([native backends](#native-backends)). Every language can test a bit without parsing or freeing anything.

Each binding asks the library for its interface once, before anything else crosses into it, and refuses another number with a message that names both:

| Binding | The number it needs | A library with another number |
| --- | --- | --- |
| Swift | `RustCore.interfaceVersion` | Ends the process at the first parse, layout or reading, because the library is linked into the app. |
| Kotlin | `Native.INTERFACE_VERSION` | Throws `UnsatisfiedLinkError` when the library loads, as for one that cannot be loaded. |
| C++ | `MML_ABI_VERSION` of the header it is compiled with | Throws `LayoutError` from every parse, layout, reading and vocabulary. |
| C# | `Native.InterfaceVersion` | Throws `TypeInitializationException` from every call into the library, with the message in its inner exception. |

A library without `mml_abi_version` fails as any library that lacks a function does: at the link in Swift and C++, and with the function's name in Kotlin and C#.

Kotlin and C# state the words and the phrases of a vocabulary again, as `MathWord` and `MathPhrase`, and the library reads and writes as many words as it has. Both compare their own numbers with `mml_word_count` and `mml_phrase_count` right after the interface's number, and refuse a library with other numbers the same way, before any list of words crosses. Swift and C++ take the words from the header.

The Android library registers each of its functions with the signature that [`Native.kt`](../src/bindings/android/src/main/kotlin/com/vocaro/mathmotif/Native.kt) declares it with, from the table at the end of [`math_motif_jni.c`](../src/bindings/android/src/main/jni/math_motif_jni.c). A function that Kotlin declares otherwise is not registered, and the package throws an `UnsatisfiedLinkError` that names it when the library loads. [`test_header_mirrors.py`](../scripts/tests/test_header_mirrors.py) compares the table, the functions and the declarations without a device.

### C interface tests

The [Rust tests](#rust-tests) include the C interface. [`interface.rs`](../src/capi/tests/interface.rs) compares layout and speech results across the C and Rust APIs. It also exercises host-supplied vocabularies, the built-in vocabularies handed back as a host's, fallback faces, images, resource lifetimes, numbers that are no value of an enum, callbacks that lay out with their own face, and objects shared by several threads. [`program.rs`](../src/capi/tests/program.rs) compiles the header as C99, C17 and C++11 and runs the example with the system C compiler.

[`tree.rs`](../src/capi/tests/tree.rs) hands trees over through an `MMLTree` as a binding does. It compares what the tree keeps with the core's rules written out apart from it, lays out and reads what is kept beside the whole tree, and takes a tree to each bound and one past it.

[`guard.rs`](../src/capi/tests/guard.rs) reads the sources of both crates and fails for a function that C calls whose body is not one `guard!`, and reads the headers and fails for an enum that a host supplies. [`panics.rs`](../src/capi/src/panics.rs) makes each function of the header panic and checks what it returns and that the library still works. A new function needs a line there. The [panic tests](#panic-tests) do the same through each binding. [`structures.rs`](../src/capi/tests/structures.rs) compares the size of each structure and the place of each field with what the system C compiler makes of the header, and with the numbers that a 64-bit system has.

## Native backends

Application builds use public SDK or operating-system facilities when they provide the behavior Math Motif needs and achieve comparable performance. This reduces the code and data distributed with an app and allows the platform to make use of its font and text services. The mathematical layout engine, MathML semantics, operator dictionary, and mathematical speech remain shared.

Every proposed replacement must pass the relevant functional tests and be measured against the Rust implementation on the target platform, with the same workload, fonts, toolchain and OS. [Platform baselines](performance.md#platform-baselines) provide reference sizes and timings. In a controlled comparison, a reproducible regression of about 20 percent in representative end-to-end latency or throughput is a starting point for retaining the faster implementation; the absolute cost, size savings, memory and API availability also determine the default. Add component-specific workloads when the shared formulas do not exercise the affected work.

The application build scripts accept independent `auto`, `native`, and `rust` selections for each supported service. The application defaults are:

| Service | Apple | Android | Windows |
| --- | --- | --- | --- |
| Legacy XML encoding | Native | Native | Native |
| Glyph ink measurement | Native | Rust | Native |

A build using the complete set of Rust alternatives can be requested with:

```sh
MATH_MOTIF_ENCODINGS=rust MATH_MOTIF_INK=rust scripts/build-rust-core.sh
```

Use the same variables with `scripts/build-android.sh` or `scripts/build-windows.sh`. Standalone Cargo builds use the Rust implementations by default, and Linux CI explicitly exercises them together. The application bindings still use the platform's font discovery and graphics APIs to draw.

The [performance report](performance.md#backend-comparisons) gives the measurements behind these choices.

Each option of a build has a lane that runs the tests with it:

| Option | Lanes that test it |
| --- | --- |
| `MATH_MOTIF_ENCODINGS=native` | `gate` on Apple platforms, `gate-platform` on Android |
| `MATH_MOTIF_ENCODINGS=rust` | `gate-rust-core` for the core, `gate-apple-rust` on Apple platforms, `gate-platform` for the C++ and C# packages |
| `MATH_MOTIF_INK=native` | `gate` on Apple platforms |
| `MATH_MOTIF_INK=rust` | `gate-rust-core` for the core, `gate-apple-rust` on Apple platforms, `gate-platform` on Android |
| `MATH_MOTIF_INPUT_FORMATS=mathml` and `latex` | `gate-rust-core`, through the C interface |

On Windows, the [Windows workflow](../.github/workflows/windows.yml) tests the DLL with the native services and with the Rust ones. `gate-platform` type-checks both for Windows without running them.

### Build-time encoding selection

Application builds have a configurable legacy XML encoding decoder. Select it with the environment variable `MATH_MOTIF_ENCODINGS` when building from a checkout:

| Selection | Behavior |
| --- | --- |
| `auto` (default) | Use the platform's selected default, currently the native decoder on each platform. |
| `native` | Use Foundation, Java Charset, or Windows code pages. |
| `rust` | Use the Rust core's `encoding_rs` tables for supported legacy encodings. |

```sh
MATH_MOTIF_ENCODINGS=rust scripts/build-rust-core.sh
MATH_MOTIF_ENCODINGS=rust scripts/build-android.sh
MATH_MOTIF_ENCODINGS=rust scripts/build-windows.sh
```

The selection is the core's `encodings` feature, and nothing else in a build depends on it. The core reads the XML declaration on every platform, applies the 4 MiB bound to the document's bytes, and checks the name: 1 to 64 ASCII letters, digits and `-`, `_`, `.` or `:`, with `utf-8` and `utf8` the only names of Unicode's that it reads there. A core with the feature then decodes with its own tables. A core without it calls the decoder that the binding gave [`mml_node_parse_with_decoder`](../src/capi/src/node.rs), which only decodes the bytes in the named character set: Swift with Foundation, Kotlin with `Charset`, and `mmlw_node_parse` with Windows code pages. Each binding gives its decoder with every document, so Gradle and the Swift package need no setting, and [`mml_features`](#interface-version-and-build-features) says which a library has. An error in the declaration, a name that is not known and bytes that are not text in the encoding are all invalid markup with the reason `encoding`, on every platform.

`scripts/build-android.sh` records its selection in the generated JNI directory, and rebuilds previously built ABIs when switching selections. The `math-motif-windows` package forwards the feature as `rust-encodings`. Switch back with `MATH_MOTIF_ENCODINGS=native` and repeat the build command. Published Apple archives use the native default. Standalone Rust and C builds continue to use their Cargo feature defaults; the C++ and C# packages have no decoder outside Windows, and read legacy encodings there only from a library with the feature.

The legacy character set names and mappings are those of the selected decoder, so they can vary between implementations and OS versions. The [XML parser](#xml-parser) is the same in both configurations. [`shared-encodings.tsv`](../tests/fixtures/formulas/README.md) has the declarations that every binding's tests read, with the answer that each must give.

### Unicode tables

The core segments extended grapheme clusters with `unicode-segmentation` and resolves bidirectional text with `unicode-bidi`, on every platform. Clusters decide stack columns, fences, spoken characters and locale matching. The bidirectional levels decide the order in which a line's runs are shaped, and the core resets the levels of white space and controls at the end of each wrapped line. The tables are pinned in `src/Cargo.lock`, so a formula has the same columns, reading and order whatever version of Unicode the system has. The systems' own services are not used: their rules change with the version of the system, CoreFoundation's character ranges differ from Unicode's clusters, and Apple has no public call for a paragraph's levels. [What the tables cost](performance.md#shared-text-services) is in the performance report.

### XML parser

The core reads XML with [roxmltree](https://github.com/RazrFalcon/roxmltree) on every platform, behind the `mathml` feature, and no option selects another parser. The systems' parsers disagree about which documents are malformed and what to say of them, so one parser gives an app the same tree, or the same refusal with the same reason, everywhere. The rules on top of it, such as the bounds and the refusal of document type declarations, are in [`mathml.rs`](../src/core/src/mathml.rs). [`shared-parser.tsv`](../tests/fixtures/formulas/README.md) has the documents that the tests of the core and of every binding read, with the tree or the reason that each must give. [What the parser costs](performance.md#xml-parser) is in the performance report.

### Build-time glyph ink selection

Apple and Windows application builds can measure every glyph's ink through the same native font object used to draw it, which is the default on those platforms. Set `MATH_MOTIF_INK=auto|native|rust` independently of the other backend selections. The native option uses CoreText glyph rectangles or DirectWrite design glyph metrics. The Rust option is the `outline-ink` feature. A native build leaves it out, with Rust's outline reading code, and the font host must supply a measurer when loading each face. The host also supplies glyph outlines through `MMLFontData.outline`, which Apple reads with `CTFontCreatePathForGlyph` and Windows with `GetGlyphRunOutline`. The core uses them to draw a radical sign and its bar as one shape and to place a root's index. Without them, the sign and bar are drawn apart and the index stays where the font's MATH constants put it. Rust remains the standalone default and continues to measure outlines, with native callbacks available for glyph types that the Rust outline reader does not support. Android retains Rust outline measurement because its SDK glyph measurements did not meet the existing layout precision tests.

### Font discovery and shaping

Native font discovery and fallback are already standard on the application platforms. Their Rust alternative requires a way to give the native renderer the exact faces selected by the Rust font resolver. The remaining font-data code reads OpenType MATH tables, character-to-glyph mappings, variation coordinates, and design metrics for those same faces. Native ink measurement removes the outline-measuring portion while retaining the other font-data services needed by layout and shaping.

The shaping engine needs per-glyph source clusters, explicit direction and script, surrounding text, and the OpenType `ssty` feature under the `math` script. Android's SDK [`PositionedGlyphs`](https://developer.android.com/reference/android/graphics/text/PositionedGlyphs) provides glyph IDs, positions and selected fonts. The source cluster array is absent. Apple's CoreText automatically determines the script, which prevents `ssty` from applying to STIX Two Math's Latin characters. DirectWrite has richer shaping interfaces, including script analysis and glyph cluster mapping. A candidate would need to preserve the math-script feature selection and the cluster semantics used for alignment and wrapping. The shared Rust shaper remains necessary for consistent output across these platforms. A compatible replacement can be measured using the same package probes and shaping fixtures.

## Worker stack coverage

Layout and speech recurse once per level of markup. When the calling thread has less than 256 KB of stack left, `limits::with_stack` can continue on a 2 MB segment. On Android and Apple platforms the core first checks the thread’s own stack. This avoids allocating a new segment for every formula on systems where `stacker` cannot find the stack bounds.

Android's runtime refuses calls into Java from a stack outside the thread's own stack. If a callback starts on a separate segment, the JNI layer makes the call on another thread. An exception from a callback cannot cross the core: the JNI layer keeps the first one and throws it from the call of `parse`, `layout` or `read` that led to it, once the core has returned.

`WorkerDepthTests` asserts these 64-level shapes on an **exactly 512 KB** worker in debug and release, against an 8 MB reference worker. Leaves are `mi` containing `x`; structural siblings are `mn` containing `1`. Fixtures use the default math font, 12-point style, default attributes, no images and unconstrained width. Geometry, drawing-item counts, ink bounds, a 128×128-pixel rendering and all five base-language readings are compared with the reference and repeated runs.

| Shape | Wrappers above the leaf |
| --- | --- |
| Single-child `mrow`, `msqrt`, `mstyle`, `mpadded`, `semantics` | 63 |
| Numerator-nested `mfrac`, base-nested `msup`, radicand-nested `mroot` | 63 |
| Single-cell `mtable` → `mtr` → `mtd` | 21 tables (63 element levels) |
| Script-nested `msub`, base-nested `munderover` | 48, plus 15 outer `mrow` |

Additional fixed 64-level tests cover the same shape matrix with inherited `dir="rtl"`, and RTL table alignment through 58 nested rows, including a wrapped neighboring-element target. Geometry, drawing-item counts, ink, pixels and all five base-language readings match the 8 MB reference on an exactly 512 KB worker, including repeated runs. Generated sign reflection keeps the font's glyph runs and introduces no extra drawing-tree depth.

The same shapes are laid out and read on exactly 128 KB and 256 KB stacks too, in debug and release, and compared with the 8 MB reference.

[LineBreakingFuzzTests](../tests/apple/LineBreakingFuzzTests.swift) flags generated layouts with more than 100,000 drawing items. That threshold is a test assertion. The [user guide](user-guide.md#bounds-and-limitations) lists the limits enforced during layout.

### Measuring worker depth

Set `MATHML_MEASURE_WORKER_DEPTH=1` to report the deepest successful pure chain in each fixture; it does not replace the assertions of the 64-level mixed-shape matrix. After integration changes, run it with each complete suite and retain the output for the actual compiler/platform. On iOS the flag must reach the test process: a plain `xcodebuild test` skips `testMeasureWorkerDepth`, so pass it with xcodebuild's `TEST_RUNNER_` prefix.

## Bidirectional text regressions

`BidiTextTests` uses the original purpose-built `MathMLBidiTest.ttf` fixture, generated by [generate_font.py](../tools/biditext/generate_font.py) with fontTools 4.66.1. Its design units are 1,000 per em, character advances 500, and space advances 250. Glyphs are rectangles with known extents; Arabic `isol`, `init`, `medi` and `fina` substitutions have distinct glyph IDs. The fixture and generator are dedicated to the public domain under CC0 1.0.

The assertions were written from the [Unicode Bidirectional Algorithm](https://www.unicode.org/reports/tr9/) rules: word ranges are selected in logical order, numbers keep their internal left-to-right order inside RTL, odd embedding levels reverse the Hebrew letter runs and word placement, brackets mirror at odd levels, and embedding/isolate context survives a soft line boundary. They explicitly list expected visual glyph sequences; they do not derive expected results by invoking the library or another CoreText line. The Arabic sequence `بت تب` has initial then final forms in each two-letter word, giving the visual glyph sequence `beh.fina`, `teh.init`, space, `teh.fina`, `beh.init`. The final word stays on the next logical line.

The fixture checksum is pinned. The core resolves direction for the full token before selecting lines. A control opened before the line can still affect its contents. Breaking at logical word boundaries preserves combining sequences and Arabic joining within a word. See [Shaping](#shaping) and [Line breaking](user-guide.md#line-breaking).

Regression coverage includes exact advances, neutral punctuation, bracket mirroring, embedded numbers, RLO/PDF, LRI/PDI, NBSP and narrow NBSP, fallback-font ink containment, formula neighbors, author paragraph-edge spaces, numeric parentheses in an inherited RTL stack, and consistency of the reported minimum wrapping width. System fallback font shapes are deliberately not used as a glyph-ID oracle.

Mixed-token cases also give inline images known widths and baseline offsets. For the RTL line `אב [13-point image] גד`, the two 20-point Hebrew words and two 5-point spaces produce a 63-point line; its image occupies x = 25 through 38, between the reversed visual words. Adjacent 11-point and 17-point images appear physically in reverse order under RTL while keeping their logical source ownership. Tests cover decorated Arabic fallbacks, explicit LTR token overrides, RLO across an image line, authored edge spaces and image offsets above and below the baseline. Separate integration tests compare repeated layouts and complete versus per-row bitmap drawing, verify wrapped token marks, and retry the reported minimum after removing a smaller authored cap.

`RTLSchemaTests` checks numeric component placements, sign contours, Arabic/Hebrew and mixed nesting, token shaping, explicit table marks, wrapping minima and ink containment with STIX and a non-MATH fallback font. `MathKernTests` independently checks physical RTL corners with synthetic font data. `WorkerDepthTests` compares the 64-level RTL schema matrix on exact 512 KB and 8 MB stacks, including geometry, drawing items, ink, pixels and all base-language readings.

### Elementary math regressions

`ElementaryMathTests` verifies the physical policy under inherited LTR and RTL contexts:

| Requirement | Coverage |
| --- | --- |
| Column coordinates and alignment | Every `stackalign` and `charalign`, signed positions and group shifts, source operator order, Arabic digits and inherited decimal separators. |
| Carries and rules | Every compass point, overridden carry locations, all crossout slopes, asymmetric overhang and ink containment. |
| Long division | Every supported frame with numeric operands; inherited Arabic/Hebrew mixed token operands and carries, explicit token overrides, frame separators and ink containment. |
| Speech | Identical logical stack coordinates in all five base languages and identical division frame coordinates under either direction. |

`DirectionalityScopeTests` checks that invalid direction attributes on table, row, cell and style contexts retain inherited RTL alignment policy, while a valid LTR override changes back to LTR column and group progression. `BidiTextTests` checks logical token wrapping with paragraph bidi context and numeric parentheses in an RTL stack. These tests verify the supported token and elementary scope; separate `RTLSchemaTests` cover structural RTL layout.

## External MathML validation

The harness checks selected standards cases, font data, and real-world inputs.

### Pinned standards subset

[`wpt/manifest.json`](../tests/fixtures/wpt/manifest.json) contains **81 individual numeric assertions from five WPT files**, at revision `38d608e1005d6d7f0fecefb3b7b14109ab3c3b1d`. Cases cover fraction/stack parameters, script shifts/gaps, under/over limits, and radical parameters. This is a count of assertions, not 81 distinct upstream HTML documents.

[`supplemental.json`](../tests/fixtures/wpt/supplemental.json) adds eight checks from two more WPT files at that revision: six grouping-operator spacing cases and two table-cell `mrow` equivalences. The original Ahem font is included unchanged for operator measurements. Source markup, hashes and transformations are recorded separately from the 81-case numeric manifest. These checks run in the same `ExternalValidationTests` class; set `MATHML_EXTERNAL_SUPPLEMENT_REPORT` to export their measurements. Their expectations are upstream geometry assertions, not library baselines.

Each case carries its upstream provenance (file, revision and test identifier), and the original upstream HTML files and BSD license are included. Thirty-six purpose-built fonts are repackaged from WOFF as sfnt using fontTools, with unchanged MATH bytes and glyph metrics, and recorded with their PostScript names. No STIX font is distributed.

CSS backgrounds become MathML `mathbackground`; CSS `mspace {font-size:10px}` becomes `mathsize="10px"`. These measured rectangles have the same geometric meaning as the upstream DOM boxes. The two measured backgrounds are red and blue. For measurements the library's foreground glyphs/rules are drawn transparently in an extra pass; the ordinary opaque draw still supplies bounds checks and gallery images.

Coordinates in reports are points/CSS pixels, relative to the baseline, with **y down**. This requires negating CoreGraphics y-up top/bottom coordinates. The 1-point upstream tolerance is retained; it exceeds the 0.25-point raster quantization.

The manifest explains exclusions for CSS and DOM integration, MathKernInfo, operator spacing, delimiter sizing and stretchy-arrow labels. The numeric subset also excludes one symbolic radical-width assertion and table spans. `MathKernTests` and `TableSpanTests` cover kerning and spans independently. See [Supported markup](user-guide.md#supported-markup) for the operator and script policies.

`reviewed-outcomes.json` records known discrepancies with their classification and observed values. Set `MATHML_STRICT_EXTERNAL=1` to check the upstream expectations even for those cases.

### Batch rendering and reference gallery

The renderer is a Swift package of its own in `tools/externalvalidation/renderer`, which links the checkout's Math Motif. Run it from the repository root on supported macOS/Xcode:

```sh
swift run --package-path tools/externalvalidation/renderer MathMLExternalRender \
  tests/fixtures/wpt/manifest.json external-validation-output
```

The renderer exports PNGs and `mathmotif.json`: root width/ascent/descent, rows, unbreakable width, ink bounds by color, measured background rectangles, readings, clipping observations, registered font identity, platform, a hash of the input manifest, and the actual baseline origin in each PNG's pixel coordinates. Per-case errors, the batch raster budget and the distinct measurements are kept separate: ink bounds, advances and reference boxes are different quantities, and an oversized image is rejected by the batch raster budget rather than drawn.

The reference adapter uses pinned Playwright **1.62.1**, including its pinned browser revisions. Install Node 20+ and pnpm, then:

```sh
cd tools/externalvalidation
pnpm install --frozen-lockfile
pnpm exec playwright install chromium
cd ../..
node tools/externalvalidation/references.cjs \
  tests/fixtures/wpt/manifest.json external-validation-output chromium
```

Use `firefox` or `webkit` as the final argument after installing those Playwright engines. The published reference results cover Chromium only. The tool loads every fixture font explicitly before measuring, parses input as XML into an isolated DOM, and reports anything the adapter cannot reproduce as a per-case reference error rather than a library failure; its allowlist admits only MathML presentation elements and attributes.

The adapter and its browser serve the gallery and comparisons made on request. No gate lane starts a browser, and `gate.py --setup` installs neither Playwright nor Chromium. After a change to the adapter or its pins, run its test, which draws six cases in Chromium:

```sh
python3 tools/externalvalidation/browser_reference_test.py
```

Use a Python 3.14 virtual environment for the gallery, which imports the shared toolkit.

```sh
python3.14 -m venv /tmp/mathml-validation-venv
/tmp/mathml-validation-venv/bin/pip install -r tools/externalvalidation/requirements.txt
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/gallery.py \
  tests/fixtures/wpt/manifest.json external-validation-output
```

Open `external-validation-output/index.html`. It is a standalone gallery with source markup, engine metadata, side-by-side images, baseline-aligned overlays, absolute RGB difference maps, outcome filtering, and numeric discrepancies. `comparison.json` groups results by feature and includes exclusions, errors and issue links. Clipped results and changed/newly passing known discrepancies require review; a failed reference assertion is categorized as an unsuitable reference/test. The shared report rules also cover report validation and how geometry and pixels decide outcomes.

For arbitrary inputs the renderer accepts a manifest with `cases` containing safe unique `id`, standalone `markup`, optional `fontSize` (default 20), and optional `maximumWidth`. Sizes and width constraints must be finite and positive; invalid values are reported per case. An optional `images` object gives an `mglyph`'s image by its `src`: `width` and `height` in points, and optionally a `color` (`red`, `blue`, `gray` or `transparent`) it is filled with, `stretchDirection`, `italicCorrection` and `topAccentAttachment`. Without it, every `mglyph` shows its `alt` text. An optional `fonts` array supplies local paths, PostScript names and SHA-256 hashes. Corpus cases without registered fonts use system STIX Two Math. The browser adapter reports cases with `maximumWidth` constraints as unsupported references; matching browser line breaking requires separate implementation and review.

### Comparison with a browser

`compare.py` draws the formulas of [`comparison/formulas.json`](../tools/externalvalidation/comparison/formulas.json) with Math Motif and with an installed browser, and compares where each draws their parts. They cover scripts, limits, fractions, roots, fences, tables, enclosures, elementary math and right-to-left formulas. It runs on request, on macOS with the built core, Python with Pillow, and Firefox in `/Applications`. It installs nothing.

```sh
python3 tools/externalvalidation/compare.py external-validation-output
```

Open `external-validation-output/index.html` for each formula's two drawings, an overlay and the differences with their reviews. `report.json` holds the same with every part's bounds, the renderer versions, the font's path, version and hash, and the Math Motif revision.

- **Same input.** Both sides draw the same markup at 20 points, four pixels to the point, with the system's STIX Two Math and Geeza Pro for the Arabic letters it lacks. The run stops if a plain row differs.
- **Parts.** Each element with an `id` is a part, drawn in its own `mathcolor`. The tool measures the ink of each color: a part with its marked descendants, and as `:own` what the element draws itself, such as a fraction bar or a surd. `(unmarked)` is the rest and `(all)` the whole formula. Horizontal positions are from the formula's leftmost ink and vertical ones from the baseline. Ink bounds leave out the two renderers' different conventions for element boxes.
- **Differences.** A part differs when an edge is more than 0.05 em from the reference's, when one side does not draw it, or, at the same size, when its pixels do not match, as with a mirrored glyph.
- **Reviews.** [`comparison/review.json`](../tools/externalvalidation/comparison/review.json) records each difference as `acceptable` or a `fault`, with the reason, and under `issue` a name shared by the faults of one cause. The run fails on a difference without a review, on one that no longer matches what was reviewed, and on a review without a difference. Look at the pictures before recording one. Where renderers disagree, the MathML specification decides, or TeX's rules where it is silent.
- **What a browser cannot judge.** A formula with `unjudged` is drawn but not compared: elementary math, `bevelled` and `numalign`, and the `radical` and `northeastarrow` notations. Look at its drawing when it changes. `mfenced` is compared with the `mrow` that MathML 3 defines as equivalent (`referenceMarkup`).

`--also chrome` adds Chrome's drawing and differences, which need no review; Chrome implements no `menclose`. `--renderer chrome` compares with Chrome instead, against its own section of the reviews. Each browser runs headless with a new temporary profile, and stays open for 40 pictures, or fewer when it holds more than 4 GB of memory ([`browsers.py`](../tools/externalvalidation/browsers.py)).

To check that a misplaced part is reported, raise one in Math Motif's drawing only; the run fails and names it:

```sh
python3 tools/externalvalidation/compare.py external-validation-output --displace frac-inline/num
```

The tests of the measurements and the review rules need no browser:

```sh
python3 tools/externalvalidation/test_compare.py
```

### Contact sheet

`contact_sheet.py` draws the formulas of [`contact_sheet_formulas.py`](../tools/externalvalidation/contact_sheet_formulas.py) with Math Motif and other renderers, for comparison by eye. It makes pictures for readers and judges nothing; [`compare.py`](#comparison-with-a-browser) measures differences.

```sh
scripts/build-rust-core.sh macos
python3 tools/externalvalidation/peers.py
python3 tools/externalvalidation/contact_sheet.py
```

`peers.py` fetches MathJax and KaTeX from the npm registry, checks them against the hashes in [`peer-pins.json`](../tools/externalvalidation/peer-pins.json) and keeps them in `~/Library/Caches/MathMotif/peers`. SwiftPM fetches SwiftMath at the commit pinned in [its comparison package](../tools/layoutperformance/swiftmath/macos/Package.swift). Run it once in each checkout.

This draws the pairs listed in `PAIRS`, each a formula by one other renderer and by Math Motif, and replaces everything in [`doc/renderings/comparison`](renderings/comparison): a picture for each drawing, and [`report.json`](renderings/comparison/report.json), the record of each renderer's version, the font and the markup. A formula that the other renderer does not support has only Math Motif's picture.

The pictures have no text, so the README's table names each renderer and its version. After a run, update the versions and look at each pair again, since another version may not have the fault. Choose a pair by its drawings: the fault should be plain at the README's size without an explanation, and this guide should say when other markup for the same formula avoids it: Chrome stretches the bar of De Morgan's law if it is written as U+203E instead of U+00AF. Each row of the table has a `<tbody>` of its own, so that GitHub does not shade every second one behind the white pictures.

All the pictures have the same width, so the README's `width="300"` shows them at one scale.

To review the renderings by eye, draw every formula, with a column for each renderer, LuaTeX and XeTeX among them. The README's pictures stay as they are:

```sh
python3 tools/externalvalidation/contact_sheet.py --all --output .build/contact-sheet-all
```

This writes `sheet.png`, or `sheet-1.png` and so on for more than 15 formulas. Both commands write `report.json` and each renderer's drawings to the output directory, `.build/contact-sheet` by default. The tool needs macOS, the built core, Xcode and Python with Pillow, and it installs nothing:

| Column | Needs |
| --- | --- |
| LuaTeX, XeTeX | `lualatex` or `xelatex` with `unicode-math`, `amsmath` and `cancel`, and Poppler's `pdftoppm` |
| MathJax, KaTeX | `peers.py`, and Firefox to run them and draw what they make |
| SwiftMath | `peers.py`; the tool builds a small program that draws with it |
| Safari | nothing more; `webkit_snapshot.swift` draws with the system's WebKit |
| Firefox, Chrome | the browser in `/Applications`, run headless with a new temporary profile and kept open for all the pictures of a run |

- **Missing renderers.** The tool names a renderer that it cannot run, leaves its column or pairs out, fails, and does not replace the README's pictures.
- **Pages that make markup.** MathJax and KaTeX run in a page of a browser of its own ([`browser_page.py`](../tools/externalvalidation/browser_page.py)), as the pages of `coverage.py` and `peer_chart.py` do. That browser ends with the run, also when the run is killed. The run fails if the browser exits or the page's `/alive` connection closes before the page reports a result. A silent page times out after 5 minutes (10 for `peer_chart.py`).
- **Input.** The browsers get the MathML that Math Motif gets. TeX, KaTeX and SwiftMath get the LaTeX beside it, and so does MathJax, or the MathML where a formula has no LaTeX.
- **Font and size.** Every drawing is at 20 points and four pixels to the point. All have the system's STIX Two Math, with Geeza Pro for the Arabic letters it lacks, except these, which the `--all` sheets and the report name:
  - MathJax has its own build of STIX Two, which can differ from the system's version.
  - KaTeX has its own fonts, the only ones for which its layout has measurements. The tool undoes its enlargement of 1.21, so its em is that of the other columns.
  - SwiftMath has Latin Modern Math, its default. Its converter for other fonts fails on STIX Two Math, and with XITS Math, its nearest relative, SwiftMath draws a missing-glyph box for `\overrightarrow`.
- **TeX.** It draws at its design size of 10 points, with the font's script sizes of 70% and 55%, and its pages are rasterized to match.
- **MathJax extension.** MathJax draws right-to-left and elementary math with `mml3`, an extension that its documentation calls experimental. It needs a browser with XSLT, which Firefox has and Chrome does not.
- **Pixels.** Each drawing is cropped to its ink and pasted on the baseline of its row or pair. Nothing is scaled, thresholded or retouched.
- **Unsupported formulas.** A cell of the `--all` sheets says "not supported" where a browser does not implement an element or attribute, as listed in `UNSUPPORTED`, where TeX, KaTeX or SwiftMath has no LaTeX for the formula, or where a renderer says that it does not know a command. A cell with "error" makes the run fail.

The tests of the formulas and the sheet need no renderer:

```sh
python3 tools/externalvalidation/test_contact_sheet.py
python3 tools/externalvalidation/test_peers.py
python3 tools/externalvalidation/test_browser_page.py
```

The stand-in browser stays alive while a child process opens `/alive` and exits without cleanup. The test allows five seconds for the tool to detect the loss, including startup. A browser can keep the socket open in a separate network process after a renderer dies. In that case the timeout still applies. Closing a tab can also close the socket, so a lost connection alone cannot prove a crash.

For a [manual Firefox crash check](https://github.com/vocaro/math-motif/issues/160#issuecomment-8209359104), start [`browsers.Browser('firefox', 60)`](../tools/externalvalidation/browsers.py) with its temporary profile. Let it open a Marionette session and finish its warmup before navigating to the test server's loopback URL. Verify the page's URL and marker, then confirm that the server is holding the page's `/alive` request open. A timeout before this point leaves the crash check untested. Firefox can log macOS sandbox warnings even when the page connects.

Time detection from a confirmed page process crash until `browser_page.run` reports failure. Check that the browser itself stayed alive. Firefox 162.0.2 refuses WebDriver navigation to `about:crashcontent`, so a navigation error alone cannot verify crash detection.

### Coverage of several renderers

`coverage.py` measures how much of the markup in [W3C's MathML test suite](#w3c-mathml-test-suite) Math Motif, MathJax, Firefox, Safari and Chrome act on. For each test it takes out one element or attribute at a time and compares the drawings with and without it. A drawing that does not change shows that the renderer ignores the markup there. Every comparison is between two drawings of one renderer, so no renderer is the reference for another.

```sh
python3 -I tools/externalvalidation/w3c_suite.py fetch --markup-only
scripts/build-rust-core.sh macos
python3 tools/externalvalidation/peers.py
python3 tools/externalvalidation/coverage.py .build/coverage
```

`report.json` has the scores, the versions, the ID of the measured `src` tree and what each renderer never acts on. `git rev-parse COMMIT:src` prints the tree of a commit, which stays the same when the commit gets another ID on landing. `details.json` has every check. `--only` takes a part of the suite, and `--resume` continues a run that stopped.

- **What it does not show.** A renderer that acts on markup can still draw it wrongly. This is not a count of tests passed, and it does not compare the look of the layouts.
- **What is taken out.** An attribute is removed. A layout element becomes an `mrow`, and an `mi`, `mo` or `ms` becomes an `mtext`. The last need not look different, so the scores are also given without these swaps.
- **What counts.** A check counts if the change shows in at least two renderers. MathML 3 markup that all but one ignore is therefore left out.
- **MathML Core.** Core checks have only elements, attributes and values that Core defines. The browsers implement Core, which leaves out much of MathML 3 on purpose.
- **Left out.** The 40 tests of `ErrorHandling`, for which no drawing is prescribed, `id`, `xref`, `class` and `href`, attributes of other namespaces, and the checks whose drawing is too large for the tool in any renderer.
- **Scale.** The drawings have four pixels to the point, and a shift of one pixel counts as rounding, so a shift of half a point shows. A check whose drawing is too large for a page at that scale in any renderer is drawn at two pixels to the point by all of them.
- **Same conditions.** Browsers get the markup as XML at 20 points with the system's STIX Two Math. Math Motif and the browsers also have Noto Sans Math for the Arabic mathematical letters, which no font of macOS has; the tool fetches it as [the suite's own tests](#w3c-mathml-test-suite) do. MathJax has its own fonts, with STIX Two for the letters, its own style sheet and its `mml3` extension. An `mglyph` picture is the same gray block for all.
- **Checks that need not show.** Taking out markup that repeats what already holds changes no drawing, so a renderer can miss such a check without a fault. In `Presentation/CSS/mprescripts/mprescripts-15`, `mathvariant="normal"` on monospace letters shows only where a renderer has italic monospace ones; Math Motif [draws them with the math font's](user-guide.md#fonts-named-in-markup), which are upright. No check is left out for this.
- **Repeatability.** The tool draws about 60 formulas a second time at other places at each scale, and exits with 1 if a renderer draws one differently.

Checks acted on, measured on December 29, 2026, with macOS 27.3.1:

| Renderer | All (3,304) | All without swaps (2,269) | Core (2,415) | Core without swaps (1,399) |
| --- | ---: | ---: | ---: | ---: |
| Math Motif at 9a1f244 | 3,227 (97.7%) | 2,251 (99.2%) | 2,339 (96.9%) | 1,382 (98.8%) |
| MathJax 4.1.3 | 3,201 (96.9%) | 2,210 (97.4%) | 2,347 (97.2%) | 1,375 (98.3%) |
| Safari 27.3.1 | 2,892 (87.5%) | 1,903 (83.9%) | 2,339 (96.9%) | 1,350 (96.5%) |
| Firefox 162.0.2 | 2,662 (80.6%) | 1,690 (74.5%) | 2,318 (96.0%) | 1,351 (96.6%) |
| Chrome 159.0.8154.113 | 2,289 (69.3%) | 1,371 (60.4%) | 2,249 (93.1%) | 1,332 (95.2%) |

Math Motif acts on the largest share of all checks. On Core it and MathJax act on about the same share, and which is ahead depends on the swaps. Both act on more of MathML 3 than the browsers. On Core all five are close. Math Motif has been [checked against this suite](#w3c-mathml-test-suite) during its development, which the comparison does not correct for. 320 of the 4,480 checks were too large to draw, and 148 were drawn at two pixels to the point.

The tests of the checks and scores need no renderer:

```sh
python3 tools/externalvalidation/test_coverage.py
```

### Comparison with TeX

`src/core/tests/tex_positions.rs` compares where Math Motif and LuaTeX draw the parts of the formulas in [`tex-formulas.json`](../tests/fixtures/tex/tex-formulas.json), with STIX Two Math on both sides. They cover rows, fractions, roots, scripts, large operators, delimiters, accents and matrices. TeX's results are stored, so the test needs no TeX.

- **Parts.** An element with an `id` in a formula's `markup` is the part that `\P{id}{...}` marks in its `latex`. A part's bounds are those of the ink it draws outside the parts within it, in ems, from the formula's leftmost ink and its baseline.
- **Differences.** An edge more than 0.02 em from TeX's needs a review in [`tex-differences.json`](../tests/fixtures/tex/tex-differences.json), with what was observed (Math Motif minus TeX: left, bottom, right and top, y up) and the name of a reason. The test also fails when a reviewed difference changes by more than 0.005 em or goes away.
- **Reasons.** Each has a verdict: `deliberate` for a chosen departure from TeX, `specification` where MathML or OpenType says otherwise, `acceptable` for a choice that none of them settles, and `suspected fault` for what looks wrong in Math Motif. Compare the drawings before recording one, and do not excuse a fault.
- **Settings.** Scripts have no minimum size, except in a formula with `defaultMinimumSize`. TeX's `\nulldelimiterspace` and `\arraycolsep` have Math Motif's values, which `tex-positions.json` records with the versions of TeX and its packages and the font's hash.

After changing the formulas, record the positions again. This needs LuaLaTeX with `unicode-math` and `amsmath`, as in TeX Live, and macOS's STIX Two Math (or the same file, named with `--font`):

```sh
python3 tools/externalvalidation/tex_positions.py
cargo test --manifest-path src/Cargo.toml --locked --test tex_positions
```

`--keep DIRECTORY` keeps TeX's input and output. Review the change to `tex-positions.json` when the version of TeX changes. The tests of the tool need no TeX:

```sh
python3 tools/externalvalidation/test_tex_positions.py
```

### Independently decoded font data

`stix-fonttools.json` records fontTools **4.63.0** expectations for the installed STIX Two Math: all 56 constants, coverage-keyed italic/accent values, minimum connector overlap, variants, assemblies, and glyph IDs. The Rust core's `src/core/tests/face.rs` queries every glyph, including absent coverage entries. Lengths in constants are em units; percentages remain percentages; glyph measurements remain font design units. This static-font oracle checks unadjusted metrics only. It is decoded by fontTools, not by the library, and bound to the hash of the installed font table, so a different system font skips visibly instead of being compared with another font's values. MathKernInfo and Device/VariationIndex records have independent synthetic byte and point-placement expectations in the Rust core's `src/core/tests/math_kern.rs`, `src/core/tests/math_adjustment.rs` and `src/core/tests/math_variation.rs`, including a generated variable-font fixture. The original CC0 fixture can be regenerated with fontTools 4.63.0 using `python3 tools/mathvariation/generate_font.py`; its SHA-256 is `b54cfe1902fd9cfe82d7280b0bd4bbd918326c18d07ec04567c7d23a91f1905e`. Its invariant rectangular outline and independent MATH/GDEF records establish a 4-point axis at the default and a 10-point axis at weight 650 (20-point font size), after `avar` remaps the normalized weight 0.5 to 0.75.

The MATH table hash must match the installed font; `MATHML_REQUIRE_FONT_ORACLE=1` makes a mismatch fail instead of skip. To run against an updated installed font, independently decode it into a temporary oracle (review changes before updating the pinned JSON):

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/font_oracle.py \
  /System/Library/Fonts/Supplemental/STIXTwoMath.otf /tmp/stix-oracle.json
MATHML_FONT_ORACLE=/tmp/stix-oracle.json MATHML_REQUIRE_FONT_ORACLE=1 \
  cargo test --manifest-path src/Cargo.toml --test face
```

### Real-world corpus

#### Bundled corpora

`ExternalCorpusTests` runs offline in the regular suite using two checked-in datasets:

- 100 textbook equations selected from 2,100 distinct formulas in eight OpenStax Precalculus 2e modules. The pinned revision `4922e46ebc04326979e19392ccc2384cb8b9076c` specifies CC-BY-4.0 in its LICENSE, README and collection metadata. Current upstream editions use different terms. Sampling uses the existing display/complexity/rare-element strata and seed 52.
- 296 distinct MathML inputs from four SRE Mathspeak files at the project's existing pinned Apache-2.0 revision. All 293 valid formulas must render, and the three incomplete script pairs must produce their recorded `invalidMarkup("mmultiscripts")` error.

Every valid bundled input checks its hash, finite/bounded dimensions, deterministic layout and raster ink containment. A bounds rejection or raster-budget exclusion fails the bundled check. These are robustness checks. Each corpus is pinned by byte count and SHA-256 with its license recorded, and tests never download anything. The textbook sample includes 52 inline and 48 display formulas; it covers functions, complex numbers, logarithms, trigonometric identities, matrices, geometric sequences, limits and derivatives. The SRE corpus adds nested roots, embellished operators, annotations and tensors. This is broader structural coverage, not a claim of representative coverage of all mathematical documents.

They are test-target resources, bundled with their full licenses, notices, source license evidence and per-case provenance. See the [corpus files](../tests/fixtures/corpora) and [third-party notices](licenses/THIRD_PARTY_NOTICES.md). `MATHML_CORPUS_REPORT` exports the combined results. `MATHML_CORPUS_MANIFEST` adds a local manifest to the bundled cases, preserving the external importer/report workflow.

##### Regenerating the bundled corpora

Use Python with `lxml==6.0.2`. From the repository root:

```sh
python3 tools/externalvalidation/bundle_corpora.py --cache /tmp/mathml-corpus-sources --download --verify
```

The script downloads missing files only when `--download` is supplied, verifies every source against `tools/externalvalidation/bundled-corpus-pins.json`, and compares deterministic regeneration with the checked-in resources. Run without `--verify` to write the regenerated bundle. With the cache populated, omit `--download` for a fully offline regeneration. The textbook sampler uses seed 52 and round-robin display/complexity/rare-element strata; SRE includes every distinct input in the four pinned files, merging speech-preference duplicates. Cases are not selected based on renderer results.

Keep the pinned textbook revision when regenerating. The upstream edition has changed its license.

#### OpenStax Calculus sample

This sample contains 100 equations from six pinned OpenStax Calculus CNXML modules. All 100 pass the layout invariants and render in both Math Motif and Chromium. The visual review covers 24 pairs and leaves some differences unclassified.

The sources and derived corpus retain **CC-BY-NC-SA-4.0**, so they stay outside the repository. The offline importer checks the six exact source hashes and the license hash and uses seed 52; display mode is inferred from CNXML equation wrappers only when MathML omits it.

For research validation under the source license, acquire the pinned local inputs:

```sh
python3 - <<'PY'
import json
import urllib.request
from pathlib import Path
pins = json.loads(Path('tools/externalvalidation/openstax-pins.json').read_text())
root = Path('/tmp/mathml-openstax-input'); root.mkdir(exist_ok=True)
base = f'https://raw.githubusercontent.com/{pins["repository"]}/{pins["revision"]}/'
for source in pins['sources'] + [{'file': 'LICENSE', 'path': 'LICENSE'}]:
    raw = urllib.request.urlopen(base + source['path'], timeout=30).read()
    (root / source['file']).write_bytes(raw)
PY
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_openstax.py \
  /tmp/mathml-openstax-input /tmp/mathml-openstax-corpus
MATHML_CORPUS_MANIFEST=/tmp/mathml-openstax-corpus/manifest.json \
  MATHML_CORPUS_REPORT=/tmp/openstax-results.json swift test --jobs 2 --filter ExternalCorpusTests
swift run --package-path tools/externalvalidation/renderer MathMLExternalRender /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery
node tools/externalvalidation/references.cjs \
  /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery chromium
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/gallery.py \
  /tmp/mathml-openstax-corpus/manifest.json /tmp/openstax-gallery
```

The gallery initially labels all corpus inputs `unreviewed`; review records its dispositions under the same shared rules. The committed results identify the 24 inspected inputs and describe the selection policy. Corpus `pass` means only a limited visual review found no obvious defect; it is not a standards claim.

#### Sampling a local HTML corpus

The command below requests 1,000 equations from a local corpus. For the [ar5iv April 2024 release](https://sigmathling.kwarc.info/resources/ar5iv-dataset-2024/), obtain access under its license agreement and supply a local subset of the `no_problem` HTML files. The importer accepts UTF-8 HTML containing presentation MathML. It does not download data or accept agreements. For another corpus, supply its own license and source metadata.

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/sample_corpus.py \
  /path/to/licensed/html /tmp/mathml-corpus --count 1000 --seed 52 \
  --release ar5iv-04-2024-no_problem --license C-UDA-1.0 \
  --source-url https://sigmathling.kwarc.info/resources/ar5iv-dataset-2024/
MATHML_CORPUS_MANIFEST=/tmp/mathml-corpus/manifest.json \
  MATHML_CORPUS_REPORT=/tmp/corpus-results.json swift test --jobs 2 --filter ExternalCorpusTests
swift run --package-path tools/externalvalidation/renderer MathMLExternalRender /tmp/mathml-corpus/manifest.json /tmp/corpus-gallery
```

Sampling is deterministic from a recorded seed and stratified by inline/display mode, logarithmic node count and rarest element. Each case also records its original source file, element/attribute usage and complexity. Token text/annotations are retained. Built-in HTML entities resolve to Unicode; no external entity loads. The pinned lxml bundles libxml2 2.14; with an older libxml2 (a different parser can change the text it reports), only its unknown-tag diagnostic for MathML and HTML5 elements is tolerated. Such a parser excludes a source that uses an HTML5-only reference or fills its 100-diagnostic log, rather than sampling markup that could differ. Input-limit exclusions and shortfalls below the requested sample count are explicit. Start with a bounded source subset; this importer keeps candidate markup in memory and does not stream the full 318 GB dataset.

Corpus tests verify each markup hash and check finite/bounded dimensions, determinism, and ink containment when the raster budget permits. At 2x, they allow one point (the public contract's two device pixels) for bitmap quantization/smoothing. Robustness success remains `unreviewed` for typography. Differential comparisons and manual review classify outcomes, input-limit errors included, as a pass, a bug, an intentional difference, an unsupported feature, invalid or out-of-bounds input, or an unsuitable reference or test.

### W3C MathML test suite

[W3C's MathML test suite](https://www.w3.org/Math/testsuite/) supplies formulas with sample renderings. Its [overview](https://www.w3.org/Math/testsuite/) places the tests under the [W3C Document License](https://www.w3.org/copyright/document-license-2023/), which allows unmodified copies but not adapted ones, and the harness adapts the markup before rendering it. No file of the suite is therefore in the repository. [`w3c-suite-pins.json`](../tools/externalvalidation/w3c-suite-pins.json) lists the tests and the SHA-256 of each file, and [`w3c-suite-outcomes.json`](../tests/fixtures/w3c-suite/w3c-suite-outcomes.json) records one outcome per test.

Fetch the files, measure every formula, and compare the measurements with the record:

```sh
python3 -I tools/externalvalidation/w3c_suite.py fetch --measure
MATHML_REQUIRE_W3C_SUITE=1 swift test --jobs 2 --filter W3CSuiteTests
```

`fetch --measure` writes `cases.json` and downloads the fonts and images used by formulas, omitting the gallery samples. `fetch --markup-only` downloads just the markup for coverage comparisons and leaves the Presentation MathML measurement manifest untouched. w3.org can serve a picture recompressed, and it then fails its hash.

The files go to `~/Library/Caches/MathMotif/w3c-mathml-suite`; `--cache` and `MATHML_W3C_SUITE` name another directory. A first fetch makes one request every three seconds. w3.org refuses clients that it takes for bots: the command then stops, keeps what it has, and can be run again later.

Two tests, `Topics/BiDi/LTR/mathvariant1` and its RTL counterpart, need Arabic mathematical letters, which no font of macOS has. They are drawn with Noto Sans Math, named under `fonts` in the pins. `fetch` downloads it from the pinned commit, checks its hash and keeps it in the same cache, so it is never part of the repository. The measuring test registers it for its own process after the other formulas are measured. The renderer registers it for the whole run, where CoreText can fall back to it for other characters that no system font has.

The regular `swift test` run always checks that each pinned test has an outcome. It measures the formulas only where a fetched copy exists, so it needs no network. A test fails when a formula's width, ascent, descent or error changes by more than 0.5 points, and, on the OS version of the record, when its bitmap changes.

For the gallery, run `python3 -I tools/externalvalidation/w3c_suite.py fetch` to download the sample pictures. To compare the pictures by eye, render the cases and write a page that shows each sample rendering beside Math Motif's picture and recorded outcome:

```sh
python3 -I tools/externalvalidation/w3c_suite.py manifest w3c-cases.json
swift run -c release --package-path tools/externalvalidation/renderer MathMLExternalRender w3c-cases.json w3c-output
python3 -I tools/externalvalidation/w3c_suite.py gallery w3c-output
```

| Field | Values |
| --- | --- |
| `outcome` | `correct`; `gap`, with `issue`; `out-of-scope`. `note` gives the reason for the last two. |
| `judged` | `looked`: a person or agent compared the picture with the sample rendering, or with the markup where there is none. `automatic`: the measurements were compared with those of a case judged by looking. `not judged`: never `correct`. |
| `observed` | What the formula measures. |

The samples use other fonts and renderers, so a judgment compares structure and position, not pixels. Tests whose layout depends on the page width are laid out at 860 points. To accept a change, review the pictures, record the measurements with `MATHML_W3C_SUITE_RECORD=observed.json`, and copy the changed `observed` values and the OS version into the outcomes file. `w3c_suite.py pin` rewrites the pins from the files that w3.org serves; review its difference before committing it.

The suite's tests for Content MathML have pins, outcomes and a cache of their own, so that either part can be fetched and recorded without the other: [`w3c-content-pins.json`](../tools/externalvalidation/w3c-content-pins.json), [`w3c-content-outcomes.json`](../tests/fixtures/w3c-suite/w3c-content-outcomes.json) and `~/Library/Caches/MathMotif/w3c-mathml-content-suite`. Give each command above `--content`, and use `MATHML_REQUIRE_W3C_CONTENT_SUITE`, `MATHML_W3C_CONTENT_SUITE` and `MATHML_W3C_CONTENT_SUITE_RECORD`. Only the markup is pinned, and the outcomes are judged from it: what Content MathML looks like is the renderer's choice, so a drawing is correct when it says what the markup means.

### Updating fixtures and lanes

Obtain a WPT checkout at the exact manifest revision, including the selected `mathml` sources and `fonts/math` files. The importer is deliberately restricted to reviewed arithmetic expressions and rectangle assertions.

```sh
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_wpt.py \
  /path/to/pinned/wpt tests/fixtures/wpt
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/convert_fonts.py \
  /path/to/pinned/wpt tests/fixtures/wpt
/tmp/mathml-validation-venv/bin/python tools/externalvalidation/import_wpt_supplement.py \
  /path/to/pinned/wpt tests/fixtures/wpt
/tmp/mathml-validation-venv/bin/python -m unittest discover \
  -s tools/externalvalidation -p 'test_*.py'
```

The importer and converter reject source/font hash mismatches using `wpt-pins.json`. Changing the WPT revision and pins is the explicit source review. Review `reviewed-outcomes.json` independently of imports; a review may change only an entry's classification, issue reference and observed value, never the expectation.

Run tooling regressions with the pinned dependencies. The optional integration test exercises the native renderer's per-case errors and PNG origins; without its environment variable it skips:

```sh
swift build --package-path tools/externalvalidation/renderer
MATHML_NATIVE_RENDERER="$(swift build --package-path tools/externalvalidation/renderer --show-bin-path)/MathMLExternalRender" \
  /tmp/mathml-validation-venv/bin/python -m unittest discover \
  -s tools/externalvalidation -p 'test_*.py'
```

The `external-debug` and `external-release` Queuekeeper lanes run the pinned subset, the font oracle and the bundled corpora in debug and release and keep their JSON reports ([bounds](#time-limits)). The normal `swift test` suite includes them as well. These Swift checks run on the maintainer Macs. Broader corpus and browser jobs run on demand. [Fuzzing](#fuzzing) has a lane of its own.

## Gate bounds

The lanes, their commands and timeouts are in [queuekeeper.json](../queuekeeper.json) and [scripts/gate.py](../scripts/gate.py). Maintainers run them through [Queuekeeper](https://github.com/vocaro/queuekeeper); contributors only need the commands in [Running tests](#running-tests). The times are from Apple silicon Macs running macOS 27 and Xcode 27, built from cold or warm caches, and are a guide, not a promise.

### Why every test is `@MainActor`

Every test runs on the main thread's 8 MB stack, as under XCTest. On a 512 KB cooperative thread, where Swift Testing otherwise runs it, freeing the deepest test trees can overflow the stack.

Swift Testing sets a time limit only for a suite or a test, and the compiler's default isolation would also put the helpers that work on other threads on the main actor. So each test says `@MainActor` and each suite `@Suite(.timeLimit(.minutes(10)))`. The gate's checks fail for one that does not (`scripts/tests/test_swift_tests.py`).

### The iOS runtime pin

The gate selects one iOS runtime deliberately (iOS 27.2, not the seeds that share its version number) so that every run uses the same simulator. The package's iOS deployment target is 17.0. The iOS lane runs the Swift suite and the Rust core's stack-limit unit tests on the same pool simulator. The latter check that a thread with enough stack stays on its own stack even on iOS, where stacker cannot find its bounds. Run `scripts/build-rust-core.sh --test-ios-limits UDID` to repeat these tests on an already booted simulator.

### Time limits

- **Per-test limit, 600 s.** Chosen, not measured. The whole gate, one lane at a time, took about 850 s from cold builds, so no single test comes near it.
- **Each lane's `timeout`.** A backstop for a hang the per-test limit cannot see, such as a build that stops answering. Each is more than twice its lane's longest passing run on the slowest machine measured. The suites took roughly 280 to 660 s for the debug lane, 60 to 390 s for the optimized lane and 280 to 700 s for the iOS lane on a quiet machine, and about twice that on a loaded one, so the whole gate and the iOS lane have 3000 s, the debug lane 2400 s and the optimized lane 2100 s. The iOS lane's limit also leaves a hung test its 600 s first.
- **The Rust core lane, 2100 s.** It runs the same tests as the optimized suite, whose longest pass beside other work took three times as long as the core's own tests.
- **The `docs` lane, 10 s.** The checker takes about half a second; the rest is room for host load.
- **The `gate-checks` lane, 60 s.** The checks took 5 to 8 s on a quiet machine. Queuekeeper's rule for a timeout is twice the slowest passing run, and at least 60 s.
- **The `gate-platform` lane, 3000 s.** This is a separate backstop for Windows cross-checking and portable tests followed by an Android native build, the build of the Rust tests for Android, an emulator boot, those tests on the emulator and the instrumentation run. The Rust tests took 33 to 56 s to build for Android from cold and under a second once built. On an API 35 arm64 emulator, running 751 tests in 80 binaries took 149 to 154 s in three runs, including the transfer of the fixtures, fonts and binaries. The lane also waits for another checkout's Android run on the same Mac to end. Each of its commands has 1200 s, and the emulator 600 s to boot.
- **The platform gate's Rust tests without debug information.** With it their build for Android took 6.4 GB of `src/target`, each of the 55 test binaries was about 110 MB, and they took 7 s longer to build and 17 s longer to run. Without it the build takes 1.4 GB and a test binary is about 19 MB.
- **The `gate-corpus` lane, 310 s.** A cold pass over the pinned 100 OpenStax and 296 SRE cases took about 150 s on the slower machine; warm runs take a few seconds. The lane reads cached sources; downloads belong to `provision`.
- **The `provision` lane, 40 s.** From empty caches it measured 9 to 10 s on a busy machine that had the Rust toolchain: it creates the virtual environments with their pinned packages, and fetches the 17 pinned corpus source files, the 18 pinned MathML Core tables and the test fonts.
- **The public API checks.** The Rust and Swift checks have 600 s each, a backstop. The Rust check took 19 s from an empty target folder, most of it to build the crate's dependencies, and 2 s after that. The Swift check took under 2 s. The Android check reads the classes that the host tests compile, and runs in the same Gradle command: with those classes compiled, the whole command took 5 to 6 s.
- **The gate's 8-minute warning budget.** With warm build products the gate occupies the machine for 250 to 430 s in the measured runs. Eight minutes rounds above the slowest warm run. These times exclude waiting for admission, provisioning and transfer.
- **Parallelism.** The gate group runs its lanes at once, with two jobs for every build, one test process per suite, one test at a time, and no parallel testing on iOS.
- **External-validation lanes.** The `external-debug` and `external-release` filter selects six tests, and both lanes run at once.

### Remaining waits

No test holds a wall-clock limit that a busy host can break. The complexity guards compare the thread CPU time of a larger input with a smaller one's, which leaves out time spent waiting for a core. The remaining waits only bound a hang, far above what a quiet host takes: two minutes for a Chromium case that draws in a fraction of a second, for example.

## Regenerating the README gallery

The [README gallery](../README.md#rendering-examples) renders the checked-in [MathML examples](examples/mathml) and [LaTeX examples](examples/latex) with [RenderGallery.swift](examples/RenderGallery.swift). On macOS 27 with Xcode 27, run these commands from the repository root:

```sh
scripts/build-rust-core.sh macos
swift build
gallery_build="$(swift build --show-bin-path)"
swiftc -swift-version 6 -target "$(uname -m)-apple-macosx27.0" -parse-as-library \
  -I "$gallery_build" -L "$gallery_build" -lMathMotif -lmath_motif \
  -I src/bindings/apple/generated/CMathMotif.xcframework/macos-arm64/Headers/CMathMotif \
  doc/examples/RenderGallery.swift -o .build/render-gallery
.build/render-gallery
```

This writes five PNGs to `doc/renderings/`. Each uses STIX Two Math at 28 points, centered on a white canvas at 2× resolution: 320 × 120 points for the gallery and 160 × 120 points for the quick start's result. If you change a MathML or LaTeX example, update the corresponding markup in the README as well.

## Releasing

Read the repository's draft security advisories, which only its administrators see and no issue mentions:

```sh
gh api repos/vocaro/math-motif/security-advisories -f state=draft -X GET --jq '.[] | "\(.ghsa_id) \(.severity) \(.summary)"'
```

For each one, check that its fix is on `main`, or decide that it waits for a later release. A draft says what else depends on it, such as work to hold back or a line that the release notes need once it is published.

Then see what the packages' [public API records](#public-api-records) say has changed since the last release, whose tag is `vLAST` here. If a line went away or changed, the version to release is a new major version, and its notes list the change:

```sh
git diff vLAST -- src/core/public-api.txt src/bindings/apple/public-api.txt src/bindings/android/api
```

Then, from a clean checkout of `main` on a Mac with GitHub CLI authenticated and Queuekeeper configured, run the release command with the intended version number:

```sh
scripts/release.py VERSION
```

For a minor or patch release, have [cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks) on the release Mac’s `PATH`. Before submitting the release branch, the command compares the Rust crate with its default features and the Swift library with the latest stable release tag. A failure of either check stops the release. A new major version allows the incompatible changes documented in the release notes.

Every release is also [fuzzed](#fuzzing) before its branch is submitted, which takes about 15 minutes. A fault or a run that could not measure stops the release. A failing input may show a vulnerability, so follow [SECURITY.md](../SECURITY.md) with it.

The command advances the tracked package versions and workspace lockfile together, adds a changelog section from the commits since the last release (or preserves an existing section for that version), and builds the Apple XCFramework with `scripts/package-release.sh VERSION`. It stores the versioned archive in `src/target/release/vVERSION/`, commits the version and checksum changes on a release branch, and lands them through Queuekeeper. It checks the landed commit against the archive's build inputs and refreshes the archive if another change to those inputs landed ahead of the release. It then waits for the Android, Linux, Windows, WebAssembly and release artifact workflow runs on the landed commit, and publishes nothing unless all of them pass within an hour. A push that changes none of the artifact workflow's paths does not start it, so the command dispatches it for the version being released. After that it publishes the GitHub release for that exact commit with the checked archive and release notes, and returns the checkout to `main`. If a command fails, correct the reported problem and rerun the same version from the clean release branch or `main`. After a hosted run fails, rerun it in GitHub Actions if the failure was by chance or a later push canceled it. Otherwise land a fix and release from `main`.

The [Android and Windows release workflow](../.github/workflows/release-artifacts.yml) builds and attaches the Android AAR archive, Windows x64 and ARM64 SDK archives, and the .NET NuGet package after the release is published. A maintainer can also dispatch that workflow for a version to verify the packages as workflow artifacts before publishing a release. After a successful stable release run, the [registry publication workflow](../.github/workflows/publish-registries.yml) automatically dispatches the Maven Central, NuGet.org, and crates.io publication workflows on `main`. Push builds, manual artifact builds, and prereleases skip registry publication. Follow the release and registry workflows in GitHub Actions to see when publication and consumer checks finish.

The workflow assembles each package with a script that runs outside the workflow too and publishes nothing. `scripts/package-android.sh VERSION` writes the Android archive and stages the Maven publications. `scripts/package-windows-sdk.sh TARGET RID VERSION` writes the SDK archive of one architecture from the library that `scripts/build-windows.sh --target TARGET` built. `scripts/package-nuget.sh VERSION RUNTIMES` packs the NuGet package from the native files of both architectures. The packages go to `dist/`. For a release, `scripts/attach-release-assets.sh` attaches them, and `scripts/dispatch-registry-publishers.sh` starts the registry publishers.

When packing the .NET library, `dotnet pack` uses Python 3 to generate the NuGet README from the [Windows section](user-guide.md#windows) of the user guide. Keep the `## Windows` heading and put its subsections under `###` headings. The [generator](../scripts/nuget_readme.py) converts local links to GitHub URLs. To preview the result from the repository root, run `python3 scripts/nuget_readme.py .build/nuget/README.md`.

### Publishing the Rust core to crates.io

The `math-motif` crate in `src/core` publishes the Rust engine used by the platform bindings. Keep its version aligned with the project's public release and update the workspace lockfile. The C and Windows native implementation crates remain private to the repository.

The registry archive includes the Rust source, its [crate README](../src/core/README.md), and copies of the project and third-party licenses. After updating `LICENSE` or `doc/licenses/`, synchronize the corresponding files under `src/core/` and run the license-copy regression check.

Configure [trusted publishing](https://crates.io/docs/trusted-publishing) for the `math-motif` crate in crates.io. Register repository owner `vocaro`, repository `math-motif`, workflow file `crates-publish.yml`, and GitHub environment `crates-release`. Restrict this environment to the `main` branch. The [registry publication workflow](../.github/workflows/publish-registries.yml) dispatches [Publish Math Motif to crates.io](../.github/workflows/crates-publish.yml) using the stable release version. The publisher checks out the released tag, verifies the crate version and license copies, performs a Cargo dry run, and publishes using a short-lived credential. It then runs a fresh consumer of the exact version from crates.io. The registry archive excludes the repository's integration tests, which depend on shared source-tree fixtures. A unit test in `src/core/src` is in the archive, so it must not read a file outside `src/core/src`. Run `scripts/build-rust-core.sh --test-package` to package the crate, verify that it builds, and run its tests from the package, as the gate does. If necessary, retry the publishing workflow on `main` with the exact release version after checking whether the version is already in the registry.

### Publishing to NuGet.org

The `MathMotif` NuGet package targets `net10.0`. Its supported Windows runtimes are `win-x64` and `win-arm64`. Adding another target framework would require checking the managed binding's API usage and compatibility, maintaining additional managed builds, and testing installation and native library loading on each supported runtime. Targeting .NET Standard alone would also broaden compile-time compatibility without broadening native operating-system support.

Configure the [NuGet.org trusted publishing policy](https://learn.microsoft.com/nuget/nuget-org/trusted-publishing) for the `MathMotif` package using the intended owner's account. Create the GitHub `nuget-release` environment with the branch restricted to `main`. Set the environment secret `NUGET_USER` to the publishing user's NuGet.org profile name. In the package owner's NuGet.org trusted publishing settings, register repository owner `vocaro`, repository `math-motif`, workflow file `nuget-publish.yml`, and environment `nuget-release`. Select the intended NuGet.org owner (the individual account or its organization) and enter the exact package pattern `MathMotif`. Enable the scope for publishing new packages for the first release and the scope for publishing new versions for subsequent releases. The first upload can create the package ID through this policy. Confirm that the ID is available or already belongs to the selected owner. The exact pattern limits the policy to this package ID. NuGet.org assigns ownership when the first package upload is accepted. If the policy is temporarily active, complete the first authenticated publication within its activation window or reactivate it in the NuGet.org account.

After the release artifact workflow attaches the validated `.nupkg`, the [registry publication workflow](../.github/workflows/publish-registries.yml) dispatches [Publish MathMotif to NuGet.org](../.github/workflows/nuget-publish.yml) with the release version. It checks the release asset digest, package metadata, licenses, and both DLL architectures, and installs it in fresh Windows x64 and ARM64 console applications. It obtains a short-lived publishing credential via GitHub's identity token and pushes the verified package to NuGet.org. Separate post-publication jobs install the version from NuGet.org once the package is indexed. If indexing takes longer than the validation window, rerun only the failed consumer jobs once the version is available.

After a change to `src/Cargo.lock`, regenerate the crate license report with `python3 tools/rust/crate_licenses.py`. The script tests [fail until it matches](#generated-files-and-pinned-versions). Check the [redistribution instructions](licenses/THIRD_PARTY_NOTICES.md#redistributing-mathmotif) and the reports for each packaged target before publishing.

[Documentation index](../README.md#documentation)
