plugins {
    id("com.android.library") version "9.5.3"
    `maven-publish`
}

group = "io.github.vocaro"
version = providers.gradleProperty("mathMotifVersion").getOrElse("2.0.0")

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
val encodingBackend = nativeLibraries.resolve(".encoding-backend").takeIf { it.isFile }?.readText()?.trim() ?: "native"
require(encodingBackend in listOf("native", "rust", "none")) { "Rebuild the native libraries: invalid encoding backend $encodingBackend" }

val xmlBackend = nativeLibraries.resolve(".xml-backend").takeIf { it.isFile }?.readText()?.trim() ?: "rust"
require(xmlBackend in listOf("native", "rust", "none")) { "Rebuild the native libraries: invalid XML backend $xmlBackend" }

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

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs(nativeLibraries)
            resources.srcDir(noticeResources.get().asFile)
            kotlin.srcDir("src/encodings/${if (encodingBackend == "none") "rust" else encodingBackend}/kotlin")
            kotlin.srcDir("src/xml/${if (xmlBackend == "none") "rust" else xmlBackend}/kotlin")
        }
        getByName("androidTest") {
            // The fonts of the Swift package's tests, which these lay out with too, the core's fixtures, and
            // the fonts that scripts/fetch-test-fonts.sh fetches there, if it has.
            assets.srcDirs("../../../tests/fixtures/ExternalFixtures/fonts", "../../../tests/fixtures/ExternalFixtures/layout", "../../../tests/fixtures/ExternalFixtures/Corpus", "../../../tests/fixtures/core", "../../target/test-fonts", "../../../tools/layoutperformance/data")
        }
    }
}

dependencies {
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
