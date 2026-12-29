import CoreGraphics
import Foundation
@testable import MathMotif
import Testing

// `MathLayout.Row.elements`: where each row draws the elements that have an `id` or an `href`, against
// the ink a context draws for them. The element a test looks for is red, and the rest black.

@Suite(.timeLimit(.minutes(10))) struct ElementFrameTests: MathTestCase {
    let em: CGFloat = 20
    let marked = "id=\"e\" mathcolor=\"red\""
    var sum: String { ["a", "b", "c", "d", "e", "f", "g"].map { "<mi>\($0)</mi>" }.joined(separator: "<mo>+</mo>") }

    func broken(_ body: String, width: CGFloat = .infinity, first: CGFloat? = nil) throws -> MathLayout {
        try MathLayout(node(body), style: MathStyle(fontSize: em, color: black), maximumWidth: width, firstRowMaximumWidth: first)
    }

    func frames(_ row: MathLayout.Row, _ id: String = "e") -> [CGRect] { row.elements.filter { $0.id == id }.map(\.frame) }

    /// One row drawn alone, as premultiplied RGBA with rows top-down, and its size in pixels.
    func pixels(_ row: MathLayout.Row, margin: CGFloat, scale: CGFloat) -> (pixels: [UInt8], width: Int, height: Int) {
        let width = Int((row.width + 2 * margin) * scale), height = Int((row.ascent + row.descent + 2 * margin) * scale)
        let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.scaleBy(x: scale, y: scale)
        row.draw(in: context, baselineOrigin: CGPoint(x: margin, y: margin + row.descent))
        let buffer = UnsafeBufferPointer(start: context.data!.assumingMemoryBound(to: UInt8.self), count: width * height * 4)
        return (Array(buffer), width, height)
    }

    /// The bounds of what a row draws in red, in points from the row's baseline origin, y up.
    func redInk(_ row: MathLayout.Row) -> CGRect? {
        let margin: CGFloat = 20, scale: CGFloat = 4
        let (pixels, width, height) = pixels(row, margin: margin, scale: scale)
        var minX = Int.max, minY = Int.max, maxX = -1, maxY = -1
        for y in 0..<height {
            for x in 0..<width {
                let pixel = (y * width + x) * 4
                let r = Int(pixels[pixel]), g = Int(pixels[pixel + 1]), b = Int(pixels[pixel + 2])
                if r > 96 && g * 3 < r && b * 3 < r { minX = min(minX, x); maxX = max(maxX, x); minY = min(minY, y); maxY = max(maxY, y) }
            }
        }
        guard maxX >= 0 else { return nil }
        let top = CGFloat(height - minY) / scale, bottom = CGFloat(height - maxY - 1) / scale
        return CGRect(x: CGFloat(minX) / scale - margin, y: bottom - margin - row.descent,
                      width: CGFloat(maxX - minX + 1) / scale, height: top - bottom)
    }

    /// Checks the boxes of the red element on each row against the row's red ink, and returns how many
    /// each row has. A box is the element's layout box made larger to cover its ink, so it holds the
    /// ink, to a pixel's edge, and is no more than the room a line of text leaves around it larger.
    @discardableResult
    func check(_ body: String, width: CGFloat = .infinity, first: CGFloat? = nil, sourceLocation: SourceLocation = #_sourceLocation) throws -> [Int] {
        let layout = try broken(body, width: width, first: first)
        return layout.rows.enumerated().map { index, row in
            let found = frames(row), ink = redInk(row)
            #expect(found.isEmpty == (ink == nil), "row \(index) of \(body)", sourceLocation: sourceLocation)
            guard let ink, let around = found.reduce(nil as CGRect?, { $0?.union($1) ?? $1 }) else { return found.count }
            #expect(around.insetBy(dx: -0.75, dy: -0.75).contains(ink), "row \(index) of \(body): \(found) around \(ink)", sourceLocation: sourceLocation)
            #expect(ink.insetBy(dx: -em, dy: -em).contains(around), "row \(index) of \(body): \(found) around \(ink)", sourceLocation: sourceLocation)
            return found.count
        }
    }

    @Test("testATokenAScriptAFractionPartAndATableCellHaveTheirBoxes") @MainActor func testATokenAScriptAFractionPartAndATableCellHaveTheirBoxes() throws {
        for body in [
            "<mi>a</mi><mo>+</mo><mi \(marked)>f</mi>",
            "<mi>a</mi><mo \(marked)>+</mo><mi>b</mi>",
            "<msup><mi>x</mi><mn \(marked)>2</mn></msup>",
            "<msubsup><mi \(marked)>f</mi><mn>1</mn><mn>2</mn></msubsup>",
            "<msup \(marked)><mi>x</mi><mn>2</mn></msup><mo>+</mo><mi>y</mi>",
            "<mfrac><mrow \(marked)><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mi>c</mi></mfrac>",
            "<mfrac><mi>a</mi><mi \(marked)>c</mi></mfrac>",
            "<mfrac \(marked)><mi>a</mi><mi>c</mi></mfrac>",
            "<msqrt \(marked)><mi>x</mi></msqrt><mo>+</mo><mn>1</mn>",
            "<mtable><mtr><mtd \(marked)><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>",
            "<mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr><mtr \(marked)><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>",
            "<mstack><mn>123</mn><msrow \(marked)><mo>+</mo><mn>45</mn></msrow><msline/><mn>168</mn></mstack>",
        ] {
            #expect(try check(body) == [1], "\(body)")
            // And in a formula that breaks around it.
            try check("\(sum)<mo>+</mo>\(body)<mo>+</mo>\(sum)", width: 150, first: 60)
        }
    }

    @Test("testARowThatBreaksHasABoxOnEachRow") @MainActor func testARowThatBreaksHasABoxOnEachRow() throws {
        let body = "<mi>x</mi><mo>=</mo><mrow \(marked)>\(sum)</mrow><mo>+</mo><mi>y</mi>"
        #expect(try check(body) == [1])
        let counts = try check(body, width: 80)
        #expect(counts.count > 3 && counts.dropLast().allSatisfy { $0 == 1 } && counts.last == 0, "the last row is `+ y`: \(counts)")
        let first = try check(body, width: 80, first: 30)
        #expect(first.count > 3 && first[0] == 0, "only `x =` fits the first row: \(first)")
        // The boxes are in their own row's coordinates: each is within its row's box.
        let layout = try broken(body, width: 80)
        for row in layout.rows {
            for frame in frames(row) {
                #expect(CGRect(x: 0, y: -row.descent, width: row.width, height: row.ascent + row.descent).insetBy(dx: -0.01, dy: -0.01).contains(frame))
            }
        }
        // A numerator that wraps has a box on each of its lines, all on the formula's one row.
        let wrapped = try check("<mfrac><mrow \(marked)>\(sum)<mo>+</mo>\(sum)</mrow><mi>z</mi></mfrac>", width: 100)
        #expect(wrapped.count == 1 && wrapped[0] > 1, "\(wrapped)")
    }

    @Test("testAnOperatorRepeatedAtALineBreakHasBothBoxes") @MainActor func testAnOperatorRepeatedAtALineBreakHasBothBoxes() throws {
        let body = "<mi>a</mi><mo \(marked) linebreak=\"newline\" linebreakstyle=\"duplicate\">+</mo><mi>b</mi>"
        #expect(try check(body) == [1, 1])
        let layout = try broken(body)
        let first = try #require(frames(layout.rows[0]).first), second = try #require(frames(layout.rows[1]).first)
        #expect(first.minX > second.minX, "it ends the first row and starts the second")
    }

    @Test("testWhatIsNotDrawnHasNoBox") @MainActor func testWhatIsNotDrawnHasNoBox() throws {
        for body in [
            "<mi>a</mi><mphantom><mi id=\"e\">b</mi></mphantom>",
            "<mi>a</mi><mphantom id=\"e\"><mi>b</mi></mphantom>",
            "<maction actiontype=\"toggle\" selection=\"2\"><mi id=\"e\">a</mi><mi>b</mi></maction>",
            "<semantics><mi>a</mi><annotation id=\"e\">a</annotation></semantics>",
            "<mi>a</mi><mspace id=\"e\" width=\"1em\"/><mi>b</mi>",
        ] {
            for width in [CGFloat.infinity, 20] {
                #expect(try broken(body, width: width).rows.allSatisfy { frames($0).isEmpty }, "\(body)")
            }
        }
    }

    @Test("testElementsAreInDocumentOrderWithTheirIdsAndLinks") @MainActor func testElementsAreInDocumentOrderWithTheirIdsAndLinks() throws {
        let body = """
        <mrow id="all"><mi href="https://example.com/a">a</mi><mo>+</mo>\
        <mfrac id="half" href="#half"><mn id="one">1</mn><mn xlink:href="two" xmlns:xlink="http://www.w3.org/1999/xlink">2</mn></mfrac>\
        <mi id="">b</mi><mi href="">c</mi><mi id="last">d</mi></mrow>
        """
        let row = try #require(try broken(body).rows.first)
        #expect(row.elements.map(\.id) == ["all", nil, "half", "one", nil, "last"])
        #expect(row.elements.map(\.href) == [nil, "https://example.com/a", "#half", nil, "two", nil])
        // Elements built in code are marked as parsed ones are.
        let built = MathMLNode(name: "math", children: [
            MathMLNode(name: "mi", attributes: ["id": "x"], text: "x"),
            MathMLNode(name: "mo", text: "+"),
            MathMLNode(name: "mi", attributes: ["href": "#y"], text: "y"),
        ])
        let elements = try MathLayout(built, style: MathStyle(fontSize: em, color: black)).rows[0].elements
        #expect(elements.map(\.id) == ["x", nil] && elements.map(\.href) == [nil, "#y"])
        #expect(elements[0].frame.maxX < elements[1].frame.minX)
        #expect(elements[0] == MathLayout.Element(id: "x", href: nil, frame: elements[0].frame, index: nil))
    }

    @Test("testMarkingElementsChangesNoLayoutAndNoDrawing") @MainActor func testMarkingElementsChangesNoLayoutAndNoDrawing() throws {
        let cases = [
            "<mi>x</mi><mo>=</mo><mrow @>\(sum)</mrow><mo>+</mo><msup><mi>y</mi><mn @>2</mn></msup>",
            "<mfrac @><mrow @>\(sum)<mo>+</mo>\(sum)</mrow><mi @>z</mi></mfrac>",
            "<mtable @><mtr @><mtd @><mi @>a</mi><maligngroup/><mo>=</mo><mi>b</mi></mtd></mtr><mtr><mtd><mi>a</mi><mi @>a</mi><maligngroup/><mo>=</mo><mi>c</mi></mtd></mtr></mtable>",
            "<mi>a</mi><mo @ linebreak=\"newline\" linebreakstyle=\"duplicate\">+</mo><mi>b</mi>",
        ]
        for body in cases {
            for (width, first) in [(CGFloat.infinity, nil as CGFloat?), (80, nil), (80, 30)] {
                let marked = try broken(body.replacingOccurrences(of: "@", with: "id=\"e\" href=\"#e\""), width: width, first: first)
                let bare = try broken(body.replacingOccurrences(of: "@", with: ""), width: width, first: first)
                #expect([marked.width, marked.ascent, marked.descent, marked.widestUnbreakableWidth] == [bare.width, bare.ascent, bare.descent, bare.widestUnbreakableWidth], "\(body)")
                #expect(marked.rows.count == bare.rows.count, "\(body)")
                for (a, b) in zip(marked.rows, bare.rows) {
                    #expect(a.origin == b.origin && [a.width, a.ascent, a.descent] == [b.width, b.ascent, b.descent], "\(body)")
                    #expect(pixels(a, margin: 4, scale: 2).pixels == pixels(b, margin: 4, scale: 2).pixels, "\(body) at \(width)")
                    // A formula with no marked element has no boxes.
                    #expect(b.elements.isEmpty)
                }
                #expect(marked.rows.contains { !$0.elements.isEmpty }, "\(body)")
            }
        }
    }
}
