import java.security.MessageDigest

plugins {
    id("com.android.library") version "9.5.3"
    `maven-publish`
}

group = "io.github.vocaro"
version = providers.gradleProperty("mathMotifVersion").getOrElse("2.0.0")

val font = providers.gradleProperty("mathMotifStixFont").map { file(it) }
    .orElse(file("../../../target/test-fonts/STIXTwoMath.otf"))
val fontHash = "3a5f3f26f40d5698b3c62dd085d48d6663696a3f80825aab8b553d5097518e8c"
val generatedAssets = layout.buildDirectory.dir("generated/font-assets")
val verifyFont = tasks.register("verifyFont") {
    inputs.file(font)
    inputs.property("fontHash", fontHash)
    doLast {
        val file = font.get()
        require(file.isFile) { "Run scripts/fetch-test-fonts.sh src/target/test-fonts first" }
        val digest = MessageDigest.getInstance("SHA-256").digest(file.readBytes())
            .joinToString("") { "%02x".format(it) }
        require(digest == fontHash) { "Unexpected STIX Two Math SHA-256: $digest" }
    }
}
val stageFont = tasks.register<Sync>("stageFont") {
    dependsOn(verifyFont)
    from(font)
    into(generatedAssets.map { it.dir("math-motif-font-stix") })
    rename { "STIXTwoMath-Regular.otf" }
}

android {
    namespace = "com.vocaro.mathmotif.font.stix"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    defaultConfig { minSdk = 31 }
    sourceSets.getByName("main").assets.srcDir(generatedAssets.get().asFile)
    publishing { singleVariant("release") }
}

tasks.named("preBuild") { dependsOn(stageFont) }

// There is no executable source. These artifacts provide the original font's source location,
// license, and changelog for this asset-only library.
val provenanceJar = tasks.register<Jar>("provenanceJar") {
    archiveClassifier = "sources"
    from("README.md")
    from("src/main/assets/math-motif-font-stix")
}
val documentationJar = tasks.register<Jar>("documentationJar") {
    archiveClassifier = "javadoc"
    from("README.md")
    from("src/main/assets/math-motif-font-stix")
}

publishing {
    publications {
        register<MavenPublication>("release") {
            artifactId = "math-motif-font-stix"
            afterEvaluate { from(components["release"]) }
            artifact(provenanceJar)
            artifact(documentationJar)
            pom {
                name = "Math Motif STIX Two Math companion"
                description = "Optional unmodified STIX Two Math font for Android math rendering."
                url = "https://github.com/vocaro/math-motif"
                licenses {
                    license {
                        name = "SIL Open Font License 1.1"
                        url = "https://openfontlicense.org/open-font-license-official-text/"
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
            url = uri(providers.gradleProperty("mathMotifStagingRepository").map { file(it) }
                .getOrElse(file("../build/maven-staging")))
        }
    }
}
