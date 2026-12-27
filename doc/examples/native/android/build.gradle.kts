plugins {
    id("com.android.application") version "9.5.3"
}

android {
    namespace = "com.vocaro.mathmotifsample"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "com.vocaro.mathmotifsample"
        minSdk = 31
        targetSdk = 35
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildTypes {
        // A release build as an app makes one: R8 shrinks and renames the package, but for what the
        // package's consumer rules keep. `src/minified` uses the package from inside the app.
        create("minified") {
            initWith(getByName("release"))
            isMinifyEnabled = true
            signingConfig = signingConfigs.getByName("debug")
            matchingFallbacks += "release"
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "minified-rules.pro")
            testProguardFiles("minified-test-rules.pro")
        }
    }
    // The instrumented tests are of one build type: this one's are in `src/androidTestMinified`.
    if (providers.gradleProperty("mathMotifMinified").orNull == "true") testBuildType = "minified"
    sourceSets.getByName("main").assets.srcDir("../gallery")
    // Optional directory with STIXTwoMath.otf, for comparing the same math font across hosts.
    providers.gradleProperty("mathFontDirectory").orNull?.let {
        sourceSets.getByName("main").assets.srcDir(it)
    }
}

dependencies {
    val aar = providers.gradleProperty("mathMotifAar").orNull
    val version = providers.gradleProperty("mathMotifVersion").orNull
    require((aar == null) != (version == null)) { "Set mathMotifAar or mathMotifVersion" }
    if (aar != null) implementation(files(aar))
    else implementation("com.vocaro:math-motif:$version")
    if (providers.gradleProperty("mathMotifStixCompanion").orNull == "true") {
        require(version != null) { "The STIX companion requires mathMotifVersion" }
        implementation("com.vocaro:math-motif-font-stix:$version")
    }
    androidTestImplementation("androidx.test:runner:1.7.0")
}
