import CoreGraphics
import CoreText
import Foundation
@testable import MathMLMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct TextPerformanceTests: MathTestCase {
    @Test("testSimpleLTRWordsReuseFullTokenGlyphsWithoutRangeLineRequests") @MainActor func testSimpleLTRWordsReuseFullTokenGlyphsWithoutRangeLineRequests() throws {
        let text = String(repeating: "word ", count: 10_000)
        #expect(text.utf16.count == MathLimits.textLength)
        let root = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)])
        let style = MathStyle(fontSize: 1, color: black)
        let output = try MathLayout(root, style: style)
        #expect(output.rows.count == 1)
        // CoreText stops kerning in a line this long and the core does not, so the core's own short
        // lines say how wide this one is.
        func width(_ text: String) throws -> CGFloat {
            try MathLayout(MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)]), style: style).width
        }
        // The last word is the widest, with the space that ends the text.
        let word = try width("word "), next = try width("word word ") - word
        #expect(abs(output.widestUnbreakableWidth - word) <= 0.001)
        #expect(abs(output.width - (word + 9_999 * next)) <= 0.01)
    }

    @Test("testSimpleLTRLigaturesKerningAndOuterSpacesMatchContextualLines") @MainActor func testSimpleLTRLigaturesKerningAndOuterSpacesMatchContextualLines() throws {
        for font in [nil, "Times-Roman", "Helvetica"] as [String?] {
            let style = MathStyle(fontSize: 20, color: black, fontName: font)
            for text in ["office affine AVATAR 123", "  office affine  "] {
                let root = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)])
                let whole = try MathLayout(root, style: style)
                for width in [CGFloat(0), whole.width / 2, whole.width] {
                    let fast = try MathLayout(root, style: style, maximumWidth: width)
                    // Explicit RTL disables segmentation. ASCII letters still run visually LTR;
                    // compare inner-word geometry without directional paragraph-edge spaces.
                    if !text.hasPrefix(" ") {
                        let contextual = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", attributes: ["dir": "rtl"], text: text)])
                        let exact = try MathLayout(contextual, style: style, maximumWidth: width)
                        #expect(abs(fast.width - exact.width) <= 0.001, "\(font ?? "default"): \(text)")
                        #expect(fast.rows.count == exact.rows.count)
                        #expect(abs(fast.widestUnbreakableWidth - exact.widestUnbreakableWidth) <= 0.001)
                    }
                    assertBoxCoversInk(fast, "simple LTR \(text)")
                }
            }
        }
    }

    @Test("testSpaceKerningDoesNotChangeSoftLineWidths") @MainActor func testSpaceKerningDoesNotChangeSoftLineWidths() throws {
        let style = MathStyle(fontSize: 20, color: black)
        for text in ["V A", "f A", "AV T", "off T"] {
            let fast = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: text)])
            let contextual = MathMLNode(name: "math", attributes: ["dir": "rtl"], children: fast.children)
            let split = try MathLayout(fast, style: style, maximumWidth: 0)
            let exact = try MathLayout(contextual, style: style, maximumWidth: 0)
            #expect(split.rows.count == exact.rows.count, Comment(rawValue: text))
            for (row, expected) in zip(split.rows, exact.rows) {
                #expect(abs(row.width - expected.width) <= 0.001, Comment(rawValue: text))
            }
            #expect(abs(split.widestUnbreakableWidth - exact.widestUnbreakableWidth) <= 0.001, Comment(rawValue: text))
        }
    }

    @Test("testFormulaSummariesRetainNegativeSpaceGeometryBesideLogicalText") @MainActor func testFormulaSummariesRetainNegativeSpaceGeometryBesideLogicalText() throws {
        let formula = [
            MathMLNode(name: "mi", text: "x"),
            MathMLNode(name: "mspace", attributes: ["width": "20em"]),
            MathMLNode(name: "mo", text: "+"),
            MathMLNode(name: "mspace", attributes: ["width": "-20em"]),
        ] + (0..<20).flatMap { _ in [MathMLNode(name: "mi", text: "x"), MathMLNode(name: "mo", text: "+")] }
            + [MathMLNode(name: "mi", text: "x")]
        let style = MathStyle(fontSize: 1, color: black)
        func rows(_ tail: MathMLNode, width: CGFloat) throws -> [MathLayout.Row] {
            let root = MathMLNode(name: "math", children: formula + [
                MathMLNode(name: "mspace", attributes: ["linebreak": "newline"]), tail,
            ])
            return try MathLayout(root, style: style, maximumWidth: width).rows
        }
        for width: CGFloat in [0, 10, 25, 50] {
            let mixed = try rows(MathMLNode(name: "mtext", text: "אב גד"), width: width)
            let plain = try rows(MathMLNode(name: "mi", text: "x"), width: width)
            #expect(mixed.prefix(plain.count - 1).map { $0.box.width } == plain.dropLast().map { $0.box.width }, "width \(width)")
        }
    }

    @Test("testRepeatedSimpleLTRTextRetainsLinearCPUScaling") @MainActor func testRepeatedSimpleLTRTextRetainsLinearCPUScaling() throws {
        func exercise(_ count: Int) throws {
            let root = MathMLNode(name: "math", children: [MathMLNode(name: "mtext", text: String(repeating: "word ", count: count))])
            let output = try MathLayout(root, style: MathStyle(fontSize: 1, color: black))
            #expect(output.rows.count == 1)
        }
        try assertCPUScaling(factor: 12, "unbounded simple LTR text", baseline: { try exercise(500) }, larger: { try exercise(2_000) })
    }
}
