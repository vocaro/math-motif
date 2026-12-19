// The Android package of MathML Motif: a library, and the tests that run on a device or an emulator.
// scripts/build-android.sh builds its native library first.

pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "mathml-motif"
