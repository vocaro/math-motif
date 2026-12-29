import CoreGraphics
import CoreText
import Foundation
import os
@testable import MathMotif
import Testing

@Suite(.timeLimit(.minutes(10))) struct AlignmentGlyphTests {
    private func image() -> CGImage {
        CGContext(data: nil, width: 30, height: 10, bitsPerComponent: 8, bytesPerRow: 120,
                  space: CGColorSpace(name: CGColorSpace.sRGB)!,
                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!.makeImage()!
    }
    private func images() -> MathImageProvider {
        let image = image()
        return MathImageProvider { _ in image }
    }
    /// What `body` is laid out as, with its first mark.
    private func marked(_ body: String, rtl: Bool = false, display: Bool = false, images: Bool = true) throws -> (box: MathBox, mark: CGFloat) {
        try markedBox(element(body), rtl: rtl, display: display, images: images ? self.images() : nil)
    }
    private func element(_ body: String) throws -> MathMLNode { try mathML(body).children[0] }
    private func imageRects(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .image(_, let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let child, let point): imageRects(child, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }
    private func shapes(_ box: MathBox, at origin: CGPoint = .zero) -> [CGRect] {
        box.items.flatMap { item -> [CGRect] in
            switch item {
            case .rect(let rect, _): [rect.offsetBy(dx: origin.x, dy: origin.y)]
            case .box(let child, let point): shapes(child, at: CGPoint(x: origin.x + point.x, y: origin.y + point.y))
            default: []
            }
        }
    }

    @Test("testImageEdgesInEveryTokenAndFirstSourceMarkWins") @MainActor func testImageEdgesInEveryTokenAndFirstSourceMarkWins() throws {
        for token in ["mi", "mn", "mo", "mtext", "ms"] {
            let quotes = token == "ms" ? "lquote='' rquote=''" : ""
            for (body, edge) in [("12<malignmark/><mglyph src='g'/>3<malignmark/>", false),
                                 ("12<mglyph src='g'/><malignmark/>3<malignmark/>", true)] {
                        let box = try marked("<\(token) \(quotes)>\(body)</\(token)>")
                let rect = try #require(imageRects(box.box).first)
                #expect(try abs(box.mark - (edge ? rect.maxX : rect.minX)) <= 0.001, Comment(rawValue: token))
            }
        }
    }

    @Test("testImageBoundaryMarksUseDrawnEdgesBesideNaturalRTLText") @MainActor func testImageBoundaryMarksUseDrawnEdgesBesideNaturalRTLText() throws {
        for (body, after) in [
            ("אב<malignmark/><mglyph src='g'/>גד", false),
            ("אב<mglyph src='g'/><malignmark/>גד", true),
        ] {
            let box = try marked("<mtext>\(body)</mtext>")
            let rect = try #require(imageRects(box.box).first)
            #expect(try abs(box.mark - (after ? rect.minX : rect.maxX)) <= 0.001)
        }
    }

    @Test("testInlineImageMarkAlignsTableCellsAndRetainsBounds") @MainActor func testInlineImageMarkAlignsTableCellsAndRetainsBounds() throws {
        let xml = "<mtable frame='solid'><mtr><mtd><maligngroup/><mtext>1<mglyph src='g' width='1em'/><malignmark/>3</mtext></mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mtext>123<mglyph src='g' width='2em'/><malignmark/>4</mtext></mtd></mtr></mtable>"
        let box = try innerBox(xml, images: images())
        let rects = imageRects(box)
        #expect(rects.count == 2)
        #expect(abs(rects[0].maxX - rects[1].maxX) <= 0.001)
        let ink = try #require(box.inkBounds)
        #expect(ink.minX >= -0.001)
        #expect(ink.maxX <= box.width + 0.001)
    }

    @Test("testUndecoratedFallbackUsesFullTokenShaping") @MainActor func testUndecoratedFallbackUsesFullTokenShaping() throws {
        func width(_ text: String) throws -> CGFloat { try innerBox("<mtext>\(text)</mtext>").width }
        let after = try marked("<mtext>1<mglyph src='missing' alt='  WIDE  '/><malignmark/>.3</mtext>", images: false)
        #expect(try abs(after.mark - width("1WIDE")) <= 0.001)
        #expect(try abs(after.box.width - width("1WIDE.3")) <= 0.001)
        #expect(imageRects(after.box).isEmpty)
        let before = try marked("<mtext>1<malignmark/><mglyph src='missing' alt='  WIDE  '/>.3</mtext>", images: false)
        #expect(try abs(before.mark - width("1")) <= 0.001)
    }

    @Test("testDecoratedFallbackAndLegacyGlyphUseTheirBoxAdvances") @MainActor func testDecoratedFallbackAndLegacyGlyphUseTheirBoxAdvances() throws {
        for attributes in ["src='missing' alt='WIDE' mathbackground='red'",
                           "fontfamily='\(CTFontCopyPostScriptName(MathFont.named(nil).base))' index='65'"] {
            let mark = try marked("<mtext>1<mglyph \(attributes)/><malignmark/>3</mtext>", images: false).mark
            let prefix = try innerBox("<mtext>1<mglyph \(attributes)/></mtext>")
            #expect(abs(mark - prefix.width) <= 0.001, Comment(rawValue: attributes))
            #expect(try prefix.width > innerBox("<mtext>1</mtext>").width)
        }
    }

    @Test("testParserSurrogatesWhitespaceVariantsAndStringQuotesMapToRenderedEdges") @MainActor func testParserSurrogatesWhitespaceVariantsAndStringQuotesMapToRenderedEdges() throws {
        let node = try element("<mi mathvariant='bold'> \n𝛼 \tA<mglyph src='g'/><malignmark/> B</mi>")
        #expect(node.children[1].tokenTextOffset == 8)
        let box = try markedBox(node, images: images())
        #expect(try abs(box.mark - #require(imageRects(box.box).first).maxX) <= 0.001)
        let before = try marked("<mi mathvariant='bold'> \n𝛼 \tA<malignmark/><mglyph src='g'/> B</mi>")
        #expect(try abs(before.mark - #require(imageRects(before.box).first).minX) <= 0.001)
        let quoted = try marked("<ms lquote='&lt;&lt;' rquote='&gt;&gt;'> A<mglyph src='g'/><malignmark/> B</ms>")
        #expect(try abs(quoted.mark - #require(imageRects(quoted.box).first).maxX) <= 0.001)
    }

    @Test("testHostOffsetsClampAndRoundInsideSurrogatesAndNilMeansDisplayedEnd") @MainActor func testHostOffsetsClampAndRoundInsideSurrogatesAndNilMeansDisplayedEnd() throws {
        for (offset, expected) in [(Int.min, 0.0), (1, 0.0), (Int.max, -1.0)] {
                let node = MathMLNode(name: "mi", children: [MathMLNode(name: "mglyph", attributes: ["src": "g"]),
                MathMLNode(name: "malignmark", tokenTextOffset: offset)], text: "𝛼\u{FFFC}")
            let box = try markedBox(node, images: images())
            #expect(try abs(box.mark - (expected < 0 ? box.box.width : expected)) <= 0.001)
        }
        let host = MathMLNode(name: "mtext", children: [MathMLNode(name: "mglyph", attributes: ["src": "g"]),
            MathMLNode(name: "malignmark")], text: "12")
        let box = try markedBox(host, images: images())
        #expect(try abs(box.mark - box.box.width) <= 0.001)
        #expect(try abs(#require(imageRects(box.box).first).maxX - box.box.width) <= 0.001)
        var explicit = host
        explicit.children[1].tokenTextOffset = Int.max
        let explicitBox = try markedBox(explicit, images: images())
        #expect(try abs(explicitBox.mark - #require(imageRects(explicitBox.box).first).minX) <= 0.001, "explicit offsets address raw text, before an unmarked appended host glyph")
        let scalarOperator = MathMLNode(name: "mo", children: [MathMLNode(name: "malignmark", tokenTextOffset: 1)], text: "𝛼")
        #expect(try abs(markedBox(scalarOperator).mark - 0) <= 0.001)
    }

    @Test("testDecimalLookupAfterImagesIncludesTheirAdvances") @MainActor func testDecimalLookupAfterImagesIncludesTheirAdvances() throws {
        let xml = "<mtable groupalign='{decimalpoint}'><mtr><mtd><maligngroup/><mn>1<mglyph src='g' width='1em'/>.3</mn></mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mn>12<mglyph src='g' width='2em'/>.4</mn></mtd></mtr></mtable>"
        let rects = imageRects(try innerBox(xml, images: images()))
        #expect(abs(rects[0].maxX - rects[1].maxX) <= 0.001)
    }

    @Test("testImageOperatorAffineScalingRetainsFirstMarkAndSourcePriority") @MainActor func testImageOperatorAffineScalingRetainsFirstMarkAndSourcePriority() throws {
        let natural = try marked("<mo stretchy='true'>→<mglyph src='g'/><malignmark/>x<malignmark/></mo>")
        let wide = try marked("<mover><mo stretchy='true'>→<mglyph src='g'/><malignmark/>x<malignmark/></mo><mspace width='8em'/></mover>")
        let rect = try #require(imageRects(wide.box).first)
        #expect(try abs(wide.mark - rect.maxX) <= 0.001)
        #expect(try wide.mark > natural.mark)
        let large = try marked("<mo largeop='true'><mglyph src='g'/><malignmark/>x</mo>", display: true)
        #expect(try abs(large.mark - #require(imageRects(large.box).first).maxX) <= 0.001)
        #expect(try large.mark > 30)
        let row = try marked("<mrow><mo largeop='true'><mglyph src='g'/><malignmark/>x</mo><mn>123<malignmark/></mn></mrow>", display: true)
        #expect(try abs(row.mark - #require(imageRects(row.box).first).maxX) <= 0.001, "the first mark in the source")
    }

    @Test("testRedundantLTRDeclarationsPreserveGroupsAndChangedDirectionDoesNot") @MainActor func testRedundantLTRDeclarationsPreserveGroupsAndChangedDirectionDoesNot() throws {
        let a = "<maligngroup/><mspace width='1em' mathbackground='red' height='1em'/><maligngroup/><mspace width='2em' height='1em'/>"
        let b = "<maligngroup/><mspace width='3em' height='1em'/><maligngroup/><mspace width='1em' height='1em'/>"
        for wrapper in ["mrow", "mstyle"] {
            let xml = "<mtable><mtr><mtd><\(wrapper) dir='ltr'>\(a)</\(wrapper)></mtd></mtr><mtr><mtd>\(b)</mtd></mtr></mtable>"
            let box = try innerBox(xml)
            #expect(abs(box.width - (5 * em)) <= 0.001)
            #expect(try abs(#require(shapes(box).first).minX - 0) <= 0.001)
            let changed = xml.replacingOccurrences(of: "dir='ltr'", with: "dir='rtl'")
            #expect(try abs(innerBox(changed).width - (4 * em)) <= 0.001)
        }
    }

    @Test("testChangedDirectionRetainsOneAtomicExtentInsideTheOuterLTRGroup") @MainActor func testChangedDirectionRetainsOneAtomicExtentInsideTheOuterLTRGroup() throws {
        let xml = "<mtable columnalign='left'><mtr><mtd><maligngroup/><mrow dir='rtl' mathbackground='red'><maligngroup/><mspace width='2em' height='1em'/><malignmark/></mrow><maligngroup/><mspace width='1em' height='1em' mathbackground='blue'/></mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mspace width='1em' height='1em' mathbackground='lime'/><maligngroup/><mspace width='3em' height='1em' mathbackground='black'/></mtd></mtr></mtable>"
        let box = try innerBox(xml), rects = shapes(box)
        #expect(abs(box.width - (5 * em)) <= 0.001)
        #expect(rects.count == 4)
        #expect(abs(rects[0].minX - 0) <= 0.001)
        #expect(abs(rects[0].maxX - rects[1].minX) <= 0.001)
        #expect(abs(rects[1].minX - rects[3].minX) <= 0.001)
        // The child has a zero authored advance but visible, overhanging ink.
        let child = "<mrow dir='rtl'><mpadded width='0px' lspace='-1em'><mspace width='2em' height='1em' mathbackground='red'/></mpadded></mrow>"
        let overhang = "<mtable columnalign='left'><mtr><mtd><maligngroup/>\(child)<maligngroup/><mspace width='1em' height='1em' mathbackground='blue'/></mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mspace width='1em' height='1em'/><maligngroup/><mspace width='1em' height='1em'/></mtd></mtr></mtable>"
        let overhanging = try innerBox(overhang), fills = shapes(overhanging)
        #expect(abs(overhanging.width - (3 * em)) <= 0.001)
        #expect(abs(fills[0].minX - 0) <= 0.001)
        #expect(abs(fills[0].maxX - fills[1].minX) <= 0.001)
        let ink = try #require(overhanging.inkBounds)
        #expect(ink.minX >= -0.001)
        #expect(ink.maxX <= overhanging.width + 0.001)
    }

    @Test("testMixedGlyphMarksKeepSharedNodeTextAndProviderBounds") @MainActor func testMixedGlyphMarksKeepSharedNodeTextAndProviderBounds() throws {
        let marks = Array(repeating: MathMLNode(name: "malignmark"), count: MathLimits.nodes - 1)
        let node = MathMLNode(name: "mn", children: marks + [MathMLNode(name: "mglyph", attributes: ["src": "g"])], text: "\u{FFFC}")
        #expect(throws: MathLayoutError.limitExceeded(.nodes)) { try markedBox(node, images: images()) }
        let largeAlt = "<mn><mglyph src='missing' alt='\(String(repeating: "1", count: MathLimits.textLength))'/><malignmark/>2</mn>"
        #expect(throws: MathLayoutError.limitExceeded(.textLength)) { try innerBox(largeAlt) }
        let calls = OSAllocatedUnfairLock(initialState: 0)
        let image = image()
        let provider = MathImageProvider { _ in calls.withLock { $0 += 1 }; return image }
        _ = try markedBox(element("<mn><mglyph src='g'/><malignmark/><mglyph src='g'/><malignmark/></mn>"), images: provider)
        #expect(calls.withLock { $0 } == 1, "alignment mapping must not resolve or lay out glyph prefixes again")
    }
    @Test("testRTLTokenMarksBesideImagesAndFallbacksRetainRenderedCoordinates") @MainActor func testRTLTokenMarksBesideImagesAndFallbacksRetainRenderedCoordinates() throws {
        for token in ["mi", "mn", "mo", "mtext", "ms"] {
            for glyph in ["src='g'", "src='missing' alt='WIDE' mathbackground='red'",
                          "fontfamily='STIX Two Math' index='65'"] {
                let images = glyph == "src='g'"
                let mark = try marked("<\(token) lquote='' rquote=''>1<mglyph \(glyph)/><malignmark/>3</\(token)>", rtl: true, images: images).mark
                let prefix = try innerBox("<mrow dir='rtl'><\(token) lquote='' rquote=''>1<mglyph \(glyph)/></\(token)></mrow>", images: images ? self.images() : nil)
                let expected = try token == "mtext" && glyph != "src='missing' alt='WIDE' mathbackground='red'"
                    ? innerBox("<mtext>3</mtext>").width : prefix.width
                #expect(abs(mark - expected) <= 0.001, Comment(rawValue: token))
            }
        }
        let body = "<mtable dir='rtl'><mtr><mtd><maligngroup/><mtext>1<mglyph src='g' width='1em'/><malignmark/>3</mtext></mtd></mtr>"
            + "<mtr><mtd><maligngroup/><mtext>123<mglyph src='g' width='2em'/><malignmark/>4</mtext></mtd></mtr></mtable>"
        let r = imageRects(try innerBox(body, images: images()))
        #expect(r.count == 2)
        #expect(abs(r[0].minX - r[1].minX) <= 0.001)
    }

    @Test("testRTLStretchedOperatorTokenEdgesUseDirectionAndRenderedWidth") @MainActor func testRTLStretchedOperatorTokenEdgesUseDirectionAndRenderedWidth() throws {
        for (text, end) in [("→<malignmark/>", true), ("<malignmark/>→", false)] {
            let stretched = try marked("<mover><mo>\(text)</mo><mspace width='8em'/></mover>", rtl: true)
            #expect(abs(stretched.mark - (end ? 0 : stretched.box.width)) <= 0.001)
        }
    }
}
