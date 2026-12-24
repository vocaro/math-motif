// swift-tools-version: 6.2
import PackageDescription

// An application that depends on Math Motif as its users do, at the minimum deployment targets.
// It takes the released package; MATH_MOTIF_PACKAGE_PATH names a checkout to use instead.
let dependency: Package.Dependency
if let path = Context.environment["MATH_MOTIF_PACKAGE_PATH"], !path.isEmpty {
    dependency = .package(name: "math-motif", path: path)
} else if let version = Context.environment["MATH_MOTIF_VERSION"].flatMap({ Version($0) }) {
    dependency = .package(url: "https://github.com/vocaro/math-motif.git", exact: version)
} else {
    fatalError("Build with run.sh, or set MATH_MOTIF_VERSION to a released version")
}

let package = Package(
    name: "MathMotifConsumer",
    platforms: [.iOS(.v17), .macOS(.v14)],
    dependencies: [dependency],
    targets: [
        .executableTarget(name: "MathMotifConsumer",
                          dependencies: [.product(name: "MathMotif", package: "math-motif")]),
    ]
)
