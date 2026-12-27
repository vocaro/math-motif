# Native formula galleries

These small apps share [five formulas](gallery/formulas.tsv): an inline fraction, a displayed quadratic formula, a long sum that wraps as the window narrows, right-to-left math and an inline image supplied by the host. Each app lets you choose the formula and its spoken-description language. The language selector changes the generated reading while preserving the formula and authored text, including the inline “Let” and image alternative text. Resize the window or rotate the device to see line breaking; the inline examples align the host's text with the formula's first baseline. Switch from the system math font to STIX Two Math to compare typography against the other platforms.

The image provider recognizes only the local `diamond` identifier and returns a generated blue image. Other identifiers receive the library's authored `alt` fallback.

## iOS, iPadOS, and macOS (SwiftUI)

Install Xcode with Swift 6.2 or later, and XcodeGen (`brew install xcodegen`). From the repository root, build the local Swift package and generate the gallery project:

```sh
scripts/build-rust-core.sh
xcodegen generate --spec doc/examples/native/apple/project.yml
open doc/examples/native/apple/MathMotifGallery.xcodeproj
```

Select the **Gallery-iOS** scheme for an iPhone or iPad simulator on Apple silicon, or for a physical device with your signing team configured in Xcode. Select **Gallery-macOS** to run on your Mac. Both schemes build the same SwiftUI source and use the shared formula fixture. Resize the macOS window or change the iPad window size to exercise line breaking.

The gallery uses Core Graphics drawing through SwiftUI Canvas, draws inline host text at the math baseline, supplies a generated image for the image attachment, and exposes the spoken formula as an accessibility label and visible text. Apple platforms already ship STIX Two Math, which is the package's default math font. The explicit STIX toggle demonstrates selecting that font by its PostScript name.

## Android

Install Android SDK 36 and build tools 36.0.0, Gradle 9.9.1, and use an Android 12 (API 31) or later device. Extract the Android release ZIP into a directory. Build and install the app with the extracted AAR from the repository root:

```sh
gradle -p doc/examples/native/android -PmathMotifAar=/absolute/path/math-motif.aar assembleDebug
adb install -r doc/examples/native/android/build/outputs/apk/debug/math-motif-gallery-debug.apk
adb shell am start -n com.vocaro.mathmotifsample/.GalleryActivity
```

For a version listed on Maven Central, use `-PmathMotifVersion=VERSION` in place of `-PmathMotifAar`. When testing a local staged Maven repository, also pass `-PmathMotifRepository=/absolute/path/to/maven-staging`.

To choose a different font, supply `-PmathFontDirectory=/absolute/path/to/font-directory` containing `STIXTwoMath.otf`. You can fetch the test font with `scripts/fetch-test-fonts.sh` into a separate directory. Only bundle fonts your app has permission to redistribute.

The custom `View` is hardware accelerated and sets its `contentDescription` to the selected reading. TalkBack users can focus the graphic; a visible text label also shows the reading and its vocabulary language. The app uses the package's Canvas drawing API in `onDraw`, with the layout rebuilt when the selection, font, or available width changes.

The instrumentation smoke test checks each formula's layout, hardware Canvas and accessible text against the packaged AAR:

```sh
gradle -p doc/examples/native/android -PmathMotifAar=/absolute/path/math-motif.aar connectedDebugAndroidTest
```

The `minified` build type is the app as R8 shrinks and renames it for release, the package included. Its rules file, [`minified-rules.pro`](android/minified-rules.pro), says nothing about the package, so the build shows whether the package's own consumer rules keep what its native library calls. Its tests parse, lay out, draw and read, also with a vocabulary of the app's:

```sh
gradle -p doc/examples/native/android -PmathMotifAar=/absolute/path/math-motif.aar -PmathMotifMinified=true connectedMinifiedAndroidTest
```

## Windows

Extract the Windows SDK ZIP for your architecture, and the .nupkg from the same release into a NuGet source directory. Both apps run on Windows 10 or later. Copy `STIXTwoMath.otf` (if desired) beside an executable to enable its font toggle. The native controls expose the spoken formula as a read-only, keyboard-accessible text field.

### C++ (Win32 and Direct2D)

Use CMake 3.16 or later and Visual Studio with the C++ desktop development tools. Run from the repository root with the extracted SDK path and its architecture (`x64` or `ARM64`):

```sh
cmake -S doc/examples/native/windows-cpp -B build-gallery -A x64 -DCMAKE_PREFIX_PATH=C:/sdk/math-motif-win-x64
cmake --build build-gallery --config Release
build-gallery/Release/gallery.exe
ctest --test-dir build-gallery --build-config Release --output-on-failure
```

The CMake imported target supplies the headers and import library. The build copies the DLL and formula gallery beside the executable. The window handles resizing and per-monitor DPI changes, draws into an `ID2D1HwndRenderTarget`, and recreates the target if Direct2D loses it. Its smoke test renders the gallery into pixel buffers and verifies its spoken descriptions.

### C# (Windows Forms)

Install the .NET 10 SDK on Windows. Use the local NuGet source directory and the actual package version from the release:

```sh
dotnet restore doc/examples/native/windows-dotnet/Gallery.csproj --source C:/packages -p:MathMotifVersion=2.0.1
dotnet run --project doc/examples/native/windows-dotnet/Gallery.csproj --no-restore -p:MathMotifVersion=2.0.1
dotnet run --project doc/examples/native/windows-dotnet/Gallery.csproj --no-restore -p:MathMotifVersion=2.0.1 -- --smoke
```

The custom control passes the available width to `MathLayout` in device-independent pixels, renders at the monitor's DPI and draws the resulting bitmap into the native window. It sets its accessible name to the spoken formula. The smoke mode renders all cases through the package and checks their readings.

### Comparing Windows and Android renderings

The C# gallery also renders the [five probe formulas](../../../tests/fixtures/ExternalFixtures/layout/rendering-probe.tsv) used by the Android package's rendering probe. This command writes separate PNGs at 56 device-independent pixels using the system math font or an explicitly selected font file:

```sh
dotnet run --project doc/examples/native/windows-dotnet/Gallery.csproj --no-restore -c Release -p:MathMotifVersion=2.0.1 -- --renderings renderings/system
dotnet run --project doc/examples/native/windows-dotnet/Gallery.csproj --no-restore -c Release -p:MathMotifVersion=2.0.1 -- --renderings renderings/stix C:/fonts/STIXTwoMath.otf
```

The release artifact workflow uploads both sets from each Windows architecture, and the Android workflow uploads corresponding probe images from API levels 31 and 35. Compare them against local PNGs produced by the Android rendering probe. Install the debug instrumentation APK after Gradle's connected test run, then run the probe with `-e renderings true` and with `-e font STIXTwoMath.otf` for the second set. Compare a common font and formula size first, then the system defaults. Check the live gallery on devices separately, including Windows display scaling, Android rotation, wrapping, and accessible text. A bitmap probe exercises the native renderer independently of the display.
