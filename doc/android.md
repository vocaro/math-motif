# Android

The Android package is a Kotlin library, `com.vocaro.mathmlmotif`, in [`src/bindings/android/`](../src/bindings/android). It
parses, lays out and reads formulas aloud with the same core as the Swift package, and draws into any
`android.graphics.Canvas`. It uses no view, web view or script engine.

It needs Android 12 (API level 31): the first version that draws glyphs by their numbers
(`Canvas.drawGlyphs`) and says which font it falls back to for a character (`TextRunShaper`).

## Installation

Download the Android ZIP from a [GitHub release](https://github.com/vocaro/mathml-motif/releases)
that includes Android artifacts, and extract `mathml-motif.aar` into the app's `libs/` directory.
Add it to the Android module's Gradle dependencies:

```kotlin
dependencies {
    implementation(files("libs/mathml-motif.aar"))
}
```

The archive contains the Kotlin library and the native core for all four Android ABIs. For an older
release or a development build, [build from a checkout](#building).

## Quick start

```kotlin
import com.vocaro.mathmlmotif.MathLayout
import com.vocaro.mathmlmotif.MathMLNode
import com.vocaro.mathmlmotif.MathStyle

val markup = """<math display="block"><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>"""
val formula = MathMLNode.parse(markup.toByteArray())
val layout = MathLayout(formula, MathStyle(fontSize = 56f, isDisplay = true))
// The left end of the first row's baseline goes to (x, y).
layout.draw(canvas, 0f, layout.ascent)
val reading = formula.accessibilityDescription(Locale.getDefault())
```

- Lengths are in the units the host draws in, usually pixels: convert a size in `sp` before it goes
  into a `MathStyle`. Everything a layout reports is in the same units.
- y grows downward, as on a canvas: a row's `originY` is positive below the first row's baseline.
  The Swift package's y grows upward, as CoreGraphics's does.
- `MathLayout` is immutable and thread-safe: lay out on any thread, draw on any.
- Parsing and layout throw a `MathLayoutException`: `Unsupported` (show the formula's `alttext`),
  `LimitExceeded` or `InvalidMarkup`.
- Line breaking, rows, images and the bounds on untrusted input are those of the Swift package:
  see [line breaking](line-breaking.md), [images](images.md) and [limits](limits.md).

## Fonts

The default is an installed math font, such as Noto Sans Math, when the device provides one.
A device without a font with a MATH table uses the system's serif. The core then uses built-in
constants and draws radicals, fences and stretched arrows itself, and operators such as ∑ and ∫ stay
at their text size. The mathematical alphabets come from the system's symbol fonts.

For a math font's typography, give the style one. Any font with a MATH table will do; STIX Two Math,
which Apple's systems have, is under the SIL Open Font License:

```kotlin
// Once, and kept: each new Font is read again.
val stix = Font.Builder(context.assets, "STIXTwoMath-Regular.otf").build()
val style = MathStyle(fontSize = 56f, font = stix)
```

A font's variation settings are those it was built with (`Font.Builder.setFontVariationSettings`).
Characters the math font lacks take the font Android itself falls back to for them. The rest of
[the font guide](fonts.md), on the MATH table's adjustments and `mathDeviceScale`, applies as written.

## Images

A `MathImageProvider` answers an `mglyph`'s `src` with a `MathImage`: an `android.graphics.Bitmap`
with the size and the metrics that [the image guide](images.md) describes. A bitmap that is only
alpha (`Bitmap.Config.ALPHA_8`) is a mask, filled with its token's color. Layout asks for each
distinct `src` once, before it lays out.

## Spoken readings

`accessibilityDescription` reads in English, and `accessibilityDescription(locale)` in the vocabulary
for a `java.util.Locale`, as [the speech guide](speech.md) describes. `MathReading.language` is the
vocabulary that was used, for a host to choose a voice by.

A host's own vocabulary implements `MathVocabulary` and goes into a `MathVocabularyCatalog`, under the
[extension contract](speech-locales.md). Where the Swift protocol has a property for each word and a
function for each phrase, the Kotlin interface has the core's own shape: `words`, a map from
`MathWord`, and one `compose` that is given a `MathPhrase` with its parts. There is no counterpart of
`MathRegionalVocabulary`.

## What Android does in the core's place

As on Apple platforms, the system does what it can and the core is built without it:

| Work | Android |
| --- | --- |
| Finding the fonts to fall back to | `TextRunShaper`, which names the system's font for a character |
| Reading a font's bytes | `Font.getBuffer`, the mapped file, without a copy |
| Measuring glyphs that are pictures or layers of color | `Font.getGlyphBounds` |
| Markup in encodings other than Unicode's | `java.nio.charset.Charset` |
| Resolving bidirectional character levels | ICU's bidirectional paragraph analysis |
| Optional XML parsing | Android's SDK pull parser |
| Drawing | `Canvas.drawGlyphs`, `drawPath`, `drawRect` and `drawBitmap` |

Shaping and outline measurement stay in the core. The package's tests hold STIX Two Math layouts
to the sizes the core gives on the other platforms.

## Building

`scripts/build-android.sh` builds the native library, the core with the JNI layer in
[`src/bindings/android/src/main/jni`](../src/bindings/android/src/main/jni), for the four ABIs into `src/target/android/jni`,
which Git does not have. Gradle packs what is there:

```sh
ANDROID_NDK_HOME=/path/to/ndk scripts/build-android.sh
gradle -p src/bindings/android assembleRelease
```

The library is `src/bindings/android/build/outputs/aar/mathml-motif-release.aar`: about 5 MB with all four ABIs,
of which an app carries the ones it ships. The build needs the Rust that `scripts/build-rust-core.sh`
names with its four Android targets, the NDK, Gradle 9, and the SDK's `platforms;android-36` and
`build-tools;36.0.0`.

Set `MATHML_MOTIF_ENCODINGS=rust` when running the native build script to select the Rust encoding
decoder. Set `MATHML_MOTIF_GRAPHEMES=native` to select Android's ICU grapheme segmentation.
`MATHML_MOTIF_BIDI=rust` overrides the default ICU bidi implementation.
`MATHML_MOTIF_XML=native` selects the SDK parser. Rust XML parsing is the default for Android.
Gradle uses the implementations recorded by that build. See [native backends](native-backends.md).

To test, on a device or emulator that `adb` reaches:

```sh
ANDROID_NDK_HOME=/path/to/ndk scripts/build-android.sh arm64-v8a
gradle -p src/bindings/android connectedDebugAndroidTest
```

The tests lay out in the fonts of the Swift package's tests and read the core's speech fixture. Those
that need a MATH font take STIX Two Math from `src/target/test-fonts`, where
`scripts/fetch-test-fonts.sh src/target/test-fonts` puts it, and are skipped without it.
`RenderingProbe` writes PNGs of sample formulas for a person to look at; its comment says how.

[Documentation index](../README.md#documentation)
