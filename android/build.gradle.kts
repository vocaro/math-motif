plugins {
    id("com.android.library") version "9.5.3"
}

group = "com.vocaro"
version = "1.0.0"

// The Rust core and the JNI layer for each ABI, which scripts/build-android.sh builds and Git does
// not have.
val nativeLibraries: File = file("../rust/target/android/jni")
val encodingBackend = nativeLibraries.resolve(".encoding-backend").takeIf { it.isFile }?.readText()?.trim() ?: "native"
require(encodingBackend in listOf("native", "rust")) { "Rebuild the native libraries: invalid encoding backend $encodingBackend" }

val xmlBackend = nativeLibraries.resolve(".xml-backend").takeIf { it.isFile }?.readText()?.trim() ?: "rust"
require(xmlBackend in listOf("native", "rust")) { "Rebuild the native libraries: invalid XML backend $xmlBackend" }

val inkBackend = nativeLibraries.resolve(".ink-backend").takeIf { it.isFile }?.readText()?.trim() ?: "rust"
require(inkBackend in listOf("native", "rust")) { "Rebuild the native libraries: invalid ink backend $inkBackend" }

android {
    namespace = "com.vocaro.mathmlmotif"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    if (providers.gradleProperty("performanceProbe").isPresent) {
        testBuildType = "release"
    }

    defaultConfig {
        // Android 12, the first that draws glyphs by their numbers (Canvas.drawGlyphs) and says which
        // font it falls back to for a character (TextRunShaper).
        minSdk = 31
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs(nativeLibraries)
            kotlin.srcDir("src/encodings/$encodingBackend/kotlin")
            kotlin.srcDir("src/xml/$xmlBackend/kotlin")
            kotlin.srcDir("src/ink/$inkBackend/kotlin")
        }
        getByName("androidTest") {
            // The fonts of the Swift package's tests, which these lay out with too, the core's fixtures, and
            // the fonts that scripts/fetch-test-fonts.sh fetches there, if it has.
            assets.srcDirs("../Tests/MathMLMotifTests/ExternalFixtures/fonts", "../rust/tests/fixtures", "../rust/target/test-fonts", "../tools/layoutperformance/data")
        }
    }
}

dependencies {
    androidTestImplementation("androidx.test:runner:1.7.0")
}
