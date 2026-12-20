pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositories {
        providers.gradleProperty("mathMotifRepository").orNull?.let { directory ->
            exclusiveContent {
                forRepository { maven { url = uri(directory) } }
                filter {
                    includeModule("com.vocaro", "math-motif")
                    includeModule("com.vocaro", "math-motif-font-stix")
                }
            }
        }
        google()
        mavenCentral()
    }
}
rootProject.name = "math-motif-gallery"
