// swift-tools-version: 6.2
import Foundation
import PackageDescription

// Layout and speech are a Rust core's. A release carries it built, as an archive that SwiftPM downloads
// and checks against `checksum`. A checkout where scripts/build-rust-core.sh has built it into src/bindings/apple/generated
// uses that copy instead; Git does not have it.
let local = "src/bindings/apple/generated/CMathMotif.xcframework"
let core: Target = FileManager.default.fileExists(atPath: Context.packageDirectory + "/" + local)
    ? .binaryTarget(name: "CMathMotif", path: local)
    : .binaryTarget(
        name: "CMathMotif",
        // Written by scripts/package-release.sh.
        url: "https://github.com/vocaro/math-motif/releases/download/v2.0.0/CMathMotif.xcframework.zip",
        checksum: "3a923590e838897b68c15f4b88205e4e025918c2ec8596e312a07973fcc859ed")

let package = Package(
    name: "MathMotif",
    platforms: [.iOS("27.0"), .macOS("27.0")],
    products: [
        .library(name: "MathMotif", targets: ["MathMotif"]),
    ],
    targets: [
        core,
        .target(name: "MathMotif", dependencies: ["CMathMotif"],
                path: "src/bindings/apple/Sources/MathMotif"),
        .executableTarget(name: "MathMLExternalRender", dependencies: ["MathMotif"],
                          path: "tools/externalvalidation/renderer"),
        .testTarget(name: "MathMotifTests", dependencies: ["MathMotif"],
                    path: "tests", exclude: ["fixtures/core"], sources: ["apple"],
                    resources: [.copy("fixtures/ExternalFixtures")]),
    ]
)
