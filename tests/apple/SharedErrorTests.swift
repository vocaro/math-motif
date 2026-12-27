import CMathMotif
import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

/// Each case of `shared-errors.tsv` is the error of its class, so that an app can tell bad markup from
/// a font that cannot be used, a defect in the package and a build without a parser.
@Suite(.timeLimit(.minutes(10))) struct SharedErrorTests {
    private func name(_ error: MathLayoutError) -> (class: String, text: String) {
        switch error {
        case .unsupported(let element): ("unsupported", element)
        case .limitExceeded: ("limit", "-")
        case .invalidMarkup(let reason): ("invalid", reason)
        case .fontUnavailable: ("font", "-")
        case .internalError: ("internal", "-")
        case .parserUnavailable(let format): ("parser", format)
        }
    }

    @Test @MainActor func sharedErrors() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-errors", withExtension: "tsv", subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 12)
        var classes: Set<String> = []
        for line in lines {
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            try #require(fields.count == 6)
            let label = Comment(rawValue: fields[0])
            let input = fields[2]
            let error: MathLayoutError
            switch fields[1] {
            case "status":
                // What the core answers only for a defect, for a font that the package does not hand it and
                // for a parser that this build has: the package's reading of the status alone.
                let status = MMLStatus(rawValue: try #require(UInt32(fields[3])))
                error = RustCore.error(status, input == "-" ? "" : input)
            case "mathml", "latex", "layout":
                do {
                    let node = try fields[1] == "latex" ? MathMLNode.parse(latex: input) : MathMLNode.parse(xml: Data(input.utf8))
                    try #require(fields[1] == "layout", label)
                    _ = try MathLayout(node, style: MathStyle(fontSize: 20, color: CGColor(gray: 0, alpha: 1)))
                    Issue.record("\(fields[0]): no error")
                    continue
                } catch let thrown as MathLayoutError {
                    error = thrown
                }
            default:
                Issue.record("\(fields[0]): unknown source")
                continue
            }
            #expect(name(error).class == fields[4], label)
            #expect(name(error).text == fields[5], label)
            classes.insert(fields[4])
        }
        #expect(classes == ["unsupported", "limit", "invalid", "font", "internal", "parser"])
    }

    /// The three that are not about the markup are no two of them the same, and none is bad markup.
    @Test @MainActor func aFontADefectAndAMissingParserAreApart() {
        let apart: [MathLayoutError] = [.fontUnavailable, .internalError, .parserUnavailable("LaTeX"), .invalidMarkup("font"), .invalidMarkup("internal error"), .unsupported("LaTeX parser unavailable")]
        for (index, error) in apart.enumerated() {
            #expect(apart.firstIndex(of: error) == index)
        }
    }
}
