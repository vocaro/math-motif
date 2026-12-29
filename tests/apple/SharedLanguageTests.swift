import CoreGraphics
import CoreText
import Foundation
import MathMotif
import Testing

/// The words that a `piecewise` is drawn with, by the cases that the core and every binding run.
@Suite(.timeLimit(.minutes(10))) struct SharedLanguageTests: MathTestCase {
    @Test @MainActor func sharedLanguages() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-languages", withExtension: "tsv",
                                                       subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 28)
        for line in lines {
            let fields = line.split(separator: "\t").map(String.init)
            try #require(fields.count == 4)
            func layout(_ markup: String, _ locale: Locale?) throws -> MathLayout {
                try MathLayout(MathMLNode.parse(xml: Data(markup.utf8)), style: MathStyle(fontSize: 20, color: black, locale: locale))
            }
            let drawn = try layout(fields[2], fields[1] == "-" ? nil : Locale(identifier: fields[1]))
            let expected = try layout(fields[3], nil)
            let label = Comment(rawValue: fields[0])
            #expect(abs(drawn.width - expected.width) < 0.01, label)
            #expect(abs(drawn.ascent - expected.ascent) < 0.01, label)
            #expect(abs(drawn.descent - expected.descent) < 0.01, label)
        }
    }

    @Test @MainActor func aLanguageIsPartOfAStyle() {
        let french = MathStyle(fontSize: 20, color: black, locale: Locale(identifier: "fr_CA"))
        #expect(french == MathStyle(fontSize: 20, color: black, locale: Locale(identifier: "fr_CA")))
        #expect(french != MathStyle(fontSize: 20, color: black))
    }
}
