# Math Motif contributor instructions

Layout and speech are the Rust core in `src/core/`, in the Cargo workspace at `src/Cargo.toml`. The shared C interface is in `src/capi/`, the platform bindings are in `src/bindings/`, and the shared test fixtures are in `tests/fixtures/`. The Swift package links the built library from `src/bindings/apple/generated`. Git does not have it: run `scripts/build-rust-core.sh` after a clone or a change to the core (`--setup` first, once per Mac). Never commit the built library: a release carries it as an archive that `scripts/package-release.sh` makes.

Build and test with `swift test --jobs 2`, in debug and in release (`-c release -Xswiftc -enable-testing`); the gate lanes are in `queuekeeper.json`. A hook warns when the built core is out of date; install it once per clone:

```sh
git config core.hooksPath scripts/hooks
```

The reasons behind the gate's bounds are in [the developer guide](doc/developer-guide.md#gate-bounds).

Take a simulator from the project's Queuekeeper pool, also for a quick manual check. Never create one with `simctl`, use another project's, or let a tool choose one. Give the tool the UDID that `take` prints, and release the simulator when you finish, also after a failure:

```sh
qk apple simulator-pool take --device iPhone-17-Pro --runtime iOS-27-2 --purpose "why you need it"
qk apple simulator-pool release UDID
```

Builds and tests can run directly.

Land changes on `main` through Queuekeeper. Commit the changes on a separate branch, submit it with `qk land <branch>`, and follow the queue to the landing result. Push directly to `main` only when the owner explicitly instructs you to do so.

The queue fails a gate that runs fewer tests than its last passing run. A commit that removes tests says so with trailers: `Tests-Removed: gate`, and one `Tests-Removed: <lane>` line for each lane in `queuekeeper.json` that runs fewer tests, such as `Tests-Removed: gate-macos-debug`.

The core is also packaged for Android (`src/bindings/android/`, Kotlin, with a JNI layer that `scripts/build-android.sh` builds) and for Windows (`src/bindings/windows/native`, the library apps load, with a C++ header and a C# library in `src/bindings/windows/`). [Android builds](doc/developer-guide.md#android-builds) and [Windows builds](doc/developer-guide.md#windows-builds) say how to build and test them. A change to what the Swift package offers belongs in all of them.

## Layout decisions

Start from the specifications: MathML Core, then MathML 3 for what Core leaves out, and the font's MATH table. Follow them for what markup means and which attributes do what. For spacing, size and position, depart from them where drawings show a better result, and record the departure and its reason in the user guide.

Other renderers are not authorities. A difference from one is a reason to look, not a fault, and agreement with one does not justify a layout. Show the owner before and after drawings of a visible change.

Judge a change by drawing it in several formulas, not only in the one that prompted it: a spacing that suits one pair of letters can look wrong with another.

## Writing

Use American spelling in code, comments, documentation and commit messages. Localized text that users see follows its own locale.

Document current behavior and actionable instructions. Omit commentary about the project's evolution, release status, work in progress, and roadmap or future plans unless the user explicitly requests it.
