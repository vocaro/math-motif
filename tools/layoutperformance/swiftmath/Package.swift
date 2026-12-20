// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "SwiftMathComparison",
    platforms: [.macOS("27.0")],
    dependencies: [
        .package(name: "MathMotif", path: "../../.."),
        .package(url: "https://github.com/mgriebling/SwiftMath.git", revision: "c4e9bd8c572266dfde749673e0119548ff25face"),
    ],
    targets: [.executableTarget(name: "Compare", dependencies: [
        .product(name: "MathMotif", package: "MathMotif"),
        .product(name: "SwiftMath", package: "SwiftMath"),
    ])]
)
