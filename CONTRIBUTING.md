# Contributing to Math Motif

## Building and testing

Use the [developer guide](doc/developer-guide.md) for the repository layout and setup. Follow the build instructions for [Apple](doc/developer-guide.md#apple-builds), [Android](doc/developer-guide.md#android-builds) or [Windows](doc/developer-guide.md#windows-builds). Run the [tests](doc/developer-guide.md#running-tests) for the components you change. For documentation, run `qk docs check` from the repository root.

## Pull requests

Open an issue first for anything larger than a small fix, so that the change can be agreed on before you spend time on it. Then open a pull request as usual, having run the relevant checks.

This repository lands on `main` through Queuekeeper's merge queue, not by merging pull requests. Once a pull request is accepted, a maintainer lands its commits through the queue, with your authorship kept, and closes the pull request. On each pull request, GitHub's runners test the Rust core on Linux, on an Android emulator and on Windows, with the Android and Windows packages, and build it for WebAssembly. They do not have the macOS and Xcode versions the Swift suites need, so the gate tests your commits on the maintainer's Macs when they land.

## Style

- Use American spelling, except in localized user-facing text.
- Write each Markdown paragraph on one source line so the reader's viewer can wrap it to fit the window.
- Change behavior and its tests together. Do not edit the pinned fixtures in `corpora`, `fonts` and `wpt` under `tests/fixtures/` to make a test pass; the manifests record where they came from.
- Update the [user guide](doc/user-guide.md) for app behavior and the [developer guide](doc/developer-guide.md) for implementation and tooling. Keep documentation in `doc/`. The [Windows section](doc/user-guide.md#windows) also supplies the NuGet README.
- Describe current behavior and the reasons for design choices. For benchmarks, give the results, conditions and limits of the comparison. Leave the sequence of fixes and reruns in version control and measurement records.
- Record third-party adaptations in [the notices](doc/licenses/THIRD_PARTY_NOTICES.md) and keep license texts in `doc/licenses/`.

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE).

To report a security problem, see [SECURITY.md](SECURITY.md) instead of opening an issue.
