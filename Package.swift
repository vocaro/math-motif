// swift-tools-version: 6.2
import Foundation
import PackageDescription

// Layout and speech are a Rust core's. A release carries it built, as an archive that SwiftPM downloads
// and checks against `checksum`. A checkout where scripts/build-rust-core.sh has built it into src/bindings/apple/generated
// uses that copy instead; Git does not have it.
let local = "src/bindings/apple/generated/CMathMLMotif.xcframework"
let core: Target = FileManager.default.fileExists(atPath: Context.packageDirectory + "/" + local)
    ? .binaryTarget(name: "CMathMLMotif", path: local)
    : .binaryTarget(
        name: "CMathMLMotif",
        // Written by scripts/package-release.sh.
        url: "https://github.com/vocaro/mathml-motif/releases/download/v1.1.0/CMathMLMotif.xcframework.zip",
        checksum: "1198f4cb69d2031a408c4d5cab627d7da11216bf17fcb2ce50320449c634418e")

let package = Package(
    name: "MathMLMotif",
    platforms: [.iOS("27.0"), .macOS("27.0")],
    products: [
        .library(name: "MathMLMotif", targets: ["MathMLMotif"]),
    ],
    targets: [
        core,
        .target(name: "MathMLMotif", dependencies: ["CMathMLMotif"],
                path: "src/bindings/apple/Sources/MathMLMotif"),
        .executableTarget(name: "MathMLExternalRender", dependencies: ["MathMLMotif"],
                          path: "tools/externalvalidation/renderer"),
        .testTarget(name: "MathMLMotifTests", dependencies: ["MathMLMotif"],
                    path: "tests", exclude: ["fixtures/core"], sources: ["apple"],
                    resources: [.copy("fixtures/ExternalFixtures")]),
    ]
)
