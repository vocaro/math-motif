import CoreGraphics
import Foundation
import MathMotif

/// The Swift example of README.md: the imports above and the statements between the marks. The test
/// `testReadmeExample` compares them with README.md and runs them.
func drawReadmeExample(in context: CGContext) throws -> (formula: MathMLNode, layout: MathLayout) {
    // README.md begins
    // `context` is the CGContext supplied by your drawing code.
    let formula = try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)
    let layout = try MathLayout(formula, style: MathStyle(
        fontSize: 28, color: CGColor(gray: 0, alpha: 1), isDisplay: true))
    layout.draw(in: context, baselineOrigin: CGPoint(x: 0, y: layout.descent))
    // README.md ends
    return (formula, layout)
}

private struct MissingExample: Error { let file: String }

/// The text of `file` between the first `start` and the next `end`.
private func excerpt(of file: URL, from start: String, to end: String) throws -> String {
    let text = try String(contentsOf: file, encoding: .utf8)
    guard let opening = text.range(of: start),
          let closing = text.range(of: end, range: opening.upperBound..<text.endIndex) else { throw MissingExample(file: file.path) }
    return String(text[opening.upperBound..<closing.lowerBound])
}

/// The first Swift block under "Quick start" in README.md.
func readmeSwiftExample() throws -> String {
    let file = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../README.md").standardized
    return try excerpt(of: file, from: "## Quick start\n", to: "\n### Kotlin")
        .components(separatedBy: "```swift\n").dropFirst().first?
        .components(separatedBy: "```").first ?? { throw MissingExample(file: file.path) }()
}

/// This file's imports and the statements of `drawReadmeExample`, as README.md lays them out.
func testedReadmeExample() throws -> String {
    let file = URL(fileURLWithPath: #filePath)
    let imports = try String(contentsOf: file, encoding: .utf8).components(separatedBy: "\n///")[0]
    let statements = try excerpt(of: file, from: "    // README.md begins\n", to: "    // README.md ends\n")
        .components(separatedBy: "\n").map { $0.hasPrefix("    ") ? String($0.dropFirst(4)) : $0 }
    return imports + "\n" + statements.joined(separator: "\n")
}
