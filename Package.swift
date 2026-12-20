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
        checksum: "d7236b25a84a4514714a8ff565d6f6f55c0050408ca317c6f7eb1c28352d4bd4")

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
