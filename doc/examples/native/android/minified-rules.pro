# Nothing here is about the package: what R8 must keep of it is for the package's own consumer rules to say.

# MinifiedPackageTest calls this class by its name.
-keep class com.vocaro.mathmotifsample.PackageUser { *; }
# The test runner is Kotlin, and finds the standard library in this app rather than in its own.
-keep class kotlin.** { *; }
