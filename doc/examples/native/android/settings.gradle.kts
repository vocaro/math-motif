pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories {
        providers.gradleProperty("mathMotifRepository").orNull?.let { directory ->
            exclusiveContent {
                forRepository { maven { url = uri(directory) } }
                filter { includeModule("io.github.vocaro", "math-motif") }
            }
        }
        google()
        mavenCentral()
    }
}
rootProject.name = "math-motif-gallery"
