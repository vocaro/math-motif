// swift-tools-version: 6.2
import PackageDescription

// The validation tool that draws a manifest of formulas with the checkout's own Math Motif.
// doc/developer-guide.md says how to run it.
let package = Package(
    name: "MathMLExternalRender",
    platforms: [.macOS(.v14)],
    dependencies: [.package(name: "MathMotif", path: "../../..")],
    targets: [
        .executableTarget(name: "MathMLExternalRender",
                          dependencies: [.product(name: "MathMotif", package: "MathMotif")],
                          path: ".", sources: ["main.swift"]),
    ]
)
