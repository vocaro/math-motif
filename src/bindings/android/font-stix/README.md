# STIX Two Math companion

This Android AAR contains STIX Two Math Regular, unmodified from [v2.13b171](https://github.com/stipub/stixfonts/tree/744a22a4dd626cd14d75728aef34fc8ad7c85db0), including its original license and font changelog. The upstream source and the exact OpenType binary are available at that revision. The binary's SHA-256 is `3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c`.

Add `io.github.vocaro:math-motif-font-stix` at the same release version as `io.github.vocaro:math-motif`. Load the font once and retain it:

```kotlin
val stix = android.graphics.fonts.Font.Builder(context.assets, "math-motif-font-stix/STIXTwoMath-Regular.otf").build()
val style = MathStyle(fontSize = 56f, font = stix)
```

The companion includes the unmodified font under the SIL Open Font License 1.1. Its copyright, license and changelog are distributed beside the font in the asset directory.
