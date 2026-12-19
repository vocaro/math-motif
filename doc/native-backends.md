# Native backends

Application builds use public SDK or operating-system facilities when they provide the behavior
MathML Motif needs and achieve comparable performance. This reduces the code and data distributed
with an app and allows the platform to make use of its font and text services. The mathematical
layout engine, MathML semantics, operator dictionary, and mathematical speech remain shared.

Every proposed replacement must pass the relevant functional tests and be measured against the
Rust implementation on the target platform, with the same workload, fonts, toolchain and OS.
[Platform baselines](platform-baselines.md) record the first measurements. In a controlled
comparison, a reproducible regression of about 20 percent in representative end-to-end latency
or throughput is a starting point for retaining the faster implementation; the absolute cost,
size savings, memory and API availability also determine the default. Add component-specific
workloads when the shared formulas do not exercise the affected work.

## Build-time encoding selection

Application builds have a configurable legacy XML encoding decoder. Select it with the environment
variable `MATHML_MOTIF_ENCODINGS` when building from a checkout:

| Selection | Behavior |
| --- | --- |
| `auto` (default) | Use the platform's selected default, currently the native decoder on each platform. |
| `native` | Use Foundation, Java Charset, or Windows code pages. |
| `rust` | Use the Rust core's `encoding_rs` tables for supported legacy encodings. |

```sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-rust-core.sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-android.sh
MATHML_MOTIF_ENCODINGS=rust scripts/build-windows.sh
```

On Apple, the local XCFramework's generated C header exposes a compile-time constant to the Swift
wrapper, matching the linked Rust build. Android records its selection in the generated JNI
directory: Gradle compiles the corresponding Kotlin source set and the build script rebuilds
previously built ABIs when switching selections. Windows can also select the Cargo feature
`rust-encodings` directly when building the `mathml-motif-windows` package. Switch back with
`MATHML_MOTIF_ENCODINGS=native` and repeat the build command. Published Apple archives use the
native default. Standalone Rust and C builds continue to use their Cargo feature defaults.

The legacy character set names and mappings are those of the selected decoder, so they can vary
between implementations and OS versions. The shared XML parser enforces the same MathML tree
contract, input limits and rejection of document type declarations in both configurations.

## Other components

Native font discovery and fallback are already standard on the application platforms. Their Rust
alternative requires a way to give the native renderer the exact faces selected by the Rust font
resolver. Unicode segmentation, bidirectional analysis, XML parsing, glyph metrics and text shaping
are candidates for further native backends, subject to the same functional and performance policy.

[Documentation index](../README.md#documentation)
