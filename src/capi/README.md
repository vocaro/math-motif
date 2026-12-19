# C interface to the MathML Motif core

A static and a dynamic library, `mathml_motif_c`, with one header,
[`include/mathml_motif.h`](include/mathml_motif.h), which documents every function. It is for hosts
in any language that can call C. The Swift package is built on it (see
[the core's README](../core/README.md#the-swift-package)), and so are the packages for
[Android](../../doc/android.md), through a JNI layer, and for [Windows](../../doc/windows.md).

A host:

1. makes an `MMLFace` from a font file's bytes, and `MMLFonts` from its faces and a fallback: the
   operating system's, or the host's own functions;
2. parses markup into an `MMLNode`, or builds one;
3. lays it out with an `MMLStyle`, to a width, into an `MMLLayout`;
4. draws each row's `MMLCommand`s: glyphs, rectangles, paths and images, in points with y up, with the
   bytes, index and variation settings of the layout's own faces;
5. reads it aloud with `mml_node_read`, in a built-in vocabulary or its own.

[`examples/describe.c`](examples/describe.c) does all of it but the drawing.

The host gives images' sizes by `src` before it lays out, where the Swift API asks for an image when
layout meets it: collect them from the tree's `mglyph`s. Offsets in text are in bytes of UTF-8, not in
UTF-16 units.

## Building

From `src/`, on a Mac:

```sh
cargo build --release --package mathml-motif-c
cc -I capi/include capi/examples/describe.c target/release/libmathml_motif_c.a \
    -liconv -framework Foundation -framework CoreText -framework CoreFoundation -lobjc -o describe
./describe /System/Library/Fonts/Supplemental/STIXTwoMath.otf
```

On other systems, `cargo rustc --release --package mathml-motif-c --lib --crate-type staticlib --
--print native-static-libs` lists what to link with the static library. The standalone core and C interface
are also built in Linux, Android, Windows, and WebAssembly CI.
`--no-default-features --features rust-graphemes,rust-bidi,rust-xml` leaves out the search of the system's fonts
and legacy encoding tables, for a host that has its own. On Apple, Android or Windows,
`--no-default-features --features native-graphemes,rust-bidi,rust-xml` uses the platform's Unicode segmentation.
Android and Windows also support `native-bidi`. Apple and Windows support `native-xml`;
the Android native XML option is specific to the Kotlin package, which supplies its parser. The
`native-ink` feature requires an ink callback in every `MMLFontData` and is intended for hosts with
an appropriate font service. See [native backends](../../doc/native-backends.md).

Build with Rust's default `panic = "unwind"`: the interface catches a panic and returns
`MML_STATUS_INTERNAL` or NULL, where `abort` would end the host's process.

## The header

[cbindgen](https://github.com/mozilla/cbindgen) writes the header from the sources, and a test fails
when it is out of date. After a change:

```sh
UPDATE_HEADER=1 cargo test --package mathml-motif-c --test header
```

The interface may still change: nothing is released with it.

## Tests

`qk run rust` runs them with the core's. `tests/interface.rs` lays out and reads the formulas of the
core's speech fixture through the interface and compares every value with the core's own, has a host
supply a vocabulary, fallback faces and images, and checks what is released when. `tests/program.rs`
compiles the header as C99, C17 and C++11, and builds and runs the example with the system's C compiler.
