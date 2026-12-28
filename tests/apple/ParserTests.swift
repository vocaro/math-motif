import Foundation
@testable import MathMotif
import Testing

/// `MathMLNode.parse(xml:)`: what it reads, what it drops, and what it refuses.
@Suite(.timeLimit(.minutes(10))) struct ParserTests {
    @Test("testLaTeXMatchesMathML") @MainActor func testLaTeXMatchesMathML() throws {
        let latex = try MathMLNode.parse(latex: #"\frac{a}{b^2}"#)
        let mathml = try parse("<math><mfrac><mi>a</mi><msup><mi>b</mi><mn>2</mn></msup></mfrac></math>")
        #expect(latex == mathml)
        #expect(latex.accessibilityDescription == mathml.accessibilityDescription)
        #expect(throws: MathLayoutError.self) { try MathMLNode.parse(latex: #"\frac{a}"#) }
    }

    private func parse(_ xml: String, encoding: String.Encoding = .utf8) throws -> MathMLNode {
        try MathMLNode.parse(xml: try #require(xml.data(using: encoding)))
    }

    @Test("testEncodings") @MainActor func testEncodings() throws {
        #expect(try MathMLNode.parse(xml: Data("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><math><mi>\u{E9}</mi></math>".unicodeScalars.map { UInt8($0.value) })) == MathMLNode(name: "math", children: [MathMLNode(name: "mi", text: "é")]))
        // Legacy encodings supported by both decoding backends.
        for (name, encoding, text) in [("Shift_JIS", CFStringEncodings.shiftJIS, "漢字"), ("Big5", .big5, "漢字"), ("EUC-KR", .EUC_KR, "한글"),
                                       ("windows-1251", .windowsCyrillic, "мир")] {
            let encoding = String.Encoding(rawValue: CFStringConvertEncodingToNSStringEncoding(CFStringEncoding(encoding.rawValue)))
            let document = "<?xml version='1.0' encoding = '\(name)'?><math><mtext>\(text)</mtext></math>"
            #expect(try parse(document, encoding: encoding) == MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)]), Comment(rawValue: name))
        }
        // A document type declaration is refused in those too, and so are bytes that are not what they are declared to be.
        for document in [Data("<?xml version='1.0' encoding='Big5'?><!DOCTYPE math><math/>".utf8),
                         Data("<?xml version='1.0' encoding='Shift_JIS'?><math><mi>".utf8) + [0x81] + Data("</mi></math>".utf8)] {
            #expect(throws: MathLayoutError.self, Comment(rawValue: String(decoding: document, as: UTF8.self))) { try MathMLNode.parse(xml: document) }
        }
    }

    /// The bytes of a field of a shared case, where `%` and two hexadecimal digits are one byte.
    private func unescaped(_ field: String) throws -> Data {
        var data = Data(), bytes = Array(field.utf8)[...]
        while let first = bytes.popFirst() {
            if first == UInt8(ascii: "%") {
                data.append(try #require(UInt8(String(decoding: bytes.prefix(2), as: UTF8.self), radix: 16)))
                bytes = bytes.dropFirst(2)
            } else {
                data.append(first)
            }
        }
        return data
    }

    /// A tree on one line, as `shared-parser.tsv` has it: a name, attributes by name, text, where a mark
    /// stands as the text before it, and children.
    private func described(_ node: MathMLNode, in parent: String = "") -> String {
        var line = node.name
        if !node.attributes.isEmpty {
            line += "[" + node.attributes.sorted { $0.key < $1.key }.map { "\($0.key)=\"\($0.value)\"" }.joined(separator: " ") + "]"
        }
        if !node.text.isEmpty { line += "\"\(node.text)\"" }
        if let offset = node.tokenTextOffset { line += "@\"" + (parent as NSString).substring(to: offset) + "\"" }
        if !node.children.isEmpty { line += "(" + node.children.map { described($0, in: node.text) }.joined(separator: " ") + ")" }
        return line
    }

    /// The cases that every binding runs: the same tree, or the same refusal for the same reason.
    @Test @MainActor func sharedDocuments() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-parser", withExtension: "tsv", subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 59)
        for line in lines {
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            try #require(fields.count == 4)
            let (document, expected) = (try unescaped(fields[2]), String(decoding: try unescaped(fields[3]), as: UTF8.self))
            let outcome: (String, String)
            do {
                outcome = ("tree", described(try MathMLNode.parse(xml: document)))
            } catch MathLayoutError.invalidMarkup(let reason) {
                outcome = ("invalid", reason)
            } catch MathLayoutError.limitExceeded {
                outcome = ("limit", "-")
            }
            #expect(outcome == (fields[1], expected), Comment(rawValue: fields[0]))
        }
    }

    /// The cases that every binding runs: the core reads the declaration, so each gives the same answer.
    @Test @MainActor func sharedEncodingDeclarations() throws {
        let fixture = try #require(Bundle.module.url(forResource: "shared-encodings", withExtension: "tsv", subdirectory: "fixtures/formulas"))
        let lines = try String(contentsOf: fixture, encoding: .utf8).split(separator: "\n")
        #expect(lines.count == 27)
        for line in lines {
            let fields = line.split(separator: "\t", omittingEmptySubsequences: false).map(String.init)
            try #require(fields.count == 4)
            let label = Comment(rawValue: fields[0])
            let document = try unescaped(fields[2])
            switch fields[1] {
            case "text":
                #expect(try MathMLNode.parse(xml: document).children.first?.text == fields[3], label)
            case "encoding":
                #expect(throws: MathLayoutError.invalidMarkup("encoding"), label) { try MathMLNode.parse(xml: document) }
            default:
                Issue.record("\(fields[0]) has the outcome \(fields[1])")
            }
        }
    }

    @Test("testInputLargerThanFourMebibytesIsRefused") @MainActor func testInputLargerThanFourMebibytesIsRefused() throws {
        let limit = 4 * 1024 * 1024
        let open = "<math><!--", close = "--><mi>x</mi></math>"
        let padded = open + String(repeating: "p", count: limit - open.utf8.count - close.utf8.count) + close
        #expect(padded.utf8.count == limit)
        #expect(try parse(padded).children == [MathMLNode(name: "mi", text: "x")], "exactly 4 MiB is read")
        #expect(throws: MathLayoutError.limitExceeded(.markupBytes)) { try parse(open + "p" + padded.dropFirst(open.count)) }
    }

    @Test("testDepthLimitIsExactlySixtyFourLevels") @MainActor func testDepthLimitIsExactlySixtyFourLevels() throws {
        func nested(_ levels: Int) -> String {
            // `levels` elements deep: math, then mrows, then the mi.
            "<math>" + String(repeating: "<mrow>", count: levels - 2) + "<mi>x</mi>" + String(repeating: "</mrow>", count: levels - 2) + "</math>"
        }
        #expect(throws: Never.self) { try parse(nested(MathLimits.depth)) }
        #expect(throws: MathLayoutError.limitExceeded(.depth)) { try parse(nested(MathLimits.depth + 1)) }
        // What the parser accepts, layout accepts: the two bounds agree.
        let deepest = try parse(nested(MathLimits.depth))
        #expect(throws: Never.self) { try MathLayout(deepest, style: MathStyle(fontSize: 17, color: black)) }
    }

    @Test("testNodeLimitIsExactlyTwentyThousandElements") @MainActor func testNodeLimitIsExactlyTwentyThousandElements() throws {
        func wide(_ elements: Int) -> String { "<math>" + String(repeating: "<mi>x</mi>", count: elements - 1) + "</math>" }
        #expect(try parse(wide(MathLimits.nodes)).children.count == MathLimits.nodes - 1)
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try parse(wide(MathLimits.nodes + 1)) }
        // Elements inside tokens count too.
        let glyphs = "<math><mi>" + String(repeating: "<mglyph/>", count: MathLimits.nodes) + "</mi></math>"
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try parse(glyphs) }
    }

    @Test("testMarksOfALongTokenArePlacedFromOneReadingOfItsText") @MainActor func testMarksOfALongTokenArePlacedFromOneReadingOfItsText() throws {
        // Each mark's place is counted in UTF-16 units when the token is parsed, and in bytes when it is
        // handed back to the core.
        func exercise(_ characters: Int, _ marks: Int) throws {
            let parsed = try parse("<math><mtext>" + String(repeating: "𝒜", count: characters) + String(repeating: "<malignmark/>", count: marks) + "</mtext></math>")
            let token = try #require(parsed.children.first)
            #expect(token.children.count == marks)
            #expect(token.children.allSatisfy { $0.tokenTextOffset == 2 * characters })
            let exceeded = RustCore.tree(parsed).exceeded
            #expect(exceeded == nil)
        }
        try assertCPUScaling(factor: 12, "marks in a long token", baseline: { try exercise(25_000, 2_000) }, larger: { try exercise(100_000, 8_000) })
    }
}
