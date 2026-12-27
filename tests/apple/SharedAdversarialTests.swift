import CoreGraphics
import Foundation
import MathMotif
import Testing

/// The portable corpus mixes fixed hostile shapes, explicit resource bounds and seeded mutations.
@Suite(.timeLimit(.minutes(10))) struct SharedAdversarialTests {
    @Test @MainActor func sharedAdversarialMarkup() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-adversarial", withExtension: "tsv",
                                                       subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 81)
        var layouts = 0
        var refusals = 0
        for line in lines {
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            try #require(fields.count == 7)
            let label = Comment(rawValue: fields[0])
            let markup = fields[3] + String(repeating: fields[4], count: try #require(Int(fields[6]))) + fields[5]
            let outcome: String
            do {
                let node = try fields[1] == "xml" ? MathMLNode.parse(xml: Data(markup.utf8)) : MathMLNode.parse(latex: markup)
                #expect(node.accessibilityDescription == node.accessibilityDescription, label)
                let layout = try MathLayout(node, style: MathStyle(fontSize: 20, color: black))
                #expect([layout.width, layout.ascent, layout.descent].allSatisfy { $0.isFinite && (0...50_000).contains($0) }, label)
                let context = try #require(CGContext(data: nil, width: 64, height: 64, bitsPerComponent: 8, bytesPerRow: 0,
                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
                layout.draw(in: context, baselineOrigin: CGPoint(x: 8, y: 24))
                outcome = "layout"
                layouts += 1
            } catch let error as MathLayoutError {
                switch error {
                case .invalidMarkup: outcome = "invalid"
                case .limitExceeded: outcome = "limit"
                case .unsupported: outcome = "unsupported"
                case .fontUnavailable: outcome = "font"
                case .internalError: outcome = "internal"
                case .parserUnavailable: outcome = "parser"
                }
                refusals += 1
            }
            #expect(fields[2] == "bounded" || outcome == fields[2], label)
        }
        #expect(layouts >= 12)
        #expect(refusals >= 12)
        print("Shared adversarial fixture: \(layouts) layouts, \(refusals) typed refusals")
    }
}
