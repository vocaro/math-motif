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
    else implementation("io.github.vocaro:math-motif:$version")
    if (providers.gradleProperty("mathMotifStixCompanion").orNull == "true") {
        require(version != null) { "The STIX companion requires mathMotifVersion" }
        implementation("io.github.vocaro:math-motif-font-stix:$version")
    }
    androidTestImplementation("androidx.test:runner:1.7.0")
}
