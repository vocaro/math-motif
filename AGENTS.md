# MathML Motif contributor instructions

Layout and speech are the Rust core in `rust/`, which the package links from `rust/apple`. Git does not
have it: run `scripts/build-rust-core.sh` after a clone or a change to the core (`--setup` first, once
per Mac). Never commit the built library: a release carries it as an archive that
`scripts/package-release.sh` makes.

Build and test with `swift test --jobs 2`, in debug and in release (`-c release -Xswiftc
-enable-testing`); the gate lanes are in `queuekeeper.json`. A hook warns when the built core is out of date;
install it once per clone:

```sh
git config core.hooksPath scripts/hooks
```

The reasons behind the gate's bounds are in [doc/gate-measurements.md](doc/gate-measurements.md).

The core is also packaged for Android (`android/`, Kotlin, with a JNI layer that
`scripts/build-android.sh` builds) and for Windows (`rust/windows`, the library apps load, with a C++
header and a C# library in `windows/`). [doc/android.md](doc/android.md) and
[doc/windows.md](doc/windows.md) say how to build and test them. A change to what the Swift package
offers belongs in all of them.

## Writing

Use American spelling in code, comments, documentation and commit messages. Localized text that
users see follows its own locale.
