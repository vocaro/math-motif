import com.android.build.api.artifact.ScopedArtifact
import com.android.build.api.variant.ScopedArtifacts
import kotlinx.validation.api.dump
import kotlinx.validation.api.filterOutNonPublic
import kotlinx.validation.api.loadApiFromJvmClasses

plugins {
    id("com.android.library") version "9.5.3"
    `maven-publish`
    // For its library alone, which the API tasks below call.
    id("org.jetbrains.kotlinx.binary-compatibility-validator") version "0.18.1" apply false
}

kotlin { explicitApi() }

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

// The folder of the library that `scripts/build-panic-tests.sh kotlin` builds, for the host tests that need one.
val panicLibrary: File? = providers.gradleProperty("mathMotifPanicLibrary").orNull?.let { file(it) }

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
        ndk.abiFilters += listOf("arm64-v8a", "x86_64")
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
            if (panicLibrary == null) {
                it.filter.excludeTestsMatching("com.vocaro.mathmotif.PanicTests")
            } else {
                it.inputs.dir(panicLibrary)
                it.systemProperty("java.library.path", panicLibrary.path)
            }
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
            assets.srcDirs("../../../tests/fixtures/fonts", "../../../tests/fixtures/formulas", "../../../tests/fixtures/corpora", "../../../tests/fixtures/golden", "../../target/test-fonts", "../../../tools/layoutperformance/data")
        }
    }
}

// The public API as Java and Kotlin callers link it, against the recorded one: `gradle checkKotlinAbi`
// compares, and `gradle updateKotlinAbi` records a deliberate change. The validator's own plugin and the
// Kotlin plugin's `abiValidation` make no tasks for the Kotlin that the Android plugin builds in, so these
// call the validator's library. They read the debug variant, which the host tests compile too.
abstract class KotlinAbi : DefaultTask() {
    @get:Classpath abstract val jars: ListProperty<RegularFile>
    @get:Classpath abstract val folders: ListProperty<Directory>
    @get:Internal abstract val record: RegularFileProperty
    @get:Input abstract val updates: Property<Boolean>

    @TaskAction
    fun compare() {
        val classes = folders.get().flatMap { it.asFile.walk().filter { file -> file.extension == "class" }.sorted() }
        // The jars hold the R class, which the package has no resources for.
        val current = classes.asSequence().map { it.inputStream() }.loadApiFromJvmClasses().filterOutNonPublic()
            .dump(StringBuilder()).toString()
        if (current.isBlank()) throw GradleException("The Android package showed no public API.")
        val file = record.get().asFile
        if (updates.get()) {
            file.parentFile.mkdirs()
            file.writeText(current)
            return
        }
        val recorded = if (file.exists()) file.readText() else ""
        if (current == recorded) return
        val (old, new) = recorded.lines() to current.lines()
        val difference = (old - new.toSet()).map { "-$it" } + (new - old.toSet()).map { "+$it" }
        throw GradleException(
            "The public API of the Android package differs from ${file.path}:\n" +
                difference.ifEmpty { listOf("Its declarations are in another order or class.") }.joinToString("\n") +
                "\nIf the change is deliberate, record it with `gradle -p src/bindings/android updateKotlinAbi`, and " +
                "see doc/developer-guide.md#public-api-records for what else it needs.",
        )
    }
}

val abiTasks = mapOf("checkKotlinAbi" to false, "updateKotlinAbi" to true).map { (name, isUpdate) ->
    tasks.register<KotlinAbi>(name) {
        record = layout.projectDirectory.file("api/math-motif.api")
        updates = isUpdate
    }
}
androidComponents.onVariants(androidComponents.selector().withBuildType("debug")) { variant ->
    for (task in abiTasks) {
        variant.artifacts.forScope(ScopedArtifacts.Scope.PROJECT).use(task)
            .toGet(ScopedArtifact.CLASSES, KotlinAbi::jars, KotlinAbi::folders)
    }
}

dependencies {
    // The host tests, which need no device: `gradle testDebugUnitTest`.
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
