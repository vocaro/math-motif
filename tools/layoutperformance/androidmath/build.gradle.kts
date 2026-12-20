import java.security.MessageDigest

plugins { id("com.android.application") version "9.5.3" }

val motifAar = file(providers.gradleProperty("mathMotifAar").get())
val mathAar = file(providers.gradleProperty("androidMathAar").get())
fun sha256(file: File) = MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") { "%02x".format(it) }
require(sha256(mathAar) == "2fd80ca27109a7c342a9ee3d4a2f8e973d752d6c91fe5f657b099cd00bae487a") { "AndroidMath v1.1.0 AAR digest mismatch" }

android {
    namespace = "com.vocaro.mathcomparison"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    defaultConfig {
        applicationId = "com.vocaro.mathcomparison"
        minSdk = 31
        targetSdk = 35
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        testInstrumentationRunnerArguments["motifRevision"] = providers.gradleProperty("mathMotifRevision").get()
        testInstrumentationRunnerArguments["motifAarSha256"] = sha256(motifAar)
    }
    buildTypes.getByName("release").signingConfig = signingConfigs.getByName("debug")
    testBuildType = "release"
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets.getByName("androidTest").assets.srcDir("../data")
}

dependencies {
    implementation(files(motifAar, mathAar))
    implementation("org.jetbrains.kotlin:kotlin-stdlib:2.2.10")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
