plugins {
    id("com.android.library") version "9.5.3"
    `maven-publish`
}

group = "com.vocaro"
version = providers.gradleProperty("mathMotifVersion").getOrElse("2.0.1")

val repositoryDirectory = rootDir.resolve("../../../").canonicalFile
val noticeResources = layout.buildDirectory.dir("generated/publication-notices")
val stageNotices = tasks.register<Sync>("stageNotices") {
    into(noticeResources)
    into("META-INF/math-motif") {
        from(repositoryDirectory.resolve("LICENSE"))
        from(repositoryDirectory.resolve("doc/licenses")) { exclude("RUST-CRATES.txt") }
        from(providers.gradleProperty("mathMotifRustNotices").map { file(it) }
            .orElse(repositoryDirectory.resolve("doc/licenses/RUST-CRATES.txt"))) { rename { "RUST-CRATES.txt" } }
    }
}

// The Rust core and the JNI layer for each ABI, which scripts/build-android.sh builds and Git does
// not have.
val nativeLibraries: File = file("../../target/android/jni")

// Gradle packs whatever is there, also nothing, into a package that then fails at its first use. This
// fails the build that would pack it instead.
val checkNativeLibraries = tasks.register("checkNativeLibraries") {
    val libraries = fileTree(nativeLibraries) { include("*/libmath_motif.so") }
    val directory = nativeLibraries.path
    inputs.files(libraries)
    doLast {
        if (libraries.isEmpty) {
            throw GradleException("No libmath_motif.so is under $directory. Run scripts/build-android.sh, which builds the library for each ABI, before Gradle packages it.")
        }
    }
}
tasks.matching { Regex("merge.*JniLibFolders").matches(it.name) }.configureEach { dependsOn(checkNativeLibraries) }

// The arrays of bytes that the host tests in src/test read: what src/capi/tests/bytes.rs holds the core's writers to.
val byteFixtures: File = repositoryDirectory.resolve("tests/fixtures/android")

android {
    namespace = "com.vocaro.mathmotif"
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

    publishing {
        singleVariant("release") { withSourcesJar() }
    }

    testOptions {
        unitTests.all {
            it.inputs.dir(byteFixtures)
            it.systemProperty("mathMotifByteFixtures", byteFixtures.path)
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs(nativeLibraries)
            resources.srcDir(noticeResources.get().asFile)
        }
        getByName("androidTest") {
            // The fonts of the Swift package's tests, which these lay out with too, the core's fixtures, and
            // the fonts that scripts/fetch-test-fonts.sh fetches there, if it has.
            assets.srcDirs("../../../tests/fixtures/ExternalFixtures/fonts", "../../../tests/fixtures/ExternalFixtures/layout", "../../../tests/fixtures/ExternalFixtures/Corpus", "../../../tests/fixtures/core", "../../target/test-fonts", "../../../tools/layoutperformance/data")
        }
    }
}

dependencies {
    // The host tests, which need no device and no native library: `gradle testDebugUnitTest`.
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:runner:1.7.0")
}

// Ship the library guide as the documentation artifact for the Kotlin API.
val documentationJar = tasks.register<Jar>("documentationJar") {
    archiveClassifier = "javadoc"
    from(repositoryDirectory.resolve("doc/user-guide.md"))
    from(repositoryDirectory.resolve("LICENSE"))
}

tasks.named("preBuild") { dependsOn(stageNotices) }

publishing {
    publications {
        register<MavenPublication>("release") {
            artifactId = "math-motif"
            afterEvaluate { from(components["release"]) }
            artifact(documentationJar)
            pom {
                name = "Math Motif"
                description = "MathML and LaTeX parsing, layout, drawing and spoken readings for Android."
                url = "https://github.com/vocaro/math-motif"
                licenses {
                    license {
                        name = "MIT License"
                        url = "https://opensource.org/license/mit"
                    }
                }
                developers {
                    developer {
                        id = "vocaro"
                        name = "Vocaro Technologies LLC"
                        url = "https://github.com/vocaro"
                    }
                }
                scm {
                    connection = "scm:git:https://github.com/vocaro/math-motif.git"
                    developerConnection = "scm:git:ssh://git@github.com/vocaro/math-motif.git"
                    url = "https://github.com/vocaro/math-motif"
                }
            }
        }
    }
    repositories {
        maven {
            name = "staging"
            url = uri(layout.buildDirectory.dir("maven-staging"))
        }
    }
}
