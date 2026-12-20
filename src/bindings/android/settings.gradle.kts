// The Android package of Math Motif: a library, and the tests that run on a device or an emulator.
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

rootProject.name = "math-motif"
