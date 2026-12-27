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

<!-- queuekeeper:agents begin sha256=a8b15fc8f1023fe7 -- written by `qk agents setup`; `qk agents remove` takes it out -->
Never push to main. Commit on your own branch, then run `qk land --wait BRANCH` as a
background command from your own session's folder, even when the branch is checked out in
another worktree such as a subagent's, and follow it to its result. Exit 0 means landed, 1 means it came back
with a reason, and 75 means the queue is held or the wait reached its limit. Your branch is in the queue
only once the output says `queued ID` or `ID already holds`: it then stays queued if the wait ends at 75 or
is interrupted, so follow it with `qk queue wait ID`, or run the same `qk land --wait BRANCH` again, which
follows the entry already queued. While the output says that your commit `is not queued`, as it does while it
waits for conflicting entries ahead, nothing lands it: if the wait ends there, run the same command again, and
never report the branch as queued. Run tests and builds with `qk run LANE` or
`qk admit -- COMMAND`, never bare, so that they wait their turn on the shared Macs. Run unittest
suites with `qk unittest`, never `python3 -m unittest`. Send a long run's output to a file, never
through `tail` or `head`, and trim when reading it; `qk progress` says how far a run has got.
Never poll for a run in a `sleep` loop: a background command reports when it ends.
Do not commit, switch branch or otherwise move HEAD in a checkout while a `qk run` is running in it: a run on
this Mac then ends unmeasured (exit 3), so commit first or hold the commit until the run reports.
A commit that removes tests carries a trailer `Tests-Removed: LANE`, beside its other trailers, for each
lane that then runs fewer tests, or the queue sends the branch back; a gate that runs those lanes needs none of its own.
When a landing comes back with a conflict, settle it by rebasing your own commits onto
`origin/main`, not by merging main into the branch. Unlike other long runs, run `qk land --wait BRANCH`
bare, with no `cd`, redirect or wrapper around it: the background command's output file and exit
status already hold the result, and a permission rule that allows `qk land` matches only the bare
command, leaving a compound one to Claude Code auto mode's classifier, which may refuse it.
Take every simulator from this project's pool, also for a quick check by hand:
`qk admit --here -- qk apple simulator-pool take --device TYPE --runtime RUNTIME` prints its UDID, and
`qk apple simulator-pool release UDID` gives it back when you are done; `qk apple simulator-tests` takes its
own. Never create or clone a simulator yourself, and never use one of another project, another session or
Xcode's defaults. Give the UDID that `take` printed to every tool that drives a simulator, one from an MCP
server included, before it attaches to a device or picks one itself; never a name or `booted`.
<!-- queuekeeper:agents end -->
